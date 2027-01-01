// Used invitations: in memory, in a folder, and when the base answers later.
import assert from "node:assert/strict";
import { fork } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { connect, listen, Refused, usedHere } from "../index.js";
import { Guest } from "../steps.js";
import { usedFolder } from "../used-folder.js";

const name = (i) => createHash("sha256").update(String(i)).digest("hex");
const AHEAD = 1_020;
const MANY = 200;

if (process.argv[2] === "one") {
  // One of several programs on the same folder. Lines end at once, so that they are erased while the others ask.
  const store = usedFolder(process.argv[3]);
  const got = [];
  process.send("ready");
  const [start, many] = await new Promise((go) => process.once("message", go)); // all at once, however long each took to begin
  while (Date.now() < start);
  for (let i = 0; i < many; i++) {
    for (let twice = 0; twice < 2; twice++) {
      try {
        if (store.add(name(i), Math.floor(start / 1000) + 1 + Math.floor(i / 50))) got.push(i);
      } catch (e) {
        if (!(e instanceof Refused) && e.code !== "EPERM") throw e;
      }
    }
  }
  process.send(got, () => process.exit());
} else {
  const is = (reason) => (e) => e instanceof Refused && e.reason === reason;
  const turn = (ms = 5) => new Promise((r) => setTimeout(r, ms));
  const folder = (t) => {
    const at = mkdtempSync(join(tmpdir(), "ab-ante-used-"));
    t.after(() => rmSync(at, { recursive: true, force: true }));
    return join(at, "used");
  };
  const real = Date.now;
  const clock = (t) => {
    t.after(() => void (Date.now = real));
    return (s) => void (Date.now = () => s * 1000);
  };

  for (const [kind, make] of [["memory", () => usedHere()], ["a folder", (t) => usedFolder(folder(t))]]) {
    test(`${kind}: once, whatever the clock does`, (t) => {
      const at = clock(t);
      at(1_000_000);
      const store = make(t);
      const [a, b] = [name("a"), name("b")];
      assert.equal(store.add(a, 1_000_900), true);
      assert.equal(store.add(a, 1_000_900), false);
      assert.deepEqual(store.read(1_000_900).split("\n"), [a]);
      for (const until of [1_000_000, 999_999]) for (const ask of [() => store.add(b, until), () => store.read(until)]) assert.throws(ask, is("InvitationEnded"));
      for (const line of ["../x", "", a.toUpperCase(), `${a}\n`, 3]) assert.throws(() => store.add(line, 1_000_900), is("Malformed"));
      for (const until of [1.5, "1000900", undefined]) assert.throws(() => store.add(b, until), is("Malformed"));
      // Its hour comes: it is erased, and a clock set back does not bring it to life again.
      at(1_000_900);
      store.sweep();
      assert.equal(store.read(), "");
      at(1_000_100);
      assert.throws(() => store.add(a, 1_000_900), is("InvitationEnded"));
      assert.equal(store.add(b, 1_000_901), true);
    });

    test(`${kind}: a clock a year ahead, then set right`, (t) => {
      const at = clock(t);
      const YEAR = 31_536_000;
      const store = make(t);
      at(1_000_000);
      store.add(name("before"), 1_000_900);
      at(1_000_000 + YEAR);
      store.add(name("x"), 1_000_900 + YEAR);
      at(1_000_900 + YEAR);
      store.sweep();
      at(1_000_100);
      for (const ask of [() => store.add(name("new"), 1_001_000), () => store.read(1_001_000)]) assert.throws(ask, is("ClockWentBack"));
      store.clockChecked();
      // What was erased while the clock was wrong serves no more, whatever its hour.
      assert.throws(() => store.add(name("before"), 1_000_900), is("InvitationEnded"));
      at(1_000_100 + AHEAD - 900 + 1);
      assert.equal(store.add(name("new"), 1_000_100 + AHEAD + 1), true);
    });
  }

  test("a folder: what it holds, and a line that says nothing still refuses", (t) => {
    const at = clock(t);
    at(1_000_000);
    const where = folder(t);
    const store = usedFolder(where);
    store.add(name(1), 1_000_900);
    assert.deepEqual([readdirSync(where), readFileSync(join(where, name(1)), "utf8")], [[name(1)], "1000900"]);
    if (process.platform !== "win32") assert.deepEqual([statSync(where).mode & 0o777, statSync(join(where, name(1))).mode & 0o777], [0o700, 0o600]);
    writeFileSync(join(where, name(2)), ""); // a program died between two gestures
    at(1_000_900);
    usedFolder(where); // opening it erases what ended
    assert.deepEqual(readdirSync(where).sort(), [name(2), "floor-1000900"].sort());
    assert.equal(store.add(name(2), 1_001_000), false);
    at(1_010_000);
    store.add(name(3), 1_010_100);
    at(1_010_100);
    store.sweep();
    assert.deepEqual(readdirSync(where).filter((n) => n.startsWith("floor")), ["floor-1010100"]); // the old floor went
  });

  test("a folder: another program erases the line between the two looks", (t) => {
    // The very order of the fault, and the same store without its second look, which then lets the invitation serve again.
    const source = readFileSync(new URL("../used-folder.js", import.meta.url), "utf8");
    const second = "      // Another program may have erased this very line just before: its floor was written first, so it is seen now.\n      inTime(until, floor());\n";
    assert.equal(source.split(second).length, 2);
    const beside = (text) => text.replace(/from "\.\/(.*?)"/g, (_, f) => `from "${new URL(`../${f}`, import.meta.url)}"`);
    const load = (text) => import(`data:text/javascript;base64,${Buffer.from(beside(text)).toString("base64")}`);
    const pause = (text) => text.replace("      if (!create(folder, line", "      globalThis.between?.();\n      if (!create(folder, line");
    const play = async (text) => {
      const at = clock(t);
      at(1_000_000);
      const where = folder(t);
      const [first, late] = [usedFolder(where), (await load(pause(text))).usedFolder(where)];
      globalThis.between = () => {
        delete globalThis.between;
        first.add(name("x"), 1_000_010);
        at(1_000_010);
        first.sweep();
        at(1_000_000);
      };
      return late.add(name("x"), 1_000_010);
    };
    return (async () => {
      await assert.rejects(play(source), is("InvitationEnded"));
      assert.equal(await play(source.replace(second, "")), true);
    })();
  });

  test("a folder: four programs at once, and one killed at any moment", async (t) => {
    const where = folder(t);
    // What it says next; a program that ends without a word fails the trial, instead of holding it.
    const said = (one) => Promise.race([new Promise((yes) => one.once("message", yes)), one.gone.then((how) => assert.fail(`ended: ${how}`))]);
    const run = async () => {
      const one = fork(import.meta.filename, ["one", where], { execArgv: [] });
      one.gone = new Promise((yes) => one.once("exit", (code, signal) => yes(signal ?? code)));
      await said(one);
      return one;
    };
    const programs = await Promise.all(Array.from({ length: 4 }, run));
    const start = Date.now() + 100;
    const all = await Promise.all(programs.map((one) => (one.send([start, MANY]), said(one))));
    const granted = all.flat();
    assert.ok(granted.length > 20, `${granted.length}`);
    assert.equal(new Set(granted).size, granted.length);
    for (let i = 0; i < 5; i++) {
      const one = await run();
      one.send([Date.now(), 1e9]); // it never ends by itself
      await turn(20 + 30 * i);
      one.kill("SIGKILL");
      assert.equal(await one.gone, "SIGKILL");
      const until = Math.floor(Date.now() / 1000) + 60;
      const next = usedFolder(where);
      assert.deepEqual([next.add(name(`after ${i}`), until), next.add(name(`after ${i}`), until)], [true, false]);
    }
  });

  test("a base that answers later: the letter waits for its yes", async () => {
    for (const [late, state, left] of [[true, "connecting", 2], [false, "closed", 1]]) {
      let say;
      const sent = [];
      const a = listen({ send: (t) => queueMicrotask(() => b.receive(t)) });
      const asked = [];
      const b = connect(a.invite, { send: (t) => (sent.push(t), queueMicrotask(() => a.receive(t))), used: {
        read: () => "", add: (line, until) => (asked.push(until), new Promise((yes) => (say = yes))),
      } });
      await turn();
      assert.deepEqual([sent.length, asked], [1, [JSON.parse(a.invite).deadline]]);
      say(late);
      await turn();
      assert.deepEqual([sent.length, b.state, b.ended], [left, state, late ? null : "broken"]);
    }
    // It left meanwhile: nothing leaves afterwards. And a base that fails ends the link.
    for (const leaves of [true, false]) {
      const [sent, wrong] = [[], []];
      let end;
      const a = listen({ send: (t) => queueMicrotask(() => b.receive(t)) });
      const b = connect(a.invite, { send: (t) => (sent.push(t), queueMicrotask(() => a.receive(t))), used: { read: () => "", add: () => new Promise((yes, no) => (end = leaves ? yes : no)) } });
      b.onerror = (e) => wrong.push(e.message);
      await turn();
      if (leaves) b.close();
      end(leaves ? true : new Error("the base"));
      await turn();
      assert.deepEqual([sent.length, b.ended, wrong], leaves ? [1, "left", []] : [1, "broken", ["the base"]]);
    }
  });

  test("a base that answers later: meanwhile, a letter that comes twice marks once, and the hour goes on", async (t) => {
    const meet = async () => {
      const it = { sent: [], toGuest: [], asked: 0, wrong: [] };
      it.a = listen({ send: (text) => (it.toGuest.push(text), queueMicrotask(() => it.b.receive(text))) });
      it.b = connect(it.a.invite, { send: (text) => (it.sent.push(text), queueMicrotask(() => it.a.receive(text))), used: {
        read: () => "", add: () => (it.asked++, new Promise((yes) => (it.say = yes))),
      } });
      it.b.onerror = (e) => it.wrong.push(e.message);
      await turn();
      assert.deepEqual([it.sent.length, it.asked], [1, 1]);
      return it;
    };
    const twice = await meet();
    try {
      twice.b.receive(twice.toGuest[0]);
    } catch (e) {
      assert.ok(e instanceof Refused, e);
    }
    assert.deepEqual([twice.sent.length, twice.asked, twice.b.state], [1, 1, "connecting"]);
    twice.say(true);
    await turn();
    assert.deepEqual([twice.sent.length, twice.asked, twice.b.state], [2, 1, "connecting"]);
    assert.match(twice.b.code, /^\d{6}$/);

    // A host that shows its own value before it was asked: nothing is opened, no digits are shown, and the link goes on.
    const receive = Guest.prototype.receive;
    let answer = null;
    Guest.prototype.receive = function (...given) {
      const step = receive.apply(this, given);
      answer ??= step.envelope;
      return step;
    };
    const early = await meet().finally(() => void (Guest.prototype.receive = receive));
    early.a.receive(answer);
    await turn();
    assert.equal(early.toGuest.length, 2); // its value came
    assert.deepEqual([early.b.code, early.b.state, early.wrong, early.asked], [null, "connecting", ["Refused"], 1]);
    early.say(true);
    await turn();
    early.b.receive(early.toGuest[1]);
    assert.match(early.b.code, /^\d{6}$/);

    // The base answers once the hour of the invitation has come, or never: nothing leaves, and the link has ended.
    for (const answers of [true, false]) {
      const late = await meet();
      const at = clock(t);
      at(JSON.parse(late.a.invite).deadline);
      if (answers) late.say(true);
      await turn();
      assert.deepEqual([late.sent.length, late.b.state, late.b.ended], [1, "closed", "unopened"]);
      Date.now = real;
    }
  });

  test("an invitation that ended is refused before anything else", (t) => {
    const at = clock(t);
    at(1_000_000);
    const { invite } = listen({ send() {} });
    const used = usedHere();
    used.add(name(1), 1_000_950);
    at(1_000_950);
    used.sweep();
    at(1_000_100); // the clock went back: the floor says so at once
    assert.throws(() => connect(invite, { send() {}, used }), is("InvitationEnded"));
  });
}
