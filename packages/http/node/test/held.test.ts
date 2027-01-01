// The held read (A212, chapter 13), from the receiver's side: the file's held events read back byte for byte, every
// refusal by its name, then end to end over loopback — a consumer that writes `heldEvent`s on a stream it admits by
// the signed headers, cuts it, resumes after `Last-Event-ID`, says a lapsed cursor; and a reply with codes read
// against the solicitation the stream carried.

import { test } from "node:test";
import assert from "node:assert/strict";
import { createServer, type IncomingMessage, type ServerResponse } from "node:http";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { fakeSigner } from "./fake-signer.ts";
import { HELD_PAUSES_MS, HELD_PENDING_MAX, HeldReader, readHeld, reply, type Held, type StreamFetch } from "../src/client.ts";
import {
  Refused, checkExpected, fromWire, heldEvent, secretFromText, verify, type Message, type Reply, type Solicitation,
} from "../src/index.ts";

const VECTORS = new Map<string, string>();
for (const line of readFileSync(fileURLToPath(new URL("../../../../conformity/http-vectors.txt", import.meta.url)), "utf8").split(/\r?\n/)) {
  if (line.startsWith("#") || !line.trim()) continue;
  const i = line.indexOf("=");
  VECTORS.set(line.slice(0, i), line.slice(i + 1));
}
const v = (k: string): string => {
  const value = VECTORS.get(k);
  assert.ok(value !== undefined, k);
  return value;
};
const SIGNING = v("sig.secret");
const TS = Number(v("sig.timestamp"));
const HELD = ["notice", "solicitation", "statement"].map((k) => JSON.parse(v(`held.${k}`)) as string);

async function refusal(p: Promise<unknown>): Promise<unknown> {
  try {
    await p;
  } catch (e) {
    if (e instanceof Refused) return e.reason;
    throw e;
  }
  assert.fail("not refused");
}

test("the file's held events read back, whatever the pieces and the line ends; the keep-alive is skipped", async () => {
  const stream = ": \n\n" + HELD.join(": \n");
  for (const text of [stream, stream.replaceAll("\n", "\r\n"), stream.replaceAll("\n", "\r")]) {
    for (const size of [1, 7, text.length]) {
      const reader = new HeldReader(SIGNING);
      const got = [];
      for (let i = 0; i < text.length; i += size) got.push(...(await reader.feed(text.slice(i, i + size), TS)));
      assert.deepEqual(got.map((h) => [h.cursor, h.id, h.message.kind]), [
        ["c-41", v("sig.id"), "notice"], ["c-41", v("sig.id"), "solicitation"], ["c-41", v("sig.id"), "statement"],
      ], `${JSON.stringify(text.slice(0, 6))} by ${size}`);
    }
  }
});

test("a held event is refused by its name, never cleaned", async () => {
  const notice = HELD[0] as string;
  const cases: [string, number, unknown][] = [
    [notice.replace('fingerprint\\":\\"3f2a9c', 'fingerprint\\":\\"3f2a9d'), TS, { refusal: "Unsigned" }],
    [notice, TS + 301, { refusal: "Stale" }],
    [notice.replace("event: notice", "event: statement"), TS, { refusal: "Malformed", what: "event" }],
    [notice.replace("id: c-41", `id: ${JSON.parse(v("refuse.cursor_nul")) as string}`), TS, { refusal: "Malformed", what: "cursor" }],
    [notice.replace("id: c-41\n", ""), TS, { refusal: "Malformed", what: "cursor" }],
    [notice.replace("event: notice\n", "event: notice\nretry: 1\n"), TS, { refusal: "Malformed", what: "event" }],
    [notice.replace('"body":', '"more":"x","body":'), TS, { refusal: "Malformed", what: "data" }],
  ];
  for (const [text, now, wanted] of cases) {
    assert.deepEqual(await refusal(new HeldReader(SIGNING).feed(text, now)), wanted, text.slice(0, 60));
  }
});

// ── End to end, over loopback ──────────────────────────────────────────────────────────────────────────────────────

type Seen = { lastEventId: string | undefined; half: string };

function consumer(messages: Message[], asked: Solicitation) {
  const secret = secretFromText(SIGNING);
  const opened: Seen[] = [];
  const replies: Reply[] = [];
  let streams = 0;
  const now = (): number => Math.floor(Date.now() / 1000);
  const body = (req: IncomingMessage): Promise<string> =>
    new Promise((ok) => {
      let text = "";
      req.setEncoding("utf8");
      req.on("data", (c: string) => (text += c));
      req.on("end", () => ok(text));
    });
  const admitted = async (req: IncomingMessage, text: string): Promise<boolean> => {
    if (req.headers["x-ab-ante-attachment"] !== "cab/tk-1") return false;
    const h = (k: string): string => String(req.headers[k] ?? "");
    return verify(secret, h("webhook-id"), h("webhook-timestamp"), h("webhook-signature"), text, now()).then(() => true, () => false);
  };
  const server = createServer(async (req: IncomingMessage, res: ServerResponse) => {
    const text = await body(req);
    if (!(await admitted(req, text))) return void res.writeHead(401).end('{"code":"UNSIGNED"}');
    if (req.url === "/base/reply") {
      const r = fromWire(text) as Reply;
      try {
        checkExpected(r, asked);
      } catch {
        return void res.writeHead(422).end('{"code":"UNEXPECTED"}');
      }
      replies.push(r);
      return void res.writeHead(200, { "content-type": "application/json" }).end('{"recorded":true}');
    }
    if (req.url !== "/base/read" || req.headers.accept !== "text/event-stream") return void res.writeHead(404).end();
    const lastEventId = req.headers["last-event-id"] as string | undefined;
    opened.push({ lastEventId, half: (JSON.parse(text) as { half: string }).half });
    // The cursor is `c-<n>`, n messages read; one the consumer did not give is no longer kept.
    const from = lastEventId === undefined ? 0 : Number(/^c-(\d+)$/.exec(lastEventId)?.[1] ?? NaN);
    if (!Number.isInteger(from) || from > messages.length) return void res.writeHead(410).end('{"code":"READ_LAPSED"}');
    streams += 1;
    res.writeHead(200, { "content-type": "text/event-stream", "cache-control": "no-store" });
    res.write(": \n\n");
    // The first stream is cut after one event: the receiver resumes after its cursor.
    const until = streams === 1 ? Math.min(from + 1, messages.length) : messages.length;
    for (let n = from; n < until; n++) {
      res.write(await heldEvent(secret, `w-${n}`, now(), messages[n] as Message, `c-${n + 1}`));
    }
    if (streams === 1) return void res.end();
  });
  return { server, opened, replies };
}

test("end to end: held read with a cut and a resumption, a lapsed cursor said, a reply with codes recorded", async () => {
  const asked = fromWire(v("wire.solicitation_codes")) as Solicitation;
  const notice = fromWire(v("wire.notice"));
  const { server, opened, replies } = consumer([notice, asked], asked);
  await new Promise<void>((ok) => server.listen(0, "localhost", ok));
  // The address the server is bound to, as it says it: the client calls that one, never a name to resolve again.
  const { address, family, port } = server.address() as { address: string; family: string; port: number };
  const host = family === "IPv6" ? `[${address}]` : address;
  const a = { base: `http://${host}:${port}/base`, attachment: "cab/tk-1", secret: SIGNING };
  const clock = (): number => Math.floor(Date.now() / 1000);
  const stop = new AbortController();
  const got: Held[] = [];
  const paused: number[] = [];
  const sleep = async (ms: number): Promise<void> => void paused.push(ms);
  try {
    for await (const held of readHeld(fetch, a, "ab_ante", "c-old", clock, { signal: stop.signal, sleep })) {
      got.push(held);
      if (got.filter((h) => h.kind === "message").length === 2) stop.abort();
    }
    assert.deepEqual(got.map((h) => (h.kind === "message" ? [h.cursor, h.id, h.message.kind] : "lapsed")), [
      "lapsed", ["c-1", "w-0", "notice"], ["c-2", "w-1", "solicitation"],
    ]);
    assert.deepEqual(opened, [
      { lastEventId: "c-old", half: "ab_ante" },
      { lastEventId: undefined, half: "ab_ante" },
      { lastEventId: "c-1", half: "ab_ante" },
    ]);
    assert.deepEqual(paused, [HELD_PAUSES_MS[0]], "a pause after the lapsed opening, none after the cut that gave an event");
    const s = got[2]?.kind === "message" ? (got[2].message as Solicitation) : assert.fail("no solicitation");
    assert.ok(s.answer !== null && s.expected[0] !== undefined);
    const codes = Object.fromEntries(Object.entries(s.codes).map(([k, n]) => [k, "x".repeat(n)]));
    await reply(fetch, a, { id: "r-9", solicitation: s.id, answer: s.answer, outcome: "accept", expected: s.expected[0], codes }, clock());
    assert.deepEqual(replies.map((r) => [r.id, r.codes]), [["r-9", codes]]);
    const longer = Object.fromEntries(Object.entries(codes).map(([k, val]) => [k, val + "x"]));
    await assert.rejects(
      reply(fetch, a, { id: "r-10", solicitation: s.id, answer: s.answer, outcome: "accept", expected: s.expected[0], codes: longer }, clock()),
      /422 UNEXPECTED/,
    );
  } finally {
    server.closeAllConnections();
    await new Promise<void>((ok) => server.close(() => ok()));
  }
});

// ── L-1 and L-2 ────────────────────────────────────────────────────────────────────────────────────────────────────

const stream = (text: string): ReadableStream<Uint8Array> =>
  new ReadableStream({ start: (c) => (text && c.enqueue(new TextEncoder().encode(text)), c.close()) });
const a = { base: "https://consumer.example/base", attachment: "cab/tk-1", secret: SIGNING };

test("L-1 — openings that give nothing verified are paused, longer each time, up to the last", async () => {
  let opened = 0;
  const fetch: StreamFetch = async () => (opened++, { status: 200, body: stream(": \n\n"), text: async () => "" });
  const paused: number[] = [];
  const stop = new AbortController();
  const sleep = async (ms: number): Promise<void> => {
    paused.push(ms);
    if (paused.length === HELD_PAUSES_MS.length + 2) stop.abort();
  };
  for await (const _ of readHeld(fetch, a, "ab_ante", null, () => TS, { signal: stop.signal, sleep })) assert.fail("nothing to give");
  assert.deepEqual(paused, [...HELD_PAUSES_MS, HELD_PAUSES_MS.at(-1), HELD_PAUSES_MS.at(-1)]);
  assert.equal(opened, HELD_PAUSES_MS.length + 2);
});

test("L-1 — a second 410 with no cursor sent ends the read by its name", async () => {
  const sent: (string | undefined)[] = [];
  const fetch: StreamFetch = async (_url, init) => (
    sent.push(init.headers["last-event-id"]), { status: 410, body: stream('{"code":"READ_LAPSED"}'), text: async () => "" }
  );
  const got: Held[] = [];
  await assert.rejects(
    (async () => {
      for await (const h of readHeld(fetch, a, "ab_ante", "c-old", () => TS, { sleep: async () => undefined })) got.push(h);
    })(),
    (e: unknown) => e instanceof Error && e.message === "410 READ_LAPSED",
  );
  assert.deepEqual(got, [{ kind: "lapsed" }]);
  assert.deepEqual(sent, ["c-old", undefined]);
});

test("L-2 — what waits for its end is bounded: a line, an event, a refusal's body", async () => {
  const at = HELD_PENDING_MAX + 1;
  assert.deepEqual(await refusal(new HeldReader(SIGNING).feed("x".repeat(at), TS)), { refusal: "Malformed", what: "event" });
  const reader = new HeldReader(SIGNING);
  const half = Math.ceil(at / 2);
  await reader.feed(`data: ${"x".repeat(half)}\n`, TS);
  assert.deepEqual(await refusal(reader.feed(`id: ${"y".repeat(half)}\n`, TS)), { refusal: "Malformed", what: "event" });
  assert.deepEqual(await new HeldReader(SIGNING).feed("x".repeat(HELD_PENDING_MAX), TS), [], "the bound itself is held");
  let pulled = 0;
  const endless = new ReadableStream<Uint8Array>({
    pull: (c) => (pulled++, c.enqueue(new TextEncoder().encode("y".repeat(4096)))),
  });
  const fetch: StreamFetch = async () => ({ status: 500, body: endless, text: async () => assert.fail("never read whole") });
  await assert.rejects(
    (async () => {
      for await (const _ of readHeld(fetch, a, "ab_ante", null, () => TS)) assert.fail("nothing to give");
    })(),
    (e: unknown) => e instanceof Error && e.message === "500 refused",
  );
  assert.ok(pulled * 4096 <= HELD_PENDING_MAX + 2 * 4096, `read ${pulled * 4096} characters of a refusal`);
});

test("remark (a) — a fetch that fails before the headers ends the read and leaves no timer behind", async () => {
  const fetch: StreamFetch = async () => {
    throw new TypeError("fetch failed");
  };
  await assert.rejects(
    (async () => {
      for await (const _ of readHeld(fetch, a, "ab_ante", null, () => TS)) assert.fail("nothing to give");
    })(),
    /fetch failed/,
  );
});

// ── The browser target's Signer (A213) ────────────────────────────────────────────────────────────────────────────

test("a held read verifies by a Signer: the file's events read back, its refusals by their names", async () => {
  const signer = fakeSigner(SIGNING);
  const reader = new HeldReader(signer);
  const got = await reader.feed(HELD.join(""), TS);
  assert.deepEqual(got.map((h) => h.message.kind), ["notice", "solicitation", "statement"]);
  assert.equal(signer.verified, 3);
  const notice = HELD[0] as string;
  const tampered = notice.replace('fingerprint\\":\\"3f2a9c', 'fingerprint\\":\\"3f2a9d');
  assert.notEqual(tampered, notice);
  assert.deepEqual(await refusal(new HeldReader(signer).feed(tampered, TS)), { refusal: "Unsigned" });
  assert.deepEqual(await refusal(new HeldReader(signer).feed(notice, TS + 301)), { refusal: "Stale" });
});

test("W-3 — only « Stale » and « Unsigned » become refusals; anything else a Signer throws is thrown again as it is", async () => {
  const thrown = new Error("the signer was closed with its session");
  const closed = { sign: () => "", verify: () => { throw thrown; } };
  await assert.rejects(new HeldReader(closed).feed(HELD[0] as string, TS), (e: unknown) => e === thrown);
  const near = { sign: () => "", verify: () => { throw new Error("Stale "); } };
  await assert.rejects(new HeldReader(near).feed(HELD[0] as string, TS), (e: unknown) => !(e instanceof Refused) && (e as Error).message === "Stale ");
  const odd = { sign: () => "", verify: () => { throw "Unsigned"; } };
  await assert.rejects(new HeldReader(odd).feed(HELD[0] as string, TS), (e: unknown) => e === "Unsigned");
});

test("outside a secure context, readHeld opens by a Signer and verifies by it; a mixed attachment sends nothing", async () => {
  const signer = fakeSigner(SIGNING);
  const opened: Record<string, string>[] = [];
  const fetch: StreamFetch = async (_url, init) => (
    opened.push(init.headers), { status: 200, body: stream(HELD[0] as string), text: async () => "" }
  );
  const real = Object.getOwnPropertyDescriptor(globalThis, "crypto");
  const random = globalThis.crypto.getRandomValues.bind(globalThis.crypto);
  Object.defineProperty(globalThis, "crypto", { value: { getRandomValues: random }, configurable: true, writable: true });
  const got: Held[] = [];
  try {
    const stop = new AbortController();
    const signed = { base: a.base, attachment: a.attachment, signer };
    for await (const h of readHeld(fetch, signed, "ab_ante", null, () => TS, { signal: stop.signal, sleep: async () => undefined })) {
      got.push(h);
      stop.abort();
    }
    await assert.rejects(
      (async () => {
        for await (const _ of readHeld(fetch, { ...signed, secret: SIGNING }, "ab_ante", null, () => TS)) assert.fail("nothing");
      })(),
      (e: unknown) => e instanceof Refused && e.reason.refusal === "Malformed" && e.reason.what === "signer",
    );
  } finally {
    Object.defineProperty(globalThis, "crypto", real as PropertyDescriptor);
  }
  assert.equal(got.length, 1);
  assert.equal(opened.length, 1, "the mixed attachment opened nothing");
  const h = opened[0] as Record<string, string>;
  await verify(secretFromText(SIGNING), h["webhook-id"] ?? "", h["webhook-timestamp"] ?? "", h["webhook-signature"] ?? "", '{"half":"ab_ante"}', TS);
  assert.ok(signer.signed === 1 && signer.verified === 1);
});
