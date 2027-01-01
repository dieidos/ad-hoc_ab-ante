import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";

const file = path => readFileSync(new URL(path, import.meta.url), "utf8");
const { modules } = JSON.parse(file("./app.json"));
const body = runInNewContext(file("./protocolBody.js") + "\nprotocolBody");
const vectors = file("../../conformity/http-vectors.txt").split(/\r?\n/);

for (const name of ["ask", "observation", "reply", "reply_codes"]) {
  test("Make writes wire." + name, () => {
    const prefix = "wire." + name + "=";
    const wire = vectors.find(line => line.startsWith(prefix)).slice(prefix.length);
    const p = JSON.parse(wire);
    if (p.codes) p.codes = Object.entries(p.codes).reverse().map(([key, value]) => ({key, value}));
    assert.equal(body(p.kind, p), wire);
  });
}

test("A216: two fields, no ticket, separate halves", () => {
  assert.equal(body("read", {half:"ad_hoc", ticket:"unused"}), '{"half":"ad_hoc","cursor":null}');
  assert.equal(body("read", {half:"ab_ante", cursor:"c1"}), '{"half":"ab_ante","cursor":"c1"}');
  assert.throws(() => body("read", {half:"both"}));
  assert.throws(() => body("read", {half:"ad_hoc", cursor:1}));
});

test("A214 and A218 reject ambiguous codes before signing", () => {
  const p = {id:"id", space:"s", solicitation:"s", answer:"a", outcome:"cancel"};
  for (const kind of ["reply","ask","observation"]) {
    for (const key of ["__proto__", "a b", "é", ""]) {
      assert.throws(() => body(kind, {...p, codes:[{key, value:"x"}]}), /codes|required/);
    }
    const pair = {key:"a", value:"x"};
    assert.throws(() => body(kind, {...p, codes:[pair, pair]}), /codes/);
  }
  assert.throws(() => body("reply", {...p, codes:[{key:"a",value:"a b"}]}), /codes/);
});

test("Each action signs the same wire and timestamp it sends", () => {
  for (const [name, kind] of Object.entries({reply:"reply", read:"read", raiseHand:"ask", reportObservation:"observation"})) {
    const c = modules[name].communication;
    assert.equal(c.temp.wire, "{{protocolBody('" + kind + "'; parameters)}}");
    assert.equal(c.type, "raw");
    assert.equal(c.body, "{{temp.wire}}");
    assert.equal(c.headers["webhook-timestamp"], "{{temp.stamp}}");
    assert.match(c.headers["webhook-signature"], /temp\.stamp .*temp\.wire/);
  }
});

test("Only a complete, timely signature is accepted, including during rotation", () => {
  const verifyRaw = runInNewContext(file("./protocolSignature.js") + "\nprotocolSignature");
  const verify = (...args) => verifyRaw(...args, "{}");
  const mac = "A".repeat(43) + "=";
  const valid = "v1," + mac;
  assert.equal(verifyRaw("m", "100", valid, mac, 100, {}), false);
  assert.ok(verify("m", "100", "v1,old " + valid, mac, 400));
  for (const token of ["x" + valid, valid + "x", "v1,wrong", undefined])
    assert.equal(verify("m", "100", token, mac, 100), false);
  assert.equal(verify("m", "100", valid, mac, 401), false);
  assert.equal(verify("m", "401", valid, mac, 100), false);
  assert.equal(verify("", "100", valid, mac, 100), false);
  assert.equal(verify("m", "1e2", valid, mac, 100), false);
});

test("The trigger uses the signed bytes and the binding HMAC vector", async () => {
  const {createHmac} = await import("node:crypto");
  const hook = JSON.parse(file("./app.json")).webhooks.ab_ante;
  assert.equal(hook.verification, undefined);
  assert.match(hook.condition, /^\{\{protocolSignature/);
  assert.ok(hook.respond.status.includes(hook.condition.slice(2,-2)));
  assert.doesNotMatch(file("./app.json"), /base64decode|rawBody|'binary'/);
  const v = name => vectors.find(l => l.startsWith(name + "=")).slice(name.length+1);
  const mac = createHmac("sha256", Buffer.from(v("sig.secret").slice(6), "base64"))
    .update([v("sig.id"),v("sig.timestamp"),v("sig.body")].join(".")).digest("base64");
  const verify = runInNewContext(file("./protocolSignature.js") + "\nprotocolSignature");
  assert.ok(verify(v("sig.id"), v("sig.timestamp"), v("sig.signature"), mac, v("sig.timestamp"), v("sig.body")));
  const decode = runInNewContext(file("./protocolMessage.js") + "\nprotocolMessage");
  assert.equal(decode(v("wire.solicitation")).kind,"solicitation");
  assert.throws(() => decode(v("wire.reply")));
  assert.throws(() => decode({}));
});

test("A215: no unsigned fallback when the webhook has no secret", () => {
  const key = runInNewContext(file("./protocolKey.js") + "\nprotocolKey");
  assert.throws(() => key(undefined));
  for (const n of [23,24,32,64,65]) {
    const encoded = Buffer.alloc(n).toString("base64");
    if (n < 24 || n > 64) assert.throws(() => key("whsec_" + encoded));
    else assert.equal(key("whsec_" + encoded), encoded);
  }
  assert.match(JSON.parse(file("./app.json")).webhooks.ab_ante.condition, /protocolKey\(webhook.secret\)/);
});

test("A221: a secret has one spelling", () => {
  const key = runInNewContext(file("./protocolKey.js") + "\nprotocolKey");
  const texts = vectors.find(l => l.startsWith("form.secrets=")).slice("form.secrets=".length);
  for (const text of JSON.parse(texts)) assert.throws(() => key(text));
});

test("A221: an id and a timestamp have one spelling", () => {
  const verify = runInNewContext(file("./protocolSignature.js") + "\nprotocolSignature");
  const list = name => JSON.parse(vectors.find(l => l.startsWith(name + "=")).slice(name.length + 1));
  const mac = "A".repeat(43) + "=", ts = "1614265330";
  assert.ok(verify("m", ts, "v1," + mac, mac, 1614265330, "b"));
  for (const id of list("form.webhook_ids")) assert.equal(verify(id, ts, "v1," + mac, mac, 1614265330, "b"), false);
  for (const t of list("form.timestamps")) assert.equal(verify("m", t, "v1," + mac, mac, Number(t) || 0, "b"), false, t);
});
