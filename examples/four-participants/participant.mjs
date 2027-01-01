// One participant, alone in its process: its keys, its views of the zones it is in, and what its person approved.
// The process that started it is the network and the person's hand. It sees sealed envelopes and six digits.
import { readFileSync } from "node:fs";
import { score } from "./score.mjs";
import init, { invitation_terms, MeetingGuest, MeetingHost, ZoneView } from "../two-devices/pkg/ad_hoc_ab_ante_wasm.js";
import { checkExpected, checkReceipt, fingerprint, fromWire, mentionHolds, pieceOf, toWire } from "../../packages/http/node/src/index.ts";

await init({ module_or_path: readFileSync(new URL("../two-devices/pkg/ad_hoc_ab_ante_wasm_bg.wasm", import.meta.url)) });

const now = () => BigInt(Math.floor(Date.now() / 1000));
const random = (n) => crypto.getRandomValues(new Uint8Array(n));
const encoder = new TextEncoder(), decoder = new TextDecoder();
// Its own program, read from its own disk.
const held = new Map([["score.mjs", readFileSync(new URL("./score.mjs", import.meta.url))]]);
const hex = (n) => Buffer.from(random(n)).toString("hex");
const HOUR = 3600;
const zones = new Map();
const board = []; // what this participant holds, each contribution with the role that signed it
const refused = []; // what it did not take, by name
let online = true;
let waiting = []; // what could not leave: words, never sealed in advance

const post = (room, to, envelope) => process.send({ room, to, envelope });
const holds = (z) => JSON.parse(z.view.holds(now()));
const seat = (z, role) => holds(z).members.find((m) => m.role === role && !m.left);

/** The person's yes: this text, these recipients, and no other. */
const yes = (room, text, to) => JSON.stringify([room, text, [...to].sort()]);
const approved = new Set();

/** Every road out. Judged here, for each recipient, at the moment it leaves. */
function send(room, to, text, answered) {
  if (!online) return void waiting.push([room, to, text, answered]);
  const z = zones.get(room);
  const other = seat(z, to);
  if (!other) throw new Error("NO_SEAT");
  post(room, to, z.hand.seal_to(z.view, other.key, text, answered, now() + 900n, now(), random(56)));
}

function tell(room, to, text, answered) {
  if (!approved.has(yes(room, text, to))) throw new Error("NOT_APPROVED");
  for (const role of to) send(room, role, text, answered);
}

function gesture(z, signed) {
  z.view.receive(signed, now());
  z.gestures.push(signed);
}

/** A gesture of one's own goes to all the others. */
function announce(room, signed) {
  const z = zones.get(room);
  const others = holds(z).members.filter((m) => m.role !== z.role && !m.left).map((m) => m.role);
  gesture(z, signed);
  for (const role of others) send(room, role, signed);
}

/** The host's side of a meeting, then the new member shown to the others before anything goes to it. */
function hosting(room, z, from, envelope) {
  const key = JSON.parse(envelope).sender;
  const step = JSON.parse(z.arrived.has(key) ? z.hand.receive(envelope, now(), random(56)) : z.hand.arrive(envelope, now(), random(88)));
  z.arrived.set(key, from);
  if (step.envelope) post(room, from, step.envelope);
  if (step.next === "compare") z.compare = { digits: step.digits, answer: (same) => z.hand.confirm(key, same) };
  if (step.next !== "confirmed") return;
  const seated = JSON.parse(z.hand.seat(key, undefined, undefined, now(), random(56)));
  const before = [...z.gestures];
  const others = holds(z).members.filter((m) => m.role !== z.role && !m.left).map((m) => m.role);
  for (const signed of [seated.admit, seated.guest]) {
    gesture(z, signed);
    for (const role of others) send(room, role, signed);
  }
  post(room, from, seated.envelope);
  for (const signed of before) send(room, from, signed);
}

function arriving(room, z, from, envelope) {
  const step = JSON.parse(z.guest.receive(envelope, z.spent, now(), random(56)));
  if (step.next === "spend") {
    z.spent += ` ${step.spent}`; // ⛔ kept before the envelope leaves
    post(room, from, step.envelope);
  } else if (step.next === "compare") {
    z.compare = { digits: step.digits, answer: (same) => post(room, from, z.guest.confirm(same, random(56))) };
  } else {
    z.hand = z.guest.member();
    z.guest = undefined;
    z.view = new ZoneView(z.terms, z.hand.key());
    for (const signed of [step.admit, step.guest, step.host]) gesture(z, signed);
  }
}

/** Whatever comes in: who sealed it, then whether it may pass, then whether it was already there. */
async function hear(room, from, envelope) {
  const z = zones.get(room);
  if (z.guest) return arriving(room, z, from, envelope);
  const { sender } = JSON.parse(envelope);
  const known = holds(z).members.find((m) => m.key === sender);
  if (z.arrived && !known) return hosting(room, z, from, envelope);
  if (!known) throw new Error("NO_SEAT");
  const text = z.hand.open_from(z.view, sender, envelope, now());
  if (text.startsWith('{"gesture":')) return void gesture(z, text);
  const message = fromWire(text);
  const asked = message.kind === "reply" ? z.asked.get(message.solicitation) : undefined;
  z.view.allowed(sender, text, asked && toWire(asked), z.hand.key(), now());
  if (asked) checkExpected(message, asked);
  const id = `${sender} ${message.id}`;
  if (z.seen.has(id)) throw new Error("DOUBLE");
  z.seen.add(id);
  board.push({ room, by: known.role, text });
}

const does = {
  /** Opens a zone. The terms come without the host's keys, which are drawn here. */
  open(room, terms) {
    const zone = hex(16), at = Number(now());
    const hand = new MeetingHost(zone, random(64));
    const { role } = terms.host;
    const offer = {
      ...terms, zone, host: { ...terms.host, key: hand.key(), exchange: hand.exchange() }, renewal: HOUR,
      ends: { ...terms.ends, deadline: at + HOUR },
    };
    const invitation = JSON.stringify({
      spec: "ad-hoc-ab-ante-meeting/1", host: "http://localhost/", offer, offer_at: null,
      bindings: ["ad-hoc-ab-ante-http/1"], deadline: at + 900, key: hex(32),
    });
    const nature = terms.members.find((m) => m.role === role).nature;
    const own = hand.open(invitation, nature, BigInt(at + HOUR), now());
    const agreement = invitation_terms(invitation);
    const z = { role, hand, terms: agreement, arrived: new Map(), gestures: [], seen: new Set(), asked: new Map() };
    z.view = new ZoneView(agreement, hand.key());
    zones.set(room, z);
    gesture(z, own);
    return invitation;
  },
  /** Accepts an invitation, and nothing else than it was given. */
  join(room, invitation, host, role, nature) {
    const at = now();
    const guest = new MeetingGuest(invitation, "", role, nature, undefined, at + BigInt(HOUR), at, random(152));
    const terms = invitation_terms(invitation);
    zones.set(room, { role, guest, terms, spent: "", gestures: [], seen: new Set(), asked: new Map() });
    post(room, host, guest.first());
  },
  digits: (room) => zones.get(room).compare?.digits,
  same(room, answer) {
    const z = zones.get(room);
    z.compare.answer(answer);
    z.compare = undefined;
  },
  members: (room) => zones.get(room).view && holds(zones.get(room)).members.filter((m) => !m.left).map((m) => m.role).sort(),
  closed: (room) => holds(zones.get(room)).closed,
  key: (room) => zones.get(room).hand.key(),
  approve: (room, text, to) => void approved.add(yes(room, text, to)),
  tell,
  ask(room, to, text) {
    const question = fromWire(text);
    zones.get(room).asked.set(question.id, question);
    tell(room, to, text);
  },
  /** Answers a question received in this zone. */
  answer(room, to, text) {
    const { solicitation } = fromWire(text);
    tell(room, to, text, board.find((c) => c.room === room && fromWire(c.text).id === solicitation)?.text);
  },
  /** Keeps only the rights to receive, or nothing: then it leaves. */
  withdraw(room, keep) {
    const z = zones.get(room);
    const mine = holds(z).members.find((m) => m.role === z.role).rights.filter((r) => keep && r.startsWith(`${keep}:`));
    announce(room, z.hand.withdraw(z.terms, mine.join(" "), now()));
  },
  net(up) {
    online = up;
    if (!up) return [];
    const late = waiting;
    waiting = [];
    return late.map(([room, to, text, answered]) => {
      try {
        send(room, to, text, answered);
        return "sent";
      } catch (e) {
        return e.message;
      }
    });
  },
  board: (room) => board.filter((c) => c.room === room),
  refused: () => refused,
  /** What a contribution builds on, found in what this participant itself holds. */
  async thread(room, text) {
    const here = board.filter((c) => c.room === room).map((c) => fromWire(c.text));
    return Promise.all((fromWire(text).builds_on ?? []).map(async (m) => {
      const target = here.find((h) => h.id === m.id);
      return { as: m.as, holds: target !== undefined && (await mentionHolds(m, target)) };
    }));
  },
  mention: async (text, as, unchecked) => ({
    id: fromWire(text).id, fingerprint: await fingerprint(fromWire(text)), as, ...(unchecked && { unchecked }),
  }),
  /** What this participant has of its own, by the names the two agents agreed on. A name that comes in a message opens nothing. */
  hold: (name, text) => void held.set(name, encoder.encode(text)),
  /** Measures what it holds, and says on what, how, and with what. */
  async measure() {
    const pieces = (names) => Promise.all(names.map((name) => pieceOf(name, held.get(name))));
    return {
      content: score(decoder.decode(held.get("answers.csv"))),
      receipt: { of: await pieces(["answers.csv", "questions.txt"]), how: "Lines that agree, over all lines.", with: await pieces(["score.mjs"]) },
    };
  },
  /** Checks a result received here with its own copies, does the measure again, and gives what it can say of it. */
  async check(room, id) {
    const text = board.find((c) => c.room === room && fromWire(c.text).id === id).text;
    const { content, receipt } = fromWire(text);
    const told = await checkReceipt(receipt, held);
    const all = [...told.of, ...told.with];
    const named = (seen) => all.filter((one) => one.seen === seen).map((one) => one.name).join(", ");
    if (named("other")) return { says: `Not what I hold: ${named("other")}.`, mention: await does.mention(text, "contests") };
    // A measure done again on something else checks nothing: both must be the very ones the receipt names, each in its place.
    const same = (list, name) => list.some((one) => one.name === name && one.seen === "same");
    if (!same(told.of, "answers.csv") || !same(told.with, "score.mjs")) return { says: `I cannot check it. Not in hand: ${named("not_held") || "what it says it measured, or its program"}.` };
    const mine = score(decoder.decode(held.get("answers.csv")));
    if (mine !== content) return { says: `I find ${mine}.`, mention: await does.mention(text, "contests") };
    const unchecked = named("not_held") ? `Not seen: ${named("not_held")}.` : "Not checked: whether the answers are the right ones.";
    return { says: `I find ${mine} too.`, mention: await does.mention(text, "verifies", unchecked) };
  },
};

process.on("message", async ({ call, does: what, args, room, from, envelope }) => {
  if (envelope !== undefined) {
    try {
      await hear(room, from, envelope);
    } catch (e) {
      refused.push(e.message);
    }
    return process.send({ heard: true });
  }
  try {
    process.send({ call, value: await does[what](...args) });
  } catch (e) {
    process.send({ call, error: e.message });
  }
});
process.send({ ready: true });
