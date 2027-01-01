// Around the opening: a road that delivers at once, one that breaks, a call given up, and what data may cross.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { connect, listen, Refused, terms } from "../index.js";

const is = (reason) => (e) => e instanceof Refused && e.reason === reason;
const turn = () => new Promise((r) => setTimeout(r, 5));
const used = () => ({ read: () => "", add: () => true });

/** Two sides, neither of which said yes. `atOnce`: the road gives each text inside `send`. `breaks`: which texts of `b` fail. */
async function pair({ atOnce = false, breaks = [] } = {}) {
  let sent = 0;
  const carry = atOnce ? (f) => f() : queueMicrotask;
  const a = listen({ terms: ["t"], send: (text) => carry(() => b.receive(text)) });
  const send = (text) => {
    if (breaks.includes(++sent)) throw new Error("the road");
    carry(() => a.receive(text));
  };
  const b = connect(a.invite, { send, used: used() });
  await turn();
  const yes = async () => {
    a.confirm(true);
    b.confirm(true);
    await turn();
    assert.deepEqual([a.state, b.state], ["open", "open"]);
  };
  return { a, b, yes };
}

test("what was said early arrives in order, whether the road delivers at once or later", async () => {
  for (const atOnce of [true, false]) {
    const { a, b, yes } = await pair({ atOnce });
    const [atA, atB, wrong] = [[], [], []];
    a.onerror = b.onerror = (e) => wrong.push(e);
    a.subscribe("t", (n) => void atA.push(n));
    b.subscribe("t", (n) => void atB.push(n));
    for (const n of [1, 2, 3]) {
      a.publish("t", n);
      b.publish("t", n);
    }
    await yes();
    b.publish("t", 4);
    await turn();
    assert.deepEqual([atA, atB, wrong], [[1, 2, 3, 4], [1, 2, 3], []]);
  }
});

test("a call given up before the opening never leaves", async () => {
  const { a, b, yes } = await pair();
  const [ran, wrong] = [[], []];
  b.subscribe("t", (n) => void ran.push(n), { answers: true });
  await assert.rejects(a.call("t", 1, { timeout: 5 }), is("NotSent"));
  const kept = a.call("t", 2);
  await yes();
  assert.equal(await kept, null);
  assert.deepEqual(ran, [2]);
  let go;
  b.subscribe("t", (n) => new Promise((r) => { ran.push(n); go = r; }), { answers: true });
  a.onerror = (e) => wrong.push(e.reason);
  await assert.rejects(a.call("t", 3, { timeout: 50 }), is("Timeout")); // it left, and it ran
  go();
  await turn();
  assert.deepEqual([ran, wrong], [[2, 3], ["NotAsked"]]);
});

test("a road that breaks at the opening does not hold back the next texts", async () => {
  const { a, b, yes } = await pair({ breaks: [4, 6] }); // after the three steps of the meeting
  const [got, wrong, opened] = [[], [], []];
  a.subscribe("t", (n) => void got.push(n), { answers: true });
  b.onerror = (e) => wrong.push(e.message);
  b.onopen = () => opened.push(b.state);
  b.publish("t", 1);
  b.publish("t", 2);
  const lost = assert.rejects(b.call("t", 3), /the road/);
  const kept = b.call("t", 4);
  await yes();
  await lost;
  assert.equal(await kept, null);
  assert.deepEqual([got, wrong, opened], [[2, 4], ["the road"], ["open"]]);
});

test("a host whose last letter is lost does not believe it is open", async () => {
  const out = [];
  const send = (text) => {
    if (out.length === 2) throw new Error("the road");
    out.push(text);
  };
  const a = listen({ terms: ["t"], send });
  const b = connect(a.invite, { send: (text) => a.receive(text), used: used() });
  let ended = 0;
  a.onclose = () => (ended += 1);
  const waits = assert.rejects(a.call("t", 1), is("Closed"));
  await turn();
  b.receive(out[0]);
  b.receive(out[1]);
  b.confirm(true);
  assert.throws(() => a.confirm(true), /the road/);
  assert.deepEqual([a.state, ended], ["closed", 1]);
  await waits;
});

const busy = (ms) => { for (const end = performance.now() + ms; performance.now() < end; ); };

test("a call whose time is over never leaves, though the program was too busy to see it", async () => {
  const { a, b, yes } = await pair({ atOnce: true });
  const ran = [];
  a.subscribe("t", (n) => {
    ran.push(n);
    if (n !== "go") return;
    late.push(assert.rejects(b.call("t", 2, { timeout: 10 }), is("NotSent"))); // the road is taken: it waits behind
    busy(30);
  }, { answers: true });
  const late = [assert.rejects(b.call("t", 1, { timeout: 10 }), is("NotSent"))];
  busy(30);
  await yes();
  b.publish("t", "go");
  await Promise.all(late);
  assert.deepEqual(ran, ["go"]);
});

test("what was not given to the road when you leave never is", async () => {
  const { a, b, yes } = await pair({ atOnce: true });
  await yes();
  const got = [];
  let call;
  a.subscribe("t", (n) => {
    got.push(n);
    b.publish("t", 2); // the road is taken: these wait
    call = assert.rejects(b.call("t", 3), is("Closed"));
    b.close();
  }, { answers: true });
  b.publish("t", 1);
  await call;
  await turn();
  assert.deepEqual([got, a.state, b.state], [[1], "closed", "closed"]);
});

test("what was not given to the road at the hour agreed never is", async (t) => {
  const real = Date.now;
  t.after(() => void (Date.now = real));
  const { a, b, yes } = await pair({ atOnce: true });
  await yes();
  const got = [];
  a.subscribe("t", (n) => {
    got.push(n);
    b.publish("t", 2);
    Date.now = () => real() + 3_700_000;
    assert.equal(b.state, "closed");
    Date.now = real;
  });
  b.publish("t", 1);
  await turn();
  assert.deepEqual(got, [1]);
});

test("the hour agreed wins over a road that kept the program busy", async (t) => {
  const real = Date.now;
  t.after(() => void (Date.now = real));
  const { a, b, yes } = await pair({ atOnce: true });
  await yes();
  const [got, ended] = [[], []];
  let call;
  b.onclose = () => ended.push(1);
  a.subscribe("t", (n) => {
    got.push(n);
    for (const n of [2, 3]) b.publish("t", n);
    call = assert.rejects(b.call("t", 4), is("Closed"));
    Date.now = () => real() + 3_700_000; // and nobody looks at the state of `b`
  });
  b.publish("t", 1);
  Date.now = real;
  await call;
  assert.deepEqual([got, ended], [[1], [1]]);
});

test("whoever leaves during the meeting sends nothing more, not even the yes", async () => {
  const sent = [];
  const a = listen({ terms: ["t"], send: (text) => b.receive(text) });
  const b = connect(a.invite, { used: used(), send: (text) => (sent.push(text), a.receive(text)) });
  a.publish("t", 1);
  a.oncode = () => a.confirm(true);
  b.oncode = () => (b.confirm(true), b.close()); // the road of `b` is busy: the yes waits behind it
  await turn();
  assert.deepEqual([sent.length, b.state, a.state], [2, "closed", "connecting"]);
});

test("an answer that comes after the time is refused, though the program was too busy to see its timer", async () => {
  const { a, b, yes } = await pair({ atOnce: true });
  await yes();
  const wrong = [];
  b.onerror = (e) => wrong.push(e.reason);
  a.subscribe("t", (n) => {
    for (const until = performance.now() + 60; performance.now() < until; );
    return n;
  }, { answers: true });
  await assert.rejects(b.call("t", 1, { timeout: 20 }), is("Timeout"));
  await turn();
  assert.deepEqual(wrong, ["NotAsked"]);
});

test("an async road that fails is told like any other", async () => {
  const { a, b, yes } = await pair();
  await yes();
  const lost = listen({ terms: ["t"], send() {} });
  const c = connect(lost.invite, { send: async () => { throw new Error("the road"); }, used: used() });
  const wrong = [];
  c.onerror = (e) => wrong.push(e.message);
  await turn();
  assert.deepEqual([wrong, c.state, a.state, b.state], [["the road"], "closed", "open", "open"]);
});

test("both sides stop waiting at the hour of the invitation", (t) => {
  const real = Date.now;
  t.after(() => void (Date.now = real));
  const a = listen({ terms: ["t"], send() {} });
  Date.now = () => real() + 300_000;
  const b = connect(a.invite, { send() {}, used: used() });
  Date.now = () => real() + 890_000;
  assert.deepEqual([a.state, b.state], ["connecting", "connecting"]);
  Date.now = () => real() + 902_000;
  assert.deepEqual([a.state, b.state], ["closed", "closed"]);
});

test("the invitations of the vectors are the very text this language writes", () => {
  const lines = readFileSync(new URL("../../../../conformity/link-vectors.txt", import.meta.url), "utf8").split(/\r?\n/);
  const all = lines.filter((l) => l.startsWith("invitation.")).map((l) => terms(l.slice(l.indexOf("=") + 1)));
  assert.deepEqual(all.map((t) => [t.topics, t.reversible]), [[["message"], false], [["a", "é"], true], [["both", "down", "up"], false]]);
});

test("a guest whose first text is lost says so, and ends", async () => {
  const a = listen({ terms: ["t"], send() {} });
  const b = connect(a.invite, { send: () => { throw new Error("the road"); }, used: used() });
  const [wrong, ended] = [[], []];
  b.onerror = (e) => wrong.push(e.message);
  b.onclose = () => ended.push(1);
  await turn();
  assert.deepEqual([wrong, ended, b.state], [["the road"], [1], "closed"]);
  const silent = connect(listen({ send() {} }).invite, { send: () => { throw new Error("the road"); }, used: used() });
  await turn(); // with nobody to tell, the program goes on
  assert.equal(silent.state, "closed");
});

test("what waits behind a road that calls back is counted", async () => {
  const { a, b, yes } = await pair({ atOnce: true });
  await yes();
  const [got, wrong] = [[], []];
  a.subscribe("t", (n) => {
    if (n !== "go") return void got.push(n);
    for (let i = 0; i < 1_000; i++) b.publish("t", i); // inside the `send` of `b`
    assert.throws(() => b.publish("t", 1_000), is("Full"));
  });
  a.onerror = (e) => wrong.push(e);
  b.publish("t", "go");
  await turn();
  assert.deepEqual([got.length, got.at(-1), wrong], [1_000, 999, []]);
});

test("what the other languages would not read alike is refused", async () => {
  const { a, b, yes } = await pair({ atOnce: true });
  await yes();
  const deep = (n) => Array.from({ length: n }).reduce((inside) => [inside], 1);
  for (const [reason, data] of [
    ["BadNumber", 2 ** 53], ["BadNumber", [{ id: -(2 ** 53) }]], ["BadNumber", 1e300], ["BadNumber", NaN], ["BadNumber", { a: Infinity }],
    ["Malformed", "\ud800"], ["Malformed", { "\ud800": 1 }], ["TooDeep", deep(101)],
  ]) {
    assert.throws(() => a.publish("t", data), is(reason));
    await assert.rejects(a.call("t", data), is(reason));
  }
  b.subscribe("t", (v) => v, { answers: true });
  for (const same of [2 ** 53 - 1, 0.1, 5e-324, "🌿", deep(100)]) assert.deepEqual(await a.call("t", same), same);
  assert.equal(await a.call("t"), null);
  b.subscribe("t", () => NaN, { answers: true });
  await assert.rejects(a.call("t"), is("Failed"));
});

test("`TooLong` says by how much", async () => {
  const { a, yes } = await pair();
  await yes();
  const over = (n) => {
    try {
      a.publish("t", "x".repeat(n));
      return 0;
    } catch (e) {
      return e.over;
    }
  };
  const most = 100_000 - over(100_000);
  assert.deepEqual([over(most), over(most + 1)], [0, 1]);
});
