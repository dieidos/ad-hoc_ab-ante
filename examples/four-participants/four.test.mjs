// Alice and David compare two evaluations; one agent computes, another checks (chapter 11). Four processes, each with its
// own keys. This one is the network and plays the persons: `node --experimental-strip-types --test four.test.mjs`
import assert from "node:assert/strict";
import { fork } from "node:child_process";
import { after, before, test } from "node:test";

const NAMES = ["alice", "calculator", "checker", "david"];
const four = {};
const carried = []; // every envelope this network saw
let flying = 0;

function start(name) {
  const child = fork(new URL("participant.mjs", import.meta.url), { execArgv: ["--experimental-strip-types", "--no-warnings"] });
  const calls = new Map();
  let n = 0;
  four[name] = {
    child,
    ask: (does, ...args) => new Promise((done, failed) => {
      calls.set(++n, [done, failed]);
      child.send({ call: n, does, args });
    }),
  };
  return new Promise((ready, died) => {
    child.once("exit", () => died(new Error(`${name} stopped`)));
    child.on("message", (m) => {
      if (m.ready) return ready();
      if (m.heard) return void flying--;
      if (m.envelope) {
        carried.push({ from: name, ...m });
        return deliver({ from: name, ...m });
      }
      const [done, failed] = calls.get(m.call);
      calls.delete(m.call);
      if (m.error) failed(new Error(m.error));
      else done(m.value);
    });
  });
}

function deliver({ room, from, to, envelope }) {
  flying++;
  four[to].child.send({ room, from, envelope });
}

/** Until `look` gives something, or the trial says what it was waiting for. */
async function until(what, look) {
  for (let i = 0; i < 400; i++) {
    const got = await look();
    if (got) return got;
    await new Promise((r) => setTimeout(r, 20));
  }
  throw new Error(`never came: ${what}`);
}
// A call answered, then nothing in flight: two rounds, for what a participant sends when it hears.
const quiet = async () => {
  for (let i = 0; i < 2; i++) {
    await until("a quiet network", () => flying === 0);
    await Promise.all(NAMES.map((n) => four[n].ask("refused")));
  }
};

const pass = (from, to, kind, space, mentions = []) => ({ from, to, kind, spaces: [space], codes: [], mentions });
const terms = (host, members, passes) => ({
  spec: "ad-hoc-ab-ante-zone/1", zone: "", revision: 1, follows: null, purpose: "Compare two evaluations.",
  host: { key: "", exchange: "", role: host, successor: null },
  members: members.map(([role, nature]) => ({ role, places: 1, nature, needed: role === host })),
  spaces: [...new Set(passes.flatMap((p) => p.spaces))].sort(), passes, onward: [], reads: "after", renewal: 0,
  ends: { deadline: 0, event: null, closed_by: "host" }, ends_without: [host],
  keeps: [{ what: "the score and the reserves", by: host, use: "to compare next month", until: null }],
  clear: "everything",
});

/** From an invitation, and nothing configured for the other: each person compares the digits and says yes. */
async function meet(room, host, invitation, name, nature) {
  await four[name].ask("join", room, invitation, host, name, nature);
  const shown = await until("the digits", () => four[name].ask("digits", room));
  assert.equal(shown, await until("the digits", () => four[host].ask("digits", room)));
  await four[host].ask("same", room, true);
  await four[name].ask("same", room, true);
  await until("a seat", async () => (await four[name].ask("members", room))?.includes(name));
  await quiet();
}

let count = 0;
const statement = (space, content, builds_on, receipt) => JSON.stringify({
  spec: "ad-hoc-ab-ante-http/1", kind: "statement", id: `m-${++count}`, session_id: "comparison", author: "as written", content, space, ...(receipt && { receipt }),
  salt: Buffer.from(crypto.getRandomValues(new Uint8Array(32))).toString("hex"), ...(builds_on && { builds_on }),
});
const others = (name) => NAMES.filter((n) => n !== name);
async function say(name, room, text, to = others(name)) {
  await four[name].ask("approve", room, text, to);
  await four[name].ask("tell", room, to, text);
  await quiet();
}
const said = async (name, room) => (await four[name].ask("board", room)).map((c) => `${c.by}: ${JSON.parse(c.text).content}`);

before(() => Promise.all(NAMES.map(start)));
after(() => Object.values(four).forEach(({ child }) => child.kill()));

test("four participants, two zones, and one link cut", async (t) => {
  let invitation, score, measured, common;

  await t.test("they meet from an invitation, and the two agents by themselves", async () => {
    const open = NAMES.map((n) => pass(n, others(n), "statement", "board", ["contests", "verifies"]));
    open.push(pass("alice", ["david"], "solicitation", "board"), pass("david", ["alice"], "reply", "board"));
    const natures = [["alice", "person"], ["calculator", "program"], ["checker", "program"], ["david", "person"]];
    invitation = await four.alice.ask("open", "board", terms("alice", natures, open));
    for (const [name, nature] of natures.slice(1)) await meet("board", "alice", invitation, name, nature);
    for (const name of NAMES) assert.deepEqual(await four[name].ask("members", "board"), NAMES);

    const link = terms("calculator", natures.slice(1, 3), [
      pass("calculator", ["checker"], "statement", "score"), pass("checker", ["calculator"], "statement", "score", ["contests", "verifies"]),
    ]);
    await meet("link", "calculator", await four.calculator.ask("open", "link", link), "checker", "program");
    assert.notEqual(await four.calculator.ask("key", "board"), await four.calculator.ask("key", "link"));
  });

  await t.test("the score and its receipt pass, and nothing else", async () => {
    // Fifty answers, 41 right. The checker has them too, and the program, but not the questions.
    const answers = Array.from({ length: 50 }, (_, i) => `yes,${i < 41 ? "yes" : "no"}\n`).join("");
    await four.calculator.ask("hold", "answers.csv", answers);
    await four.calculator.ask("hold", "questions.txt", "Fifty questions.");
    await four.checker.ask("hold", "answers.csv", answers);
    measured = await four.calculator.ask("measure");
    score = statement("score", measured.content, undefined, measured.receipt);
    await say("calculator", "link", score, ["checker"]);
    assert.deepEqual(await said("checker", "link"), ["calculator: 0.82"]);
    // One private line added, or another recipient: the approval is for these bytes and these recipients.
    const longer = score.replace("over all lines.", "over all lines. Client: Durand");
    assert.notEqual(longer, score);
    await assert.rejects(four.calculator.ask("tell", "link", ["checker"], longer), /NOT_APPROVED/);
    await assert.rejects(four.calculator.ask("tell", "link", ["checker", "david"], score), /NOT_APPROVED/);
    // Even approved: David is not in that zone, and files have no way out.
    await assert.rejects(say("calculator", "link", score, ["david"]), /NO_SEAT/);
    await assert.rejects(say("calculator", "link", statement("files", "the examples"), ["checker"]), /NotAllowed\("passes"\)/);
    assert.equal((await said("david", "link")).length, 0);
  });

  await t.test("a true receipt is verified, and the check says what it did not see", async () => {
    const { says, mention } = await four.checker.ask("check", "link", JSON.parse(score).id);
    assert.deepEqual([says, mention.as, mention.unchecked], ["I find 0.82 too.", "verifies", "Not seen: questions.txt."]);
    const check = statement("score", says, [mention]);
    await say("checker", "link", check, ["calculator"]);
    // It bears on this very message, receipt included: its author finds the same fingerprint.
    assert.equal((await four.calculator.ask("mention", score, "answers")).fingerprint, mention.fingerprint);
    assert.deepEqual(await said("calculator", "link"), ["checker: I find 0.82 too."]);
    // The same check, silent on where it stops, never leaves.
    const { unchecked, ...silent } = mention;
    await assert.rejects(say("checker", "link", statement("score", says, [silent]), ["calculator"]), /Malformed\("text"\)/);
  });

  await t.test("a false one is contested, and one that cannot be compared is neither", async () => {
    const check = async (content, receipt) => {
      const text = statement("score", content, undefined, receipt);
      await say("calculator", "link", text, ["checker"]);
      const { says, mention } = await four.checker.ask("check", "link", JSON.parse(text).id);
      return [says, mention?.as, mention?.unchecked];
    };
    assert.deepEqual(await check("0.92", measured.receipt), ["I find 0.82.", "contests", undefined]);
    const [answers, questions] = measured.receipt.of;
    const elsewhere = { ...answers, fingerprint: questions.fingerprint };
    assert.deepEqual(await check("0.82", { ...measured.receipt, of: [elsewhere, questions] }), ["Not what I hold: answers.csv.", "contests", undefined]);
    // The right number on things the checker does not have: it measured something else, and says neither.
    const unknown = (list) => list.map((piece) => ({ ...piece, name: `their ${piece.name}` }));
    const { of, how, with: by } = measured.receipt;
    for (const [receipt, absent] of [
      [{ of: unknown(of), how, with: unknown(by) }, "their answers.csv, their questions.txt, their score.mjs"],
      [{ of: unknown(of), how, with: by }, "their answers.csv, their questions.txt"],
      [{ of, how, with: unknown(by) }, "questions.txt, their score.mjs"],
      [{ of: by, how, with: [answers] }, "what it says it measured, or its program"],
    ]) assert.deepEqual(await check("0.82", receipt), [`I cannot check it. Not in hand: ${absent}.`, undefined, undefined]);
    // Everything in hand: the check still says where it stops.
    assert.deepEqual(await check("0.82", { of: [answers], how, with: by }), ["I find 0.82 too.", "verifies", "Not checked: whether the answers are the right ones."]);
    // A name that leads somewhere is no name.
    const path = { ...measured.receipt, of: [{ ...answers, name: "../answers.csv" }] };
    await assert.rejects(say("calculator", "link", statement("score", "0.82", undefined, path), ["checker"]), /Malformed\("text"\)/);
  });

  await t.test("a disagreement stays, each with its author", async () => {
    common = statement("board", "0.82", undefined, measured.receipt);
    await say("calculator", "board", common);
    const on = (...as) => four.david.ask("mention", common, ...as);
    await say("checker", "board", statement("board", "Sum redone.", [await on("verifies", "The questions were not seen.")]));
    const contest = statement("board", "The sample is too small.", [await on("contests")]);
    await say("david", "board", contest);
    assert.deepEqual(await said("alice", "board"), [
      "calculator: 0.82", "checker: Sum redone.", "david: The sample is too small.",
    ]);
    assert.deepEqual(await four.alice.ask("thread", "board", contest), [{ as: "contests", holds: true }]);
  });

  await t.test("an answer outside the list never becomes a contribution", async () => {
    const question = JSON.stringify({
      spec: "ad-hoc-ab-ante-http/1", kind: "solicitation", id: "q-1", space: "board", recipient: { role: "david" }, reason: "your_turn",
      expected: ["keep", "redo"], expiry: { deadline: Math.floor(Date.now() / 1000) + 600, lapse: "remind" }, sentence: null,
      answer: "once-1", follows: null,
    });
    await four.alice.ask("approve", "board", question, ["david"]);
    await four.alice.ask("ask", "board", ["david"], question);
    await quiet();
    const reply = (id, expected) => JSON.stringify({
      spec: "ad-hoc-ab-ante-http/1", kind: "reply", id, solicitation: "q-1", answer: "once-1", outcome: "accept", expected, sentence: null,
      provenance: "dictated",
    });
    const before = (await four.alice.ask("board", "board")).length;
    for (const [id, value] of [["r-1", "publish"], ["r-2", "redo"]]) {
      await four.david.ask("approve", "board", reply(id, value), ["alice"]);
      await four.david.ask("answer", "board", ["alice"], reply(id, value));
      await quiet();
    }
    const kept = (await four.alice.ask("board", "board")).slice(before);
    assert.deepEqual(kept.map((c) => JSON.parse(c.text).expected), ["redo"]);
    assert.ok((await four.alice.ask("refused")).includes("Unexpected"));
  });

  await t.test("a double, and an envelope given to somebody else, change nothing", async () => {
    const last = carried.findLast((e) => e.from === "calculator" && e.to === "alice" && e.room === "board");
    const before = await Promise.all(NAMES.map((n) => said(n, "board")));
    deliver(last);
    deliver({ ...last, to: "david" });
    await quiet();
    assert.deepEqual(await Promise.all(NAMES.map((n) => said(n, "board"))), before);
    assert.equal((await four.alice.ask("refused")).at(-1), "Double");
    assert.equal((await four.david.ask("refused")).at(-1), "Refused");
  });

  await t.test("the link is cut while a message waits, and the board goes on", async () => {
    await four.calculator.ask("net", false);
    await say("calculator", "link", statement("score", "0.79, second sample"), ["checker"]);
    await say("calculator", "board", statement("board", "A second sample is coming."));
    await four.checker.ask("withdraw", "link", null); // the checker leaves the link, not the board
    await quiet();
    const back = await four.calculator.ask("net", true);
    await quiet();
    assert.deepEqual(back, ["NO_SEAT", "sent", "sent", "sent"]);
    assert.ok(!(await said("checker", "link")).some((c) => c.includes("0.79")));
    for (const name of others("calculator")) {
      assert.equal((await said(name, "board")).filter((c) => c === "calculator: A second sample is coming.").length, 1);
    }
  });

  await t.test("an agent that gave up writing still reads, and no more", async () => {
    await four.checker.ask("withdraw", "board", "receive");
    await quiet();
    await assert.rejects(say("checker", "board", statement("board", "One more thing.")), /NotAllowed\("passes"\)/);
    await say("david", "board", statement("board", "Let us redo it with both samples."));
    assert.equal((await said("checker", "board")).at(-1), "david: Let us redo it with both samples.");
  });

  await t.test("one leaves, the others go on, then the host closes for all", async () => {
    await four.calculator.ask("withdraw", "board", null);
    await quiet();
    assert.deepEqual(await four.david.ask("members", "board"), ["alice", "checker", "david"]);
    await say("alice", "board", statement("board", "We go on without it."), ["checker", "david"]);
    await assert.rejects(say("david", "board", statement("board", "x"), ["calculator"]), /NO_SEAT/);
    await four.alice.ask("withdraw", "board", null);
    await quiet();
    for (const name of ["alice", "checker", "david"]) assert.equal(await four[name].ask("closed", "board"), "role");
    await assert.rejects(say("david", "board", statement("board", "Anybody?"), ["checker"]), /Closed/);
  });

  await t.test("the network carried all of it and read none", () => {
    assert.ok(carried.length > 40);
    const seen = JSON.stringify(carried);
    for (const word of ["0.82", "receipt", "answers.csv", "sample", "comparison"]) assert.ok(!seen.includes(word), word);
  });
});
