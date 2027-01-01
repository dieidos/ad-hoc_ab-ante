// Two devices, the real relay, the real browser module: `node --test meet.test.mjs`
import assert from "node:assert/strict";
import net from "node:net";
import { test } from "node:test";
import { invite, join, relay, TEXT_MAX } from "./meet.js";
import { base, list, meet } from "./trial.mjs";

test("two devices meet, talk and leave", async () => {
  const { a, b, digits } = await meet();
  const [host, guest] = [a.value, b.value];
  assert.match(digits[0], /^\d{6}$/);
  assert.equal(digits[0], digits[1]);
  assert.equal(host.seed, guest.seed);
  assert.equal(host.fingerprint, guest.fingerprint);
  const heard = guest.hear();
  await host.say("Bonjour 🌿");
  assert.equal((await heard.next()).value, "Bonjour 🌿");
  await host.say("🌿".repeat(TEXT_MAX / 2)); // the longest the page lets somebody type
  assert.equal((await heard.next()).value.length, TEXT_MAX);
  await guest.leave();
  await assert.rejects(guest.say("after"), /Closed/);
  assert.equal((await host.hear().next()).done, true);
  await assert.rejects(host.say("after"), /Closed/);
  assert.equal(guest.holds().closed, "role");
});

test("digits said to differ end the meeting, and nobody gets a seat", async () => {
  const { a, b } = await meet({ says: [true, false] });
  assert.equal(b.reason.message, "NotRecognised");
  assert.equal(a.reason.message, "STOPPED");
});

test("a relay that puts its own keys in the invitation shows other digits", async () => {
  // It plays the host towards the guest, and the guest towards the host.
  const honest = relay(base);
  let shown;
  const waits = new Promise((r) => { shown = r; });
  const digits = [];
  const same = (n) => async (d) => { digits[n] = d; return true; };
  let over = false;
  const stopped = () => over;
  const between = { room: shown, accept: async () => true, same: async () => true };
  let real;
  const room = new Promise((r) => { real = r; });
  const all = [
    invite(honest, { room: real, same: same(0) }, "A trial.", stopped),
    room.then((r) => join(honest, between, r, list(), stopped)),
    invite(honest, between, "A trial.", stopped),
    waits.then((r) => join(honest, { accept: async () => true, same: same(1) }, r, list(), stopped)),
  ];
  await Promise.all(all);
  over = true;
  assert.notEqual(digits[0], digits[1]);
});

test("an invitation used once does not open a second meeting on this device", async () => {
  const { spent, room } = await meet();
  const person = { accept: async () => true, same: async () => true };
  await assert.rejects(join(relay(base), person, await room, spent), /Spent/);
});

test("a page signs only the terms its words describe", async () => {
  const road = relay(base);
  let invitation;
  const kept = { ...road, open: async (text) => { invitation = text; throw new Error("KEPT"); } };
  await assert.rejects(invite(kept, {}, "A trial."), /KEPT/);
  const HOUR = 3600;
  const changes = {
    "somebody else has a place": (t) => t.members.push({ role: "other", places: 64, nature: "any", needed: false }),
    "something is kept": (t) => t.keeps.push({ what: "Everything you write.", by: "host", use: "Anything.", until: null }),
    "it goes on elsewhere": (t) => t.onward.push("Anybody who pays."),
    "agents may come": (t) => { t.members[0].nature = "any"; },
    "it lasts a day": (t) => { t.ends.deadline += 23 * HOUR; },
    "the renewal is longer": (t) => { t.renewal = 2 * HOUR; },
  };
  for (const [name, change] of Object.entries(changes)) {
    const read = JSON.parse(invitation);
    change(read.offer);
    let shown = false;
    const person = { accept: async () => { shown = true; return false; } };
    const other = { ...road, invitation: async () => JSON.stringify(read) };
    await assert.rejects(join(other, person, "", list()), { message: "OTHER_TERMS" }, name);
    assert.equal(shown, false, name);
  }
  const same = { ...road, invitation: async () => invitation };
  await assert.rejects(join(same, { accept: async () => false }, "", list()), /DECLINED/);
});

test("what cannot be read stops neither side", async () => {
  const road = relay(base);
  const refused = [];
  const noisy = { ...road, open: async (text) => {
    const room = await road.open(text);
    for (const bad of ["{", "null", "[]", '{"sender":null}']) {
      await road.send(room, "host", bad);
      await road.send(room, "guest", bad);
    }
    return room;
  } };
  const { a, b } = await meet({ host: noisy, refused: (why) => refused.push(why) });
  assert.equal(a.value.seed, b.value.seed);
  assert.equal(refused.length, 8);
});

test("a message is heard at once, and a read held for nothing gives way", async () => {
  const { a, b } = await meet();
  const heard = b.value.hear();
  const took = [];
  for (let i = 0; i < 9; i++) {
    const next = heard.next();
    await new Promise((r) => setTimeout(r, 60)); // the other side is already waiting
    const sent = performance.now();
    await a.value.say(`message ${i}`);
    assert.equal((await next).value, `message ${i}`);
    took.push(performance.now() - sent);
  }
  assert.ok(took.sort((x, y) => x - y)[4] < 100, `the middle one of nine took ${took[4]} ms`);
});

test("the relay holds two reads for each side of a room, and answers the third at once", async () => {
  const road = relay(base);
  const room = await road.open("{}");
  const ask = () => fetch(`${base}/room/${room}/host/0/held`).then((r) => r.json());
  const two = [ask(), ask()];
  await new Promise((r) => setTimeout(r, 300));
  const at = performance.now();
  assert.deepEqual(await ask(), { envelopes: [] });
  assert.ok(performance.now() - at < 1_000);
  await road.send(room, "guest", "for the other side");
  await road.send(room, "host", "sealed");
  assert.deepEqual(await Promise.all(two), [{ envelopes: ["sealed"] }, { envelopes: ["sealed"] }]);
});

test("somebody who stops does not wait for the relay to answer", async () => {
  const road = relay(base);
  const room = await road.open("{}");
  let over = false;
  const next = road.receive(room, "host", () => over)[Symbol.asyncIterator]().next();
  setTimeout(() => { over = true; }, 100);
  const at = performance.now();
  assert.equal((await next).done, true);
  assert.ok(performance.now() - at < 5_000);
});

test("a network that goes away without a word loses no message", async () => {
  // Between the guest and the relay: while `gone`, what the relay answers never arrives, and no connection is closed.
  let gone = false;
  const lost = new Set();
  const between = net.createServer((near) => {
    const far = net.connect(new URL(base).port, "localhost");
    near.on("error", () => far.destroy()).on("close", () => far.destroy());
    far.on("error", () => near.destroy()).on("close", () => { if (!lost.has(near)) near.destroy(); });
    near.on("data", (d) => far.write(d));
    far.on("data", (d) => { if (gone) lost.add(near); if (!lost.has(near)) near.write(d); });
  });
  await new Promise((r) => between.listen(0, "localhost", r));
  try {
    const { a, b } = await meet({ guest: relay(`http://localhost:${between.address().port}`) });
    const heard = b.value.hear();
    const first = heard.next();
    await new Promise((r) => setTimeout(r, 100));
    gone = true;
    await a.value.say("during the cut");
    await new Promise((r) => setTimeout(r, 300));
    assert.ok(lost.size > 0, "the cut swallowed an answer");
    gone = false;
    await a.value.say("after it");
    const at = performance.now();
    assert.equal((await first).value, "during the cut");
    assert.equal((await heard.next()).value, "after it");
    assert.ok(performance.now() - at < 10_000);
  } finally {
    between.close();
  }
});

test("the relay passes nothing that is not asked for, and holds its bounds", async () => {
  const post = (path, body, type = "application/json") =>
    fetch(base + path, { method: "POST", headers: { "content-type": type }, body });
  assert.equal((await fetch(`${base}/serve.py`)).status, 404);
  assert.equal((await fetch(`${base}/pkg/../serve.py`)).status, 404);
  assert.equal((await post("/room", "{}", "text/plain")).status, 400);
  assert.equal((await post("/room", "x".repeat(40_001))).status, 400);
  assert.equal((await post("/room/AAAAAA/host", "{}")).status, 404);
  const { headers } = await fetch(base);
  assert.equal(headers.get("access-control-allow-origin"), null);
  assert.equal(headers.get("x-frame-options"), "DENY");
});

/** One connection, what is written on it as it is, and all that comes back until it closes or falls silent. */
const raw = (text) => new Promise((said) => {
  const { port } = new URL(base);
  let all = "", closed = false;
  const wire = net.connect(port, "localhost", () => wire.write(text, "latin1"));
  wire.on("data", (d) => { all += d; }).on("error", () => {}).on("close", () => { closed = true; said({ all, closed }); });
  setTimeout(() => { if (!closed) { said({ all, closed }); wire.destroy(); } }, 1_500);
});

test("a call whose end is not certain closes its connection, and says so", async () => {
  const then = "GET /nothing HTTP/1.1\r\nhost: localhost\r\n\r\n";
  const post = (head, body = "") => `POST /room HTTP/1.1\r\nhost: localhost\r\n${head}\r\n\r\n${body}`;
  const wrong = [
    `GET / HTTP/1.1\r\nhost: localhost\r\ncontent-length: ${then.length}\r\n\r\n`,
    "GET / HTTP/1.1\r\nhost: localhost\r\ntransfer-encoding: chunked\r\n\r\n",
    post("content-type: text/plain\r\ncontent-length: 5"),
    post("content-type: application/json\r\ntransfer-encoding: chunked\r\ncontent-length: 2"),
    post("content-type: application/json\r\ncontent-length: 2", "\xff\xff"),
  ];
  for (const [n, got] of (await Promise.all(wrong.map((w) => raw(w + then)))).entries()) {
    assert.match(got.all, /^HTTP\/1\.1 400 /, `${n}`);
    assert.match(got.all, /connection: close/i, `${n}`);
    assert.equal(got.all.split("HTTP/1.1").length, 2, `${n}: nothing else is answered`);
    assert.equal(got.closed, true, `${n}`);
  }
  assert.equal((await raw(then + then)).all.split("HTTP/1.1 404").length, 3);
});

test("a long answer that is still coming is not a silence", async () => {
  const body = JSON.stringify({ envelopes: ["sealed"] });
  let asked = 0;
  const slow = net.createServer((wire) => {
    wire.on("error", () => {}).once("data", () => {
      asked += 1;
      wire.write(`HTTP/1.1 200 OK\r\ncontent-type: application/json\r\nconnection: close\r\ncontent-length: ${body.length}\r\n\r\n`);
      [...body].forEach((c, i) => setTimeout(() => wire.write(c), i * 400)); // longer in all than the longest silence
    });
  });
  await new Promise((r) => slow.listen(0, "localhost", r));
  try {
    const all = relay(`http://localhost:${slow.address().port}`).receive("AAAAAA", "host", () => false);
    assert.equal((await all[Symbol.asyncIterator]().next()).value, "sealed");
    assert.equal(asked, 1);
  } finally {
    slow.close();
  }
});
