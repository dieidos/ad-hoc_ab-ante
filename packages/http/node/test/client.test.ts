// The client side of `packages/http/`, against a consumer stub that verifies like a consumer: every signed call checked as
// received, a key admitted only by its header, a lapsed cursor refused by its name.

import { test } from "node:test";
import assert from "node:assert/strict";
import { Answered, checkedReply, ask, attachByKey, detachByKey, keyed, observe, read, readHeld, receive, reply, type Fetch, type StreamFetch } from "../src/client.ts";
import { type Solicitation, type Reply, toWire, Refused, importSecret, secretFromText, sign, verify } from "../src/index.ts";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { fakeSigner } from "./fake-signer.ts";

// The vector's own secret (the Standard Webhooks example), read from the file — never written here (A31).
const VECTORS = readFileSync(fileURLToPath(new URL("../../../../conformity/http-vectors.txt", import.meta.url)), "utf8");
const SIGNING = (/^sig\.secret=(.*)$/m.exec(VECTORS) as RegExpExecArray)[1] as string;
const NOW = 1_700_000_000;
const PAGE = '{"spec":"ad-hoc-ab-ante-http/1","messages":[],"cursor":"c-3"}';

function stub(): { fetch: Fetch; seen: { path: string; headers: Record<string, string>; body: string }[] } {
  const seen: { path: string; headers: Record<string, string>; body: string }[] = [];
  const fetch: Fetch = async (url, init) => {
    const path = new URL(url).pathname.replace(/^\/base\//, "");
    seen.push({ path, headers: init.headers, body: init.body });
    const out = (status: number, body: unknown) => ({ status, text: async () => JSON.stringify(body) });
    if (path.startsWith("key/")) {
      if (init.headers["x-ab-ante-key"] !== "cab/dk_1") return out(401, { code: "ATTACHMENT_REFUSED" });
      return path === "key/attach"
        ? out(200, { ticket: "tk-1", attachment: "cab/tk-1", secret: SIGNING })
        : out(200, { detached: true });
    }
    const h = init.headers;
    await verify(secretFromText(SIGNING), h["webhook-id"] ?? "", h["webhook-timestamp"] ?? "", h["webhook-signature"] ?? "", init.body, NOW);
    if (path === "read") {
      return JSON.parse(init.body).cursor === "c-0" ? out(410, { code: "READ_LAPSED" }) : out(200, { page: PAGE });
    }
    return out(200, { ok: true });
  };
  return { fetch, seen };
}

test("a platform subscribes with the key, reads, replies, asks, and unsubscribes", async () => {
  const { fetch, seen } = stub();
  const a = await attachByKey(fetch, "https://consumer.example/base", "cab/dk_1", {
    platform: "n8n", endpoint: null, spaces: ["board.solicitation"], ab_ante: "pull", ad_hoc: "pull",
  });
  assert.deepEqual(a, { base: "https://consumer.example/base", attachment: "cab/tk-1", secret: SIGNING, observe: null });
  assert.equal((await read(fetch, a, "ab_ante", null, NOW)).cursor, "c-3");
  assert.equal(seen.at(-1)?.body, '{"half":"ab_ante","cursor":null}', "the half and the cursor, both always there");
  await reply(fetch, a, { id: "r-1", solicitation: "msg-2", answer: "tok-1", outcome: "accept", expected: "yes" }, NOW);
  await ask(fetch, a, { id: "a-1", space: "board.solicitation:x", request: "raised_hand", codes: { person: "pt-1" } }, NOW);
  assert.equal(await detachByKey(fetch, a.base, "cab/dk_1", a.attachment), true);
  assert.deepEqual(seen.map((s) => s.path), ["key/attach", "read", "reply", "ask", "key/detach"]);
  assert.ok(seen.slice(1, 4).every((s) => s.headers["x-ab-ante-attachment"] === "cab/tk-1"));
});

test("a wrong key and a lapsed cursor are refused by their names", async () => {
  const { fetch } = stub();
  await assert.rejects(
    attachByKey(fetch, "https://consumer.example/base", "cab/dk_x", {
      platform: "zapier", endpoint: "https://hooks.example/h", spaces: ["board.effect"], ab_ante: "push", ad_hoc: "pull",
    }),
    (e: unknown) => e instanceof Answered && e.code === "ATTACHMENT_REFUSED",
  );
  const a = { base: "https://consumer.example/base", attachment: "cab/tk-1", secret: SIGNING };
  await assert.rejects(read(fetch, a, "ab_ante", "c-0", NOW), (e: unknown) => e instanceof Answered && e.code === "READ_LAPSED");
});

test("N1 — without WebCrypto, a signed call is refused by name before anything is sent", async () => {
  const sent: string[] = [];
  const fetch: Fetch = async (url) => {
    sent.push(url);
    return { status: 200, text: async () => "{}" };
  };
  const a = { base: "https://consumer.example/base", attachment: "cab/tk-1", secret: SIGNING };
  const real = Object.getOwnPropertyDescriptor(globalThis, "crypto");
  Object.defineProperty(globalThis, "crypto", { value: undefined, configurable: true, writable: true });
  try {
    await assert.rejects(read(fetch, a, "ab_ante", null, NOW), (e: unknown) => e instanceof Refused && e.reason.refusal === "CryptoUnavailable");
  } finally {
    Object.defineProperty(globalThis, "crypto", real as PropertyDescriptor);
  }
  assert.deepEqual(sent, []);
});

test("a page keeps the key, not the text: keyed() drops the secret, and every call still verifies (W3)", async () => {
  const { fetch, seen } = stub();
  const given = { base: "https://consumer.example/base", attachment: "cab/tk-1", secret: SIGNING };
  const a = await keyed(given);
  assert.equal("secret" in a, false);
  assert.equal(a.key?.extractable, false);
  assert.equal(JSON.stringify(a).includes(SIGNING.slice(6)), false);
  assert.equal((await read(fetch, a, "ab_ante", null, NOW)).cursor, "c-3");
  await reply(fetch, a, { id: "r-2", solicitation: "msg-2", answer: "tok-1", outcome: "accept", expected: "yes",
    codes: { reaction: "joy", idea: "i-12" } }, NOW);
  const sent = seen.at(-1)!;
  assert.ok(sent.body.includes('"expected":"yes","codes":{"idea":"i-12","reaction":"joy"},"sentence":null'), sent.body);
  const plain = seen.find((s) => s.path === "read")!;
  assert.equal(plain.body.includes("codes"), false);
});

test("a reply without codes is the reply of before, byte for byte (A214)", async () => {
  const { fetch, seen } = stub();
  const a = { base: "https://consumer.example/base", attachment: "cab/tk-1", secret: SIGNING };
  await reply(fetch, a, { id: "r-1", solicitation: "msg-2", answer: "tok-1", outcome: "accept", expected: "yes" }, NOW);
  assert.equal(seen.at(-1)!.body,
    '{"spec":"ad-hoc-ab-ante-http/1","kind":"reply","id":"r-1","solicitation":"msg-2","answer":"tok-1","outcome":"accept","expected":"yes","sentence":null,"provenance":"dictated"}');
});

test("a push is received with an imported key as with the text", async () => {
  const body = '{"spec":"ad-hoc-ab-ante-http/1","kind":"notice","id":"msg-1","space":"board.solicitation:d","fingerprint":"ab"}';
  const headers = { "webhook-id": "w-1", "webhook-timestamp": String(NOW), "webhook-signature": await sign(secretFromText(SIGNING), "w-1", NOW, body) };
  const key = await importSecret(SIGNING);
  assert.equal((await receive(headers, body, key, NOW)).message.kind, "notice");
  await assert.rejects(receive(headers, body.replace("ab", "cd"), key, NOW));
});

test("a push is received as sent, and a tampered one is refused", async () => {
  const body = '{"spec":"ad-hoc-ab-ante-http/1","kind":"notice","id":"msg-1","space":"board.solicitation:d","fingerprint":"ab"}';
  const headers = { "webhook-id": "w-1", "webhook-timestamp": String(NOW), "webhook-signature": await sign(secretFromText(SIGNING), "w-1", NOW, body) };
  assert.equal((await receive(headers, body, SIGNING, NOW)).message.kind, "notice");
  await assert.rejects(receive(headers, body.replace("ab", "cd"), SIGNING, NOW));
});

test("an observation goes to the path the attachment named, resolved, signed, and nowhere without one (A204)", async () => {
  const seen: { url: string; body: string; headers: Record<string, string> }[] = [];
  const fetch: Fetch = async (url, init) => {
    seen.push({ url, body: init.body, headers: init.headers });
    if (url.endsWith("/key/attach")) {
      return { status: 200, text: async () => JSON.stringify({ attachment: "cab/tk-1", secret: SIGNING, observe: "../shadow" }) };
    }
    const h = init.headers;
    await verify(secretFromText(SIGNING), h["webhook-id"] ?? "", h["webhook-timestamp"] ?? "", h["webhook-signature"] ?? "", init.body, NOW);
    return { status: 200, text: async () => JSON.stringify({ ok: true, status: "observed" }) };
  };
  const a = await attachByKey(fetch, "https://consumer.example/api/zdr/sortie", "cab/dk_1", {
    platform: "n8n", endpoint: null, spaces: ["board.effect"], ab_ante: "pull", ad_hoc: "pull",
  });
  assert.equal(a.observe, "../shadow");
  const out = await observe(fetch, a, { id: "o-1", space: "board.effect", codes: { tool: "invoices_create", person: "pt-1" },
    provenance: "generated" }, NOW);
  assert.equal(out["status"], "observed");
  assert.equal(seen[1]?.url, "https://consumer.example/api/zdr/shadow", "the consumer's own Shadow door");
  assert.equal(seen[1]?.headers["x-ab-ante-attachment"], "cab/tk-1");
  assert.match(seen[1]?.body ?? "", /"kind":"observation".*"codes":\{"person":"pt-1","tool":"invoices_create"\}/);
  await assert.rejects(observe(fetch, { ...a, observe: null }, { id: "o-2", space: "board.effect", codes: {},
    provenance: "generated" }, NOW), (e: unknown) => e instanceof Answered && e.code === "NO_OBSERVATION_DOOR");
  assert.equal(seen.length, 2, "nothing sent without a door");
});


// ── The browser target's Signer (A213: the second form, outside a secure context) ─────────────────────────────────

const v = (k: string): string => (new RegExp(`^${k.replace(".", "\\.")}=(.*)$`, "m").exec(VECTORS) as RegExpExecArray)[1] as string;

/** Runs `f` with a `crypto` that has `getRandomValues` and no `subtle`, as a page served in plain HTTP has it. */
async function outsideSecureContext<T>(f: () => Promise<T>, crypto: unknown = { getRandomValues: globalThis.crypto.getRandomValues.bind(globalThis.crypto) }): Promise<T> {
  const real = Object.getOwnPropertyDescriptor(globalThis, "crypto");
  Object.defineProperty(globalThis, "crypto", { value: crypto, configurable: true, writable: true });
  try {
    return await f();
  } finally {
    Object.defineProperty(globalThis, "crypto", real as PropertyDescriptor);
  }
}

test("the Signer signs the sig.* vector byte for byte, as the port does", async () => {
  const s = fakeSigner(v("sig.secret"));
  const ts = Number(v("sig.timestamp"));
  assert.equal(s.sign(v("sig.id"), BigInt(ts), v("sig.body")), v("sig.signature"));
  assert.equal(await sign(secretFromText(v("sig.secret")), v("sig.id"), ts, v("sig.body")), v("sig.signature"));
});

test("outside a secure context, a Signer's attachment reads, replies, asks and observes, each call verified", async () => {
  const seen: { path: string; headers: Record<string, string>; body: string }[] = [];
  const fetch: Fetch = async (url, init) => {
    seen.push({ path: new URL(url).pathname.replace(/^\/base\//, ""), headers: init.headers, body: init.body });
    return { status: 200, text: async () => (url.endsWith("/read") ? JSON.stringify({ page: PAGE }) : "{}") };
  };
  const signer = fakeSigner(SIGNING);
  const a = { base: "https://consumer.example/base", attachment: "cab/tk-1", observe: "observe", signer };
  await outsideSecureContext(async () => {
    assert.equal((await read(fetch, a, "ab_ante", null, NOW)).cursor, "c-3");
    await reply(fetch, a, { id: "r-1", solicitation: "msg-2", answer: "tok-1", outcome: "accept", expected: "yes" }, NOW);
    await ask(fetch, a, { id: "a-1", space: "board.solicitation:x", request: "raised_hand", codes: { person: "pt-1" } }, NOW);
    await observe(fetch, a, { id: "o-1", space: "board.effect", codes: {}, provenance: "generated" }, NOW);
  });
  assert.equal(signer.signed, 4);
  assert.deepEqual(seen.map((s) => s.path), ["read", "reply", "ask", "observe"]);
  for (const s of seen) {
    const h = s.headers;
    assert.match(h["webhook-id"] ?? "", /^msg_[0-9a-f]{24}$/);
    await verify(secretFromText(SIGNING), h["webhook-id"] ?? "", h["webhook-timestamp"] ?? "", h["webhook-signature"] ?? "", s.body, NOW);
  }
});

test("W-2 — outside a secure context, a secret is refused by name; a Signer without getRandomValues too", async () => {
  const sent: string[] = [];
  const fetch: Fetch = async (url) => (sent.push(url), { status: 200, text: async () => "{}" });
  const base = { base: "https://consumer.example/base", attachment: "cab/tk-1" };
  const unavailable = (e: unknown) => e instanceof Refused && e.reason.refusal === "CryptoUnavailable";
  await outsideSecureContext(() => assert.rejects(read(fetch, { ...base, secret: SIGNING }, "ab_ante", null, NOW), unavailable));
  await outsideSecureContext(
    () => assert.rejects(read(fetch, { ...base, signer: fakeSigner(SIGNING) }, "ab_ante", null, NOW), unavailable),
    {},
  );
  assert.deepEqual(sent, []);
});

test("W-2 — one form per attachment: a Signer with a secret or a key, or a Signer that is not one, is Malformed", async () => {
  const sent: string[] = [];
  const fetch: Fetch = async (url) => (sent.push(url), { status: 200, text: async () => "{}" });
  const base = { base: "https://consumer.example/base", attachment: "cab/tk-1" };
  const signer = fakeSigner(SIGNING);
  const malformed = (e: unknown) => e instanceof Refused && e.reason.refusal === "Malformed" && e.reason.what === "signer";
  const mixed = [
    { ...base, signer, secret: SIGNING },
    { ...base, signer, key: await importSecret(SIGNING) },
    { ...base, signer: { sign: () => "v1,x" } as never },
  ];
  for (const a of mixed) await assert.rejects(read(fetch, a, "ab_ante", null, NOW), malformed);
  assert.deepEqual(sent, []);
  assert.equal(signer.signed, 0, "nothing signed, by no form");
});

test("checkedReply binds approval to the exact request, ticket and body through async approval", async () => {
  const a = { base: "https://example.org", attachment: "room/1", secret: SIGNING };
  const q: Solicitation = { kind: "solicitation", id: "q", space: "review", recipient: { role: "reader" },
    reason: "review", expected: ["yes"], codes: {}, expiry: { deadline: NOW + 1, lapse: "remind" },
    sentence: null, answer: "token", follows: null };
  const r: Reply = { kind: "reply", id: "r", solicitation: "q", answer: "token", outcome: "accept",
    expected: "yes", codes: {}, sentence: null, provenance: "dictated" };
  const body = toWire(r);
  let calls = 0;
  const send: Fetch = async (url, init) => {
    calls++;
    assert.equal(url, "https://example.org/reply");
    assert.equal(init.headers["x-ab-ante-attachment"], "room/1");
    assert.equal(init.body, body);
    assert.equal(Reflect.get(init, "redirect"), "error");
    return { status: 200, text: async () => "{}" };
  };
  let now = NOW;
  const clock = () => now;
  for (const change of [{ solicitation: "other" }, { answer: "other" }, { expected: "no" }, { codes: { private: "x" } }])
    await assert.rejects(checkedReply(send, a, q, { ...r, ...change }, () => true, clock), Refused);
  await assert.rejects(checkedReply(send, a, q, r, () => false, clock), Refused);
  await assert.rejects(checkedReply(send, a, q, r, async () => { now++; return true; }, clock), Refused);
  assert.equal(calls, 0);
  now = NOW;
  await checkedReply(send, a, q, r, async (url, ticket, wire) => {
    assert.deepEqual([url, ticket, wire], ["https://example.org/reply", "room/1", body]);
    a.base = "https://other.example";
    a.attachment = "other";
    r.sentence = "private";
    return true;
  }, clock);
  assert.equal(calls, 1);
});

const inClear = (e: unknown): boolean => e instanceof Refused && e.message === "malformed address";

test("an address passes or is refused as the shared list says, before anything is sent", async () => {
  const list = readFileSync(fileURLToPath(new URL("../../../../conformity/addresses.txt", import.meta.url)), "utf8");
  const lines = list.split(/\r?\n/).filter((l) => l && !l.startsWith("#"))
    .map((l) => l.replace(/(\d+)-(\d+)-(\d+)-(\d+)/, "$1.$2.$3.$4").split("\t") as [string, string]);
  const told: string[] = [];
  const fetch: Fetch = async (url) => (told.push(url), { status: 200, text: async () => '{"detached":true}' });
  for (const [passes, base] of lines) {
    told.length = 0;
    if (passes === "yes") assert.equal(await detachByKey(fetch, base, "cab/dk_1", "cab/tk-1"), true, base);
    else await assert.rejects(detachByKey(fetch, base, "cab/dk_1", "cab/tk-1"), inClear, base);
    assert.equal(told.length, passes === "yes" ? 1 : 0, base);
  }
  assert.deepEqual([lines.filter(([p]) => p === "yes").length, lines.filter(([p]) => p === "no").length], [9, 28]);
});

test("no call leaves in clear, and an observation goes only where a call may", async () => {
  const told: string[] = [];
  const fetch: Fetch = async (url) => (told.push(url), { status: 200, text: async () => "{}" });
  const a = { base: "http://consumer.example/base", attachment: "cab/tk-1", secret: SIGNING, observe: "observe" };
  const chosen = { id: "r-1", solicitation: "m", answer: "t", outcome: "decline" as const, expected: null };
  const o = { id: "o", space: "s", codes: {}, provenance: "generated" as const };
  const wanted = { platform: "webhook", endpoint: null, spaces: [], ab_ante: "pull", ad_hoc: "pull" } as const;
  for (const call of [
    () => attachByKey(fetch, a.base, "cab/dk_1", { ...wanted, spaces: [] }), () => detachByKey(fetch, a.base, "cab/dk_1", a.attachment),
    () => read(fetch, a, "ad_hoc", null, NOW), () => reply(fetch, a, chosen, NOW),
    () => ask(fetch, a, { id: "a", space: "s", request: "raised_hand", codes: {} }, NOW), () => observe(fetch, a, o, NOW),
    async () => { for await (const _ of readHeld(fetch as unknown as StreamFetch, a, "ab_ante", null, () => NOW)) assert.fail("read"); },
  ]) await assert.rejects(call, inClear, String(call));
  assert.deepEqual(told, []);
  const safe = { ...a, base: "https://consumer.example/base" };
  for (const path of ["http://other.example/o", "HTTP://other.example/o", "http://localhost@other.example/", "ftp://other.example/o"]) {
    await assert.rejects(observe(fetch, { ...safe, observe: path }, o, NOW), inClear, path);
  }
  assert.deepEqual(told, []);
  for (const path of ["../o", "//other.example/o", "http://localhost:8080/o"]) await observe(fetch, { ...safe, observe: path }, o, NOW);
  assert.deepEqual(told, ["https://consumer.example/o", "https://other.example/o", "http://localhost:8080/o"]);
});
