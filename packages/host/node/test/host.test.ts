// The TypeScript host holds the rules of `spec/18-hosting.md`, over both stores, by the library's own client. The same
// trials as `packages/host/python/tests/test_host.py`, under the same names.

import { after, test } from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { Answered, ask, attachByKey, detachByKey, observe, read, readHeld, type Attachment, type Fetch, type StreamFetch } from "../../../http/node/src/client.ts";
import { secretFromText, sign, toWire, type Half, type Message, type Reply, type Solicitation } from "../../../http/node/src/index.ts";
import { Host, MemoryStore, Unavailable, covers, type HostOptions, type Store } from "../src/index.ts";
import { SqliteStore } from "../src/sqlite.ts";

const T0 = 1_700_000_000;
const BASE = "https://room.example";
const YES: Reply = {
  kind: "reply", id: "r-1", solicitation: "q-1", answer: "token", outcome: "accept", expected: "yes", codes: {}, sentence: null,
  provenance: "generated",
};
const TABLES = ["invitations", "participants", "tickets", "queues", "questions", "received", "seen"];
const folder = mkdtempSync(join(tmpdir(), "ab-ante-host-"));
const open: SqliteStore[] = [];
let files = 0;
let calls = 0;
after(() => {
  for (const store of open) store.close();
  rmSync(folder, { recursive: true, force: true });
});

function inAFile(path = join(folder, `${(files += 1)}.db`)): { store: SqliteStore; path: string } {
  const store = new SqliteStore(path, { waitMs: 50 });
  open.push(store);
  return { store, path };
}

class Room {
  time = T0;
  recorded: [string, Message][] = [];
  refusing = false;
  may: (who: string, message: Message) => boolean = () => true;
  readonly store: Store;
  host: Host;
  readonly options: HostOptions;

  constructor(store: Store, more: Partial<HostOptions> = {}) {
    this.store = store;
    this.options = {
      name: "room", observations: true, clock: () => this.time, allowed: (who, message) => this.may(who, message),
      record: (who, message) => {
        if (this.refusing) throw new Error("the disk is full");
        this.recorded.push([who, message]);
        return { kept: this.recorded.length };
      },
      ...more,
    };
    this.host = new Host(store, this.options);
  }

  post: Fetch = async (url, init) => {
    const { status, body } = await this.host.handle(url.slice(BASE.length), init.headers, init.body);
    return { status, text: async () => body };
  };

  attach(key: string, spaces = ["board"]): Promise<Attachment> {
    return attachByKey(this.post, BASE, key, { platform: "webhook", endpoint: null, spaces, ab_ante: "pull", ad_hoc: "pull" });
  }

  async seated(more: { seats?: number } = {}): Promise<{ key: string; who: string; ticket: Attachment }> {
    const { key, participant } = this.host.invite(["board"], { until: T0 + 9_000, ...more });
    return { key, who: participant, ticket: await this.attach(key) };
  }

  question(who: string, n = 1): void {
    const asked: Solicitation = {
      kind: "solicitation", id: `q-${n}`, space: "board", recipient: { role: "guest" }, reason: "check", expected: ["yes", "no"],
      codes: {}, expiry: { deadline: T0 + 5_000, lapse: "remind" }, sentence: "?", answer: "token", follows: null,
    };
    this.host.address(who, asked);
  }

  say(n: number, space = "board"): void {
    this.host.publish({ kind: "statement", id: `m-${n}`, session_id: "s", author: "a", content: `said ${n}`, space });
  }

  async page(ticket: Attachment, half: Half = "ad_hoc", cursor: string | null = null): Promise<[string[], string]> {
    const page = await read(this.post, ticket, half, cursor, this.time);
    return [page.messages.map((m) => m.id), page.cursor];
  }

  async ids(ticket: Attachment, half: Half = "ad_hoc", cursor: string | null = null): Promise<string[]> {
    return (await this.page(ticket, half, cursor))[0];
  }

  /** Signed here and not by the client's own `reply`, which always writes `dictated`. */
  async reply(ticket: Attachment, more: Partial<Reply> = {}): Promise<unknown> {
    const body = toWire({ ...YES, ...more });
    const id = `msg_${(calls += 1)}`;
    const signature = await sign(secretFromText(ticket.secret!), id, this.time, body);
    const { status, body: said } = await this.host.handle("reply", {
      "X-Ab-Ante-Attachment": ticket.attachment, "webhook-id": id, "webhook-timestamp": String(this.time), "webhook-signature": signature,
    }, body);
    const answer = JSON.parse(said) as Record<string, unknown>;
    if (status !== 200) throw new Answered(status, String(answer["code"]));
    return answer;
  }

  everything(): Record<string, [string, unknown][]> {
    return this.store.open((kept) => Object.fromEntries(TABLES.map((t) => [t, kept.all(t)])));
  }
}

const refused = (call: Promise<unknown>, code = "ATTACHMENT_REFUSED"): Promise<void> =>
  assert.rejects(call, (e) => e instanceof Answered && e.code === code);

/** Every trial below runs once per store. */
function rule(name: string, trial: (room: Room) => Promise<void> | void): void {
  test(`${name}, in memory`, () => trial(new Room(new MemoryStore())));
  test(`${name}, in a file`, () => trial(new Room(inAFile().store)));
}

rule("H1: calls sent together take one seat", async (room) => {
  const { key } = room.host.invite(["board"], { until: T0 + 9 });
  const four = await Promise.allSettled([1, 2, 3, 4].map(() => room.attach(key)));
  assert.equal(four.filter((f) => f.status === "fulfilled").length, 1);
  for (const f of four) if (f.status === "rejected") assert.equal((f.reason as Answered).code, "SESSION_FULL");
});

rule("H2: a seat comes back once", async (room) => {
  const { key, ticket } = await room.seated();
  await refused(room.attach(key), "SESSION_FULL");
  assert.ok(await detachByKey(room.post, ticket.base, key, ticket.attachment));
  await refused(detachByKey(room.post, ticket.base, key, ticket.attachment));
  await room.attach(key);
  await refused(room.attach(key), "SESSION_FULL");
});

rule("H4: a seat nobody used is freed early", async (room) => {
  const { key, ticket: unused } = await room.seated();
  room.time += 60;
  const used = await room.attach(key);
  await refused(room.ids(unused));
  await room.ids(used);
  room.time += 600;
  await refused(room.attach(key), "SESSION_FULL");
});

rule("H5: reading does not erase, and coming back does", async (room) => {
  const { ticket } = await room.seated();
  room.say(1);
  room.say(2);
  const [first, cursor] = await room.page(ticket);
  assert.deepEqual([first, await room.ids(ticket)], [["m-1", "m-2"], ["m-1", "m-2"]]);
  room.say(3);
  assert.deepEqual(await room.ids(ticket, "ad_hoc", cursor), ["m-3"]);
  assert.deepEqual(await room.ids(ticket, "ad_hoc", cursor), ["m-3"], "the same cursor again");
  assert.deepEqual(await room.ids(ticket), ["m-3"], "the others left the queue");
});

rule("an empty page gives a cursor that misses nothing", async (room) => {
  const { ticket } = await room.seated();
  const [none, cursor] = await room.page(ticket);
  room.say(1);
  assert.deepEqual([none, await room.ids(ticket, "ad_hoc", cursor)], [[], ["m-1"]]);
});

rule("what the window no longer keeps is said", async (room) => {
  room.host = new Host(room.store, { ...room.options, keepS: 100 });
  const { ticket } = await room.seated();
  const [, cursor] = await room.page(ticket);
  room.say(1);
  room.time += 100;
  room.say(2);
  await refused(room.ids(ticket, "ad_hoc", cursor), "READ_LAPSED");
  assert.deepEqual(await room.ids(ticket), ["m-2"]);
});

rule("a cursor is of no use to another ticket", async (room) => {
  const { ticket: one } = await room.seated();
  const { ticket: other } = await room.seated();
  room.say(1);
  const [, cursor] = await room.page(one);
  await refused(room.ids(other, "ad_hoc", cursor), "READ_LAPSED");
});

rule("H7: a space covers its levels and not its look-alikes", async (room) => {
  assert.ok(covers("board.wall", "board.wall") && covers("board.wall", "board.wall:d-1"));
  assert.ok(!covers("board.wall", "board.wallpaper") && !covers("board.wall", "board"));
  const { ticket } = await room.seated();
  room.say(1, "boards");
  room.say(2, "board:d-1");
  assert.deepEqual(await room.ids(ticket), ["m-2"]);
  const { key } = room.host.invite(["board"], { until: T0 + 9_000 });
  await refused(room.attach(key, ["elsewhere"]));
});

rule("H8: a failed record leaves the question open", async (room) => {
  const { who, ticket } = await room.seated();
  room.question(who);
  await room.ids(ticket);
  room.refusing = true;
  const before = room.everything();
  await refused(room.reply(ticket), "UNAVAILABLE");
  assert.deepEqual(room.everything(), before, "all or nothing: not even the call is remembered");
  assert.deepEqual(await room.ids(ticket, "ab_ante"), ["q-1"]);
  room.refusing = false;
  assert.deepEqual(await room.reply(ticket), { kept: 1 });
  assert.deepEqual(await room.ids(ticket, "ab_ante"), []);
});

rule("a promise is no answer: nothing is kept, and nothing passes", async (room) => {
  const { who, ticket } = await room.seated();
  room.question(who);
  const later = { record: async () => ({ kept: 1 }), allowed: async () => true } as unknown as HostOptions;
  room.host = new Host(room.store, { ...room.options, record: later.record });
  await refused(room.reply(ticket), "UNAVAILABLE");
  room.host = new Host(room.store, { ...room.options, allowed: later.allowed });
  await refused(room.ids(ticket, "ab_ante"), "UNAVAILABLE");
  room.host = new Host(room.store, room.options);
  assert.deepEqual(await room.reply(ticket), { kept: 1 });
});

rule("another token does not answer", async (room) => {
  const { who, ticket } = await room.seated();
  room.question(who);
  await refused(room.reply(ticket, { answer: "another" }));
  await refused(room.reply(ticket, { answer: "tokeN" }));
  assert.deepEqual(room.recorded, []);
});

rule("H9: the same reply again, and after coming back", async (room) => {
  const { key, who, ticket } = await room.seated();
  room.question(who);
  assert.deepEqual(await room.reply(ticket), await room.reply(ticket));
  await detachByKey(room.post, ticket.base, key, ticket.attachment);
  const again = await room.attach(key);
  assert.deepEqual(await room.reply(again), { kept: 1 });
  await refused(room.reply(again, { expected: "no" }));
  await refused(room.reply(again, { id: "r-2" }));
  assert.equal(room.recorded.length, 1);
});

rule("H9: two replies sent together are recorded once", async (room) => {
  const { who, ticket } = await room.seated();
  room.question(who);
  assert.deepEqual(await Promise.all([1, 2, 3].map(() => room.reply(ticket))), [{ kept: 1 }, { kept: 1 }, { kept: 1 }]);
  assert.equal(room.recorded.length, 1);
});

rule("H10: cancelling decides nothing and leaves room to answer", async (room) => {
  const { who, ticket } = await room.seated();
  room.question(who);
  for (let n = 0; n < 3; n += 1) await room.reply(ticket, { id: `c-${n}`, outcome: "cancel", expected: null });
  assert.deepEqual(await room.ids(ticket, "ab_ante"), ["q-1"]);
  assert.deepEqual(await room.reply(ticket), { kept: 4 });
});

test("answering for long refuses nobody and keeps a bounded memory", async () => {
  const room = new Room(new MemoryStore());
  const { who, ticket } = await room.seated();
  for (let n = 1; n <= 260; n += 1) {
    room.question(who, n);
    assert.deepEqual(await room.reply(ticket, { id: `r-${n}`, solicitation: `q-${n}` }), { kept: n });
  }
  assert.deepEqual(await room.reply(ticket, { id: "r-260", solicitation: "q-260" }), { kept: 260 });
  await refused(room.reply(ticket)); // forgotten, and its question is closed: never twice
  assert.deepEqual([room.recorded.length, room.everything()["received"]!.length], [260, 256]);
});

rule("a body beyond the bound is refused before it is read", async (room) => {
  const { key, ticket } = await room.seated();
  const parse = JSON.parse;
  let long = 0;
  JSON.parse = (text: string, ...more: []) => {
    if (text.length > 16_000) long += 1;
    return parse(text, ...more) as unknown;
  };
  try {
    for (const raw of [" ".repeat(32_001), "é".repeat(16_001)]) {
      assert.equal((await room.host.handle("/key/detach", { "x-ab-ante-key": key }, raw)).status, 400);
      assert.equal((await room.host.hold({ "x-ab-ante-attachment": ticket.attachment }, raw)).status, 400);
    }
  } finally {
    JSON.parse = parse;
  }
  assert.equal(long, 0);
});

rule("recording may publish while a read is held", async (room) => {
  const { who, ticket } = await room.seated();
  room.question(who);
  room.host = new Host(room.store, { ...room.options, record: () => (room.say(9), {}) });
  const heard = readHeld(opening(room), ticket, "ad_hoc", null, () => room.time);
  const first = heard.next();
  await room.reply(ticket);
  const got = (await first).value;
  assert.ok(got?.kind === "message" && got.message.id === "m-9");
  await heard.return(undefined);
});

rule("H11: the provenance reaches the record", async (room) => {
  const { who, ticket } = await room.seated();
  room.question(who);
  await room.reply(ticket);
  assert.deepEqual(room.recorded, [[who, YES]]);
});

rule("the token is the question's, and any ticket of the participant answers", async (room) => {
  const { key, who } = await room.seated({ seats: 2 });
  room.question(who);
  await room.reply(await room.attach(key));
  const { ticket: stranger } = await room.seated();
  await refused(room.reply(stranger, { id: "r-9" }));
});

rule("H12: a captured call does not pass twice", async (room) => {
  const { ticket } = await room.seated();
  const sent: Parameters<Fetch>[] = [];
  await read((url, init) => (sent.push([url, init]), room.post(url, init)), ticket, "ad_hoc", null, room.time);
  for (const later of [0, 299]) {
    room.time = T0 + later;
    assert.equal((await room.post(...sent[0]!)).status, 400);
  }
  // Two copies sent at the same instant: the signature is checked outside the transaction, the call is counted inside.
  const caught: Parameters<Fetch>[] = [];
  await assert.rejects(read(async (url, init) => (caught.push([url, init]), { status: 500, text: async () => "{}" }), ticket, "ad_hoc", null, room.time));
  const two = await Promise.all([room.post(...caught[0]!), room.post(...caught[0]!)]);
  assert.deepEqual(two.map((r) => r.status).sort(), [200, 400]);
});

rule("a call signed by another ticket, or changed on the way, is refused", async (room) => {
  const { ticket } = await room.seated();
  const { ticket: other } = await room.seated();
  await refused(room.ids({ ...ticket, attachment: other.attachment }));
  await refused(read((url, init) => room.post(url, { ...init, body: init.body.replace("ad_hoc", "ab_ante") }), ticket, "ad_hoc", null, room.time));
});

rule("H13, H14: rights are read when it leaves, and silence is a no", async (room) => {
  const { who, ticket } = await room.seated();
  room.say(1);
  room.question(who);
  room.may = () => false;
  assert.deepEqual(await room.ids(ticket), []);
  await refused(room.reply(ticket));
  room.may = () => {
    throw new Error("down");
  };
  await refused(room.ids(ticket), "UNAVAILABLE");
  room.may = () => true;
  assert.deepEqual(await room.ids(ticket), ["m-1"]);
});

rule("a question waits for whoever is not there yet, and lapses", async (room) => {
  const { key, participant } = room.host.invite(["board"], { until: T0 + 9_000 });
  room.question(participant);
  const ticket = await room.attach(key);
  const [, cursor] = await room.page(ticket, "ab_ante");
  await room.ids(ticket, "ab_ante", cursor);
  assert.deepEqual(await room.ids(ticket, "ab_ante"), ["q-1"], "read, and still to be answered");
  room.time = T0 + 5_000;
  assert.deepEqual(await room.ids(ticket, "ab_ante"), []);
  await refused(room.reply(ticket));
});

rule("an invitation for many keeps each apart", async (room) => {
  const { key } = room.host.invite(["board"], { until: T0 + 9_000, seats: 2, many: true });
  const tickets = [await room.attach(key), await room.attach(key)];
  const [first, second] = room.host.participants();
  room.question(first!);
  room.host.publish({ kind: "notice", id: "n-1", space: "board", fingerprint: "f" });
  const got = await Promise.all(tickets.map((t) => room.ids(t, "ab_ante")));
  assert.deepEqual(got.sort((a, b) => a.length - b.length), [["n-1"], ["q-1", "n-1"]]);
  room.host.revoke(second!);
  assert.deepEqual(room.host.participants(), [first]);
});

rule("the end is told to the genuine key, and everything goes", async (room) => {
  const { key, who, ticket } = await room.seated();
  room.say(1);
  room.question(who);
  await room.reply(ticket);
  room.time = T0 + 9_000;
  await refused(room.attach(key), "INVITATION_ENDED");
  await refused(room.attach("room/dk_nobody"));
  await refused(room.ids(ticket));
  room.host.sweep();
  room.time += 86_400;
  room.host.sweep();
  assert.deepEqual(room.everything(), Object.fromEntries(TABLES.map((t) => [t, []])));
});

rule("A210: no key, ticket or identifier is kept", async (room) => {
  const { key, who, ticket } = await room.seated();
  room.question(who);
  await room.reply(ticket);
  const { queues: _, questions: __, ...rest } = room.everything();
  for (const said of [key, ticket.attachment, "r-1", "q-1"]) assert.ok(!JSON.stringify(rest).includes(said));
});

rule("asks and observations are recorded once", async (room) => {
  const { ticket } = await room.seated();
  for (let n = 0; n < 2; n += 1) {
    await ask(room.post, ticket, { id: "a-1", space: "board", request: "raised_hand", codes: {} }, room.time);
    await observe(room.post, ticket, { id: "o-1", space: "board", codes: { level: "3" }, provenance: "generated" }, room.time);
  }
  assert.deepEqual(room.recorded.map(([, m]) => m.id), ["a-1", "o-1"]);
  await refused(ask(room.post, ticket, { id: "a-2", space: "else", request: "x", codes: {} }, room.time));
});

rule("an unknown path is refused, whatever its name", async (room) => {
  const { ticket } = await room.seated();
  for (const path of ["constructor", "__proto__", "toString", "", "key", "READ"]) {
    const { status, body } = await room.host.handle(`/${path}`, { "x-ab-ante-attachment": ticket.attachment }, "{}");
    assert.deepEqual([status, body], [400, '{"code":"ATTACHMENT_REFUSED"}'], path);
  }
});

/** What nobody writes in good faith. The first one stopped the whole host once: an object that no text can be made of. */
const HOSTILE = [
  '{"ticket":{"toString":null,"valueOf":null}}', '{"ticket":[]}', '{"ticket":{}}', '{"ticket":null}', '{"ticket":"\\ud800"}',
  '{"half":{"toString":null},"cursor":null}', '{"half":"ad_hoc","cursor":{"toString":null}}', '{"half":"ad_hoc","cursor":[]}',
  '{"half":{"toString":null}}', '{"__proto__":1}', "[]", "null", "1", '"x"', "", "{", "[".repeat(20_000),
  '{"platform":{"toString":null},"endpoint":null,"spaces":["board"],"ab_ante":"pull","ad_hoc":"pull"}',
  '{"platform":"webhook","endpoint":null,"spaces":[{"toString":null}],"ab_ante":"pull","ad_hoc":"pull"}',
  '{"platform":"webhook","endpoint":null,"spaces":["board.\\ud800"],"ab_ante":"pull","ad_hoc":"pull"}',
];

rule("no body stops the host, signed or not, and none changes what it keeps", async (room) => {
  const { key, ticket } = await room.seated({ seats: 2 });
  const known = room.everything();
  const told: unknown[] = [];
  room.host = new Host(room.store, { ...room.options, onerror: (e) => told.push(e) });
  for (const raw of HOSTILE) {
    const id = `msg_${(calls += 1)}`;
    const signed = {
      "x-ab-ante-key": key, "x-ab-ante-attachment": ticket.attachment, "webhook-id": id, "webhook-timestamp": String(T0),
      "webhook-signature": await sign(secretFromText(ticket.secret!), id, T0, raw),
    };
    for (const headers of [{}, signed]) {
      for (const path of ["key/attach", "key/detach", "read", "reply", "ask", "observations"]) {
        assert.deepEqual(await room.host.handle(path, headers, raw), { status: 400, body: '{"code":"ATTACHMENT_REFUSED"}' }, `${path} ${raw.slice(0, 80)}`);
      }
      assert.equal((await room.host.hold(headers, raw)).status, 400);
    }
  }
  assert.deepEqual([told, room.everything()], [[], known]); // each was refused for what it is, and by no accident
});

rule("a fault nobody foresaw is refused, told, and undone", async (room) => {
  const { who, ticket } = await room.seated();
  room.question(who);
  const told: unknown[] = [];
  const fault = new TypeError("a fault of the host");
  let failing = false;
  const store: Store = {
    open: (work) => room.store.open((kept) => {
      const given = work(kept);
      if (failing) throw fault;
      return given;
    }),
  };
  room.host = new Host(store, { ...room.options, onerror: (e) => { told.push(e); throw new Error("its own"); } });
  const held = await room.host.hold(...(await signedRead(room, ticket)));
  assert.ok("pieces" in held);
  const before = room.everything();
  failing = true;
  await refused(room.reply(ticket));
  assert.deepEqual(await held.pieces.next(), { value: undefined, done: true });
  assert.deepEqual([told, room.everything()], [[fault, fault], before]);
  failing = false;
  room.recorded = [];
  assert.deepEqual(await room.reply(ticket), { kept: 1 });
});

rule("what another language could not read is never kept", async (room) => {
  const whole = T0 + 9;
  for (const [spaces, given] of [
    [["a.\ud800"], { until: whole }], [[1], { until: whole }], ["board", { until: whole }], [["board"], { until: whole + 0.5 }],
    [["board"], { until: 2 ** 53 }], [["board"], { until: whole, seats: 1.5 }], [["board"], { until: Infinity }],
  ] as [string[], { until: number }][]) assert.throws(() => room.host.invite(spaces, given), RangeError);
  assert.deepEqual(room.everything()["invitations"], []);
  const { who, ticket } = await room.seated();
  room.question(who);
  const nested = (levels: number): Record<string, unknown> => (levels === 1 ? {} : { in: nested(levels - 1) });
  const answering = (answer: Record<string, unknown>): Host => new Host(room.store, { ...room.options, record: () => answer });
  for (const answer of [{ a: "\ud800" }, { "\udc00": 1 }, { a: [2 ** 53] }, { a: -(2 ** 53) }, nested(33)]) {
    room.host = answering(answer);
    await refused(room.reply(ticket), "UNAVAILABLE");
  }
  room.host = answering({ a: [2 ** 53 - 1, 0.5, "😀"], ...nested(32) });
  assert.deepEqual(await room.reply(ticket), { a: [2 ** 53 - 1, 0.5, "😀"], ...nested(32) });
  room.host = new Host(room.store, { ...room.options, clock: () => T0 + 0.9 });
  room.host.invite(["board"], { until: whole });
  room.say(1);
  const { received: _, ...kept } = room.everything();
  assert.doesNotMatch(JSON.stringify(kept), /\d\.\d/);
});

rule("from inside its own transaction, the host refuses", async (room) => {
  const { who, ticket } = await room.seated();
  room.question(who);
  const said: unknown[] = [];
  const attempt = (call: () => unknown): void => {
    try {
      call();
    } catch (e) {
      said.push(e instanceof Unavailable);
    }
  };
  const all = [() => room.host.revoke(who), () => room.host.sweep(), () => room.host.participants(), () => room.host.invite(["board"], { until: T0 + 9 })];
  room.may = () => ([...all, () => room.say(1)].forEach(attempt), true);
  room.host = new Host(room.store, { ...room.options, record: () => (all.forEach(attempt), {}) });
  await room.reply(ticket);
  assert.deepEqual(said, Array(9).fill(true));
  assert.deepEqual(room.host.participants(), [who]);
});

async function signedRead(room: Room, ticket: Attachment): Promise<[Record<string, string>, string]> {
  const raw = '{"half":"ad_hoc"}';
  const id = `msg_${(calls += 1)}`;
  const signature = await sign(secretFromText(ticket.secret!), id, room.time, raw);
  return [{ "x-ab-ante-attachment": ticket.attachment, "webhook-id": id, "webhook-timestamp": String(room.time), "webhook-signature": signature }, raw];
}

function opening(room: Room): StreamFetch {
  return (async (_url: string, init: { headers: Record<string, string>; body: string }) => {
    const held = await room.host.hold(init.headers, init.body);
    if (!("pieces" in held)) return { status: held.status, body: null, text: async () => held.body };
    return { status: 200, body: (ReadableStream as unknown as { from(all: AsyncIterable<string>): ReadableStream<string> }).from(held.pieces).pipeThrough(new TextEncoderStream()), text: async () => "" };
  }) as unknown as StreamFetch;
}

rule("H6: a held read picks up, and ends with its ticket", async (room) => {
  const { key, ticket } = await room.seated();
  room.say(1);
  room.say(2);
  let cursor: string | null = null;
  for (const wanted of ["m-1", "m-2"]) {
    for await (const heard of readHeld(opening(room), ticket, "ad_hoc", cursor, () => room.time)) {
      assert.ok(heard.kind === "message");
      assert.equal(heard.message.id, wanted);
      cursor = heard.cursor;
      break;
    }
  }
  const seen: [string, string][] = [];
  // Opened by hand, to see the end of the stream itself.
  const heard = readHeld((async (_: string, init: { headers: Record<string, string>; body: string }) => {
    const held = await room.host.hold(init.headers, init.body);
    assert.ok("pieces" in held);
    const first = await held.pieces.next();
    seen.push(["first", String(first.value)]);
    await detachByKey(room.post, ticket.base, key, ticket.attachment);
    seen.push(["end", String((await held.pieces.next()).done)]);
    return { status: 400, body: null, text: async () => '{"code":"ATTACHMENT_REFUSED"}' };
  }) as unknown as StreamFetch, ticket, "ad_hoc", null, () => room.time);
  await assert.rejects(heard.next(), Answered);
  assert.match(seen[0]![1], /m-1/);
  assert.deepEqual(seen[1], ["end", "true"]);
});

test("what is erased is no longer in the file", async () => {
  const { store, path } = inAFile();
  const room = new Room(store);
  const { who } = await room.seated();
  room.host.publish({ kind: "statement", id: "m-1", session_id: "s", author: "a", content: "a very private sentence ".repeat(20), space: "board" });
  const secret = (room.everything()["tickets"]![0]![1] as { secret: string }).secret;
  assert.ok(readFileSync(path).includes("a very private sentence") && readFileSync(path).includes(secret));
  room.host.revoke(who);
  room.host.sweep();
  assert.ok(!readFileSync(path).includes("a very private sentence") && !readFileSync(path).includes(secret));
});

test("a refused commit is undone, and a store that does not answer is said by its name", async () => {
  const { store, path } = inAFile();
  const room = new Room(store);
  const { ticket } = await room.seated();
  const other = new DatabaseSync(path);
  try {
    const before = room.everything();
    other.exec("BEGIN");
    other.prepare("SELECT * FROM kept").get();
    assert.throws(() => room.host.invite(["board"], { until: T0 + 9 }));
    other.exec("COMMIT");
    assert.deepEqual(room.everything(), before);
    room.host.invite(["board"], { until: T0 + 9 });
    other.exec("BEGIN IMMEDIATE");
    await refused(room.ids(ticket), "UNAVAILABLE");
    other.exec("ROLLBACK");
    assert.deepEqual(await room.ids(ticket), []);
  } finally {
    other.close();
  }
});

test("a stop loses nothing the tickets depend on", async () => {
  const { store, path } = inAFile();
  const room = new Room(store);
  const { who, ticket } = await room.seated();
  room.question(who);
  room.say(1);
  const kept = await room.reply(ticket);
  const again = new Room(inAFile(path).store);
  assert.deepEqual(await again.reply(ticket), kept);
  assert.deepEqual(await again.ids(ticket), ["m-1"]);
  assert.deepEqual(again.recorded, []);
});
