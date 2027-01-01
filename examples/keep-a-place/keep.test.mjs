// A page that keeps its place, and is loaded anew: `node --test keep.test.mjs`. The module and WebCrypto are the real ones; the
// browser's store and its locks are played here.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { before, test } from "node:test";
import init, { connection_of, invitation_terms, MeetingGuest, MeetingHost, Resumed, ZoneView } from "../two-devices/pkg/ad_hoc_ab_ante_wasm.js";
import { claim as claimed, sweep } from "./keep.mjs";

const here = (name) => new URL(name, import.meta.url);
let NEW, OTHER; // connections
before(async () => {
  await init({ module_or_path: readFileSync(here("../two-devices/pkg/ad_hoc_ab_ante_wasm_bg.wasm")) });
  [NEW, OTHER] = ["n", "o"].map((t) => connection_of(t.repeat(22)));
});

const claim = (name, on) => claimed(name, { Resumed, ...on });
const T = () => BigInt(Math.floor(Date.now() / 1000));
const random = (n) => crypto.getRandomValues(new Uint8Array(n));
const hex = (bytes) => Buffer.from(bytes).toString("hex");

/** A disk that outlives the page, and can fail. It compares and writes in one step, as `indexedStore` does. */
function disk() {
  const held = new Map();
  return {
    held, full: false, stuck: false,
    names: async () => [...held.keys()],
    read: async (name) => held.get(name),
    async write(name, place, count) {
      if (this.full) throw new Error("QUOTA");
      if ((held.get(name)?.count ?? 0n) !== count) throw new Error("READ_FIRST");
      held.set(name, place);
    },
    async erase(name) {
      if (this.stuck) throw new Error("DISK");
      held.delete(name);
    },
  };
}

/** One browser's locks, shared by its tabs. */
function locksOf() {
  const taken = new Set();
  return {
    async request(name, _, act) {
      if (taken.has(name)) return act(null);
      taken.add(name);
      try { return await act({ name }); } finally { taken.delete(name); }
    },
  };
}

/** A host and a guest that have met. */
function met() {
  const at = Number(T()), hour = 3600, zone = hex(random(16));
  const host = new MeetingHost(zone, random(64));
  const pass = (from, to) => ({ from, to: [to], kind: "statement", spaces: ["talk"], codes: [], mentions: [] });
  const place = (role) => ({ role, places: 1, nature: "person", needed: true });
  const offer = {
    spec: "ad-hoc-ab-ante-zone/1", zone, revision: 1, follows: null, purpose: "A trial.",
    host: { key: host.key(), exchange: host.exchange(), role: "host", successor: null },
    members: [place("guest"), place("host")], spaces: ["talk"], passes: [pass("guest", "host"), pass("host", "guest")],
    onward: [], reads: "after", renewal: hour, ends: { deadline: at + hour, event: null, closed_by: "any" },
    ends_without: ["guest", "host"], keeps: [], clear: "everything",
  };
  offer.passes.sort((a, b) => (a.from < b.from ? 1 : -1));
  const invitation = JSON.stringify({
    spec: "ad-hoc-ab-ante-meeting/1", host: "http://localhost/", offer, offer_at: null, bindings: ["ad-hoc-ab-ante-http/1"],
    deadline: at + 900, key: hex(random(32)),
  });
  const terms = invitation_terms(invitation), end = BigInt(at + hour);
  host.open(invitation, "person", end, T());
  const guest = new MeetingGuest(invitation, "", "guest", "person", undefined, end, T(), random(152));
  const answer = JSON.parse(host.arrive(guest.first(), T(), random(88)));
  const spend = JSON.parse(guest.receive(answer.envelope, "", T(), random(56)));
  const compare = JSON.parse(host.receive(spend.envelope, T(), random(56)));
  guest.receive(compare.envelope, "", T(), random(56));
  host.receive(guest.confirm(true, random(56)), T(), random(56));
  host.confirm(answer.guest, true);
  const seat = JSON.parse(host.seat(answer.guest, undefined, undefined, T(), random(56)));
  guest.receive(seat.envelope, "", T(), random(56));
  const member = guest.member();
  const view = (own) => {
    const all = new ZoneView(terms, own);
    for (const gesture of [seat.host, seat.guest, seat.admit]) all.receive(gesture, T());
    return all;
  };
  return { host, member, terms, end, hostView: view(host.key()), view: view(member.key()) };
}

const say = (n) => JSON.stringify({
  spec: "ad-hoc-ab-ante-http/1", kind: "statement", id: `m-${n}`, session_id: "talk", author: "x", content: `said ${n}`, space: "talk",
});

test("a page loaded anew takes its place again, and proves it on its new connection", async () => {
  const { host, member, terms, end, hostView, view } = met();
  const store = disk(), locks = locksOf();
  const before = await claim("zone", { store, locks });
  const wire = host.seal_to(hostView, member.key(), say(1), undefined, end, T(), random(56));
  assert.equal(member.open_from(view, host.key(), wire, T()), say(1));
  // Signed, stored, and the page dies before anything leaves.
  const gesture = member.renew(terms, "", end, T());
  await before.save(member, view, JSON.stringify({ leaving: [gesture], next: 7 }));
  assert.equal(store.held.get("zone").key.extractable, false);
  await before.release();

  const page = await claim("zone", { store, locks });
  const back = await page.load();
  assert.deepEqual(JSON.parse(back.beside), { leaving: [gesture], next: 7 });
  assert.equal(back.member.key(), member.key());
  assert.throws(() => back.member.open_from(back.view, host.key(), wire, T()), /Double/);

  const question = host.ask_return(NEW, T(), random(32));
  // Whoever stands in between shows the question to the true member: the answer holds on that member's connection only.
  const elsewhere = back.member.come_back(back.view, question, OTHER, T());
  assert.throws(() => host.came_back(hostView, elsewhere, T()), /Refused/);
  const answer = back.member.come_back(back.view, question, NEW, T());
  assert.deepEqual(JSON.parse(host.came_back(hostView, answer, T())), { key: member.key(), connection: NEW });
  assert.throws(() => host.came_back(hostView, answer, T()), /Refused/, "a question serves once");

  hostView.receive(gesture, T());
  const more = back.member.seal_to(back.view, host.key(), say(2), undefined, end, T(), random(56));
  assert.equal(host.open_from(hostView, member.key(), more, T()), say(2));
});

test("one tab at a time, and none without locks or keys", async () => {
  const store = disk(), locks = locksOf();
  const one = await claim("zone", { store, locks });
  await assert.rejects(claim("zone", { store, locks }), /OTHER_TAB/);
  await claim("another", { store, locks });
  await one.release();
  await assert.rejects(one.load(), /NOT_HELD/);
  const two = await claim("zone", { store, locks });
  await assert.rejects(one.wake(), /OTHER_TAB/);
  await two.release();
  await one.wake();
  assert.equal(await one.load(), null);
  await assert.rejects(claim("zone", { store, locks: null }), /NOT_SECURE/);
  await assert.rejects(claimed("zone", { store, locks }), /NO_MODULE/);
  await assert.rejects(claim("zone", { store, locks, crypto: {} }), /NOT_SECURE/);
});

test("a storing that fails is said, and the one before still opens", async () => {
  const { member, view } = met();
  const store = disk(), locks = locksOf();
  const place = await claim("zone", { store, locks });
  await place.save(member, view, "one");
  store.full = true;
  await assert.rejects(place.save(member, view, "two"), /QUOTA/);
  const back = await place.load();
  assert.equal(back.beside, "one");
  store.full = false;
  await assert.rejects(place.save(member, view, "the one before"), /OTHER_MEMBER/);
  await Promise.all([place.save(back.member, back.view, "three"), place.save(back.member, back.view, "four")]);
  assert.equal((await place.load()).beside, "four");
});

test("what cannot be taken again is erased", async () => {
  const other = (s, change) => s.held.set("zone", { ...s.held.get("zone"), ...change(s.held.get("zone")) });
  const changes = {
    changed: (s) => other(s, ({ text }) => ({ text: text.replace(/..."}$/, (e) => (e[0] === "0" ? "1" : "0") + e.slice(1)) })),
    "another salt": (s) => other(s, () => ({ salt: random(32) })),
    "without its key": (s) => other(s, () => ({ key: undefined })),
  };
  for (const [name, change] of Object.entries(changes)) {
    const { member, view } = met();
    const store = disk();
    const place = await claim("zone", { store, locks: locksOf() });
    await place.save(member, view, "");
    change(store);
    await assert.rejects(place.load(), undefined, name);
    assert.equal(store.held.size, 0, name);
    await assert.rejects(place.save(member, view, ""), /ERASED/, name);
  }
});

test("an older text put back is refused while the page remembers a newer one", async () => {
  const { member, view } = met();
  const store = disk();
  const place = await claim("zone", { store, locks: locksOf() });
  await place.save(member, view, "old");
  const old = store.held.get("zone");
  await place.save(member, view, "new");
  store.held.set("zone", old);
  await assert.rejects(place.save(member, view, "newer"), /READ_FIRST/);
  await assert.rejects(place.load(), /count/);
  assert.equal(store.held.get("zone"), old, "it may be another yes: left there");
  await assert.rejects(place.save(member, view, ""), /ERASED/);
  await place.release();
});

test("who left keeps nothing, and its key proves nothing", async () => {
  const { host, member, terms, hostView, view } = met();
  const store = disk();
  const place = await claim("zone", { store, locks: locksOf() });
  await place.save(member, view, "");
  const question = host.ask_return(NEW, T(), random(32));
  const answer = member.come_back(view, question, NEW, T());
  const gone = member.withdraw(terms, "", T());
  view.receive(gone, T());
  await assert.rejects(place.save(member, view, ""), /Closed|Lapsed/);
  await place.erase();
  assert.equal(store.held.size, 0);
  hostView.receive(gone, T());
  assert.throws(() => host.came_back(hostView, answer, T()), /Refused/);
});


test("a page that wakes does not write over what another tab did since", async () => {
  const { member, terms, end, view, hostView } = met();
  const store = disk(), locks = locksOf();
  const a = await claim("zone", { store, locks });
  await a.save(member, view, "a");
  await a.release();
  const b = await claim("zone", { store, locks });
  const got = await b.load();
  const signed = got.member.renew(terms, "", end, T());
  await b.save(got.member, got.view, signed);
  hostView.receive(signed, T());
  await b.release();

  await a.wake();
  await assert.rejects(a.save(member, view, "over"), /READ_FIRST/);
  const back = await a.load();
  assert.equal(back.beside, signed);
  await assert.rejects(a.save(member, view, "over"), /OTHER_MEMBER/);
  await a.save(back.member, back.view, "on");
  assert.equal(hostView.receive(back.member.withdraw(terms, "", T()), T()), true);
  await a.release();

  // A new page that stores without having read, and a page whose place another tab erased.
  const c = await claim("zone", { store, locks });
  await assert.rejects(c.save(member, view, "over"), /READ_FIRST/);
  await c.erase();
  await c.release();
  await a.wake();
  assert.equal(await a.load(), null);
  await assert.rejects(a.save(back.member, back.view, "again"), /ERASED/);
  assert.equal(store.held.size, 0);
});

test("a page that wakes does not erase a new yes", async () => {
  const { member, view } = met();
  const store = disk(), locks = locksOf();
  const a = await claim("zone", { store, locks });
  for (const n of ["1", "2", "3"]) await a.save(member, view, n);
  await a.release();
  const b = await claim("zone", { store, locks });
  await b.erase();
  await b.release();
  const c = await claim("zone", { store, locks });
  await c.save(member, view, "a new yes");
  await c.release();
  await a.wake();
  await assert.rejects(a.load(), /count/);
  await a.release();
  assert.equal((await (await claim("zone", { store, locks })).load()).beside, "a new yes");
});

test("an erasing that fails is said, and tried again", async () => {
  const { member, view } = met();
  const store = disk();
  const place = await claim("zone", { store, locks: locksOf() });
  await place.save(member, view, "");
  store.stuck = true;
  await assert.rejects(place.erase(), /DISK/);
  await assert.rejects(place.save(member, view, ""), /ERASED/);
  store.stuck = false;
  await place.erase();
  assert.equal(store.held.size, 0);
});

test("a page that opens erases the places whose time is over", async () => {
  const { member, view } = met();
  const store = disk(), locks = locksOf();
  for (const name of ["alive", "over"]) await (await claim(name, { store, locks })).save(member, view, "");
  const { text } = store.held.get("over");
  store.held.get("over").text = text.replace(/"until":\d+/, `"until":${T()}`);
  store.held.set("broken", {});
  assert.deepEqual(await sweep(store), ["alive"]);
  assert.deepEqual([...store.held.keys()], ["alive"]);
});
