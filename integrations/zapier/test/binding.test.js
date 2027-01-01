// The Zapier app's embedded binding replays the crate's vector (the Standard Webhooks example). The app itself is
// loaded without `zapier-platform-core` installed: only its binding is played here.

const { test } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const Module = require("node:module");

const original = Module._load;
Module._load = function (request, ...rest) {
  if (request === "zapier-platform-core") return { version: "0.0.0" };
  return original.call(this, request, ...rest);
};
const app = require("../index.js");
Module._load = original;

const vectors = new Map(
  fs.readFileSync(path.join(__dirname, "..", "..", "..", "conformity", "http-vectors.txt"), "utf8")
    .split(/\r?\n/)
    .filter((l) => l && !l.startsWith("#"))
    .map((l) => [l.slice(0, l.indexOf("=")), l.slice(l.indexOf("=") + 1)]),
);

test("the app's signature is the standard's, and a tampered push is refused", () => {
  const { sign, verify, secretOf } = app._binding;
  const secret = secretOf(vectors.get("sig.secret"));
  const ts = Number(vectors.get("sig.timestamp"));
  assert.equal(sign(secret, vectors.get("sig.id"), ts, vectors.get("sig.body")), vectors.get("sig.signature"));
  verify(secret, vectors.get("sig.id"), String(ts), vectors.get("sig.signature"), vectors.get("sig.body"), ts);
  assert.throws(() => verify(secret, vectors.get("sig.id"), String(ts), vectors.get("sig.signature"), "{}", ts));
});

test("every hook trigger subscribes and unsubscribes on its own, and the actions bring in, never by hand", () => {
  for (const t of ["solicitation", "membership"]) {
    const op = app.triggers[t].operation;
    assert.equal(op.type, "hook");
    assert.equal(typeof op.performSubscribe, "function");
    assert.equal(typeof op.performUnsubscribe, "function");
  }
  assert.deepEqual(Object.keys(app.creates).sort(), ["ask", "observe", "reply"]);
  assert.ok(!fs.readFileSync(path.join(__dirname, "..", "index.js"), "utf8").includes('"by_hand"'));
});

test("A214 — a reply's codes have the crate's bytes, absent when empty; a key or value the protocol refuses is refused", () => {
  const { replyBody } = app._binding;
  const wire = JSON.parse(vectors.get("wire.reply_codes"));
  assert.equal(replyBody({ ...wire, codes: { reaction: "joy", path: "3-7-9", idea: "i-12" } }), vectors.get("wire.reply_codes"));
  assert.equal(replyBody({ id: "r-1", solicitation: "msg-2", answer: "tok-1", outcome: "accept", expected: "yes" }), vectors.get("wire.reply"));
  for (const text of ['{"__proto__":"x"}', '{"_x":"x"}', '{"x y":"x"}', '{"x":"a b"}', '{"x":""}', '{"x":"é"}']) {
    const codes = JSON.parse(text);
    assert.throws(() => replyBody({ id: "r-1", solicitation: "msg-2", answer: "tok-1", outcome: "accept", expected: "yes", codes }), /malformed codes/, text);
  }
});

test("A215 — a secret is strict base64 of 24 to 64 bytes", () => {
  const { secretOf } = app._binding;
  assert.equal(secretOf(vectors.get("sig.secret")).length, 24);
  for (const text of [vectors.get("refuse.secret_short"), vectors.get("refuse.secret_long"), "whsec_", "whsec_!!!", "nope"]) {
    assert.throws(() => secretOf(text), /malformed secret/, text);
  }
});

test("an observation has the crate's bytes and goes where the attachment said (A204)", () => {
  const { observationBody, observationUrl } = app._binding;
  assert.equal(
    observationBody({ id: "o-1", space: "board.effect:d-12:i-3", codes: { event: "mail_received", count: "3" } }),
    vectors.get("wire.observation"),
  );
  assert.equal(observationUrl("https://consumer.example/api/zdr/sortie", "../shadow"), "https://consumer.example/api/zdr/shadow");
  assert.throws(() => observationUrl("https://consumer.example/api/zdr/sortie", ""), /NO_OBSERVATION_DOOR/);
  assert.ok(app.creates.observe, "the action is offered");
});

test("A218 — an ask's and an observation's codes keep the key rule; refused before anything is signed", () => {
  const { askBody, observationBody } = app._binding;
  const ask = { id: "a-1", space: "board.solicitation:d-12", request: "raised_hand" };
  const seen = { id: "o-1", space: "board.observation:x", provenance: "generated" };
  for (const text of ['{"__proto__":"x"}', '{"_x":"x"}', '{"-x":"x"}', '{"x y":"x"}', '{"\u00e9":"x"}', '{"":"x"}']) {
    const codes = JSON.parse(text);
    assert.throws(() => askBody({ ...ask, codes }), /malformed codes/, text);
    assert.throws(() => observationBody({ ...seen, codes }), /malformed codes/, text);
  }
  assert.equal(askBody({ ...ask, codes: { person: "pt-1" } }), vectors.get("wire.ask"));
});

test("A221 - a secret has one spelling", () => {
  for (const text of JSON.parse(vectors.get("form.secrets"))) assert.throws(() => app._binding.secretOf(text), /malformed secret/);
});

test("A221 - an id and a timestamp have one spelling", () => {
  const { verify } = app._binding;
  for (const id of JSON.parse(vectors.get("form.webhook_ids"))) {
    assert.throws(() => verify(Buffer.alloc(32), id, "1614265330", "v1,x", "b", 1614265330), /malformed/);
  }
  for (const ts of JSON.parse(vectors.get("form.timestamps"))) {
    assert.throws(() => verify(Buffer.alloc(32), "m", ts, "v1,x", "b", 1614265330), /malformed/);
  }
});
