// What the browser module holds once its objects are freed: `node --test memory.test.mjs`. The stack is left aside, and it is said: what
// passes there is overwritten by the calls that follow, not zeroed. The first MiB of the memory is the stack, the rest is searched.
import assert from "node:assert/strict";
import { beforeEach, test } from "node:test";
import { invitation_terms, MeetingGuest, MeetingHost, ZoneView } from "./pkg/ad_hoc_ab_ante_wasm.js";
import { relay } from "./meet.js";
import { base, meet, memory } from "./trial.mjs";

const STACK = 1 << 20;
const SENTENCE = "the orange heron reads at noon";
const PURPOSE = "Two blue kettles, on a boat.";
const now = () => BigInt(Math.floor(Date.now() / 1000));
const hex = (bytes) => Buffer.from(bytes).toString("hex");

const drawn = [];
const random = (n) => crypto.getRandomValues(new Uint8Array(n));
/** The module zeroes the array it is given: a copy is kept, to look for. `meet.js` draws from the same place. */
const draw = crypto.getRandomValues.bind(crypto);
crypto.getRandomValues = (into) => {
  draw(into);
  drawn.push(Buffer.from(into));
  return into;
};
beforeEach(() => { drawn.length = 0; });
const lies = (raw) => {
  const heap = Buffer.from(memory.buffer).subarray(STACK);
  return [raw, Buffer.from(hex(raw)), Buffer.from(raw.toString("base64").replace(/=+$/, "").slice(0, -1))].some((form) => heap.includes(form));
};
const text = (said) => lies(Buffer.from(said));
/** How many private keys lie there: 32 bytes, at any place they may have been taken from. */
const keys = () => drawn.filter((d) => d.length > 32).flatMap((d) => Array.from({ length: (d.length - 24) >> 3 }, (_, i) => d.subarray(8 * i, 8 * i + 32))).filter(lies).length;

test("once its objects are freed, the module holds neither a key nor a text", () => {
  const at = Number(now());
  const zone = hex(crypto.getRandomValues(new Uint8Array(16)));
  const host = new MeetingHost(zone, random(64));
  const place = (role) => ({ role, places: 1, nature: "any", needed: true });
  const pass = (from, to) => ({ from, to: [to], kind: "statement", spaces: ["chat"], codes: [], mentions: [] });
  const offer = {
    spec: "ad-hoc-ab-ante-zone/1", zone, revision: 1, follows: null, purpose: PURPOSE,
    host: { key: host.key(), exchange: host.exchange(), role: "host", successor: null },
    members: [place("guest"), place("host")], spaces: ["chat"], passes: [pass("host", "guest"), pass("guest", "host")],
    onward: [], reads: "after", renewal: 3600, ends: { deadline: at + 3600, event: null, closed_by: "any" },
    ends_without: ["guest", "host"], keeps: [], clear: "everything",
  };
  const invitation = JSON.stringify({
    spec: "ad-hoc-ab-ante-meeting/1", host: "http://localhost/", offer, offer_at: null, bindings: ["ad-hoc-ab-ante-http/1"],
    deadline: at + 900, key: hex(crypto.getRandomValues(new Uint8Array(32))),
  });
  const until = BigInt(at + 3600);
  host.open(invitation, "program", until, now());
  const guest = new MeetingGuest(invitation, "", "guest", "program", undefined, until, now(), random(152));
  const from = JSON.parse(guest.first()).sender;
  const spend = JSON.parse(guest.receive(JSON.parse(host.arrive(guest.first(), now(), random(88))).envelope, "", now(), random(56)));
  const compare = JSON.parse(guest.receive(JSON.parse(host.receive(spend.envelope, now(), random(56))).envelope, spend.spent, now(), random(56)));
  assert.equal(compare.next, "compare");
  host.receive(guest.confirm(true, random(56)), now(), random(56));
  host.confirm(from, true);
  const seat = JSON.parse(host.seat(from, undefined, undefined, now(), random(56)));
  assert.equal(JSON.parse(guest.receive(seat.envelope, spend.spent, now(), random(56))).next, "seated");
  const [a, b] = [host.member(seat.guest), guest.member()];
  const view = new ZoneView(JSON.stringify(offer), a.key());
  for (let i = 0; i < 3; i += 1) assert.equal(a.open(b.seal(SENTENCE + "\n".repeat(300 * i), now() + 100n, random(56)), now()).slice(0, 30), SENTENCE);

  // Handed over, the text is gone. The control: two keys a side, and the purpose, are found while the objects live.
  assert.equal(text(SENTENCE), false);
  assert.deepEqual([keys(), text(PURPOSE)], [4, true]);
  for (const held of [a, b, view]) held.free();
  assert.deepEqual([keys(), text(PURPOSE), text(SENTENCE)], [0, false, false]);
});

test("the page's conversation: when a side leaves, both sides' keys are gone, the page still open", async () => {
  const { a, b } = await meet();
  const [host, guest] = [a.value, b.value];
  const heard = host.hear();
  await guest.say(SENTENCE);
  assert.equal((await heard.next()).value, SENTENCE);
  assert.deepEqual([keys(), text(SENTENCE)], [4, false]);
  await guest.leave();
  assert.equal(keys(), 2); // the host does not know yet
  assert.equal((await heard.next()).done, true);
  assert.equal(keys(), 0);
  for (const side of [host, guest]) {
    assert.equal(side.holds().closed, "role");
    for (const act of [side.say("after"), side.leave()]) await assert.rejects(act, /Closed/);
  }
});

test("a departure the network refused is sent when asked again, though the keys are gone", async () => {
  let cut = false;
  const road = relay(base);
  const { a, b } = await meet({ guest: { ...road, send: (...given) => (cut ? Promise.reject(new Error("CUT")) : road.send(...given)) } });
  cut = true;
  await assert.rejects(b.value.leave(), /CUT/);
  assert.equal(keys(), 2);
  cut = false;
  await b.value.leave();
  assert.equal((await a.value.hear().next()).done, true);
  assert.equal(keys(), 0);
});

test("at the hour both signed, nobody touching the page, the keys are gone", async () => {
  // The hour is not waited for: the page's own clock is moved, and its long timers are rung by hand.
  const { setTimeout: real } = globalThis, { now: hour } = Date, rung = [];
  globalThis.setTimeout = (act, wait, ...more) => (wait >= 50_000 ? (rung.push(act), 0) : real(act, wait, ...more));
  try {
    const { a, b } = await meet();
    assert.equal(rung.splice(0).map((act) => act()).length, 2);
    await new Promise((r) => real(r, 20));
    assert.deepEqual([keys(), rung.length], [4, 2]); // too early: it looks again later
    Date.now = () => hour() + 3_601_000;
    for (const act of rung) act();
    await new Promise((r) => real(r, 20));
    assert.equal(keys(), 0);
    assert.deepEqual([a.value.holds().closed, b.value.holds().closed], ["deadline", "deadline"]);
  } finally {
    Object.assign(globalThis, { setTimeout: real });
    Date.now = hour;
  }
});

test("a meeting that stops leaves no key", async () => {
  const { a, b } = await meet({ says: [true, false] });
  assert.deepEqual([a.status, b.status], ["rejected", "rejected"]);
  assert.equal(keys(), 0);
});

test("the relay forgot the room: the keys are gone, and nothing more can be said", async () => {
  const road = relay(base);
  let gone = false;
  const { a, b } = await meet({ host: { ...road, send: async (...to) => { if (gone) throw new Error("NO_ROOM"); return road.send(...to); } } });
  gone = true;
  await assert.rejects(a.value.say(SENTENCE), /NO_ROOM/);
  assert.equal(keys(), 2); // those of the other side alone
  await assert.rejects(a.value.say(SENTENCE), /Closed/);
  await b.value.leave();
  assert.equal(keys(), 0);
});

/** A meeting that goes to its end, where the module may have been worn out before. */
const works = async () => {
  const { a, b } = await meet();
  const heard = a.value.hear();
  await b.value.say(SENTENCE);
  assert.equal((await heard.next()).value, SENTENCE);
  await b.value.leave();
};

test("an object freed again, or used once freed, takes nothing from the module", async () => {
  for (let i = 0; i < 1_000; i += 1) {
    const host = new MeetingHost("0".repeat(32), random(64));
    host.free();
    host.free();
    assert.throws(() => host.key(), /moved value/);
  }
  await works();
});

test("what is refused, a thousand times, takes nothing from the module either", async () => {
  const host = new MeetingHost("0".repeat(32), random(64));
  for (let i = 0; i < 1_000; i += 1) {
    assert.throws(() => host.arrive(`{"spec":"${i}"`, now(), random(88)));
    assert.throws(() => invitation_terms("x".repeat(i)));
    assert.throws(() => new ZoneView("{}", host.key()));
  }
  host.free();
  await works();
});
