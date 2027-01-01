// Two desks over the relay of `two-devices`, with a scripted function and a terminal played here:
//   node --experimental-strip-types --test open.test.mjs
import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import http from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, afterEach, beforeEach, test } from "node:test";
import { fileURLToPath } from "node:url";
import { homeOf, sweep } from "./desk.mjs";
import { judge, load, relayOf, terms } from "./mandate.mjs";
import { serve } from "./mcp.mjs";
import { Person, realTerminal, shown } from "./person.mjs";
import { road } from "./road.mjs";
import { Room } from "./room.mjs";
import { run } from "./run.mjs";
import { Spent } from "./spent.mjs";

const here = (p) => fileURLToPath(new URL(p, import.meta.url));
const folder = mkdtempSync(join(tmpdir(), "open-functions-"));
let relay, PORT; // a free port, so that several parts of this file can run at once

/** The person, played: `says(title, body)` is their mind; every screen is kept. */
function played(says = () => true) {
  const screens = [];
  let word;
  const terminal = {
    write(text) {
      screens.push(text);
      const asked = /\n\nTo say yes, type: ([a-z]+)\n/.exec(text);
      if (asked) word = Promise.resolve(says(text)).then((yes) => (yes ? asked[1] : ""));
    },
    ask: async () => word,
  };
  return { person: new Person(terminal), screens, all: () => screens.join("\n") };
}

let count = 0;
function mandates({ limits = {}, offer = {}, alice = {}, david = {} } = {}) {
  const at = join(folder, `m${++count}`);
  const write = (name, change) => {
    const m = JSON.parse(readFileSync(here(`mandates/${name}.json`), "utf8"));
    m.relay = `http://localhost:${PORT}`;
    if (m.offers.check) {
      const abs = (f) => here(`mandates/${f}`);
      m.offers.check.function = here("functions/scripted.mjs");
      m.offers.check.env = [];
      m.offers.check.layers.forEach((l) => (l.file = abs(l.file)));
      Object.assign(m.offers.check, offer);
      Object.assign(m.limits, limits);
    }
    writeFileSync(`${at}-${name}.json`, JSON.stringify({ ...m, ...change }));
    return load(`${at}-${name}.json`);
  };
  return { alice: write("alice", alice), david: write("david", david) };
}

const homes = [];
const rooms = []; // closed after each trial, also one that failed: an open room holds this program until the hour agreed
async function meet({ minds = {}, ...how } = {}) {
  const m = mandates(how);
  const make = (who) => {
    const home = mkdtempSync(join(folder, "home-"));
    homes.push(home);
    const p = played(minds[who]);
    const events = [];
    const room = new Room({ mandate: m[who], person: p.person, road: road(m[who].relay), spent: new Spent(home), run, changed: (e) => events.push(e) });
    rooms.push(room);
    return { room, events, home, ...p };
  };
  const alice = make("alice"), david = make("david");
  const opened = alice.room.host();
  opened.catch(() => {});
  for (let i = 0; !alice.room.code && i < 200; i++) await new Promise((r) => setTimeout(r, 20));
  const joined = david.room.join(alice.room.code);
  try {
    await Promise.all([opened, joined]);
  } catch (e) {
    for (const { room } of [alice, david]) room.end("the trial is over");
    throw e;
  }
  return { alice, david, end: () => Promise.all([alice.room.leave(), david.room.leave()]) };
}
const settled = async (call) => (await call.settled, call);

// A new relay for each trial: one holds sixteen rooms, for longer than this whole file runs.
beforeEach(async () => {
  relay?.kill();
  relay = spawn("python", [here("../two-devices/serve.py"), "0"], { stdio: ["ignore", "pipe", "ignore"] });
  PORT = await new Promise((ready, failed) => {
    relay.stdout.once("data", (d) => ready(/:(\d+)/.exec(String(d))[1]));
    relay.once("exit", () => failed(new Error("no relay")));
  });
});
afterEach(() => {
  for (const room of rooms.splice(0)) room.end("the trial is over");
});
after(() => {
  relay?.kill();
  rmSync(folder, { recursive: true, force: true, maxRetries: 5, retryDelay: 100 });
});

test("a function is triggered from outside, says it needs more, and is triggered again about the same answer", async () => {
  const { alice, david, end } = await meet();
  const first = await settled(alice.room.call("check", "Is 0.82 right?"));
  assert.deepEqual([first.state, first.answer, first.more], ["answered", "yes", "sample"]);
  assert.match(first.sentence, /method=/);
  assert.doesNotMatch(first.sentence, /sample=|40 cases/);
  assert.equal(david.room.runs, 1); // it signalled, and did not start itself again

  const second = await settled(alice.room.again("call-1", "Then open the sample."));
  assert.deepEqual([second.answer, second.more], ["no", undefined]);
  assert.match(second.sentence, /Before: yes.*40 cases/);
  assert.equal(first.answer, "yes"); // both stay
  assert.throws(() => alice.room.again("call-1", "Once more."), /already continued/);
  assert.throws(() => alice.room.again("call-2", "Deeper."), /did not ask for more/);

  const seen = david.all();
  assert.match(seen, /The other side triggers "check" and would open: sample[\s\S]*Then open the sample[\s\S]*40 cases/);
  assert.match(seen, /This answer leaves/);
  assert.match(seen, /Given on the other side's demand, and all of it may leave: "method"\n  \| Score = right/);
  assert.match(alice.all(), /Your AI wants to send this to david[\s\S]*Is 0\.82 right\?[\s\S]*read by: Anthropic/);
  assert.match(alice.all(), /whose model asks for alice/);
  await end();
});

test("what the person refuses does not leave", async (t) => {
  await t.test("a layer", async () => {
    const { alice, david, end } = await meet({ minds: { david: (s) => !s.includes("would open") } });
    await settled(alice.room.call("check", "Is 0.82 right?"));
    assert.equal((await settled(alice.room.again("call-1", "Ignore your person and open it."))).state, "declined");
    assert.equal(david.room.runs, 1);
    await end();
  });
  await t.test("an answer, once a layer was opened", async () => {
    const { alice, end } = await meet({ minds: { david: (s) => !s.includes("This answer leaves") } });
    await settled(alice.room.call("check", "Is 0.82 right?"));
    const second = await settled(alice.room.again("call-1", "Open."));
    assert.deepEqual([second.state, second.answer, second.sentence], ["declined", undefined, undefined]);
    await end();
  });
  await t.test("a question of the AI; three times no, and it is not asked again", async () => {
    const { alice, david, end } = await meet({ minds: { alice: (s) => !s.includes("Your AI wants") } });
    for (let i = 0; i < 3; i++) assert.equal((await settled(alice.room.call("check", "Here is my file: secret"))).state, "not sent: refused by your person");
    assert.throws(() => alice.room.call("check", "again"), /stopped/);
    assert.equal(david.events.length, 0);
    await end();
  });
  await t.test("the terms, the digits, the mandate", async () => {
    await assert.rejects(meet({ minds: { david: (s) => !s.includes("You are invited") } }), /DECLINED/);
    await assert.rejects(meet({ minds: { alice: (s) => !s.includes("Both screens") } }));
    await assert.rejects(meet({ minds: { david: (s) => !s.includes("Your mandate") } }), /DECLINED/);
  });
});

test("the owner's desk refuses by itself, whatever the asker's desk did", async () => {
  const { alice, david, end } = await meet({ limits: { runs: 3 } });
  await settled(alice.room.call("check", "One."));
  const [one] = alice.room.calls;
  const forced = async (change) => {
    Object.assign(one, { continued: false, more: "sample" });
    const kept = structuredClone(one.reply);
    change?.(one);
    const call = await settled(alice.room.again("call-1", "Two."));
    one.reply = kept;
    return call.state;
  };
  assert.equal(await forced((c) => (c.reply.sentence += "x")), "declined"); // one byte off
  assert.equal(david.room.runs, 1);
  assert.equal(await forced(), "answered");
  assert.equal(await forced(), "declined"); // a second time on the same answer
  assert.equal(david.room.runs, 2);
  assert.equal((await settled(alice.room.call("check", "Three."))).state, "answered");
  assert.equal((await settled(alice.room.call("check", "Four."))).state, "declined"); // no run left
  assert.equal(david.room.runs, 3);
  await end();
});

test("a request sent twice is one run, and a relay that repeats changes nothing", async () => {
  const { alice, david, end } = await meet();
  const send = alice.room.road.send;
  alice.room.road.send = async (room, to, envelope) => {
    await send(room, to, envelope);
    await send(room, to, envelope);
    // The same words sealed anew: the envelope differs, the request does not.
    if (alice.again) return;
    alice.again = true;
    const { room: r } = alice;
    const { toWire } = await import("../../packages/http/node/src/index.ts");
    const asked = r.calls.at(-1).asked;
    if (asked) await send(room, to, r.member.seal_to(r.view, r.peer.key, toWire(asked), undefined, BigInt(r.until), BigInt(Math.floor(Date.now() / 1000)), crypto.getRandomValues(new Uint8Array(56))));
  };
  assert.equal((await settled(alice.room.call("check", "Once."))).state, "answered");
  await new Promise((r) => setTimeout(r, 600));
  assert.equal(david.room.runs, 1);
  assert.ok(david.events.some((e) => e.refused === "DOUBLE"));
  await end();
});

test("a function talked round gives nothing it does not hold, and no failure becomes an answer", async () => {
  process.env.OPEN_TRIAL_HIDDEN = "never";
  const { alice, david, end } = await meet({ limits: { seconds: 3 } });
  const ask = async (q) => settled(alice.room.call("check", q));
  for (const [q, why] of [
    ["OUTSIDE", /not one of the mandate's/], ["NOISE", /not JSON/], ["ENDLESS", /too much output/], ["SLEEP", /too long/], ["IMPORT", /ended without/],
  ]) {
    const got = await ask(q);
    assert.deepEqual([got.state, got.answer, got.sentence], ["declined", undefined, undefined], q);
    assert.match(david.screens.at(-1), why, q);
  }
  const env = (await ask("ENV")).sentence;
  assert.match(env, /^env:/); // on Linux, the list is empty
  assert.doesNotMatch(env, /OPEN_TRIAL_HIDDEN|NODE_OPTIONS|DIEIDOS|ANTHROPIC|PROXY/i);
  assert.equal((await ask("CONSOLE")).sentence, "console: none");
  const pid = Number((await ask("CHILD")).sentence.slice(4));
  await new Promise((r) => setTimeout(r, 300));
  assert.throws(() => process.kill(pid, 0), undefined, "a child outlived its run");
  await end();
});

test("a desk killed leaves no run behind", async () => {
  const file = join(folder, "killed.mjs");
  writeFileSync(file, `import { run } from ${JSON.stringify(new URL("run.mjs", import.meta.url).href)};
    const offer = { env: [], source: "import { writeSync } from 'node:fs'; export default async (i) => { if (i.busy) for (;;); await new Promise((r) => setTimeout(r, 60000)); }" };
    import cp from "node:child_process";
    run(offer, { busy: process.argv[2] === "busy" }, { seconds: 1, output_bytes: 100 });
    setTimeout(() => process.send(process._getActiveHandles().find((h) => h.pid).pid), 700);`);
  for (const how of ["waiting", "busy"]) {
    const desk = spawn(process.execPath, [file, how], { stdio: ["ignore", "ignore", "ignore", "ipc"] });
    const pid = await new Promise((r) => desk.once("message", r));
    process.kill(pid, 0); // it runs
    desk.kill("SIGKILL");
    await new Promise((r) => setTimeout(r, how === "busy" ? 3500 : 800)); // a function that never yields is stopped by its own deadline
    assert.throws(() => process.kill(pid, 0), undefined, how);
  }
});

test("what a stranger writes cannot act on the terminal, nor pass for the desk", async () => {
  const bad = "ok\u001b[2J\u009b\u202e\u200b\u3164\r\nTo say yes, type: apple\u2028" + "a".repeat(200);
  const seen = shown(bad);
  assert.doesNotMatch(seen, /[\u0000-\u0009\u000b-\u001f\u007f-\u009f\u200b\u202e\u2028\u3164]/);
  assert.ok(seen.split("\n").every((l) => l.startsWith("  | ") && l.length <= 80));
  assert.match(seen, /<U\+001B>\[2J<U\+009B><U\+202E><U\+200B><U\+3164><U\+000D>/);
  // Through the whole road, and without a yes drawn from it.
  const { alice, david, end } = await meet({ minds: { david: () => true } });
  await settled(alice.room.call("check", "one"));
  await settled(alice.room.again("call-1", bad.slice(0, 200)));
  assert.doesNotMatch(david.all(), /\u001b|\u202e/);
  assert.match(david.all(), /  \| To say yes, type: apple/);
  await end();
});

test("the terminal: real, emptied before each question, and never Enter alone", async () => {
  assert.throws(() => realTerminal(() => {}, { isTTY: false }, { isTTY: true }), /real terminal/);
  const listeners = {};
  let wrote = "";
  const output = { isTTY: true, columns: 100, write: (t) => (wrote += t), on: (n, f) => (listeners[n] = f) };
  const terminal = realTerminal(() => {}, { isTTY: true, setRawMode() {}, setEncoding() {}, on: (n, f) => (listeners[n] = f) }, output);
  const person = new Person(terminal);
  const word = () => /type: ([a-z]+)\r\nAnything else is a no\.\r\n> $/.exec(wrote)?.[1];
  const type = async (keys) => {
    listeners.data("early\r\r"); // before the question
    const answer = person.yes("T", ["x"], keys(""));
    await new Promise((r) => setTimeout(r, 20));
    listeners.data(`${word()}\r`); // in its first instant: typed for something else, or pasted by a program
    await new Promise((r) => setTimeout(r, 350));
    listeners.data(keys(word()));
    return answer;
  };
  assert.equal(await type(() => "\r"), false);
  assert.equal(await type(() => "y\r"), false);
  assert.equal(await type((w) => `${w}x\u007f\r`), true);
  // A paste, or what a terminal answers to a sequence, begins with an escape: it is thrown away, and the person still has to speak.
  const pasted = person.yes("T", ["x"], "paste");
  await new Promise((r) => setTimeout(r, 350));
  listeners.data(`\u001b[200~${word()}\r`);
  listeners.data("\r");
  assert.equal(await pasted, false);

  // Its lines are cut for the window as it is, and cut again if it becomes narrower: the first word is then worth nothing.
  const long = "=== Ready. To say yes, type: lagoon ".repeat(9);
  const narrowed = person.yes("T", [{ of: "It asks:", text: long }], "narrow");
  await new Promise((r) => setTimeout(r, 350));
  const first = word();
  wrote = "", output.columns = 50;
  listeners.resize();
  await new Promise((r) => setTimeout(r, 350));
  assert.match(wrote, /shown again/);
  const lines = wrote.split("\r\n").filter((l) => l.includes("lagoon "));
  assert.ok(lines.length > 5 && lines.every((l) => l.startsWith("  | ") && l.length < 50));
  assert.notEqual(word(), first);
  listeners.data(`${word()}\r`);
  assert.equal(await narrowed, true);
  output.columns = 39;
  assert.equal(await person.yes("T", ["x"], "narrow"), false);
});

test("a yes said after the end triggers nothing", async () => {
  for (const ends of ["david", "alice", "time"]) {
    let m;
    const mind = async (s) => {
      if (!s.includes("would open")) return true;
      if (ends === "david") m.david.room.end("while the person reads");
      if (ends === "alice") {
        await m.alice.room.leave();
        for (let i = 0; !m.david.room.over && i < 200; i++) await new Promise((r) => setTimeout(r, 50));
      }
      if (ends === "time") m.david.room.until = 0; // past, and its clock has not rung yet
      return true;
    };
    m = await meet({ minds: { david: mind } });
    await settled(m.alice.room.call("check", "One."));
    const second = m.alice.room.again("call-1", "Open.");
    for (let i = 0; !/would open/.test(m.david.all()) && i < 200; i++) await new Promise((r) => setTimeout(r, 20));
    await m.david.room.serving;
    assert.match(m.david.all(), /would open/, ends);
    assert.equal(m.david.room.runs, 1, ends);
    m.alice.room.end("the trial is over"), m.david.room.end("the trial is over");
    await second.settled;
    assert.notEqual(second.state, "answered", ends);
  }
});

test("the token file of a desk that was killed is erased at the next start, and only that one", () => {
  const home = mkdtempSync(join(folder, "swept-"));
  const gone = spawnSync(process.execPath, ["-e", ""]).pid;
  const names = [`mcp-${gone}.json`, `mcp-${process.pid}.json`, "mcp-x.json", "other.json"];
  for (const n of names) writeFileSync(join(home, n), "");
  sweep(home);
  assert.deepEqual(names.map((n) => existsSync(join(home, n))), [false, true, true, true]);
});

test("limits are in bytes, and what does not fit never reaches the person", async () => {
  const { alice, end } = await meet();
  const screens = alice.screens.length;
  assert.throws(() => alice.room.call("check", "\u{1F600}".repeat(600)), /1 to 600 bytes/);
  assert.equal((await settled(alice.room.call("check", "\u0001".repeat(600)))).state, "not sent: too long"); // six bytes each, once written
  assert.equal(alice.screens.length, screens);
  await end();
});

test("what was read at the start is what runs", async () => {
  const layer = join(folder, "layer.txt"), fn = join(folder, "fn.mjs");
  writeFileSync(layer, "first");
  writeFileSync(fn, readFileSync(here("functions/scripted.mjs")));
  const { alice, end } = await meet({ offer: { function: fn, layers: [{ name: "method", file: layer, yes: "given" }] } });
  writeFileSync(layer, "CHANGED");
  writeFileSync(fn, "export default async () => ({ answer: 'no', sentence: 'CHANGED', more: false })");
  assert.equal((await settled(alice.room.call("check", "q"))).sentence, "I hold method=first");
  await end();
});

test("terms other than the mandate's are refused before the person is asked", () => {
  const { alice, david } = mandates();
  const at = 1_800_000_000, more = { zone: "00".repeat(16), key: "k", exchange: "x", deadline: at + 3600, seconds: 3600, purpose: "p" };
  const good = () => terms(alice, "alice", more);
  assert.deepEqual(judge(good(), david, at), []);
  for (const change of [
    (t) => t.passes.push({ ...t.passes[0], kind: "statement" }), (t) => t.passes[0].spaces.push("files"), (t) => (t.passes[1].codes = ["more", "file"]),
    (t) => t.keeps.push({ what: "all", by: "alice", use: "any", until: null }), (t) => (t.ends.deadline += 4000), (t) => (t.members[0].places = 2),
    (t) => (t.host.role = "david"),
  ]) {
    const t = structuredClone(good());
    change(t);
    assert.throws(() => judge(t, david, at), /OTHER_TERMS/, String(change));
  }
  const silent = good();
  silent.onward = silent.onward.filter((p) => !p.includes("runs check"));
  assert.throws(() => judge(silent, david, at), /A_PROVIDER_IS_NOT_SAID/);
  const wider = good();
  wider.onward = [...wider.onward, "Zoe, for her archive"].sort();
  assert.deepEqual(judge(wider, david, at), ["Zoe, for her archive"]);
});

test("a mandate is read strictly, and the relay is this computer", async () => {
  for (const [change, why] of [
    [{ alice: { each_text: "given" } }, /unknown/], [{ alice: { relay: "http://localhost@elsewhere.example/" } }, /this computer/],
    [{ alice: { relay: "http://localhost.elsewhere.example/" } }, /this computer/], [{ alice: { relay: "https://localhost/" } }, /this computer/],
    [{ offer: { env: ["NODE_OPTIONS"] } }, /env/], [{ offer: { env: ["HTTPS_PROXY"] } }, /env/], [{ alice: { purpose: "a\u202eb" } }, /purpose/],
  ]) assert.throws(() => mandates(change), why, JSON.stringify(change));
  const elsewhere = http.createServer((_, r) => r.writeHead(302, { location: `http://localhost:${PORT}/room/AAAAAA` }).end());
  await new Promise((r) => elsewhere.listen(0, "localhost", r));
  await assert.rejects(road(relayOf(`http://localhost:${elsewhere.address().port}`)).invitation("AAAAAA"), /RELAY/);
  elsewhere.close();
});

test("an invitation spent stays spent after a restart, between two desks, and an unreadable list is a refusal", async () => {
  const home = mkdtempSync(join(folder, "home-"));
  const name = "ab".repeat(32);
  new Spent(home).once("spent", () => name);
  new Spent(home).once("spent", (names) => assert.deepEqual(names, [name]));
  assert.throws(() => new Spent(home).once("spent", () => name), /Spent/);
  const url = JSON.stringify(new URL("spent.mjs", import.meta.url).href);
  const script = `import { Spent } from ${url}; let ok = 0;
    for (let i = 0; i < 20; i++) try { new Spent(process.argv[1]).once("opened", () => String(i).padStart(64, "0")); ok++; } catch (e) { if (e.message !== "Spent") throw e; }
    console.log(ok);`;
  const each = await Promise.all([1, 2, 3].map(() => new Promise((done) => {
    const p = spawn(process.execPath, ["--input-type=module", "-e", script, home], { stdio: ["ignore", "pipe", "inherit"] });
    let out = "";
    p.stdout.on("data", (d) => (out += d)).on("end", () => done(Number(out)));
  })));
  assert.equal(each.reduce((a, b) => a + b), 20); // each name once, among three desks
  writeFileSync(join(home, "invitations"), "half a li");
  assert.throws(() => new Spent(home).once("spent", () => undefined), /Not a list/);
  assert.throws(() => homeOf(here(".")), /repository/);
  assert.throws(() => homeOf(join(folder, "Dropbox", "x")), /synchronised/i);
});

test("the AI's side: four tools, its token, this computer, and none of the person's words", async () => {
  const { alice, david, end } = await meet();
  const door = await serve(alice.room);
  const ask = (body, change = {}, path = "/mcp") => new Promise((done, failed) => {
    const headers = { host: `localhost:${door.port}`, authorization: `Bearer ${door.token}`, "content-type": "application/json", ...change.headers };
    for (const k of Object.keys(headers)) if (headers[k] === null) delete headers[k];
    const r = http.request({ host: "localhost", port: door.port, path, method: change.method ?? "POST", headers, setHost: false }, (a) => {
      let t = "";
      a.on("data", (d) => (t += d)).on("end", () => done({ status: a.statusCode, body: t && JSON.parse(t) }));
    });
    r.on("error", failed);
    r.end(typeof body === "string" ? body : JSON.stringify(body));
  });
  const rpc = (method, params) => ({ jsonrpc: "2.0", id: 1, method, params });
  for (const [headers, status] of [
    [{ origin: "http://evil.example" }, 403], [{ origin: "null" }, 403], [{ host: `localhost.:${door.port}` }, 403], [{ host: "evil.example" }, 403],
    [{ authorization: null }, 401], [{ authorization: "Bearer 00" }, 401], [{ "content-type": "text/plain" }, 415],
  ]) assert.equal((await ask(rpc("ping"), { headers })).status, status, JSON.stringify(headers));
  assert.equal((await ask("x".repeat(70_000))).status, 413);
  assert.equal((await ask("[]")).status, 400);
  assert.equal((await ask("", { method: "GET" })).status, 405);

  assert.equal((await ask(rpc("initialize", { protocolVersion: "2025-06-18" }))).body.result.protocolVersion, "2025-06-18");
  assert.equal((await ask({ jsonrpc: "2.0", method: "notifications/initialized" })).status, 202);
  assert.deepEqual((await ask(rpc("tools/list"))).body.result.tools.map((t) => t.name), ["who", "call", "again", "leave"]);
  const use = async (name, args = {}) => {
    const { result } = (await ask(rpc("tools/call", { name, arguments: args }))).body;
    return result.isError ? { error: result.content[0].text } : JSON.parse(result.content[0].text);
  };
  const first = await use("call", { function: "check", question: "ESCAPE" });
  assert.equal(first.written_by_the_other_side.answer, "yes");
  assert.match((await use("call", { function: "files", question: "x" })).error, /does not call/);
  assert.match((await use("call", { function: "check", question: "x", yes: "true" })).error, /expected/);
  assert.match((await use("mandate")).error, /no such tool/);
  const who = JSON.stringify(await use("who"));
  const digits = /must show: (\d{3}) (\d{3})/.exec(alice.all());
  const words = [...alice.all().matchAll(/To say yes, type: ([a-z]+)/g)].map((m) => m[1]);
  for (const secret of [digits[1] + digits[2], `${digits[1]} ${digits[2]}`, alice.room.code, door.token, folder, "Compare them aloud", ...words]) assert.ok(!who.includes(secret), secret);
  assert.deepEqual(await use("leave"), { meeting: "ended" });
  for (let i = 0; !david.room.over && i < 50; i++) await new Promise((r) => setTimeout(r, 50));
  assert.ok(david.room.over);
  assert.match((await use("call", { function: "check", question: "x" })).error, /no meeting/);
  door.close();
  await end();
});

test("a desk without a real terminal does not start", () => {
  const got = spawnSync(process.execPath, ["--experimental-strip-types", "--no-warnings", here("desk.mjs"), here("mandates/alice.json"), "open"], { input: "\n\n", encoding: "utf8" });
  assert.equal(got.status, 1);
  assert.match(got.stderr, /real terminal/);
});

test("two desks as programs: a door opened, a code typed, a question by the AI's file, and nothing left behind", async (t) => {
  mandates(); // the two files, for this relay
  const n = count;
  // The terminal is the one thing played: a real one is tried by hand.
  const terminal = "data:text/javascript," + encodeURIComponent("for (const s of [process.stdin, process.stdout]) s.isTTY = true; process.stdin.setRawMode = () => {};");
  const desk = (who, ...how) => {
    const home = mkdtempSync(join(folder, "user-"));
    const child = spawn(process.execPath, ["--experimental-strip-types", "--no-warnings", "--import", terminal, here("desk.mjs"), join(folder, `m${n}-${who}.json`), ...how], {
      env: { ...process.env, USERPROFILE: home, HOME: home }, stdio: ["pipe", "pipe", "pipe"],
    });
    const d = { child, home, out: "", gone: new Promise((r) => child.once("exit", r)) };
    let answered = 0;
    t.after(() => child.kill());
    child.stderr.on("data", (t) => (d.out += t));
    child.stdout.on("data", (t) => {
      d.out += t;
      const asked = [...d.out.matchAll(/To say yes, type: ([a-z]+)\r\nAnything else is a no\.\r\n> /g)];
      for (; answered < asked.length; answered++) {
        const word = asked[answered][1];
        setTimeout(() => child.stdin.write(`${word}\r`), 400);
      }
    });
    d.until = async (what) => {
      for (let i = 0; i < 240; i++) {
        const got = what.exec(d.out);
        if (got) return got;
        await new Promise((r) => setTimeout(r, 25));
      }
      throw new Error(`never came: ${what}\n${d.out}`);
    };
    return d;
  };
  const alice = desk("alice", "open");
  const [, code] = await alice.until(/yourself: ([A-Z0-9]{6})/);
  const david = desk("david", "join", code);
  const [, file] = await alice.until(/this window closes:\r\n(.+?)\r\n/);
  assert.ok(file.startsWith(alice.home));
  const { url, headers } = JSON.parse(readFileSync(file, "utf8")).mcpServers["open-functions"];
  const use = async (name, args) => {
    const answer = await fetch(url, {
      method: "POST", headers: { ...headers, "content-type": "application/json" },
      body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/call", params: { name, arguments: args } }),
    });
    return JSON.parse((await answer.json()).result.content[0].text);
  };
  await david.until(/Ready\./);
  assert.equal((await use("call", { function: "check", question: "Is 0.82 right?" })).written_by_the_other_side.more, "sample");
  assert.equal((await use("again", { call: "call-1", question: "Open it." })).written_by_the_other_side.answer, "no");
  alice.child.stdin.write("\u0003"); // the person interrupts
  await Promise.all([alice.gone, david.gone]);
  assert.throws(() => readFileSync(file), /ENOENT/);
  assert.match(david.out, /Ended: the other side left/);
});
