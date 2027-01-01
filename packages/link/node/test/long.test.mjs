// Letters that are numbered, messages in several pieces, and what is said of a loss.
import assert from "node:assert/strict";
import { randomBytes } from "node:crypto";
import { test } from "node:test";
import { connect, listen, Refused } from "../index.js";
import { Host } from "../steps.js";

const is = (reason) => (e) => e instanceof Refused && e.reason === reason;
const turn = () => new Promise((r) => setTimeout(r, 5));
const used = () => ({ read: () => "", add: () => true });

/** Two sides open on one topic. What `a` sends goes through `road`, an array of texts given to `deliver`. */
async function opened(options = {}) {
  const out = [];
  let through = (text) => b.receive(text);
  const a = listen({ terms: ["t"], ...options, send: (t) => through(t), confirm: () => true });
  const b = connect(a.invite, { send: (t) => queueMicrotask(() => a.receive(t)), used: used(), confirm: () => true });
  const [got, told] = [[], []];
  b.subscribe("t", (v) => (got.push(v), v), { answers: true });
  b.onerror = (e) => told.push(e.reason === "Lost" ? `Lost ${e.missing}` : e.reason ?? e.message);
  await turn();
  assert.deepEqual([a.state, b.state], ["open", "open"]);
  through = (t) => void out.push(t);
  return { a, b, got, told, out };
}

/** Gives `b` all that `a` sends, and the more that leaves as `b` reads. Tells how many came, and of how many sizes. */
async function all({ out, b }) {
  const sizes = new Set();
  let count = 0;
  for (; out.length; count++) {
    sizes.add(out[0].length);
    b.receive(out.shift());
    await null;
  }
  return [count, sizes.size];
}

test("a long message arrives whole, either way, and a call too", async () => {
  const one = await opened();
  const { a, b, got, out } = one;
  const long = { text: "é🌿\"\n".repeat(5_000) };
  const answer = a.call("t", long);
  const [count, sizes] = await all(one);
  assert.ok(count > 20 && count <= 64 && sizes === 1, `${count} ${sizes}`);
  let came = false;
  answer.then(() => (came = true), () => (came = true));
  for (; !came; await turn()) await all(one); // the answer is long too: it waits for what this side reads
  assert.deepEqual(await answer, long);
  got.length = 0;
  // What a letter writes at length may fit in a single piece.
  for (const count of [300, 400, 600, 700]) {
    a.publish("t", "\n".repeat(count));
    assert.equal(out.length, count < 700 ? 1 : 2);
    for (const t of out.splice(0)) b.receive(t);
    assert.equal(got.pop(), "\n".repeat(count));
  }
});

test("what was said before it opened keeps its hour", async (t) => {
  const real = Date.now;
  t.after(() => void (Date.now = real));
  const start = real();
  const at = (s) => void (Date.now = () => start + s * 1000);
  at(0);
  const [sent, got, told] = [[], [], []];
  const a = listen({ terms: ["t"], send: (x) => sent.push(x) });
  const b = connect(a.invite, { send: (x) => a.receive(x), used: used() });
  b.subscribe("t", (v) => got.push(v));
  b.onerror = (e) => told.push(e.reason);
  a.publish("t", "early");
  await turn();
  while (sent.length) b.receive(sent.shift());
  at(600);
  a.confirm(true), b.confirm(true);
  assert.equal(sent.length, 2); // the one that opens, then the message
  b.receive(sent[0]);
  assert.equal(b.state, "open");
  at(901);
  b.receive(sent[1]);
  assert.deepEqual([got, told], [[], ["TooOld"]]);
});

test("it ends though its goodbye cannot be sealed, and whatever your functions throw", async () => {
  const dry = (run) => {
    crypto.getRandomValues = () => {
      throw new Error("no random bytes");
    };
    try {
      run();
    } finally {
      delete crypto.getRandomValues;
    }
  };
  const one = await opened();
  let why = null;
  one.a.onclose = (w) => (why = w);
  dry(() => assert.throws(() => one.a.close(), /no random bytes/));
  assert.deepEqual([one.a.state, one.a.ended, why, one.out.length], ["closed", "left", "left", 0]);
  assert.throws(() => one.a.publish("t", 1), is("Closed"));

  // A goodbye that follows a loss is read, though `onerror` throws.
  const two = await opened();
  two.b.onerror = () => {
    throw new Error("your own");
  };
  two.a.publish("t", "lost");
  two.out.length = 0;
  two.a.close();
  assert.throws(() => two.b.receive(two.out[0]), /your own/);
  assert.deepEqual([two.b.state, two.b.ended], ["closed", "other"]);
});

test("64 letters at most, all or none", async () => {
  const one = await opened();
  const { a, got, out } = one;
  let over;
  try {
    a.publish("t", "x".repeat(200_000));
  } catch (e) {
    over = e.over;
  }
  assert.equal(out.length, 0);
  a.publish("t", "x".repeat(200_000 - over));
  assert.deepEqual(await all(one), [64, 1]);
  assert.equal(got[0].length, 200_000 - over);

  // The queue takes all the pieces, or none.
  const waits = listen({ send() {} });
  for (let i = 0; i < 995; i++) waits.publish("message", i);
  assert.throws(() => waits.publish("message", "x".repeat(20_000)), is("Full"));
  for (let i = 0; i < 5; i++) waits.publish("message", i);
  assert.throws(() => waits.publish("message", 1), is("Full"));
});

test("a letter lost at each place is given again, and never half a message is read", async () => {
  for (let lost = 0; lost < 5; lost++) {
    const { a, b, got, told, out } = await opened();
    a.publish("t", "before");
    a.publish("t", "y".repeat(3_000)); // 3 pieces
    a.publish("t", "after");
    assert.equal(out.length, 5);
    out.forEach((t, i) => i !== lost && b.receive(t));
    const whole = () => got.map((v) => v.slice(0, 6));
    assert.deepEqual(whole(), [[], ["before"], ["before"], ["before"], ["before", "yyyyyy"]][lost]);
    out.length = 0;
    a.back();
    for (const t of out) b.receive(t);
    assert.deepEqual([whole(), told], [["before", "yyyyyy", "after"], []], `lost ${lost}`);
  }
});

test("the goodbye has its number: a loss just before it is seen", async () => {
  const { a, b, told, out } = await opened();
  a.publish("t", 1);
  a.publish("t", 2);
  a.close();
  const ended = [];
  b.onclose = (why) => ended.push(why, told.length);
  b.receive(out[0]);
  b.receive(out[2]);
  assert.deepEqual([told, ended, b.ended, a.ended], [["Lost 1"], ["other", 1], "other", "left"]);
});

test("5,000 letters pass at once: nothing fills up", async () => {
  const one = await opened();
  const { a, got, told } = one;
  for (let round = 0; round < 50; round++) {
    for (let i = 0; i < 100; i++) a.publish("t", i);
    assert.equal((await all(one))[0], 100);
  }
  assert.deepEqual([got.length, told], [5_000, []]);
});

test("a call given up at each of its pieces did not run", async () => {
  for (const at of [1, 2, 3]) {
    const got = [];
    let count = 0;
    const a = listen({ terms: ["t"], confirm: () => true, send: (t) => {
      if (a?.state === "open" && ++count === at + 1) { // the first letter of an open host is the seat
        const until = performance.now() + 260;
        while (performance.now() < until); // the road takes longer than the call
      }
      b.receive(t);
    } });
    const told = [];
    const b = connect(a.invite, { send: (t) => queueMicrotask(() => a.receive(t)), used: used(), confirm: () => true });
    b.subscribe("t", (v) => (got.push(v), 1), { answers: true });
    b.onerror = (e) => told.push(e.reason);
    await turn();
    count = 1;
    const asked = a.call("t", "z".repeat(3_000), { timeout: 200 });
    if (at < 3) {
      await assert.rejects(asked, is("NotSent"));
      assert.deepEqual(got, []);
      a.publish("t", "next");
      assert.deepEqual([got, told], [["next"], ["GivenUp"]]);
    } else await assert.rejects(asked, is("Timeout")); // its last piece had left: nobody knows
  }
});

test("whoever leaves in the middle of a long message sends no more of it", async () => {
  let count = 0;
  const a = listen({ terms: ["t"], confirm: () => true, send: (t) => {
    b.receive(t);
    if (b.state === "open" && ++count === 3) a.close();
  } });
  const b = connect(a.invite, { send: (t) => queueMicrotask(() => a.receive(t)), used: used(), confirm: () => true });
  const [got, told] = [[], []];
  b.subscribe("t", (v) => got.push(v));
  b.onerror = (e) => told.push(e.reason);
  await turn();
  count = 0;
  a.publish("t", "z".repeat(9_000));
  assert.deepEqual([got, told, b.ended, count], [[], [], "other", 3]);
});

test("what waited more than fifteen minutes does not leave", async (t) => {
  const real = Date.now;
  t.after(() => void (Date.now = real));
  const { a, b, got, told, out } = await opened();
  const wrong = [];
  a.onerror = (e) => wrong.push(e.reason);
  // The road is busy with the first text for that long.
  const busy = listen({ terms: ["t"], confirm: () => true, send: (text) => {
    guest.receive(text);
    if (guest.state === "open" && stop) {
      stop = false;
      busy.publish("t", "order");
      asked = busy.call("t", "and this", { timeout: 2_000 });
      asked.catch(() => {});
      Date.now = () => real() + 901_000;
    }
  } });
  let [stop, asked] = [false, null];
  const guest = connect(busy.invite, { send: (x) => queueMicrotask(() => busy.receive(x)), used: used(), confirm: () => true });
  const seen = [];
  guest.subscribe("t", (v) => seen.push(v));
  busy.onerror = (e) => wrong.push(e.reason);
  await turn();
  stop = true;
  busy.publish("t", "first");
  await assert.rejects(asked, is("NotSent"));
  assert.deepEqual([seen, wrong], [["first"], ["NotSent"]]);
  Date.now = real;
  // And on the road: the other side refuses it, by its name.
  a.publish("t", 1);
  Date.now = () => real() + 901_000;
  b.receive(out[0]);
  assert.deepEqual([got, told], [[], ["TooOld"]]);
  Date.now = real; // set back, the clock gives nothing more to read
  b.receive(out[0]);
  assert.deepEqual([got, told], [[], ["TooOld", "TooOld"]]);
});

/** An open guest `b`, in front of a host that holds the protocol's own objects and writes any letter it likes. */
async function facing(options = {}) {
  const host = new Host();
  const model = listen({ send() {}, ...options });
  const [old, own] = [JSON.parse(model.agreement), model.invite];
  const invite = own.replaceAll(old.zone, host.zone).replace(old.host.key, host.key()).replace(old.host.exchange, host.exchange());
  host.open(invite, old.ends.deadline);
  const out = [];
  const b = connect(invite, { send: (t) => out.push(t), used: used(), confirm: () => true });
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
  const [got, told] = [[], []];
  for (const t of b.terms) b.subscribe(t, (v) => got.push(v));
  b.onerror = (e) => told.push(e.reason ?? e.message);
  const statement = (content, space = b.terms[0]) => JSON.stringify({
    spec: "ad-hoc-ab-ante-http/1", kind: "statement", id: randomBytes(16).toString("hex"), session_id: host.zone, author: "host", content: JSON.stringify(content), space,
  });
  const letter = ({ no, message }) => b.receive(bad.seal(JSON.stringify({ no, ...(no && { heard: 0 }), message }), Math.floor(Date.now() / 1000) + 100));
  return { b, got, told, statement, letter, out, seat };
}

test("the former version is refused, and told goodbye in a way it reads", async () => {
  const { b, got, told, statement, letter, out } = await facing();
  letter({ message: statement({ data: 1 }) });
  assert.deepEqual([got, told, b.state, b.ended, out.length], [[], ["OtherVersion"], "closed", "broken", 1]);
});

test("a letter of the meeting sent again does not end the link", async () => {
  const { b, told, seat } = await facing();
  b.receive(seat.envelope);
  assert.deepEqual([told, b.state], [[], "open"]);
});

test("whoever leaves when told that a message was given up reads no more", async () => {
  const { b, got, told, statement, letter } = await facing();
  b.onerror = (e) => (told.push(e.reason), b.close());
  const room = Math.floor((2_048 - JSON.stringify({ no: Number.MAX_SAFE_INTEGER, heard: Number.MAX_SAFE_INTEGER, message: statement({ piece: [64, 64], text: "" }) }).length) / 4) * 4;
  letter({ no: 1, message: statement({ piece: [1, 2], text: "A".repeat(room) }) });
  letter({ no: 2, message: statement({ data: "instead" }) });
  assert.deepEqual([got, told, b.ended], [[], ["GivenUp"], "left"]);
});

test("a call that comes on a topic of one side only does not run", async () => {
  const { got, told, statement, letter, out } = await facing({ fromHost: ["down"] });
  const left = out.length;
  letter({ no: 1, message: statement({ call: "ab".repeat(16), data: 1 }, "down") });
  assert.deepEqual([got, told, out.length], [[], ["OneWay"], left]);
});

test("pieces have one way to be written", async () => {
  const piece = (rank, of, text, more) => ({ piece: [rank, of], text, ...more });
  const b64 = (t) => Buffer.from(t).toString("base64url");
  const { b, got, told, statement, letter } = await facing();
  let no = 0;
  const say = (content) => letter({ no: ++no, message: statement(content) });
  // What one full piece holds, as the other side counts it.
  const room = Math.floor((2_048 - JSON.stringify({ no: Number.MAX_SAFE_INTEGER, heard: Number.MAX_SAFE_INTEGER, message: statement(piece(64, 64, "")) }).length) / 4) * 3;
  const all = JSON.stringify({ data: "w".repeat(room + 500) });
  const [one, two] = [b64(all.slice(0, room)), b64(all.slice(room))];
  const good = () => {
    say(piece(1, 2, one));
    say(piece(2, 2, two));
  };
  good();
  assert.deepEqual([got.length, told], [1, []]);
  const wrong = [
    [piece(1, 1, one)], [piece(0, 2, one)], [piece(3, 2, one)], [piece(1, 65, one)], [piece(1.5, 2, one)], [piece("1", 2, one)], [{ piece: [1], text: one }], [{ piece: [1, 2] }],
    [piece(1, 2, one, { data: 1 })], [piece(2, 2, two)], [piece(1, 2, one.slice(4))], [piece(1, 2, one + "AAAA")], [piece(1, 2, `${one}=`)], [piece(1, 2, "é")], [piece(1, 2, "")],
    [piece(1, 2, one), piece(2, 2, "")], [piece(1, 2, one), piece(2, 3, two)],
    [piece(1, 2, one), piece(2, 2, b64(Buffer.from([0xff, 0xfe])))], // not a text
    [piece(1, 2, one), piece(2, 2, b64("no more JSON"))], [piece(1, 2, b64("[".repeat(room))), piece(2, 2, b64("["))],
    [piece(1, 2, b64(`{"data":1}${" ".repeat(room - 10)}`)), piece(2, 2, b64(" ".repeat(room)))], // spaces: read, see below
  ];
  const spaced = wrong.pop();
  for (const contents of wrong) {
    told.length = got.length = 0;
    contents.forEach(say);
    assert.deepEqual([got, told], [[], ["Malformed"]], JSON.stringify(contents).slice(0, 80));
  }
  told.length = 0;
  spaced.forEach(say);
  assert.deepEqual([got.splice(0), told], [[1], []]);
  // One letter was enough.
  const small = JSON.stringify({ data: "w".repeat(room) });
  say(piece(1, 2, b64(small.slice(0, room))));
  say(piece(2, 2, b64(small.slice(room))));
  assert.deepEqual([got, told.splice(0)], [[], ["Malformed"]]);
  // The same bytes, written another way: the last letter carries bits that say nothing.
  const other = b64(`{"data":"${"w".repeat(room + 500)}"}`.slice(room));
  assert.equal(other.length % 4, 2);
  say(piece(1, 2, one));
  say(piece(2, 2, other.slice(0, -1) + String.fromCharCode(other.charCodeAt(other.length - 1) + 1)));
  assert.deepEqual([got, told.splice(0)], [[], ["Malformed"]]);
  // Two long messages mixed, and a piece inside a piece.
  say(piece(1, 2, one));
  good();
  assert.deepEqual([got.length, told.splice(0)], [1, ["GivenUp"]]);
  const inside = JSON.stringify(piece(1, 2, "w".repeat(room + 500)));
  say(piece(1, 2, b64(inside.slice(0, room))));
  say(piece(2, 2, b64(inside.slice(room))));
  assert.deepEqual([told, b.state], [["Malformed"], "open"]);
});

test("a number counts as soon as the letter opens, even if what it says is refused", async () => {
  const { got, told, statement, letter } = await facing();
  letter({ no: 1, message: statement({ data: 1 }, "another topic") });
  letter({ no: 2, message: statement({ data: 2 }) });
  letter({ no: 2, message: statement({ data: 3 }) });
  letter({ no: 9, message: statement({ data: 4 }) }); // it will come again in its turn
  letter({ no: 2 ** 53, message: statement({ data: 5 }) });
  letter({ no: 3, message: statement({ data: 6 }) });
  assert.deepEqual(got, [2, 6]);
  assert.deepEqual(told.map((t) => t.replace(/\(.*/, "")), ["NotAllowed", "Malformed"]);
});
