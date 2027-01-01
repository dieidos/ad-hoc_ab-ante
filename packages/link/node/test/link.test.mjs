// The simple words: listen, connect, publish, subscribe, call, close (once `packages/build.py` has run).
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { randomBytes } from "node:crypto";
import { test } from "node:test";
import { connect, listen, Refused, terms } from "../index.js";
import { Host } from "../steps.js";

const turn = () => new Promise((r) => setTimeout(r, 5));
const is = (reason) => (e) => e instanceof Refused && e.reason === reason;
const kept = () => {
  let all = "";
  return { read: () => all, add: (l) => !all.includes(l) && Boolean((all += `${l}\n`)) };
};

/** Two sides on a road that carries text a moment later, and keeps what it saw. */
async function pair(options = {}, { yes = [true, true], open = true } = {}) {
  const seen = [];
  const sides = {};
  const road = (to) => (text) => {
    seen.push(text);
    queueMicrotask(() => sides[to].receive(text));
  };
  sides.a = listen({ terms: ["chat", "sum"], ...options, send: road("b") });
  sides.b = connect(sides.a.invite, { send: road("a"), used: kept(), person: true });
  const codes = [];
  ["a", "b"].forEach((s, i) => {
    sides[s].oncode = (c) => {
      codes.push(c);
      queueMicrotask(() => sides[s].confirm(yes[i]));
    };
  });
  await turn();
  if (open) assert.deepEqual([sides.a.state, sides.b.state], ["open", "open"]);
  return { ...sides, seen, codes };
}

test("the whole of it: invite, compare, publish, call, close", async () => {
  const { a, b, seen, codes } = await pair({ purpose: "Try it." });
  assert.equal(codes[0], codes[1]);
  assert.match(codes[0], /^\d{6}$/);
  assert.deepEqual(terms(a.invite).topics, ["chat", "sum"]);
  assert.equal(terms(a.invite).purpose, "Try it.");
  assert.deepEqual(terms(a.invite).keeps, []);
  assert.match(terms(a.invite).says.join("\n"), /Both agree to keep nothing of what passes, once it ends\. That is a promise/);
  assert.deepEqual([a.peer.person, b.peer.person], [true, false]);
  const heard = [];
  b.subscribe("chat", (d) => heard.push(d));
  a.subscribe("sum", async (l) => l.reduce((x, y) => x + y, 0), { answers: true });
  a.publish("chat", { text: "héllo", n: [1, null] });
  assert.equal(await b.call("sum", [1, 2, 3]), 6);
  assert.deepEqual(heard, [{ text: "héllo", n: [1, null] }]);
  assert.ok(!seen.join().includes("héllo"));

  let ended = 0;
  a.onclose = b.onclose = () => (ended += 1);
  b.close();
  assert.equal(b.state, "closed");
  await turn();
  assert.deepEqual([a.state, ended], ["closed", 2]);
  assert.throws(() => a.publish("chat", 1), is("Closed"));
});

test("an `onclose` that throws does not keep the goodbye from leaving", async () => {
  const { a, b } = await pair();
  const told = [];
  a.onerror = b.onerror = (e) => told.push(e.message);
  a.onclose = b.onclose = () => { throw new Error("mine"); };
  b.close();
  await turn();
  assert.deepEqual([a.state, b.state, told], ["closed", "closed", ["mine", "mine"]]);

  const other = await pair();
  other.b.onclose = () => { throw new Error("mine"); };
  other.b.onerror = () => { throw new Error("mine too"); };
  assert.throws(() => other.b.close(), /mine too/);
  await turn();
  assert.equal(other.a.state, "closed");
});

test("the function may be on either side, and a failure says nothing of why", async () => {
  const { a, b } = await pair();
  const told = [];
  b.onerror = (e) => told.push(e.message);
  b.subscribe("sum", () => { throw new Error("my private path"); }, { answers: true });
  await assert.rejects(a.call("sum", 1), (e) => is("Failed")(e) && !e.message.includes("private"));
  assert.deepEqual(told, ["my private path"]);
  await assert.rejects(b.call("sum", 1), is("Failed")); // nobody subscribed there
  await assert.rejects(a.call("sum", 1, { timeout: 0 }), (e) => e instanceof Refused);
  b.subscribe("sum", () => new Promise(() => {}), { answers: true });
  const waits = a.call("sum", 1);
  a.close();
  await assert.rejects(waits, is("Closed"));
});

test("only the topics agreed pass", async () => {
  const { a } = await pair();
  assert.throws(() => a.publish("other", 1), is("UnknownTopic"));
  assert.throws(() => a.subscribe("other", () => {}), is("UnknownTopic"));
  await assert.rejects(a.call("other", 1), is("UnknownTopic"));
  assert.throws(() => a.publish("chat", "x".repeat(90_000)), is("TooLong"));
  assert.throws(() => listen({ send() {} }).publish("message", "é".repeat(45_000)), is("TooLong")); // said before it opens too
  a.publish("chat", "é".repeat(800));
  assert.equal(a.state, "open");
});

test("digits that differ end it, on both sides alone", async () => {
  for (const yes of [[false, true], [true, false]]) {
    const { a, b } = await pair({}, { yes, open: false });
    assert.ok([a.state, b.state].includes("closed"));
    assert.ok(![a.state, b.state].includes("open"));
  }
});

test("nothing passes before both said yes, and yes is said once", async () => {
  const a = listen({ send: () => assert.fail("something left") });
  assert.throws(() => a.confirm(true), is("NothingToConfirm"));
  a.publish("message", 1); // it waits, and nothing left
  const { b } = await pair();
  assert.throws(() => b.confirm(true), is("NothingToConfirm"));
});

test("what a stranger throws on the road, or plays again, changes nothing", async () => {
  const { a, b, seen } = await pair();
  const refused = [];
  a.onerror = b.onerror = (e) => refused.push(e.message);
  let heard = 0;
  b.subscribe("chat", () => (heard += 1));
  a.publish("chat", 1);
  await turn();
  const played = [...seen];
  for (const bad of ["", "{}", "null", "é", 3, ...played]) b.receive(bad);
  assert.equal(heard, 1);
  assert.equal(refused.length, 5 + played.length - 2); // the one that opened it, and the one it read, may come again: nothing is said
  assert.equal(b.state, "open");
});

test("a second guest cannot take the digits of the first", async () => {
  const out = [];
  const a = listen({ send: (t) => out.push(t) });
  const [one, two] = [[], []];
  const b = connect(a.invite, { send: (t) => one.push(t), used: kept() });
  const c = connect(a.invite, { send: (t) => two.push(t), used: kept() });
  await turn();
  a.receive(one.shift());
  a.receive(two.shift());
  b.receive(out.shift());
  c.receive(out.shift());
  a.receive(one.shift());
  const refused = [];
  a.onerror = (e) => refused.push(e.reason);
  const code = a.code;
  a.receive(two.shift());
  assert.equal(a.code, code);
  assert.deepEqual(refused, ["Taken"]);
});

test("an invitation serves once, and must say what it is", async () => {
  const used = kept();
  const { a } = await pair();
  const again = listen({ send: (t) => queueMicrotask(() => b.receive(t)) });
  const b = connect(again.invite, { send: (t) => queueMicrotask(() => again.receive(t)), used });
  await turn();
  assert.throws(() => connect(again.invite, { send() {}, used }), Refused);
  const wider = JSON.parse(a.invite);
  wider.offer.onward = ["my cousin"];
  assert.throws(() => terms(JSON.stringify(wider)), is("OtherTerms"));
  wider.offer.onward = [];
  wider.offer.ends.deadline += 100_000;
  assert.throws(() => connect(JSON.stringify(wider), { send() {} }), is("OtherTerms"));
  assert.throws(() => connect("", { send() {} }), Refused);
});

test("it ends by itself at the hour both signed", async () => {
  const { a, b } = await pair({ lasts: 2 });
  const alone = listen({ lasts: 2, send() {} }); // nobody comes
  const ended = [];
  for (const [name, link] of Object.entries({ a, b, alone })) link.onclose = () => ended.push(name);
  a.subscribe("chat", () => {});
  const waiting = assert.rejects(b.call("chat", 1, { timeout: 60_000 }), Refused);
  await new Promise((r) => setTimeout(r, 3_300)); // and nobody touches the links meanwhile
  assert.deepEqual(ended.sort(), ["a", "alone", "b"]);
  await waiting;
  assert.deepEqual([a.state, b.state, alone.state], ["closed", "closed", "closed"]);
});

test("an open link stops no program from ending, and one nobody holds is forgotten before its hour", async () => {
  const at = JSON.stringify(new URL("../index.js", import.meta.url).href);
  const ran = spawnSync(process.execPath, ["--input-type=module", "-e", `import { listen } from ${at}; listen({ send() {} }); console.log("done")`],
    { encoding: "utf8", timeout: 10_000 });
  assert.deepEqual([ran.status, ran.stdout], [0, "done\n"]);
  if (!globalThis.gc) return;
  // More than the module may hold at once: it would refuse if they stayed.
  for (let round = 0; round < 6; round += 1) {
    for (let i = 0; i < 1_000; i += 1) listen({ send() {} });
    globalThis.gc();
    await new Promise((r) => setTimeout(r, 20));
  }
});

test("a function for the digits, and what is said early waits", async () => {
  for (const [one, two] of [[true, true], [true, false], ["yes", true], [true, undefined]]) {
    const sides = {};
    const road = (to) => (text) => queueMicrotask(() => sides[to].receive(text));
    const read = [];
    const says = (answer) => async (digits) => {
      read.push(digits);
      if (answer === undefined) throw new Error("nobody there");
      return answer;
    };
    sides.a = listen({ send: road("b"), confirm: says(one) });
    sides.b = connect(sides.a.invite, { send: road("a"), confirm: says(two), used: kept() });
    const heard = [];
    sides.a.subscribe("message", (d) => heard.push(d));
    const early = { n: 1 };
    sides.b.publish("message", early);
    early.n = 2;
    await turn();
    assert.equal(read[0], read[1]);
    const both = one === true && two === true;
    assert.deepEqual(heard, both ? [{ n: 1 }] : []);
    assert.equal(sides.a.state === "open" && sides.b.state === "open", both);
  }
});

test("topics in any order and any language", async () => {
  const { a, b } = await pair({ terms: ["🌿", "ﬀ", "été", "a", "a"] });
  let got;
  b.subscribe("🌿", (d) => (got = d));
  a.publish("🌿", "ok");
  await turn();
  assert.equal(got, "ok");
});

test("a function answers only when its author said so", async () => {
  const { a, b } = await pair();
  const list = [];
  const told = [];
  a.onerror = (e) => told.push(e.message);
  const undo = a.subscribe("chat", (d) => list.unshift(d) && list);
  b.publish("chat", "mine");
  await assert.rejects(b.call("chat", "x"), is("Failed"));
  assert.deepEqual([list, told], [["mine"], ["AnswersNothing"]]);
  undo();
  a.subscribe("chat", () => "yes", { answers: "yes" }); // only `true` is a yes
  await assert.rejects(b.call("chat"), is("Failed"));
  assert.match(terms(a.invite).says.join("\n"), /each may also run a function that the other has opened there/);
});

test("nothing the other side writes stops this program", async () => {
  // A side that speaks the protocol well, and puts anything inside. This process would stop on a rejection nobody took.
  const zone = (text) => JSON.parse(text).zone;
  for (const heard of [false, true]) {
    const host = new Host();
    const model = listen({ send() {} });
    const text = model.agreement.replace(zone(model.agreement), host.zone)
      .replace(JSON.parse(model.agreement).host.key, host.key()).replace(JSON.parse(model.agreement).host.exchange, host.exchange());
    const invite = JSON.stringify({ ...JSON.parse(model.invite), offer: JSON.parse(text) });
    host.open(invite, JSON.parse(text).ends.deadline);
    const out = [];
    const b = connect(invite, { send: (t) => out.push(t), used: kept(), confirm: () => true });
    await turn();
    b.receive(host.arrive(out.shift()).envelope);
    const compare = host.receive(out.shift());
    b.receive(compare.envelope);
    await turn();
    host.receive(out.shift());
    host.confirm(compare.guest, true);
    const seat = host.seat(compare.guest);
    const bad = host.member(seat.guest);
    b.receive(seat.envelope);
    assert.equal(b.state, "open");
    const refused = [];
    if (heard) b.onerror = (e) => refused.push(e);
    b.subscribe("message", async () => { throw new Error("mine"); });
    const seal = (t) => bad.seal(t, Math.floor(Date.now() / 1000) + 100);
    let no = 0;
    const says = (content) => seal(JSON.stringify({ no: ++no, heard: 0, message: JSON.stringify({
      spec: "ad-hoc-ab-ante-http/1", kind: "statement", id: randomBytes(16).toString("hex"), session_id: host.zone,
      author: "host", ...(content !== undefined && { content }), space: "message",
    }) }));
    const id = "ab".repeat(16);
    const numbered = (rest) => seal(`{"no":${++no},${rest}}`);
    const wrong = [
      ...["null", "3", "[]", "x", '""', "{}", '{"gesture":3}', '{"message":[]}', '{"no":0,"message":""}', '{"no":"1","message":""}', '{"no":1.5,"message":""}'].map(seal),
      ...['"gesture":3', '"gesture":null', '"heard":0,"message":[]', '"heard":0,"message":"null"', '"message":"{}"', '"heard":-1,"message":"{}"', '"heard":0,"message":"{}","more":1', '"more":"x"', '"message":"{}","gesture":"{}"'].map(numbered),
      ...["null", "3", "[]", '"x"', "x", "", '{"reply":[1]}', '{"reply":null}', `{"reply":"${id}"}`, '{"reply":"__proto__"}', '{"call":3}',
        '{"call":null}', `{"call":"${"a".repeat(1_500)}"}`, "[".repeat(1_500)].map(says),
    ];
    for (const t of wrong) b.receive(t);
    if (heard) {
      assert.equal(refused.length, wrong.length);
      assert.ok(refused.every((e) => e instanceof Refused), refused.find((e) => !(e instanceof Refused))?.stack);
    }
    b.receive(says('{"data":1}'));
    b.receive(says(`{"call":"${id}"}`));
    await turn();
    if (heard) assert.deepEqual(refused.slice(wrong.length).map((e) => e.message).sort(), ["AnswersNothing", "mine"]);
    assert.equal(b.state, "open");
  }
});

test("an agreement cited is shown for what it is, whoever cites it", async () => {
  const { a } = await pair({ reversible: true, purpose: "The first." });
  const old = a.agreement;
  assert.equal(terms(a.invite).reversible, true);
  const { b: next } = await pair({ cites: old });
  const stranger = listen({ cites: old, send() {} }); // it only saw the old agreement
  {
    const { invite } = stranger;
    const known = terms(invite, { kept: [next.agreement, old] });
    assert.match(known.cites, /^[0-9a-f]{64}$/);
    assert.match(known.says.at(-2), /kept here, "The first\."/);
    assert.match(terms(invite).says.at(-2), /not known here/);
    for (const t of [known, terms(invite)]) assert.match(t.says.at(-1), /does not prove who invites/);
  }
  assert.equal(next.state, "open");
  assert.throws(() => listen({ cites: next.agreement, send() {} }), is("NotCitable")); // that one did not allow it
  assert.equal("cites" in JSON.parse(old), false);
});

test("reversible: over, it begins again from the other end, with a new agreement", async () => {
  const { a, b, codes } = await pair({ reversible: true, purpose: "Again and again." });
  b.subscribe("sum", (l) => l.length, { answers: true });
  assert.throws(() => b.reversible(), is("NotClosed"));
  a.close();
  await turn();
  const seen = [];
  const yes = (d) => { codes.push(d); return true; };
  let guest;
  const next = b.reversible({ send: (t) => { seen.push(t); queueMicrotask(() => guest.receive(t)); }, confirm: yes });
  next.oncode = null;
  const said = terms(next.invite, { kept: [a.agreement] });
  assert.deepEqual([said.purpose, said.topics, said.reversible], ["Again and again.", ["chat", "sum"], true]);
  assert.match(said.says.join(), /kept here, "Again and again\."/);
  assert.equal(next.state, "connecting"); // nothing of the old yes serves again
  guest = connect(next.invite, { send: (t) => queueMicrotask(() => next.receive(t)), confirm: yes, used: kept() });
  await turn();
  assert.equal(next.state, "open");
  assert.equal(codes.length, 4);
  assert.notEqual(JSON.parse(next.agreement).host.key, JSON.parse(a.agreement).host.key);
  assert.equal(await guest.call("sum", [1, 2, 3]), 3); // the same function, from the other end
  assert.throws(() => connect(a.invite, { send() {} }).receive("{}") ?? listen({ cites: "{}", send() {} }), Refused); // the old one stays over

  // Never open: nobody concluded it, so nobody cites it.
  const never = await pair({ reversible: true }, { yes: [false, false], open: false });
  for (const side of [never.a, never.b]) {
    assert.deepEqual([side.state, side.peer], ["closed", null]);
    assert.equal(terms(side.reversible({ send() {} }).invite).cites, null);
  }

  // Not signed: it begins again all the same, and cites nothing.
  const { a: plain } = await pair();
  plain.close();
  assert.equal(terms(plain.reversible().invite).cites, null);
});

test("a road that gives each letter twice changes nothing: one line, one question, one answer", async () => {
  for (const later of [false, true]) { // at once, and once more after the next one
    const [asked, sides, before] = [[], {}, {}];
    let added = 0;
    const store = kept();
    const road = (to) => (text) => {
      for (const one of [text, text, later && before[to]]) if (one) queueMicrotask(() => sides[to].receive(one));
      before[to] = text;
    };
    const ask = (who) => () => (asked.push(who), true);
    sides.a = listen({ terms: ["t"], send: road("b"), confirm: ask("a") });
    sides.b = connect(sides.a.invite, { send: road("a"), confirm: ask("b"), used: { read: store.read, add: (l) => (added++, store.add(l)) } });
    const { a, b } = sides;
    a.onerror = b.onerror = () => {};
    await turn();
    assert.deepEqual([a.state, b.state, added, asked.sort()], ["open", "open", 1, ["a", "b"]]);
    const got = [];
    b.subscribe("t", (d) => got.push(d));
    a.publish("t", 1);
    await turn();
    assert.deepEqual(got, [1]);
    a.close();
  }
});

test("an invitation another program kept a moment before is not used: the answer does not leave", async () => {
  // Read says nothing yet, as it does when two programs share a list and ask at once. Only `true` lets the answer go, now or later.
  for (const told of [false, undefined, 1, "true", Promise.resolve(false), Promise.resolve(1)]) {
    const sent = [], refused = [];
    const a = listen({ send: (t) => queueMicrotask(() => b.receive(t)) });
    const b = connect(a.invite, { send: (t) => (sent.push(t), queueMicrotask(() => a.receive(t))), used: { read: () => "", add: () => told } });
    b.onerror = (e) => refused.push(e.reason);
    await turn();
    assert.deepEqual([refused, sent.length, b.state], [["Spent"], 1, "closed"]);
    assert.equal(b.ended, "broken"); // it is of no more use
    a.close(), b.close();
  }
});
