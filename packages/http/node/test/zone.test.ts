// A222 — the zone read by a second implementation: the same bytes, the same refusals, the same judgement.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { fromWire, type Solicitation } from "../src/index.ts";
import {
  agreementFingerprint, agreementFromWire, agreementToWire, commitment, covered, digits, gestureFingerprint,
  gestureFromWire, gestureToWire, present, seed, Zone, ZoneRefused, type Agreement, type SignedGesture,
} from "../src/zone.ts";

const V = new Map(
  readFileSync(new URL("../../../../conformity/zone-vectors.txt", import.meta.url), "utf8")
    .split("\n")
    .filter((l) => l.includes("=") && !l.startsWith("#"))
    .map((l) => [l.slice(0, l.indexOf("=")), l.slice(l.indexOf("=") + 1).replace(/\r$/, "")] as const),
);
const v = (k: string): string => V.get(k) ?? assert.fail(`the vector ${k} is missing`);
const under = (prefix: string): [string, string][] => [...V].filter(([k]) => k.startsWith(prefix));
const word = async (f: () => unknown): Promise<string> => {
  try {
    await f();
    return "ok";
  } catch (e) {
    if (e instanceof ZoneRefused) return e.refusal;
    throw e;
  }
};

test("A222 — an agreement has the bytes and the fingerprint of the file", async () => {
  for (const k of ["agreement", "agreement.other", "agreement.again", "agreement.cites"]) {
    const a = agreementFromWire(v(`${k}.wire`));
    assert.equal(agreementToWire(a), v(`${k}.wire`));
    assert.equal(await agreementFingerprint(a), v(`${k}.fingerprint`));
  }
});

test("A222 — what is refused is refused by the same name", async () => {
  const agreements = under("agreement.refused.");
  const gestures = under("gesture.refused.");
  assert.ok(agreements.length > 15 && gestures.length > 5);
  for (const [k, line] of agreements) {
    const [refusal, text] = JSON.parse(line) as [string, string];
    assert.equal(await word(() => agreementFromWire(text)), refusal, k);
  }
  for (const [k, line] of gestures) {
    const [refusal, text] = JSON.parse(line) as [string, string];
    assert.equal(await word(() => gestureFromWire(text)), refusal, k);
  }
});

test("A222 — no spelling of a weak key is taken", async () => {
  const text = v("agreement.wire");
  const { host } = agreementFromWire(text);
  for (const weak of v("weak.signing").split(" "))
    assert.equal(await word(() => agreementFromWire(text.replace(host.key, weak))), 'Malformed("key")', weak);
  for (const weak of v("weak.exchange").split(" "))
    assert.equal(await word(() => agreementFromWire(text.replace(host.exchange, weak))), 'Malformed("exchange")', weak);
});

test("A222 — a gesture has the bytes of the file, and its signature holds", async () => {
  for (const act of ["propose", "accept", "admit", "decline", "renew", "withdraw", "close", "takeover"]) {
    const s = await gestureFromWire(v(`gesture.${act}`));
    assert.equal(gestureToWire(s), v(`gesture.${act}`));
    assert.equal(await gestureFingerprint(s.gesture), v(`gesture.${act}.fingerprint`));
  }
});

test("A222 — the commitments, the six digits and the seed of the meeting", async () => {
  const step = (n: number) => JSON.parse(v(`meeting.step.${n}`)) as Record<string, string> & { accept: SignedGesture };
  const { offer } = JSON.parse(v("meeting.invitation")) as { offer: Agreement };
  const guest = step(1).accept.gesture;
  assert.equal(guest.do === "accept" && guest.exchange, v("meeting.guest_exchange"));
  const k = await covered(offer, guest.key, v("meeting.guest_exchange"));
  const [ofGuest, ofHost] = [step(3)["value"]!, step(4)["value"]!];
  assert.equal(await commitment(k, "guest", ofGuest), step(1)["commitment"]);
  assert.equal(await commitment(k, "host", ofHost), step(2)["commitment"]);
  assert.equal(await digits(k, ofHost, ofGuest), v("meeting.digits"));
  assert.equal(await seed(k, ofHost, ofGuest), v("meeting.seed"));
});

test("A222 — a zone takes only what was read and verified, and it cannot be changed after", async () => {
  const signed = await gestureFromWire(v("gesture.accept"));
  const [, line] = under("judge.story.")[0]!;
  const { own, first } = JSON.parse(line) as Story;
  const zone = await Zone.of(agreementFromWire(JSON.stringify(first)), own);
  await assert.rejects(zone.receive({ ...signed }, 0), { refusal: "Unsigned" });
  await assert.rejects(zone.receive(JSON.parse(JSON.stringify(signed)), 0), { refusal: "Unsigned" });
  assert.throws(() => Object.assign(signed.gesture, { role: "host" }), TypeError);
  assert.throws(() => Object.assign(signed, { signature: "" }), TypeError);
});

type Story = {
  own: string;
  first: Agreement;
  events: ({ learn: Agreement } | { at: number; receive: SignedGesture; gives: string })[];
  now: number;
  expect: Record<string, unknown> & { allowed: [string, string, "statement" | "question" | "reply", string][] };
};

for (const [k, line] of under("judge.story.")) {
  test(`A222 — ${k}: one judgement from the same events`, async () => {
    const { own, first, events, now, expect } = JSON.parse(line) as Story;
    const zone = await Zone.of(agreementFromWire(JSON.stringify(first)), own);
    for (const e of events) {
      if ("learn" in e) await zone.learn(agreementFromWire(JSON.stringify(e.learn)));
      else {
        const signed = await gestureFromWire(JSON.stringify(e.receive));
        const gives = await zone.receive(signed, e.at).catch((x: ZoneRefused) => x.refusal);
        assert.equal(gives, e.gives);
      }
    }
    const { allowed, ...rest } = expect;
    const host = zone.host();
    assert.deepEqual(
      {
        in_force: zone.inForce()?.revision ?? null,
        members: zone.members().map((s) => [s.key, s.role, s.until, s.rights, s.left, s.stopped, present(s, now)]),
        left_out: zone.leftOut(),
        host: host.key,
        address: host.address,
        closed: zone.closed(now),
      },
      rest,
    );
    const question = fromWire(v("judge.question")) as Solicitation;
    for (const [from, to, what, gives] of allowed) {
      const message = fromWire(v(`judge.${what}`));
      const asked = what === "reply" ? question : null;
      assert.equal(await word(() => zone.allowed(from, message, asked, [to], now)), gives);
    }
  });
}
