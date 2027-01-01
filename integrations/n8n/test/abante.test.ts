// The embedded binding of the n8n nodes replays the crate's vector: the Standard Webhooks example, and a reply and
// a request written byte for byte as the crate writes them.

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { askBody, firstTime, halfOf, observationBody, observationUrl, replyBody, secretFromText, sign, verify } from "../src/abante.ts";

const file = fileURLToPath(new URL("../../../conformity/http-vectors.txt", import.meta.url));
const v = new Map<string, string>();
for (const line of readFileSync(file, "utf8").split(/\r?\n/)) {
  if (line.startsWith("#") || !line.trim()) continue;
  const i = line.indexOf("=");
  v.set(line.slice(0, i), line.slice(i + 1));
}
const get = (k: string): string => v.get(k) as string;

test("the embedded signature is the standard's", () => {
  const secret = secretFromText(get("sig.secret"));
  const ts = Number(get("sig.timestamp"));
  assert.equal(sign(secret, get("sig.id"), ts, get("sig.body")), get("sig.signature"));
  verify(secret, get("sig.id"), get("sig.timestamp"), get("sig.signature"), get("sig.body"), ts);
  assert.throws(() => verify(secret, get("sig.id"), get("sig.timestamp"), get("sig.signature"), "{}", ts));
});

test("a reply and a request have the crate's bytes", () => {
  assert.equal(replyBody({ id: "r-1", solicitation: "msg-2", answer: "tok-1", outcome: "accept", expected: "yes" }), get("wire.reply"));
  assert.equal(askBody({ id: "a-1", space: "board.solicitation:d-12", request: "raised_hand", codes: { person: "pt-1" } }), get("wire.ask"));
});

test("A214 — a reply's codes have the crate's bytes, absent when empty; a key or value the protocol refuses is refused", () => {
  const wire = JSON.parse(get("wire.reply_codes")) as Record<string, unknown>;
  const written = replyBody({
    id: String(wire.id), solicitation: String(wire.solicitation), answer: String(wire.answer), outcome: String(wire.outcome),
    expected: wire.expected as string, codes: { reaction: "joy", path: "3-7-9", idea: "i-12" },
  });
  assert.equal(written, get("wire.reply_codes"));
  assert.equal(replyBody({ id: "r-1", solicitation: "msg-2", answer: "tok-1", outcome: "accept", expected: "yes", codes: {} }), get("wire.reply"));
  for (const text of ['{"__proto__":"x"}', '{"_x":"x"}', '{"x y":"x"}', '{"x":"a b"}', '{"x":""}', '{"x":"é"}']) {
    const codes = JSON.parse(text) as Record<string, string>;
    assert.throws(() => replyBody({ id: "r-1", solicitation: "msg-2", answer: "tok-1", outcome: "accept", expected: "yes", codes }), /malformed codes/, text);
  }
});

test("A215 — a secret is strict base64 of 24 to 64 bytes", () => {
  assert.equal(secretFromText(get("sig.secret")).length, 24);
  for (const text of [get("refuse.secret_short"), get("refuse.secret_long"), "whsec_", "whsec_!!!", "whsec_" + "A".repeat(33), "nope"]) {
    assert.throws(() => secretFromText(text), /malformed secret/, text);
  }
});

test("a push sent again is emitted once, and the halves are named", () => {
  const seen: string[] = [];
  assert.equal(firstTime(seen, "w-1"), true);
  assert.equal(firstTime(seen, "w-1"), false);
  assert.equal(halfOf("solicitation"), "ab_ante");
  assert.equal(halfOf("statement"), "ad_hoc");
});

test("an observation has the crate's bytes and goes where the attachment said (A204)", () => {
  assert.equal(
    observationBody({ id: "o-1", space: "board.effect:d-12:i-3", codes: { event: "mail_received", count: "3" }, provenance: "generated" }),
    get("wire.observation"),
  );
  assert.equal(observationUrl("https://consumer.example/api/zdr/sortie/", "../shadow"), "https://consumer.example/api/zdr/shadow");
  assert.throws(() => observationUrl("https://consumer.example/api/zdr/sortie", null), /NO_OBSERVATION_DOOR/);
});

test("A218 — an ask's and an observation's codes keep the key rule; refused before anything is signed", () => {
  const ask = { id: "a-1", space: "board.solicitation:d-12", request: "raised_hand" };
  const seen = { id: "o-1", space: "board.observation:x", provenance: "generated" };
  for (const text of ['{"__proto__":"x"}', '{"_x":"x"}', '{"-x":"x"}', '{"x y":"x"}', '{"\u00e9":"x"}', '{"":"x"}']) {
    const codes = JSON.parse(text);
    assert.throws(() => askBody({ ...ask, codes }), /malformed codes/, text);
    assert.throws(() => observationBody({ ...seen, codes } as never), /malformed codes/, text);
  }
  assert.equal(askBody({ ...ask, codes: { person: "pt-1" } }), get("wire.ask"));
});

test("A221 - a secret has one spelling, and a clock that is no number is stale", () => {
  for (const text of JSON.parse(get("form.secrets"))) assert.throws(() => secretFromText(text), /malformed secret/);
  assert.throws(() => verify(Buffer.alloc(32), "m", "1", sign(Buffer.alloc(32), "m", 1, "b"), "b", NaN), /stale/);
});

test("A221 - an id and a timestamp have one spelling", () => {
  for (const id of JSON.parse(get("form.webhook_ids"))) assert.throws(() => sign(Buffer.alloc(32), id, 1, "b"), /malformed id/);
  for (const ts of JSON.parse(get("form.timestamps"))) {
    assert.throws(() => verify(Buffer.alloc(32), "m", ts, "v1,x", "b", 1614265330), /malformed timestamp/);
  }
});
