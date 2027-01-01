// The whole protocol from Node (once `packages/build.py` has run).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import * as p from "../steps.js";

const T0 = 1_700_000_000;
const vectors = (name) =>
  Object.fromEntries(
    readFileSync(new URL(`../../../../conformity/${name}`, import.meta.url), "utf8").split(/\r?\n/)
      .filter((l) => l.includes("=") && !l.startsWith("#"))
      .map((l) => [l.slice(0, l.indexOf("=")), l.slice(l.indexOf("=") + 1)]),
  );
const Z = vectors("zone-vectors.txt");
const E = vectors("envelope-vectors.txt");
const raw = (k) => new Uint8Array(Buffer.from(E[`envelope.${k}`], "hex"));
const refused = (f, name = "") => assert.throws(f, (e) => e instanceof p.Refused && e.reason.startsWith(name));
const now = T0;

function door() {
  const host = new p.Host("a1".repeat(16));
  const old = JSON.parse(Z["agreement.wire"]).host;
  const card = Z["meeting.invitation"].replaceAll(old.key, host.key()).replaceAll(old.exchange, host.exchange());
  host.open(card, T0 + 100, { nature: "person", now });
  const guest = new p.Guest(card, "guest", T0 + 100, { nature: "person", now });
  const a = host.arrive(guest.first(), now);
  const b = guest.receive(a.envelope, { now });
  const c = host.receive(b.envelope, now);
  const d = guest.receive(c.envelope, { now });
  assert.equal(b.next, "spend");
  assert.match(c.digits, /^\d{6}$/);
  assert.equal(c.digits, d.digits);
  return { host, guest, who: a.guest, terms: p.invitationTerms(card) };
}

test("two devices meet, speak, come back and leave", () => {
  const { host: at, guest: invited, who, terms } = door();
  at.receive(invited.confirm(true), now);
  at.confirm(who, true);
  const seat = invited.receive(at.seat(who, { now }).envelope, { now });
  const [host, guest] = [at.member(seat.guest), invited.member()];
  refused(() => at.key(), "Closed");
  const sealed = host.seal("héllo", T0 + 900);
  assert.equal(guest.open(sealed, T0 + 1), "héllo");
  refused(() => guest.open(sealed, T0 + 1), "Double");

  const view = (own) => {
    const v = new p.View(terms, own);
    for (const k of ["host", "guest", "admit"]) assert.equal(v.receive(seat[k], now), true);
    return v;
  };
  const [mine, theirs] = [view(guest.key()), view(host.key())];
  const wrap = Uint8Array.from({ length: 32 }, (_, i) => i);
  const late = T0 + 2;
  const kept = guest.keep(mine, wrap, 1, { beside: "beside", now: late });
  refused(() => new p.Resumed(kept, wrap.map((b) => b + 1), 0, late));
  const again = new p.Resumed(kept, wrap, 1, late);
  assert.deepEqual([again.beside(), again.count()], ["beside", 1]);
  const [back, seen] = [again.member(), again.view()];
  assert.equal(again.member(), null);
  refused(() => back.open(sealed, late), "Double");
  const here = p.connectionOf("n".repeat(22));
  const answer = back.comeBack(seen, host.askReturn(here, late), here, late);
  assert.deepEqual(host.cameBack(theirs, answer, late), { key: guest.key(), connection: here });

  const message = Z["judge.statement"];
  theirs.allowed(guest.key(), message, host.key(), { now });
  theirs.receive(back.withdraw(terms, "", T0 + 3), T0 + 3);
  refused(() => theirs.allowed(guest.key(), message, host.key(), { now: T0 + 3 }));
});

test("different digits end the meeting", () => {
  const { guest } = door();
  refused(() => guest.confirm(false), "NotRecognised");
  refused(() => guest.member());
});

test("the shared vectors", () => {
  const [wire, to] = [E["envelope.wire"], E["envelope.recipient"]];
  assert.deepEqual(p.signingPublic(raw("sender_secret")), raw("sender"));
  p.verifyEnvelope(wire);
  assert.equal(new TextDecoder().decode(p.openEnvelope(wire, raw("recipient_secret"), raw("sender"), to, 50)), E["envelope.matter"]);
  refused(() => p.openEnvelope(wire, raw("recipient_secret"), raw("sender"), to, 101));
  const bad = Object.entries(E).filter(([k]) => k.startsWith("envelope.refused_wire."));
  assert.ok(bad.length > 10);
  for (const [, w] of bad) refused(() => p.verifyEnvelope(w));
  const mine = p.sealEnvelope(Uint8Array.of(0, 255), to, 100, "proceed", p.exchangePublic(raw("recipient_secret")), raw("sender_secret"));
  assert.deepEqual(p.openEnvelope(mine, raw("recipient_secret"), raw("sender"), to, 50), Uint8Array.of(0, 255));
});

test("a signed call", () => {
  const s = new p.Signer(`whsec_${"QUFB".repeat(8)}`);
  const signed = s.sign("m-1", T0, "{}");
  s.verify("m-1", String(T0), signed, "{}", now);
  refused(() => s.verify("m-1", String(T0), signed, "{ }", now));
  s.forget();
  refused(() => s.sign("m-1", T0, "{}"), "Closed");
});

test("keys do not leave, and what is not a text stops nothing", () => {
  const host = new p.Host();
  assert.throws(() => JSON.stringify(host), TypeError);
  assert.throws(() => new p.Member(), TypeError);
  for (const bad of ["", "é", "\0", "\ud800", null, undefined, 3, "x".repeat(300_000)]) refused(() => p.invitationTerms(bad));
  assert.equal(host.key().length, 64);
});

test("objects nobody uses are forgotten", { skip: !globalThis.gc }, async () => {
  // More than the module may hold at once: it would refuse if they stayed.
  for (let round = 0; round < 6; round += 1) {
    for (let i = 0; i < 1_000; i += 1) new p.Signer(`whsec_${"QUFB".repeat(8)}`);
    globalThis.gc();
    await new Promise((r) => setTimeout(r, 20));
  }
});
