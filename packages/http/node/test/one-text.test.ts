// A221 — one message has one text; a writer refuses what its reader refuses; the door's bodies are the file's.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { Answered, attachByKey, detachByKey, HELD_QUIET_S, HeldReader, read, readHeld } from "../src/client.ts";
import { destinationAllowed } from "../src/destination.ts";
import {
  EVENT_MAX, MESSAGE_MAX, PAGE_MAX, Refused, SPEC, fromWire, heldEvent, pageFromWire, pageToWire, secretFromText, sign, toWire, verify,
  type Statement,
} from "../src/index.ts";

const V = new Map(
  readFileSync(new URL("../../../../conformity/http-vectors.txt", import.meta.url), "utf8").split(/\r?\n/)
    .filter((l) => l !== "" && !l.startsWith("#"))
    .map((l) => [l.slice(0, l.indexOf("=")), l.slice(l.indexOf("=") + 1)] as const),
);
const v = (key: string): string => V.get(key) ?? assert.fail(key);
const NOW = 1_614_265_330;
const key = new Uint8Array(32).fill(7);
const statement = (content: string): Statement =>
  ({ kind: "statement", id: "s", session_id: "s", author: "a", content, space: "s.x" });
const malformed = (what = ""): ((e: unknown) => boolean) =>
  (e) => e instanceof Refused && e.message.startsWith(`malformed ${what}`);

test("A221 — every form of the file is refused, alone and in a page", () => {
  const forms = [...V].filter(([k]) => k.startsWith("form.") && !V.get(k)!.startsWith("["));
  assert.ok(forms.length >= 15);
  for (const [key, text] of forms) {
    assert.throws(() => fromWire(text), malformed(), key);
    assert.throws(() => pageFromWire(`{"spec":"${SPEC}","messages":[${text}],"cursor":"c"}`), malformed(), key);
  }
  assert.equal(toWire(fromWire(v("text.escapes"))), v("text.escapes"));
  assert.ok(toWire(statement("\u2028\u2029")).includes("\u2028\u2029"));
  assert.throws(() => fromWire("[".repeat(10_000)), malformed());
  assert.throws(() => pageFromWire("[".repeat(1_000_000)), malformed());
});

test("A221 — a writer refuses what its reader refuses, and the bounds hold", async () => {
  assert.throws(() => toWire(statement("")), malformed("content"));
  assert.throws(() => toWire(statement("\ud800")), malformed());
  const room = MESSAGE_MAX - toWire(statement("x")).length + 1;
  assert.equal(toWire(statement("x".repeat(room))).length, MESSAGE_MAX);
  assert.throws(() => toWire(statement("x".repeat(room + 1))), malformed("size"));
  assert.throws(() => toWire(statement("\u00e9".repeat(room))), malformed("size"));
  const quotes = statement('"'.repeat(Math.floor(room / 2)));
  pageToWire({ messages: [quotes], cursor: "c" });
  assert.ok((await heldEvent(key, "i".repeat(64), 1, quotes, "c".repeat(256))).length <= EVENT_MAX);
  const many = Array.from({ length: Math.floor(PAGE_MAX / MESSAGE_MAX) + 1 }, () => statement("x".repeat(room)));
  assert.throws(() => pageToWire({ messages: many, cursor: "c" }), malformed("size"));
});

test("A221 — a timestamp and an id have one spelling", async () => {
  for (const text of [...(JSON.parse(v("form.timestamps")) as string[]), "9".repeat(5000), "1614265330\n"]) {
    await assert.rejects(verify(key, "m", text, "v1,x", "b", NOW), malformed("timestamp"), text);
  }
  for (const id of JSON.parse(v("form.webhook_ids")) as string[]) {
    await assert.rejects(sign(key, id, 1, "b"), malformed("id"), id);
    await assert.rejects(verify(key, id, "1", "v1,x", "b", 1), malformed("id"), id);
  }
  await assert.rejects(sign(key, "m", 2 ** 53, "b"), malformed("timestamp"));
  await verify(key, "m", "0", await sign(key, "m", 0, "b"), "b", 0);
});

test("A221 — a cursor and a secret have one spelling", async () => {
  for (const cursor of [...(JSON.parse(v("form.cursors")) as string[]), "\ud800"]) {
    await assert.rejects(heldEvent(key, "m", 1, statement("x"), cursor), malformed("cursor"), cursor);
    assert.throws(() => pageToWire({ messages: [], cursor }), malformed(), cursor);
  }
  for (const text of JSON.parse(v("form.secrets")) as string[]) assert.throws(() => secretFromText(text), malformed("secret"), text);
  const good = await sign(key, "m", 1, "b");
  const next = String.fromCharCode(good.charCodeAt(good.length - 2) + 1);
  for (const odd of [good.replace("=", ""), `${good.slice(0, -2)}${next}=`, `${good.slice(0, 9)}\n${good.slice(9)}`]) {
    await assert.rejects(verify(key, "m", "1", odd, "b", 1), /unsigned/i);
  }
});

test("A221 — half a pair is refused, and a clock that is no number is stale", async () => {
  await assert.rejects(sign(key, "m", 1, "\ud800"), malformed("wire form"));
  await assert.rejects(verify(key, "m", "1", "v1,x", "\ud800", 1), malformed("wire form"));
  await assert.rejects(verify(key, "m", "1", await sign(key, "m", 1, "b"), "b", Number.NaN), /stale/i);
});

test("A221 — an answer that is no object is a refusal, and closing while opening ends the read", async () => {
  const a = { base: "https://host.example", attachment: "room/t", secret: v("sig.secret"), observe: null };
  for (const text of ["null", "[]", "1", "{"]) {
    await assert.rejects(read(async () => ({ status: 400, text: async () => text }), a, "ab_ante", null, NOW),
      (e: unknown) => e instanceof Answered && e.status === 400);
  }
  const closing = new AbortController();
  const fetch = (_: string, init: { signal?: AbortSignal | null }): Promise<never> => new Promise((_ok, refuse) => {
    init.signal?.addEventListener("abort", () => refuse(new DOMException("closed", "AbortError")));
    setTimeout(() => closing.abort(), 10);
  });
  for await (const _ of readHeld(fetch, a, "ab_ante", null, () => NOW, { signal: closing.signal })) assert.fail("nothing");
});

test("A221 — a Signer's refusal keeps its name", async () => {
  const signer = { sign: () => "v1,x", verify: () => { throw new Error('Malformed("id")'); } };
  const reader = new HeldReader(signer);
  const data = JSON.stringify({ "webhook-id": "a.b", "webhook-timestamp": "1", "webhook-signature": "v1,x", body: "b" });
  await assert.rejects(reader.feed(`id: c\nevent: notice\ndata: ${data}\n\n`, 1), malformed("id"));
});

test("A221 — IPv6 is refused unless known to be public", () => {
  for (const ip of [...v("dest.refused_ipv6").split(","), ...v("dest.refused_text").split(",")]) {
    assert.equal(destinationAllowed(ip.replaceAll("-", ".")), false, ip);
  }
});

test("A221 — the door has the bytes of the file", async () => {
  const sent: string[] = [];
  const answering = (status: number, text: string) => async (_url: string, init: { body: string }) => {
    sent.push(init.body);
    return { status, text: async () => text };
  };
  const base = "https://host.example/door";
  const a = await attachByKey(answering(200, v("door.attached")), base, "room/dk_1",
    { platform: "webhook", endpoint: null, spaces: ["review"], ab_ante: "pull", ad_hoc: "pull" });
  assert.equal(sent.at(-1), v("door.attach"));
  assert.equal(a.attachment, "room/tk-1");
  assert.equal(a.observe, "observations");
  const page = await read(answering(200, v("door.read_answer")), a, "ab_ante", null, NOW);
  assert.equal(sent.at(-1), v("door.read"));
  assert.equal(pageToWire(page), v("wire.page"));
  await assert.rejects(read(answering(410, v("door.lapsed")), a, "ab_ante", "c-41", NOW),
    (e: unknown) => e instanceof Answered && /READ_LAPSED/.test(e.message));
  assert.equal(sent.at(-1), v("door.read_from"));
  assert.equal(await detachByKey(answering(200, v("door.detached")), base, "room/dk_1", a.attachment), true);
  assert.equal(sent.at(-1), v("door.detach"));
});

test("A221 — a quiet stream closed cleanly reopens at once", async () => {
  const a = { base: "https://host.example", attachment: "room/t", secret: v("sig.secret"), observe: null };
  for (const [lived, paused] of [[HELD_QUIET_S, []], [HELD_QUIET_S - 1, [1_000, 2_000]]] as const) {
    let now = NOW;
    let openings = 0;
    const pauses: number[] = [];
    const ended = new AbortController();
    const fetch = async () => {
      now += lived;
      if (++openings >= 3) ended.abort();
      const body = new Blob([": \n"]).stream() as ReadableStream<Uint8Array>;
      return { status: 200, body, text: async () => "" };
    };
    const clock = (): number => now;
    for await (const _ of readHeld(fetch, a, "ab_ante", null, clock,
      { signal: ended.signal, sleep: async (ms) => void pauses.push(ms) })) assert.fail("nothing comes");
    assert.deepEqual(pauses, paused, String(lived));
  }
});
