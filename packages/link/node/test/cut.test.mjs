// A road that is cut and comes back, in an hour of its own: the clocks and the timers of this file move only when it says so.
import assert from "node:assert/strict";
import { randomBytes } from "node:crypto";
import { test } from "node:test";
import { connect, listen } from "../index.js";
import { Host } from "../steps.js";

const turn = ((later) => () => new Promise((r) => later(r, 0)))(setImmediate);
const start = Date.now();
let [now, timers] = [0, []];
performance.now = () => now;
Date.now = () => start + now;
globalThis.setTimeout = (run, wait) => {
  const one = { run, at: now + wait, unref() {} };
  timers.push(one);
  return one;
};
globalThis.clearTimeout = (one) => void (timers = timers.filter((t) => t !== one));
/** So many milliseconds pass, and what was to happen meanwhile happens in its order. */
async function pass(ms) {
  const end = now + ms;
  for (;;) {
    await turn();
    timers.sort((a, b) => a.at - b.at);
    if (!timers.length || timers[0].at > end) break;
    const one = timers.shift();
    now = Math.max(now, one.at);
    one.run();
  }
  now = end;
}

/** Two sides, and a road that carries at once, keeps in `held`, or loses. `left` counts what each gave it. */
async function pair({ yes = true, options = {}, used, store = () => true, slow = 0 } = {}) {
  const p = { mode: "carries", held: [], left: { a: 0, b: 0 }, texts: { a: [], b: [] }, got: [], back: [], told: { a: [], b: [] }, asked: [], spent: 0 };
  const road = (from, to) => (text) => {
    p.left[from]++;
    p.texts[from].push(text);
    if (p.fails?.(from, p.left[from])) throw new Error("the road");
    if (p.mode === "held") p.held.push([to, text]);
    else if (p.mode === "carries" && !p.loses?.(from, p.left[from])) {
      if (slow) { // one text each `slow`, in order
        p.free = Math.max(p.free ?? 0, now) + slow;
        setTimeout(() => p[to].receive(text), p.free - now);
      } else queueMicrotask(() => p[to].receive(text));
    }
  };
  const ask = (who) => () => (p.asked.push(who), yes);
  p.a = listen({ terms: ["t", "u"], lasts: 100_000, ...options, send: road("a", "b"), ...(yes && { confirm: ask("a") }) });
  p.b = connect(p.a.invite, { send: road("b", "a"), ...(yes && { confirm: ask("b") }), used: used ?? { read: () => "", add: (...x) => (p.spent++, store(...x)) } });
  for (const [side, log] of [["a", p.back], ["b", p.got]]) {
    p[side].subscribe("t", (v) => (log.push(v), v), { answers: true });
    p[side].onerror = (e) => p.told[side].push(e.reason === "Lost" ? `Lost ${e.missing}` : e.reason ?? e.message);
  }
  p.cut = () => void (p.mode = "cut");
  p.again = async () => {
    p.mode = "carries";
    p.a.back(), p.b.back();
    await turn();
  };
  p.clear = () => void ((p.left.a = p.left.b = 0), (p.texts.a = []), (p.texts.b = []));
  await turn();
  if (yes && !slow) assert.deepEqual([p.a.state, p.b.state], ["open", "open"]);
  return p;
}
const upTo = (n) => Array.from({ length: n }, (_, i) => i + 1);

test("cut after each letter of the meeting, or before it, it goes on: one line, one question for each", async () => {
  for (const lost of [1, 2, 3, 4, 5, 6]) for (const only of ["both", "a", "b"]) {
    let count = 0;
    const p = await pair({ yes: false });
    await pass(1_000);
    p.a.close(), p.b.close();
    // The same, with a road that is cut at the text number `lost`.
    const q = { told: [], asked: [], spent: 0, cut: false };
    const road = (to) => (text) => {
      if (++count === lost) q.cut = true;
      if (!q.cut) queueMicrotask(() => q[to].receive(text));
    };
    const ask = (who) => async () => (q.asked.push(who), true);
    q.a = listen({ terms: ["t"], send: road("b"), confirm: ask("a") });
    q.b = connect(q.a.invite, { send: road("a"), confirm: ask("b"), used: { read: () => "", add: () => Boolean(++q.spent) } });
    q.a.onerror = q.b.onerror = (e) => q.told.push(e.message);
    const got = [];
    q.b.subscribe("t", (v) => got.push(v));
    q.a.publish("t", "early");
    await turn();
    assert.ok(q.cut && !(q.a.state === "open" && q.b.state === "open"), `${lost}`);
    await pass(3_000);
    q.cut = false;
    count = 100;
    for (const side of only === "both" ? ["a", "b"] : [only]) q[side].back();
    await turn();
    // One side alone saw the cut: what the other one had sent and lost waits for it to see it too.
    if (only !== "both") {
      await pass(1_100);
      q.a.back(), q.b.back();
    }
    await pass(1_100);
    q.a.back(), q.a.back(), q.b.back(), q.b.back(); // for nothing
    await pass(1_100);
    assert.deepEqual([q.a.state, q.b.state, q.spent, q.asked.sort(), got, q.told], ["open", "open", 1, ["a", "b"], ["early"], []], `${lost} ${only}`);
    q.a.close();
  }
});

test("the letter that opens is lost: those that come before it are refused, and come again in their turn", async () => {
  const p = await pair({ yes: false });
  p.b.confirm(true);
  await turn();
  p.loses = (from) => from === "a";
  p.a.confirm(true);
  await turn();
  p.loses = null;
  for (const v of upTo(6)) p.a.publish("t", v);
  await pass(10);
  assert.deepEqual([p.a.state, p.b.state, p.got, p.told], ["open", "connecting", [], { a: [], b: Array(6).fill('Malformed("step")') }]);
  p.a.back();
  await pass(6_000);
  assert.deepEqual([p.b.state, p.got, p.told.a, new Set(p.told.b)], ["open", upTo(6), [], new Set(['Malformed("step")'])]);
});

test("cut while people compare: nobody is asked again, and the hour of the invitation does not move", async () => {
  const p = await pair({ yes: false });
  const codes = [p.a.code, p.b.code];
  p.cut();
  p.b.confirm(true);
  await pass(60_000);
  await p.again();
  assert.deepEqual([p.a.state, p.a.code, p.b.code], ["connecting", ...codes]);
  p.a.confirm(true);
  await turn();
  assert.deepEqual([p.a.state, p.b.state, p.spent], ["open", "open", 1]);
  const late = await pair({ yes: false });
  late.cut();
  late.b.confirm(true), late.a.confirm(true);
  await pass(901_000);
  await late.again();
  assert.deepEqual([late.a.ended, late.b.ended], ["unopened", "unopened"]);
});

test("the same arrival gets its welcome, another one is refused, and one answer a second at most", async () => {
  const out = [];
  const a = listen({ send: (t) => out.push(t) });
  const first = [];
  const b = connect(a.invite, { send: (t) => first.push(t), used: { read: () => "", add: () => true } });
  const c = connect(a.invite, { send: (t) => first.push(t), used: { read: () => "", add: () => true } });
  const told = [];
  a.onerror = (e) => told.push(e.reason);
  await turn();
  a.receive(first[0]);
  for (let i = 0; i < 1_000; i++) a.receive(first[0]);
  assert.equal(out.length, 2);
  a.receive(first[1]); // another one comes meanwhile
  await pass(5_000);
  assert.equal(new Set(out).size, 2);
  assert.equal(out.length, 4); // the welcome of the first three times, and that of the other
  b.receive(out[0]);
  a.receive(first[2]);
  a.receive(first[1]);
  assert.deepEqual(told, ["Taken"]);
  a.close(), b.close(), c.close();
});

test("while the store is asked, only what had left is given again", async () => {
  let answer;
  const p = await pair({ yes: false, store: () => new Promise((r) => (answer = r)) });
  const before = p.texts.b.slice();
  p.b.back(), p.b.back();
  await turn();
  assert.equal(new Set([...before, ...p.texts.b]).size, 1);
  answer(true);
  await turn();
  assert.equal(p.a.code, p.b.code);
  assert.match(p.a.code, /^\d{6}$/);
});

test("cut at each letter and each piece, both ways: all comes, once, in order, and nothing is said of it", async () => {
  const long = "é\n".repeat(4_000);
  for (const at of upTo(12)) {
    const p = await pair();
    p.clear();
    p.loses = () => p.left.a + p.left.b >= at;
    for (const v of [1, long, 2]) p.a.publish("t", v);
    for (const v of [3, long, 4]) p.b.publish("t", v);
    const asked = p.a.call("t", "asked", { timeout: 60_000 });
    await pass(3_000);
    p.loses = null;
    await p.again();
    await pass(10_000);
    assert.deepEqual([p.got, p.back, p.told], [[1, long, 2, "asked"], [3, long, 4], { a: [], b: [] }], `${at}`);
    assert.equal(await asked, "asked");
  }
});

test("only one side saw the cut: what it asks for comes again", async () => {
  const p = await pair();
  p.cut();
  p.a.publish("t", 1), p.a.publish("t", 2);
  await pass(6_000);
  p.mode = "carries";
  p.b.back();
  await pass(100);
  assert.deepEqual([p.got, p.told], [[1, 2], { a: [], b: [] }]);
});

test("twice, mixed, held then given back: each letter is read once, in order", async () => {
  const p = await pair();
  p.mode = "held";
  for (const v of upTo(8)) p.a.publish("t", v);
  const all = p.held.splice(0).map(([, text]) => text);
  p.mode = "carries";
  for (const i of [0, 0, 2, 1, 3, 7, 5]) p.b.receive(all[i]);
  assert.deepEqual(p.got, [1, 2]);
  await pass(20_000);
  assert.deepEqual([p.got, p.told], [upTo(8), { a: [], b: [] }]);
  for (const text of all) p.b.receive(text);
  await pass(20_000);
  assert.deepEqual([p.got, p.told], [upTo(8), { a: [], b: [] }]);
});

test("thirteen letters that nobody reads: twelve leave, and the last can still be taken back", async () => {
  const p = await pair();
  p.clear();
  p.mode = "held";
  for (const v of upTo(12)) p.a.publish("t", v);
  const asked = p.a.call("t", 13, { timeout: 1_000 });
  assert.equal(p.left.a, 12);
  const refused = assert.rejects(asked, /NotSent/);
  await pass(1_500);
  await refused;
  p.a.publish("t", 14);
  p.mode = "carries";
  for (const [, text] of p.held.splice(0)) p.b.receive(text);
  await pass(3_000);
  assert.deepEqual(p.got, [...upTo(12), 14]);
});

test("the first word that says `read` is lost: the other side is asked, and nothing is read twice", async () => {
  const p = await pair();
  p.a.publish("t", 1);
  await turn();
  p.clear();
  p.loses = (from) => from === "b" && p.left.b === 1;
  await pass(2_500);
  assert.deepEqual(p.left, { a: 0, b: 1 });
  p.loses = null;
  await pass(3_500);
  assert.deepEqual(p.left, { a: 1, b: 2 });
  await pass(600_000);
  assert.deepEqual([p.left, p.got], [{ a: 1, b: 2 }, [1]]); // then nothing more
});

test("one letter a second, one is lost: the next ones do not come late for ever, nor twice", async () => {
  const p = await pair();
  p.clear();
  p.loses = (from, n) => from === "a" && n === 3;
  for (const v of upTo(30)) {
    p.a.publish("t", v);
    await pass(1_000);
  }
  assert.deepEqual([p.got, p.told], [upTo(30), { a: [], b: [] }]);
  assert.ok(p.left.a <= 30 + 10, `${p.left.a}`);
});

test("one side alone speaks: a thousand messages and the longest one pass at once", async () => {
  const p = await pair();
  p.clear();
  for (const v of upTo(1_000)) p.a.publish("t", v);
  await pass(100);
  assert.deepEqual([p.got.length, p.left.a], [1_000, 1_000]);
  assert.ok(p.left.b <= 1_000 / 6 + 1);
  p.a.publish("t", "x".repeat(80_000));
  await pass(100);
  assert.equal(p.got[1_000].length, 80_000);
});

test("new letters mixed with old ones: a word for six new ones at most, and one a second", async () => {
  const p = await pair();
  p.clear();
  const began = now;
  for (let round = 0; round < 50; round++) {
    for (let i = 0; i < 6; i++) p.a.publish("t", i);
    await pass(50);
    for (const text of p.texts.a.slice(-20)) p.b.receive(text);
    await pass(50);
  }
  assert.equal(p.got.length, 300);
  assert.ok(p.left.b >= 50 && p.left.b <= 50 + (now - began) / 1_000 + 1, `${p.left.b}`);
});

test("a letter too far, shown a thousand times, calls for one word a second at most", async () => {
  const p = await pair();
  p.clear();
  p.loses = (from, n) => from === "a" && n === 1;
  p.a.publish("t", 1), p.a.publish("t", 2);
  for (let i = 0; i < 1_000; i++) {
    p.b.receive(p.texts.a[1]);
    await pass(3);
  }
  assert.deepEqual(p.got, []);
  assert.ok(p.left.b >= 3 && p.left.b <= 4, `${p.left.b}`);
});

test("asked again and again, a letter does not leave twice in less than five seconds", async () => {
  const p = await pair();
  p.clear();
  p.loses = (from, n) => from === "a" && n === 1;
  p.a.publish("t", 1), p.a.publish("t", 2);
  await turn();
  const [one, two] = p.texts.a;
  const times = () => [one, two].map((text) => p.texts.a.filter((t) => t === text).length);
  for (let i = 0; i < 49; i++) {
    p.b.receive(two); // `far`
    p.b.back(); // `ask`
    await pass(100);
  }
  assert.ok(p.left.b >= 4, `${p.left.b}`);
  assert.deepEqual([times(), p.got], [[1, 1], []]);
  await pass(200);
  assert.deepEqual([times(), p.got, p.told], [[2, 2], [1, 2], { a: [], b: [] }]);
});

test("a word for another cause, just after the one that six letters called, leaves within the second", async () => {
  const p = await pair();
  p.clear();
  for (const v of upTo(6)) p.a.publish("t", v);
  await pass(10);
  assert.equal(p.left.b, 1);
  p.b.receive(p.texts.a[0]);
  await pass(900);
  assert.equal(p.left.b, 1);
  await pass(100);
  assert.equal(p.left.b, 2);
});

test("ten minutes of silence: not one text, from an open link that never spoke, and after it spoke", async () => {
  const p = await pair();
  p.clear();
  await pass(600_000);
  assert.deepEqual(p.left, { a: 0, b: 0 });
  p.a.publish("t", 1), p.b.publish("t", 2);
  await pass(10_000);
  const left = { ...p.left };
  await pass(600_000);
  assert.deepEqual(p.left, left);
  assert.ok(left.a + left.b <= 4, JSON.stringify(left));
});

test("nobody reads: it is asked after 5, 10, 20, 40, 60 seconds, then each minute, until the letter is too old", async () => {
  const p = await pair();
  p.clear();
  p.cut();
  p.a.publish("t", 1);
  for (const [seconds, count] of [[4.9, 1], [0.2, 2], [9.8, 2], [0.3, 3], [20, 4], [40, 5], [60, 6], [60, 7]]) {
    await pass(seconds * 1_000);
    assert.equal(p.left.a, count, `${seconds}`);
  }
  await pass(800_000);
  const { a } = p.left;
  await pass(600_000);
  assert.equal(p.left.a, a);
});

test("words that cross or come twice stop by themselves, one a second at most", async () => {
  const p = await pair();
  p.clear();
  for (let i = 0; i < 50; i++) p.a.back(), p.b.back();
  await turn();
  assert.deepEqual(p.left, { a: 2, b: 1 }); // the letter that opens the guest, and a word from each
  await pass(5_000);
  assert.ok(p.left.a <= 4 && p.left.b <= 3, JSON.stringify(p.left)); // the second `back` was not lost: it waited
  assert.ok(p.left.a >= 2 && p.left.b >= 2);
  const left = { ...p.left };
  await pass(60_000);
  assert.deepEqual(p.left, left);
  const words = [...p.texts.a];
  for (let i = 0; i < 1_000; i++) for (const text of words) p.b.receive(text);
  await pass(5_000);
  assert.ok(p.left.b <= 4);
  assert.deepEqual(p.told, { a: [], b: [] });
});

test("an old letter given a thousand times: one answer a second at most", async () => {
  const p = await pair();
  p.a.publish("t", 1);
  const [old] = p.texts.a.slice(-1);
  await pass(10_000);
  p.clear();
  for (let i = 0; i < 1_000; i++) {
    p.b.receive(old);
    await pass(10);
  }
  assert.ok(p.left.b >= 9 && p.left.b <= 11, `${p.left.b}`);
  assert.deepEqual([p.got, p.told.b], [[1], []]);
});

test("a letter that became too old during the cut is told lost, once, and the next ones are read", async () => {
  const p = await pair();
  p.cut();
  p.a.publish("t", 1), p.a.publish("t", 2);
  await pass(600_000);
  p.a.publish("t", 3);
  await pass(301_000);
  await p.again();
  await pass(10_000);
  assert.deepEqual([p.got, p.told.b], [[3], ["Lost 2"]]);
  await p.again();
  await pass(10_000);
  assert.deepEqual(p.told.b, ["Lost 2"]);
});

test("`from` is lost, then another letter comes: it is said again", async () => {
  const p = await pair();
  p.cut();
  p.a.publish("t", 1);
  await pass(901_000);
  p.a.back(); // it says where the numbers begin again, and is lost
  await pass(2_000);
  p.mode = "carries";
  p.a.publish("t", 2);
  await pass(10_000);
  assert.deepEqual([p.got, p.told.b], [[2], ["Lost 1"]]);
});

test("a long message in progress survives a cut, and not a loss", async () => {
  const long = "w".repeat(9_000); // several pieces
  const p = await pair();
  p.clear();
  p.loses = (from) => from === "a" && p.left.a > 3;
  p.a.publish("t", long);
  await pass(1_000);
  assert.deepEqual(p.got, []);
  p.loses = null;
  await p.again();
  await pass(3_000);
  assert.deepEqual([p.got, p.told.b], [[long], []]);
  const q = await pair();
  q.clear();
  q.loses = (from) => from === "a" && q.left.a > 3;
  q.a.publish("t", long);
  await pass(901_000);
  q.loses = null;
  q.a.publish("t", "next");
  await q.again();
  await pass(10_000);
  assert.equal(q.told.b.length, 1);
  assert.match(q.told.b[0], /^Lost \d$/);
  assert.deepEqual(q.got, ["next"]);
});

test("whoever leaves during the cut gives nothing again, and `back` breaks nothing then", async () => {
  const p = await pair();
  p.cut();
  p.a.publish("t", 1);
  p.a.close();
  p.clear();
  await p.again();
  await pass(100_000);
  assert.deepEqual([p.left.a, p.got, p.b.state, p.a.ended], [0, [], "open", "left"]);
});

test("a goodbye after a hole is read, and the hole is told first", async () => {
  const p = await pair();
  p.loses = (from) => from === "a";
  p.a.publish("t", 1), p.a.publish("t", 2);
  p.loses = null;
  const last = p.texts.b.length;
  p.a.close();
  await turn();
  assert.deepEqual([p.got, p.told.b, p.b.ended], [[], ["Lost 2"], "other"]);
  await pass(10_000);
  assert.equal(p.texts.b.length, last);
});

test("a road that fails on a letter: told at once, its number is closed, and the next one is read", async () => {
  const p = await pair();
  p.clear();
  p.fails = (from, n) => from === "a" && n === 2;
  p.a.publish("t", 1);
  assert.throws(() => p.a.publish("t", 2), /the road/);
  p.a.publish("t", 3);
  await pass(10_000);
  assert.deepEqual([p.got, p.told], [[1, 3], { a: [], b: ["Lost 1"] }]);
});

test("a road that fails on one piece: the others stay, and the sender is told once", async () => {
  const p = await pair();
  p.clear();
  p.fails = (from, n) => from === "a" && n === 2;
  assert.throws(() => p.a.publish("t", "z".repeat(5_000)), /the road/);
  assert.equal(p.left.a, 2);
  p.a.publish("t", "next");
  await pass(10_000);
  assert.deepEqual([p.got, p.told], [["next"], { a: [], b: ["Lost 1"] }]);
});

test("a failure that comes late does not undo a letter that was given again meanwhile", async () => {
  for (const again of [true, false]) {
    const [got, told, wrong, fails] = [[], [], [], []];
    let async = false;
    const a = listen({ terms: ["t"], confirm: () => true, send: (t) => {
      if (!async) return void queueMicrotask(() => b.receive(t));
      async = false;
      return new Promise((_, no) => fails.push(no));
    } });
    const b = connect(a.invite, { send: (t) => queueMicrotask(() => a.receive(t)), confirm: () => true, used: { read: () => "", add: () => true } });
    b.subscribe("t", (v) => got.push(v));
    b.onerror = (e) => told.push(e.reason);
    a.onerror = (e) => wrong.push(e.message);
    await turn();
    async = true;
    a.publish("t", 1);
    if (again) a.back();
    fails[0](new Error("the road"));
    await turn();
    a.publish("t", 2);
    await pass(10_000);
    assert.deepEqual([got, told, wrong], again ? [[1, 2], [], []] : [[2], ["Lost"], ["the road"]]);
  }
});

test("a road that brings back `read` while it carries is believed", async () => {
  const sides = {};
  const wrong = [];
  sides.a = listen({ terms: ["t"], confirm: () => true, send: (t) => sides.b.receive(t) });
  sides.b = connect(sides.a.invite, { send: (t) => sides.a.receive(t), confirm: () => true, used: { read: () => "", add: () => true } });
  sides.a.onerror = sides.b.onerror = (e) => wrong.push(e.message);
  const got = [];
  sides.b.subscribe("t", (v) => got.push(v));
  await turn();
  for (const v of upTo(40)) sides.a.publish("t", v);
  await pass(5_000);
  assert.deepEqual([got, wrong], [upTo(40), []]);
});

test("a slow road, two seconds for each text, and a long message: how many leave twice", async () => {
  const p = await pair({ slow: 2_000 });
  await pass(30_000);
  assert.deepEqual([p.a.state, p.b.state], ["open", "open"]);
  p.clear();
  const long = "w".repeat(30_000);
  p.a.publish("t", long);
  await pass(300_000);
  assert.deepEqual([p.got, p.told], [[long], { a: [], b: [] }]);
  const twice = p.texts.a.length - new Set(p.texts.a).size;
  assert.equal(twice, 0);
  assert.ok(p.left.b <= 12 && p.left.a <= 40, JSON.stringify(p.left));
});

test("a guest who says nothing after the opening: nothing leaves, and its yes given again opens it", async () => {
  const p = await pair({ yes: false });
  p.a.confirm(true);
  p.loses = (from) => from === "a";
  p.b.confirm(true);
  await turn();
  assert.deepEqual([p.a.state, p.b.state], ["open", "connecting"]);
  p.clear();
  await pass(100_000);
  assert.deepEqual(p.left, { a: 0, b: 0 });
  p.a.publish("t", 1);
  p.loses = null;
  p.b.back();
  await pass(10_000);
  assert.deepEqual([p.b.state, p.got, p.told], ["open", [1], { a: [], b: [] }]);
});

/** An open guest in front of a side that writes what it wants. */
async function facing() {
  const host = new Host();
  const model = listen({ send() {} });
  const old = JSON.parse(model.agreement);
  const invite = model.invite.replaceAll(old.zone, host.zone).replace(old.host.key, host.key()).replace(old.host.exchange, host.exchange());
  host.open(invite, old.ends.deadline);
  const out = [];
  const b = connect(invite, { send: (t) => out.push(t), used: { read: () => "", add: () => true }, confirm: () => true });
  await turn();
  b.receive(host.arrive(out.shift()).envelope);
  const compare = host.receive(out.shift());
  b.receive(compare.envelope);
  await turn();
  host.receive(out.shift());
  host.confirm(compare.guest, true);
  const seat = host.seat(compare.guest);
  const member = host.member(seat.guest);
  b.receive(seat.envelope);
  const [got, told] = [[], []];
  b.subscribe("message", (v) => got.push(v));
  b.onerror = (e) => told.push(e.reason === "Lost" ? `Lost ${e.missing}` : e.reason);
  const hour = () => Math.floor(Date.now() / 1000) + 100;
  const says = (data) => JSON.stringify({
    spec: "ad-hoc-ab-ante-http/1", kind: "statement", id: randomBytes(16).toString("hex"), session_id: host.zone, author: "host", content: JSON.stringify({ data }), space: "message",
  });
  const give = (said) => b.receive(member.seal(JSON.stringify(said), hour()));
  const read = () => out.splice(0).map((t) => JSON.parse(member.hear(t)));
  return { b, got, told, give, says, read };
}

test("`heard` too great is refused and forgets nothing; behind, it says nothing", async () => {
  const { b, got, told, give, says, read } = await facing();
  b.publish("message", "x");
  read();
  const word = { back: 1, heard: 0, from: 1, far: false, ask: false };
  give({ ...word, heard: 2, ask: true });
  give({ no: 1, heard: 2, message: says(1) });
  assert.deepEqual([got, told.splice(0)], [[], ["Malformed", "Malformed"]]);
  await pass(5_500);
  assert.deepEqual(read().map((w) => [w.heard, w.ask]), [[1, false], [1, true]]); // the letter counted; its own is not forgotten
  give({ ...word, far: true });
  assert.equal(read().filter((t) => "message" in t).length, 1);
  give({ no: 2, heard: 1, message: says(2) });
  give({ no: 3, heard: 0, message: says(3) });
  assert.deepEqual([got, told], [[2, 3], []]);
  await pass(600_000);
  assert.deepEqual(read().map((w) => w.ask), [false]);
});

test("a service word has one form", async () => {
  const { b, got, told, give, says } = await facing();
  const word = { back: 1, heard: 0, from: 1, far: false, ask: false };
  const wrong = [{ back: 0 }, { back: 1.5 }, { back: "1" }, { heard: -1 }, { heard: null }, { from: 0 }, { from: 2 ** 53 }, { far: 0 }, { ask: null }, { more: 1 }, { ask: undefined }, { no: 1 }];
  for (const change of wrong) give({ ...word, ...change });
  for (const letter of [{ no: 1 }, { no: 1, message: says(1) }, { no: 1, heard: "0", message: says(1) }, { no: 1, heard: 0, message: says(1), more: 1 }]) {
    give(letter);
  }
  assert.equal(told.filter((t) => t === "Malformed").length, wrong.length + 1); // the last three came after number 1 was read
  assert.deepEqual(got, []);
  told.length = 0;
  give({ ...word, from: 4 });
  give({ no: 4, heard: 0, message: says(4) });
  assert.deepEqual([got, told, b.state], [[4], ["Lost 2"], "open"]);
  give({ ...word, from: 9 }); // the same number again says nothing
  assert.deepEqual(told, ["Lost 2"]);
});
