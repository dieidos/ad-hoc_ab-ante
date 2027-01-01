// A place kept by either side, over the real relay: `node --test place.test.mjs`. The module and its keys are the real ones; the
// browser's store and its locks are played here.
import assert from "node:assert/strict";
import { test } from "node:test";
import { Resumed } from "./pkg/ad_hoc_ab_ante_wasm.js";
import { claim as claimed, sweep } from "../keep-a-place/keep.mjs";
import { invite, relay, resume } from "./meet.js";
import { base, finished, meet } from "./trial.mjs";

/** A device's store and its locks, played: what a page writes there outlives it. */
function device() {
  const held = new Map(), taken = new Set();
  let page = 0;
  const on = {
    held, full: false,
    store: {
      names: async () => [...held.keys()],
      read: async (name) => held.get(name),
      async write(name, place, count) {
        if (on.full) throw new Error("QUOTA");
        if ((held.get(name)?.count ?? 0n) !== count) throw new Error("READ_FIRST");
        held.set(name, place);
      },
      erase: async (name) => void held.delete(name),
    },
    locks: {
      async request(name, _, act) {
        if (taken.has(name)) return act(null);
        taken.add(name);
        try { return await act({ name }); } finally { taken.delete(name); }
      },
    },
    /** The page dies: its lock goes, and nothing it holds in memory is used again. */
    reload() {
      page += 1;
      taken.clear();
    },
    claim() {
      const born = page;
      const living = (act) => (...given) => (born === page ? act.apply(on.store, given) : new Promise(() => {}));
      const store = Object.fromEntries(Object.entries(on.store).map(([k, act]) => [k, living(act)]));
      return claimed("place", { Resumed, store, locks: on.locks });
    },
  };
  return on;
}
const next = async (heard) => (await heard.next()).value;

/** A meeting whose two sides keep their place. */
async function keeping({ host, guest } = {}) {
  const { a, b, room } = await meet({ host, guest });
  const [one, two] = [device(), device()];
  await a.value.keep(await one.claim());
  await b.value.keep(await two.claim());
  return { a: a.value, b: b.value, one, two, room: await room };
}

test("each side is loaded anew, and the conversation goes on", async () => {
  const { a, b, one, two } = await keeping();
  const heard = b.hear();
  await a.say("before");
  assert.equal(await next(heard), "before");
  one.reload();
  const host = await resume(relay(base), await one.claim(), () => finished);
  assert.deepEqual([host.side, host.fingerprint, host.seed], ["host", a.fingerprint, a.seed]);
  await host.say("from the host, back");
  assert.equal(await next(heard), "from the host, back");
  void heard.next(); // shown, and it waits for more: what was shown is not kept
  await new Promise((r) => setTimeout(r, 50));
  two.reload();
  // It comes while the guest is away.
  await host.say("while you were away");
  const guest = await resume(relay(base), await two.claim(), () => finished);
  assert.equal(guest.side, "guest");
  const again = guest.hear();
  assert.equal(await next(again), "while you were away");
  await guest.say("here I am");
  const last = host.hear();
  assert.equal(await next(last), "here I am");
  await guest.leave();
  assert.equal(two.held.size, 0, "leaving erases");
  assert.equal((await last.next()).done, true);
  assert.equal(one.held.size, 0, "and so does the end");
  assert.equal(await resume(relay(base), await two.claim(), () => finished), null);
});

test("nothing is kept unless the person asked, and no text said is", async () => {
  const { a: { value: a }, b: { value: b } } = await meet();
  const one = device();
  await a.say("not kept");
  assert.equal(one.held.size, 0);
  await a.keep(await one.claim());
  assert.equal(a.kept(), true);
  const heard = a.hear();
  await b.say("a secret");
  assert.equal(await next(heard), "a secret");
  assert.ok(!JSON.stringify(one.held.get("place").text).includes("a secret"));
  await a.forget();
  assert.deepEqual([one.held.size, a.kept()], [0, false]);
  await a.say("it goes on");
});

test("cut between the writing and the sending, it leaves on coming back, once", async () => {
  let cut = false;
  const road = relay(base);
  const dying = { ...road, send: (...what) => (cut ? new Promise(() => {}) : road.send(...what)) };
  const { a, b, one } = await keeping({ host: dying });
  cut = true;
  void a.say("written, not sent");
  await new Promise((r) => setTimeout(r, 200));
  one.reload();
  const host = await resume(road, await one.claim(), () => finished);
  const heard = b.hear();
  assert.equal(await next(heard), "written, not sent");
  one.reload();
  const twice = await resume(road, await one.claim(), () => finished); // the store still held it: the other side opens it once
  await twice.say("after");
  assert.equal(await next(heard), "after");
  assert.equal(host.side, "host");
});

test("a disk that is full: nothing leaves, and what came is not shown", async () => {
  const { a, b, one } = await keeping();
  one.full = true;
  await assert.rejects(a.say("lost?"), /QUOTA/);
  one.full = false;
  await a.say("kept");
  assert.equal(await next(b.hear()), "kept");
  one.full = true;
  await b.say("to a full disk");
  await assert.rejects(a.hear().next(), /QUOTA/);
});

test("the guest leaves after the host stored its place: the host learns it before it sends", async () => {
  const { a, b, one, room } = await keeping();
  const old = structuredClone(one.held.get("place"), {});
  await b.leave();
  one.reload();
  const sent = [];
  const road = relay(base);
  const watched = { ...road, send: (...what) => { sent.push(what); return road.send(...what); } };
  const host = await resume(watched, await one.claim(), () => finished);
  assert.equal(host.holds().closed, "role");
  await assert.rejects(host.say("anybody?"), /Closed/);
  assert.deepEqual([sent, one.held.size], [[], 0]);
  // The whole store put back as it was: it forgot the departure, and finds it again in what the relay holds.
  one.reload();
  one.held.set("place", old);
  const back = await resume(watched, await one.claim(), () => finished);
  assert.equal(back.holds().closed, "role");
  assert.deepEqual([sent, room.length], [[], 6]);
});

test("what is written beside does not choose the side", async () => {
  const { a, b, one } = await keeping();
  one.reload();
  const place = await one.claim();
  const lying = { ...place, load: async () => {
    const back = await place.load();
    return { ...back, beside: JSON.stringify({ ...JSON.parse(back.beside), side: "guest" }) };
  } };
  const host = await resume(relay(base), lying, () => finished);
  assert.equal(host.side, "host");
  await host.say("still the host");
  assert.equal(await next(b.hear()), "still the host");
  assert.equal(a.side, "host");
});

test("two tabs of one host: one holds the place", async () => {
  const { a, one } = await keeping();
  await assert.rejects(one.claim(), /OTHER_TAB/);
  assert.deepEqual(await sweep(one.store), ["place"]);
  await a.say("the first goes on");
});

test("the room is gone: it is said, and the place is erased", async () => {
  const { one } = await keeping();
  one.reload();
  const road = relay(base);
  const none = { ...road, since: async () => { throw new Error("NO_ROOM"); } };
  await assert.rejects(resume(none, await one.claim(), () => finished), /NO_ROOM/);
  assert.equal(one.held.size, 0);
});

test("the door is written down before the invitation is shown", async () => {
  const order = [];
  const road = { ...relay(base), open: async () => { order.push("shown"); throw new Error("KEPT"); } };
  await assert.rejects(invite(road, { opened: (print) => order.push(print) }, "A trial."), /KEPT/);
  assert.match(order[0], /^[0-9a-f]{64}$/);
  assert.equal(order[1], "shown");
});
