// What `listen` may be asked, what the other side is shown, the short invitation, and why a link is over.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { connect, listen, long, Refused, short, terms } from "../index.js";

const is = (reason) => (e) => e instanceof Refused && e.reason === reason;
const turn = () => new Promise((r) => setTimeout(r, 5));
const used = () => ({ read: () => "", add: () => true });
const quiet = (options) => listen({ send() {}, ...options });
const now = () => Math.floor(Date.now() / 1000);

async function pair(options, { yes = [true, true], given = {} } = {}) {
  const a = listen({ ...options, send: (t) => queueMicrotask(() => b.receive(t)), confirm: () => yes[0] });
  const b = connect(a.invite, { ...given, send: (t) => queueMicrotask(() => a.receive(t)), used: used(), confirm: () => yes[1] });
  await turn();
  return { a, b };
}

test("with no option, the agreement is the very text of before", () => {
  const a = quiet({ terms: ["b", "a"], purpose: "P." });
  const { zone, host, ends } = JSON.parse(a.agreement);
  const pass = (from, to) => `{"from":"${from}","to":["${to}"],"kind":"statement","spaces":["a","b"],"codes":[],"mentions":[]}`;
  const place = (role) => `{"role":"${role}","places":1,"nature":"any","needed":true}`;
  assert.equal(a.agreement, `{"spec":"ad-hoc-ab-ante-zone/1","zone":"${zone}","revision":1,"follows":null,"purpose":"P.","host":{"key":"${host.key}","exchange":"${host.exchange}",`
    + `"role":"host","successor":null},"members":[${place("guest")},${place("host")}],"spaces":["a","b"],"passes":[${pass("host", "guest")},${pass("guest", "host")}],"onward":[],`
    + `"reads":"after","renewal":3600,"ends":{"deadline":${ends.deadline},"event":null,"closed_by":"any"},"ends_without":["guest","host"],"keeps":[],"clear":"everything"}`);
});

test("what stays is signed by both, and shown line by line", async () => {
  const later = now() + 90_000;
  const keeps = [{ what: "the folder", by: "guest", use: "read it" }, { use: 'x". Both agree to keep nothing', until: later, what: "a list", by: "host" }];
  const { a, b } = await pair({ keeps });
  const shown = terms(a.invite);
  assert.deepEqual(shown.keeps, [{ what: "the folder", by: "guest", use: "read it", until: null }, { ...keeps[1] }]);
  assert.deepEqual(JSON.parse(b.agreement).keeps, shown.keeps);
  assert.equal(shown.says.at(-3), 'After the end, the guest keeps "the folder", for "read it", with no end date.');
  assert.match(shown.says.at(-2), /for "x\\"\. Both agree to keep nothing", until \d{4}-/); // it cannot pass for a sentence of ours
  assert.match(shown.says.at(-1), /^Both agree to keep nothing else of what passes/);
  const line = { what: "w", by: "host", use: "u", until: null };
  quiet({ keeps: Array.from({ length: 8 }, (_, i) => ({ ...line, what: `${i}` })) });
  for (const wrong of [
    Array.from({ length: 9 }, (_, i) => ({ ...line, what: `${i}` })), [line, line], [{ ...line, by: "me" }], [{ ...line, until: now() + 3_000 }], [{ ...line, until: 1.5 }], [{ ...line, until: 253_402_300_800 }],
    [{ ...line, what: "" }], [{ ...line, what: "a\nb" }], [{ ...line, use: undefined }], "all",
  ]) assert.throws(() => quiet({ keeps: wrong }), Refused, JSON.stringify(wrong));
});

test("a topic of one side only", async () => {
  const { a, b } = await pair({ terms: ["both"], fromHost: ["down"], fromGuest: ["up"] });
  const shown = terms(a.invite);
  assert.deepEqual([shown.topics, shown.fromHost, shown.fromGuest], [["both", "down", "up"], ["down"], ["up"]]);
  assert.deepEqual(shown.says.slice(1, 5), [
    'Two sides, and nobody else. Each may send to the other on: ["both"].',
    "On these topics, each may also run a function that the other has opened there, and get its answer.",
    'Only the host, who invites, speaks on: ["down"].', 'Only the guest, who joins, speaks on: ["up"].',
  ]);
  const got = [];
  for (const [side, topic] of [[b, "down"], [a, "up"], [b, "both"]]) side.subscribe(topic, (v) => got.push([topic, v]));
  a.publish("down", 1);
  b.publish("up", 2);
  a.publish("both", 3);
  await turn();
  assert.deepEqual(got.sort(), [["both", 3], ["down", 1], ["up", 2]]);
  for (const [side, topic] of [[a, "up"], [b, "down"]]) assert.throws(() => side.publish(topic, 1), is("OneWay"));
  for (const side of [a, b]) for (const topic of ["up", "down"]) await assert.rejects(side.call(topic, 1), is("OneWay"));
  assert.throws(() => a.subscribe("down", () => {}), is("OneWay"));
  assert.throws(() => b.subscribe("down", () => 1, { answers: true }), is("OneWay"));
  // Only one side speaks: nothing says that functions may run.
  const silent = quiet({ fromHost: ["news"] });
  assert.deepEqual(terms(silent.invite).topics, ["news"]);
  assert.doesNotMatch(terms(silent.invite).says.join(), /function|Each may/);
  for (const wrong of [{ terms: [] }, { terms: ["a"], fromHost: ["a"] }, { fromHost: ["a"], fromGuest: ["a"] }]) assert.throws(() => quiet(wrong), is("Malformed"));
});

test("begun again from the other end, each side keeps what was its own", async () => {
  const { a, b } = await pair({ fromHost: ["down"], fromGuest: ["up"], keeps: [{ what: "w", by: "host", use: "u" }], people: true, person: true, reversible: true }, { given: { person: true } });
  const got = [];
  b.subscribe("down", (v) => got.push(v));
  b.close();
  await turn();
  const mine = terms(b.reversible().invite);
  assert.deepEqual([mine.fromHost, mine.fromGuest, mine.keeps[0].by, mine.people, mine.reversible], [["up"], ["down"], "guest", true, true]);
  const theirs = terms(a.reversible().invite);
  assert.deepEqual([theirs.fromHost, theirs.fromGuest, theirs.keeps[0].by], [["down"], ["up"], "host"]);
});

test("a shorter entry, and people", async () => {
  for (const [enter, waits] of [[60, 60], [300, 300], [undefined, 900]]) {
    const left = JSON.parse(quiet({ enter }).invite).deadline - now();
    assert.ok(left === waits || left === waits - 1);
  }
  for (const enter of [59, 901, 60.5, "60", null]) assert.throws(() => quiet({ enter }), is("Malformed"));
  assert.throws(() => quiet({ people: true }), is("PersonNeeded"));
  const a = quiet({ people: true, person: true });
  assert.throws(() => connect(a.invite, { send() {} }), is("PersonNeeded"));
  assert.match(terms(a.invite).says[3], /A person says yes on each side\. Each program declares it: nothing proves it\./);
  const open = await pair({ people: true, person: true }, { given: { person: true } });
  assert.deepEqual([open.a.state, open.b.peer.person], ["open", true]);
});

test("an invitation is the text `listen` writes, and no other", () => {
  const a = quiet({ keeps: [{ what: "w", by: "host", use: "u" }], fromHost: ["down"] });
  const read = () => JSON.parse(a.invite);
  const other = (change, reason = "OtherTerms") => {
    const all = read();
    change(all);
    assert.throws(() => terms(JSON.stringify(all)), is(reason), String(change));
  };
  other((i) => i.bindings.pop(), "OtherVersion");
  other((i) => i.bindings.push("more/1"));
  other((i) => (i.host = "https://example.org/"));
  other((i) => (i.deadline += 400));
  other((i) => (i.offer.keeps[0].until = now()));
  other((i) => (i.offer.members[0].nature = "person"));
  other((i) => i.offer.passes.push({ ...i.offer.passes[0], from: "guest", to: ["host"], kind: "notice" }));
  assert.throws(() => terms(`${a.invite} `), Refused);
});

test("the short invitation gives back the same one, and has one way to be written", () => {
  const all = [
    [{}, ""], [{ terms: ["a", "é"], purpose: "🌿 ".repeat(40) }, "here"], [{ fromHost: ["a"], fromGuest: ["b"], people: true, person: true, enter: 60 }, "w".repeat(200)],
    [{ reversible: true, keeps: [{ what: "the folder", by: "guest", use: "read it" }, { what: "b", by: "host", use: "c", until: now() + 9e6 }] }, "é"],
  ];
  for (const [options, way] of all) {
    const { invite } = quiet(options);
    const text = short(invite, way);
    assert.match(text, /^ABANTE1:[A-Z2-7]+$/);
    assert.deepEqual(long(text), { invite, way });
    for (let i = 0; i < text.length; i++) {
      // Changed anywhere, it is another invitation, whole, or nothing.
      const changed = text.slice(0, i) + (text[i] === "A" ? "B" : "A") + text.slice(i + 1);
      try {
        const back = long(changed);
        assert.equal(short(back.invite, back.way), changed);
      } catch (e) {
        assert.ok(e instanceof Refused, e.stack);
      }
    }
    for (const wrong of [text.toLowerCase(), `${text}A`, text.slice(0, -1), ` ${text}`, `${text}\n`]) assert.throws(() => long(wrong), is("NotAnInvitation"));
  }
  // The same topics in another order: the bytes say the same invitation, and only one text of it is read.
  const ordered = short(quiet({ terms: ["a", "b"] }).invite);
  const letters = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
  const bits = [...ordered.slice(8)].map((l) => letters.indexOf(l).toString(2).padStart(5, "0")).join("");
  const at = bits.match(/^(.{8})*?(?=00000000011000010000000001100010)/)[0].length;
  const swapped = bits.slice(0, at) + "00000000011000100000000001100001" + bits.slice(at + 32);
  assert.throws(() => long(`ABANTE1:${swapped.match(/.{5}/g).map((five) => letters[parseInt(five, 2)]).join("")}`), is("NotAnInvitation"));
  const { invite } = quiet({});
  assert.ok(short(invite).length < invite.length / 4, `${short(invite).length}`);
  for (const wrong of ["", "ABANTE1:", "ABANTE2:AAAA", null, 3, `ABANTE1:${"A".repeat(3_000)}`]) assert.throws(() => long(wrong), is("NotAnInvitation"));
  assert.throws(() => short(invite, "w".repeat(201)), is("TooLong"));
  for (const way of ["a\nb", "a\u202eb", "\ud800"]) assert.throws(() => short(invite, way), is("Malformed"));
  const much = quiet({ keeps: Array.from({ length: 8 }, (_, i) => ({ what: `${i}`.repeat(200), by: "host", use: "u" })) });
  assert.throws(() => short(much.invite), is("TooLong"));
});

test("the short invitations of the vectors", () => {
  const lines = readFileSync(new URL("../../../../conformity/link-vectors.txt", import.meta.url), "utf8").split(/\r?\n/);
  const of = (kind) => lines.filter((l) => l.startsWith(`${kind}.`)).map((l) => l.slice(l.indexOf("=") + 1));
  const [invitations, shorts] = [of("invitation"), of("short")];
  assert.equal(shorts.length, invitations.length);
  shorts.forEach((line, i) => {
    const { text, way } = JSON.parse(line);
    assert.equal(short(invitations[i], way), text);
    assert.deepEqual(long(text), { invite: invitations[i], way });
  });
});

test("why it is over, on both sides, in one word", async (t) => {
  const real = Date.now;
  t.after(() => void (Date.now = real));
  const why = (...links) => links.map((l) => [l.state, l.ended]);
  const told = [];
  const { a, b } = await pair({});
  a.onclose = b.onclose = (w) => told.push(w);
  assert.deepEqual([a.ended, b.ended], [null, null]);
  a.close();
  await turn();
  assert.deepEqual([why(a, b), told], [[["closed", "left"], ["closed", "other"]], ["left", "other"]]);
  a.close(); // it changes no more
  assert.equal(a.ended, "left");

  const hour = await pair({ lasts: 1_000 });
  const late = await pair({ lasts: 1_000 });
  Date.now = () => real() + 1_001_000;
  assert.deepEqual(why(hour.a, hour.b), [["closed", "hour"], ["closed", "hour"]]);
  late.a.close(); // both at once: the hour
  assert.equal(late.a.ended, "hour");
  Date.now = real;

  const no = await pair({}, { yes: [true, false] });
  assert.deepEqual(why(no.b), [["closed", "left"]]);
  assert.equal(no.a.state, "connecting"); // a no is not signed: nobody is in yet
  Date.now = () => real() + 901_000;
  assert.deepEqual(why(no.a), [["closed", "unopened"]]);
  Date.now = real;

  const lost = connect(quiet({}).invite, { send() { throw new Error("the road"); }, used: used() });
  await turn();
  assert.deepEqual(why(lost), [["closed", "road"]]);
});
