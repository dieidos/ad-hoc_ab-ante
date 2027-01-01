// The two sides of one meeting, then of one conversation, over a relay that can open nothing. No page here: `page.js`
// shows it, and `meet.test.mjs` plays it.
import {
  agreement_fingerprint, invitation_terms, MeetingGuest, MeetingHost, ZoneView,
} from "./pkg/ad_hoc_ab_ante_wasm.js";

const HOUR = 3600;
const CLOCKS = 120; // how far apart the clocks of the two devices may be
export const TEXT_MAX = 300;
const now = () => BigInt(Math.floor(Date.now() / 1000));
const random = (n) => crypto.getRandomValues(new Uint8Array(n));
const hex = (bytes) => Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
const PAUSE = 400; // between two reads, when the relay did not hold the first
const SILENCE = 7_000; // a read that says nothing for longer than the relay holds it: the network went away, ask again
const ANSWER = 15_000; // any other call: with no answer by then, it failed, and the conversation goes on
const pause = (ms) => new Promise((done) => setTimeout(done, ms));

/** The terms both read: two persons, what each writes reaches the other, one hour, and nothing kept. */
function terms(zone, key, exchange, at, purpose) {
  const pass = (from, to) => ({ from, to: [to], kind: "statement", spaces: ["talk"], codes: [], mentions: [] });
  const place = (role) => ({ role, places: 1, nature: "person", needed: true });
  return {
    spec: "ad-hoc-ab-ante-zone/1", zone, revision: 1, follows: null, purpose,
    host: { key, exchange, role: "host", successor: null },
    members: [place("guest"), place("host")], spaces: ["talk"], passes: [pass("host", "guest"), pass("guest", "host")],
    onward: [], reads: "after", renewal: HOUR,
    ends: { deadline: at + HOUR, event: null, closed_by: "any" }, ends_without: ["guest", "host"], keeps: [],
    clear: "everything",
  };
}

const sorted = (v) => JSON.stringify(v, (_, x) =>
  x && typeof x === "object" && !Array.isArray(x) ? Object.fromEntries(Object.entries(x).sort(([a], [b]) => (a < b ? -1 : 1))) : x);

/** The page says in its own words what the terms allow: they must be **these** terms, whatever the invitation carries. Only
 *  the zone, the host's keys, the purpose and the hour may differ, and the hour is never further than one from now. */
function known(t, at) {
  const start = t.ends.deadline - HOUR;
  if (sorted(t) !== sorted(terms(t.zone, t.host.key, t.host.exchange, start, t.purpose)) || start > at + CLOCKS) {
    throw new Error("OTHER_TERMS");
  }
  return t;
}

/** The relay, seen from one side. `base` is its address, empty from a page it served. */
export function relay(base = "") {
  /** `heard` is called each time something arrives: an answer that is long to come is not a silence. */
  const call = async (path, body, signal = AbortSignal.timeout(ANSWER), heard = () => {}) => {
    const answer = await fetch(base + path, body === undefined
      ? { cache: "no-store", signal }
      : { method: "POST", headers: { "content-type": "application/json" }, body, signal });
    heard();
    const read = new TextDecoder();
    let text = "";
    for (const from = answer.body.getReader(); ; heard()) {
      const { done, value } = await from.read();
      text += read.decode(value, { stream: !done });
      if (done) break;
    }
    const said = JSON.parse(text);
    if (!answer.ok) throw new Error(said.code);
    return said;
  };
  return {
    open: async (invitation) => (await call("/room", invitation)).room,
    invitation: async (room) => (await call(`/room/${room}`)).invitation,
    send: (room, to, envelope) => call(`/room/${room}/${to}`, envelope),
    /** Each envelope once, in order. Leaving a loop does not end it: the conversation goes on where the meeting stopped. */
    receive(room, side, stopped, rank = 0) {
      const envelopes = { rank, [Symbol.asyncIterator]: () => ({ next: () => all.next() }) };
      const all = this.read(room, side, stopped, envelopes);
      return envelopes;
    },
    /** What is already there from `rank`, without waiting. */
    since: async (room, side, rank) => (await call(`/room/${room}/${side}/${rank}`)).envelopes,
    /** The relay holds each read until an envelope comes. A failed read is not the end: it tries again. `at.rank` says how many
     *  envelopes were taken. */
    async *read(room, side, stopped, at) {
      const seen = new Set();
      while (!stopped()) {
        let envelopes = [];
        const asked = performance.now();
        let last = asked;
        const held = new AbortController();
        const watch = setInterval(() => { if (stopped() || performance.now() - last > SILENCE) held.abort(); }, PAUSE);
        try {
          ({ envelopes } = await call(`/room/${room}/${side}/${at.rank}/held`, undefined, held.signal, () => { last = performance.now(); }));
        } catch (e) {
          if (e.message === "NO_ROOM") throw e;
        } finally {
          clearInterval(watch);
        }
        for (const envelope of envelopes) {
          at.rank += 1;
          if (seen.has(envelope)) continue;
          seen.add(envelope);
          yield envelope;
        }
        if (envelopes.length === 0 && performance.now() - asked < PAUSE) await pause(PAUSE);
      }
    },
  };
}

/** Whoever invites. `person.opened(print)` keeps, before anybody sees the invitation, that its door was opened. `person.room(code)` shows the code; `person.same(digits)` asks, and answers true or false. */
export async function invite(road, person, purpose, stopped = () => false) {
  const at = Number(now());
  const zone = hex(random(16));
  let host = new MeetingHost(zone, random(64));
  const agreement = JSON.stringify(terms(zone, host.key(), host.exchange(), at, purpose));
  const invitation = JSON.stringify({
    spec: "ad-hoc-ab-ante-meeting/1", host: "http://localhost/", offer: JSON.parse(agreement), offer_at: null,
    bindings: ["ad-hoc-ab-ante-http/1"], deadline: at + 900, key: hex(random(32)),
  });
  try {
    host.open(invitation, "person", BigInt(at + HOUR), now());
    person.opened?.(agreement_fingerprint(agreement)); // ⛔ kept before it is shown: a door opens once
    const room = await road.open(invitation);
    person.room(room);
    const envelopes = road.receive(room, "host", stopped);
    const arrived = new Set();
    for await (const envelope of envelopes) {
      let from, step;
      try {
        from = JSON.parse(envelope).sender;
        step = JSON.parse(arrived.has(from) ? host.receive(envelope, now(), random(56)) : host.arrive(envelope, now(), random(88)));
      } catch (e) {
        person.refused?.(e.message);
        continue;
      }
      arrived.add(from);
      if (step.envelope) await road.send(room, "guest", step.envelope);
      if (step.next === "compare") host.confirm(from, await person.same(step.digits)); // no: it throws, and it is over
      if (step.next !== "confirmed") continue;
      const seated = JSON.parse(host.seat(from, undefined, undefined, now(), random(56)));
      await road.send(room, "guest", seated.envelope);
      const door = host;
      host = null; // `member` takes it
      return talk(road, room, "host", door.member(seated.guest), agreement, seated, envelopes);
    }
    throw new Error("STOPPED");
  } finally {
    host?.free(); // the meeting stopped: its keys go
  }
}

/** Whoever is invited. `person.accept(terms)` shows the terms and answers; `spent` keeps the invitations used here. */
export async function join(road, person, room, spent, stopped = () => false) {
  const invitation = await road.invitation(room);
  const agreement = invitation_terms(invitation);
  if (agreement === undefined) throw new Error("OTHER_TERMS");
  if (!(await person.accept(known(JSON.parse(agreement), Number(now()))))) throw new Error("DECLINED");
  const at = now();
  let guest = new MeetingGuest(invitation, spent.read(), "guest", "person", undefined, at + BigInt(HOUR), at, random(152));
  try {
    await road.send(room, "host", guest.first());
    const envelopes = road.receive(room, "guest", stopped);
    for await (const envelope of envelopes) {
      let step;
      try {
        step = JSON.parse(guest.receive(envelope, spent.read(), now(), random(56)));
      } catch (e) {
        if (["NotRecognised", "Spent"].includes(e.message)) throw e;
        person.refused?.(e.message);
        continue;
      }
      if (step.next === "spend") {
        spent.add(step.spent); // ⛔ kept before the envelope leaves
        await road.send(room, "host", step.envelope);
      } else if (step.next === "compare") {
        await road.send(room, "host", guest.confirm(await person.same(step.digits), random(56)));
      } else {
        const seated = guest;
        guest = null; // `member` takes it
        return talk(road, room, "guest", seated.member(), agreement, step, envelopes);
      }
    }
    throw new Error("STOPPED");
  } finally {
    guest?.free();
  }
}

/** After the meeting. Each side judges alone what may pass. */
function talk(road, room, side, member, agreement, seated, envelopes) {
  const view = new ZoneView(agreement, member.key());
  for (const gesture of [seated.admit, seated.guest, seated.host]) view.receive(gesture, now());
  return conversation({ road, room, member, view, agreement, envelopes, seed: seated.seed });
}

/** A place kept, taken again: `place` is what `claim` gave (`examples/keep-a-place`). Null: nothing was kept.
 *
 *  ⛔ What the relay holds is read **before anything is sent**: a store put back as it was may have forgotten that the other left. */
export async function resume(road, place, stopped = () => false) {
  const back = await place.load();
  if (!back) return null;
  const { room, agreement, rank, out, fresh, seed } = JSON.parse(back.beside);
  const on = { road, room, member: back.member, view: back.view, agreement, seed, out, fresh, place };
  // The side is read in what was signed, never in what was written beside.
  const side = JSON.parse(back.view.holds(now())).members.find((m) => m.key === back.member.key()).role;
  on.envelopes = road.receive(room, side, stopped, rank);
  const talking = conversation(on);
  await talking.catchUp();
  return talking;
}

/** What this member says, hears, keeps, and how it leaves. `out`: sealed and perhaps not sent; `fresh`: opened and not yet shown. */
function conversation({ road, room, member, view, agreement, envelopes, seed, out = [], fresh = [], place = null }) {
  /** What the zone said last, once its keys are gone. */
  let last = null, departure = null;
  const holds = () => last ?? JSON.parse(view.holds(now()));
  const own = member.key();
  const { role: side } = holds().members.find((m) => m.key === own);
  const { role: other, key: peer } = holds().members.find((m) => m.key !== own && !m.left);
  const until = JSON.parse(agreement).ends.deadline;
  /** ⛔ Over, whoever ended it: the module erases the keys at once, without waiting for the page to be closed. */
  const erase = () => {
    if (last) return;
    last = holds();
    clearTimeout(clock);
    member.free();
    view.free();
  };
  const alive = () => { if (last) throw new Error("Closed"); };
  let turn = Promise.resolve();
  /** One thing at a time: what is stored is a whole, and never half of the next thing. */
  const alone = (act) => {
    const next = turn.then(act);
    turn = next.catch(() => {});
    return next;
  };
  const save = () => place?.save(member, view, JSON.stringify({ room, agreement, seed, rank: envelopes.rank, out, fresh }));
  /** Not awaited by a departure, and never the reason why one fails. */
  const forget = async () => {
    const held = place;
    place = null;
    try { await held?.erase(); } finally { await held?.release(); }
  };
  /** At the hour both signed, though nobody touches the page. It looks again: a device sleeps, and its clock may be set. */
  let clock;
  const watch = () => {
    clock = setTimeout(() => alone(async () => {
      if (last) return;
      if (!holds().closed) return watch();
      await forget().catch(() => {});
      erase();
    }), Math.min(Math.max(until * 1000 - Date.now(), 980) + 20, 60_000));
    clock.unref?.(); // in Node, it keeps no program from ending
  };
  watch();
  const gone = async (e) => {
    if (e.message === "NO_ROOM") {
      await forget().catch(() => {});
      erase(); // the relay forgot the room: nothing can pass any more
    }
    throw e;
  };
  /** ⛔ Stored, then sent. Cut in between, it leaves when the place is taken again: the other side opens it once. */
  const flush = async () => {
    for (; out.length; out.shift()) await road.send(room, other, out[0]).catch(gone);
  };
  const seal = (said) => member.seal(JSON.stringify(said), now() + 900n, random(56));
  /** Opens one envelope. What does not open, or is not allowed, is not shown. */
  const take = (envelope, refused) => alone(async () => {
    try {
      alive();
      const said = JSON.parse(member.open(envelope, now()));
      if (said.gesture) view.receive(said.gesture, now());
      else {
        view.allowed(peer, said.message, undefined, own, now());
        fresh.push(JSON.parse(said.message).content);
      }
    } catch (e) {
      return refused(e.message);
    }
    if (holds().closed) {
      await forget().catch(() => {});
      erase();
    } else await save(); // ⛔ before it is shown
  });
  return {
    seed,
    side,
    fingerprint: agreement_fingerprint(agreement),
    until,
    holds,
    kept: () => place !== null,
    /** Keeps this place on this device, **only if the person asked**: `claimed` is what `claim` gave. */
    keep: (claimed) => alone(async () => {
      place = claimed;
      try {
        alive();
        await save();
      } catch (e) {
        await forget().catch(() => {});
        throw e;
      }
    }),
    forget: () => alone(forget),
    catchUp: async () => {
      for (const envelope of await road.since(room, side, envelopes.rank).catch(gone)) {
        envelopes.rank += 1;
        await take(envelope, () => {});
      }
      if (!holds().closed) await alone(flush);
    },
    say: (content) => alone(async () => {
      alive();
      const message = JSON.stringify({
        spec: "ad-hoc-ab-ante-http/1", kind: "statement", id: hex(random(16)), session_id: room, author: side, content,
        space: "talk",
      });
      view.allowed(own, message, undefined, peer, now());
      out.push(seal({ message }));
      try {
        await save();
      } catch (e) {
        out.pop(); // not stored: it does not leave
        throw e;
      }
      try {
        await flush();
      } catch (e) {
        out.pop(); // the person sees that it failed, and says it again: it must not leave twice
        await save()?.catch(() => {});
        throw e;
      }
    }),
    /** If the sending fails, asked again it sends the same departure: sealed before the keys went. */
    leave: () => alone(async () => {
      let erased;
      if (!departure) {
        alive();
        const gesture = member.withdraw(agreement, "", now());
        view.receive(gesture, now());
        out.length = 0;
        erased = forget();
        departure = seal({ gesture });
        erase();
      }
      await road.send(room, other, departure).finally(() => erased);
      departure = null;
    }),
    /** What the other says, until it leaves. */
    async *hear(refused = () => {}) {
      for (;;) {
        while (fresh.length) {
          yield fresh[0];
          await alone(async () => { fresh.shift(); await save(); }); // shown: nothing of it stays
        }
        if (holds().closed) return;
        const { value, done } = await envelopes[Symbol.asyncIterator]().next().catch(gone);
        if (done) return;
        await take(value, refused);
      }
    },
  };
}
