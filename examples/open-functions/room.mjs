// A desk in one zone of two: it meets, it lets the other side trigger what its person prepared, and it asks for its own side.
// The keys, the mandate and the thread stay here.
import { createHash, randomBytes } from "node:crypto";
import { readFileSync } from "node:fs";
import init, { invitation_terms, MeetingGuest, MeetingHost, ZoneView } from "../two-devices/pkg/ad_hoc_ab_ante_wasm.js";
import { checkExpected, fingerprint, fromWire, mentionHolds, toWire } from "../../packages/http/node/src/index.ts";
import { bytes, judge, MORE_MAX, terms } from "./mandate.mjs";

await init({ module_or_path: readFileSync(new URL("../two-devices/pkg/ad_hoc_ab_ante_wasm_bg.wasm", import.meta.url)) });

const MATTER = 2048; // what one envelope holds, in bytes
const now = () => BigInt(Math.floor(Date.now() / 1000));
const random = (n) => new Uint8Array(randomBytes(n));
const hex = (n) => randomBytes(n).toString("hex");
const id = (kind) => `${kind}-${hex(8)}`;

export class Room {
  /** `run(offer, input, limits)` gives `{ done, stop }`: `run.mjs`, or a trial's own. */
  constructor({ mandate, person, road, spent, run, changed = () => {} }) {
    Object.assign(this, { mandate, person, road, spent, run, changed });
    this.seen = new Set();
    this.given = new Map(); // what this side answered, by the reply's id: what a second question may name
    this.calls = []; // what this side asked, for the AI to read
    this.runs = 0;
    this.over = false;
    this.ready = false;
    // What the other side triggers waits for the person's yes to the mandate.
    this.serving = new Promise((start) => (this.start = start));
  }

  /** Opens a door and waits for one guest. A meeting that fails, here or below, ends this desk: nothing goes on listening. */
  host() {
    return this.#orEnd(this.#host());
  }

  /** Comes with a code. The terms are read against the mandate before the person is asked. */
  join(code) {
    return this.#orEnd(this.#join(code));
  }

  #orEnd(meeting) {
    return meeting.catch((e) => {
      this.end("the meeting did not take place");
      throw e;
    });
  }

  /** A yes said to a meeting that ended meanwhile is worth nothing. */
  async #yes(title, parts, about) {
    const said = await this.person.yes(title, parts, about);
    this.#standing();
    return said;
  }

  /** The meeting holds now: neither ended, nor left, nor past its time, even if nothing has said so yet. */
  #standing() {
    if (this.over || (this.view && (this.#holds().closed || Number(now()) >= this.until))) throw new Error("ENDED");
  }

  async #host() {
    const m = this.mandate, at = Number(now()), seconds = m.minutes * 60, zone = hex(16);
    const hand = new MeetingHost(zone, random(64));
    const offer = terms(m, m.role, {
      zone, key: hand.key(), exchange: hand.exchange(), deadline: at + seconds, seconds, purpose: m.purpose,
    });
    await this.#agree("You are about to open a meeting", offer, []);
    const key = hex(32);
    const invitation = JSON.stringify({
      spec: "ad-hoc-ab-ante-meeting/1", host: "http://localhost/", offer, offer_at: null, bindings: ["ad-hoc-ab-ante-http/1"],
      deadline: Number(now()) + 900, key,
    });
    hand.open(invitation, "program", BigInt(at + seconds), now());
    const name = createHash("sha256").update(`ad-hoc-ab-ante invitation v1\n${key}`).digest("hex");
    this.spent.once("opened", () => name); // ⛔ kept before the door is served
    this.code = await this.road.open(invitation);
    if (!/^[A-Z0-9]{6}$/.test(this.code)) throw new Error("RELAY");
    this.side = "host";
    this.person.tell(`\nThe other person types this code, which you give them yourself: ${this.code}`);
    const arrived = new Set();
    const envelopes = this.road.read(this.code, "host", () => this.over);
    for await (const envelope of { [Symbol.asyncIterator]: () => ({ next: () => envelopes.next() }) }) {
      let from, step;
      try {
        from = JSON.parse(envelope).sender;
        step = JSON.parse(arrived.has(from) ? hand.receive(envelope, now(), random(56)) : hand.arrive(envelope, now(), random(88)));
      } catch (e) {
        if (e.message === "NotRecognised") throw e;
        continue;
      }
      arrived.add(from);
      if (step.envelope) await this.road.send(this.code, "guest", step.envelope);
      if (step.next === "compare") hand.confirm(from, await this.#same(step.digits)); // no: it throws, and it is over
      if (step.next !== "confirmed") continue;
      const seated = JSON.parse(hand.seat(from, undefined, undefined, now(), random(56)));
      await this.road.send(this.code, "guest", seated.envelope);
      return this.#seated(hand.member(seated.guest), JSON.stringify(offer), seated, envelopes);
    }
    throw new Error("STOPPED");
  }

  async #join(code) {
    const m = this.mandate;
    const invitation = await this.road.invitation(code);
    const agreement = invitation_terms(invitation);
    if (agreement === undefined) throw new Error("OTHER_TERMS");
    const offer = JSON.parse(agreement);
    const unknown = judge(offer, m, Number(now()));
    await this.#agree("You are invited", offer, unknown);
    this.side = "guest";
    this.code = code;
    const guest = new MeetingGuest(invitation, "", m.role, "program", m.for, BigInt(offer.ends.deadline), now(), random(152));
    await this.road.send(code, "host", guest.first());
    const envelopes = this.road.read(code, "guest", () => this.over);
    for await (const envelope of { [Symbol.asyncIterator]: () => ({ next: () => envelopes.next() }) }) {
      let step;
      try {
        // ⛔ The list is read, and the name written, in one gesture, before the envelope leaves.
        this.spent.once("spent", (names) => {
          step = JSON.parse(guest.receive(envelope, names.join(" "), now(), random(56)));
          return step.next === "spend" ? step.spent : undefined;
        });
      } catch (e) {
        if (e.message !== "Refused" && !e.message.startsWith("Malformed")) throw e;
        continue;
      }
      if (step.next === "spend") await this.road.send(code, "host", step.envelope);
      else if (step.next === "compare") await this.road.send(code, "host", guest.confirm(await this.#same(step.digits), random(56)));
      else return this.#seated(guest.member(), agreement, step, envelopes);
    }
    throw new Error("STOPPED");
  }

  async #agree(title, offer, unknown) {
    const said = await this.#yes(title, [
      { of: "What for:", text: offer.purpose },
      { of: "What may pass, each line a question or its answer, and nothing else:",
        text: offer.passes.map((p) => `${p.from} to ${p.to[0]}: ${p.kind} on ${p.spaces[0]}`).join("\n") },
      { of: "Who else receives some of it:", text: offer.onward.join("\n") || "nobody" },
      ...(unknown.length ? [{ of: "!! Among them, NOT in your mandate:", text: unknown.join("\n") }] : []),
      `Until ${new Date(offer.ends.deadline * 1000).toLocaleTimeString()}. Either side may end it sooner.`,
      "The desks keep nothing of what is said. Others may: the providers above, your AI's application, this terminal's history.",
    ], "the meeting");
    if (!said) throw new Error("DECLINED");
  }

  #same(digits) {
    return this.#yes(`Both screens must show: ${digits.slice(0, 3)} ${digits.slice(3)}`, [
      "Compare them aloud, side by side or by voice. Not in the chat that carried the code.",
    ], "the digits");
  }

  async #seated(member, agreement, seated, envelopes) {
    Object.assign(this, { member, agreement });
    this.view = new ZoneView(agreement, member.key());
    for (const gesture of [seated.admit, seated.guest, seated.host]) this.view.receive(gesture, now());
    this.peer = this.#holds().members.find((x) => x.role === this.mandate.peer.role);
    this.until = JSON.parse(agreement).ends.deadline;
    this.clock = setTimeout(() => this.end("the time agreed has passed"), Math.max(0, this.until * 1000 - Date.now()));
    this.listening = this.#hear(envelopes);
    this.listening.catch(() => this.end("the relay is gone"));
    await this.#mandateRead();
  }

  /** What may run without another yes, whole, on one screen. */
  async #mandateRead() {
    const m = this.mandate, { runs, text_bytes: size } = m.limits;
    const parts = [{ of: "The other side says it acts for:", text: this.peer.for ?? "(nobody named)" }];
    for (const f of m.offers) {
      parts.push(`\nFUNCTION ${f.name}, run by ${f.path}`, `Its model's provider: ${f.provider ?? "none"}. Its answers: ${f.expected.join(", ")}.`);
      for (const l of f.layers) {
        if (l.yes === "given") parts.push({ of: `Given on the other side's demand, and all of it may leave: "${l.name}"`, text: l.text });
        else parts.push(`Asked of you each time: "${l.name}"`);
      }
    }
    if (m.offers.length) {
      parts.push(`\nAt most ${runs} runs, ${runs * size} bytes of sentences in all, until ${new Date(this.until * 1000).toLocaleTimeString()}.`);
    }
    if (m.calls.length) parts.push(`\nYour side may ask for: ${m.calls.map((c) => c.name).join(", ")}. Each text is shown to you first.`);
    if (!(await this.#yes("Your mandate, for this meeting only", parts, "the mandate"))) {
      await this.leave();
      throw new Error("DECLINED");
    }
    this.ready = true;
    this.start();
    this.person.tell("\nReady. Leave this window open; close it to end everything.");
  }

  #holds() {
    return JSON.parse(this.view.holds(now()));
  }

  /** The agreement in force is judged here again, whatever was said before. */
  async #send(text, answered) {
    this.#standing();
    await this.#carry(text, answered);
  }

  async #carry(text, answered) {
    const envelope = this.member.seal_to(this.view, this.peer.key, text, answered, now() + 900n, now(), random(56));
    await this.road.send(this.code, this.side === "host" ? "guest" : "host", envelope);
  }

  async #hear(envelopes) {
    for await (const envelope of envelopes) {
      try {
        await this.#heard(envelope);
      } catch (e) {
        this.changed({ refused: e.message });
      }
      if (this.#holds().closed) return this.end("the other side left");
    }
  }

  async #heard(envelope) {
    const text = this.member.open_from(this.view, this.peer.key, envelope, now());
    if (text.startsWith('{"gesture":')) return void this.view.receive(text, now());
    const m = fromWire(text);
    const call = m.kind === "reply" ? this.calls.find((c) => c.asked?.id === m.solicitation) : undefined;
    this.view.allowed(this.peer.key, text, call && toWire(call.asked), this.member.key(), now());
    if (this.seen.has(m.id)) throw new Error("DOUBLE"); // one request, one run
    this.seen.add(m.id);
    if (m.kind === "reply") return this.#answered(call, m);
    // One run at a time; the listening goes on meanwhile.
    this.serving = this.serving.then(() => this.#serve(m)).catch((e) => this.changed({ refused: e.message }));
  }

  // ---- what the other side triggers

  async #serve(asked) {
    let reply;
    try {
      reply = await this.#answerTo(asked);
    } catch (e) {
      if (this.over) return;
      // Outside, one refusal for all. The reason is for the owner.
      this.person.tell("\nDeclined a request. Why:", e.message.slice(0, 200));
      reply = this.#reply(asked, { outcome: "decline", expected: null, codes: {}, sentence: null });
    }
    await this.#send(toWire(reply), toWire(asked));
    if (reply.outcome === "accept") this.given.set(reply.id, { ...this.given.get(reply.id), reply });
    this.changed({ served: reply.outcome });
  }

  #reply(asked, said) {
    return { kind: "reply", id: id("r"), solicitation: asked.id, answer: asked.answer ?? "none", provenance: "generated", salt: hex(32), ...said };
  }

  async #answerTo(asked) {
    const { limits, offers, role } = this.mandate;
    const offer = offers.find((f) => f.name === asked.space);
    const about = asked.space;
    if (!offer || asked.recipient.role !== role || asked.answer === null || !asked.salt) throw new Error("not a request for this function");
    if (asked.expected.join() !== offer.expected.join() || Object.keys(asked.codes).join() !== "more" || asked.codes.more !== MORE_MAX) {
      throw new Error("it expects other answers than the mandate's");
    }
    if (!asked.sentence || bytes(asked.sentence) > limits.text_bytes) throw new Error("its text is absent, or too long");
    if (this.person.stopped(about)) throw new Error("stopped by three refusals");
    const before = await this.#before(asked);
    if (this.runs >= limits.runs) throw new Error("no run left");

    const depth = before ? before.depth + 1 : 1;
    const layers = offer.layers.slice(0, depth);
    const next = offer.layers[depth];
    const kept = layers.filter((l) => l.yes === "ask");
    if (kept.length) {
      const said = await this.#yes(`The other side triggers "${offer.name}" and would open: ${kept.map((l) => l.name).join(", ")}`, [
        { of: "It asks:", text: asked.sentence },
        "It is the other side that wants more. All of this may leave:",
        ...kept.map((l) => ({ of: `"${l.name}"`, text: l.text })),
        `It would also be read by: ${offer.provider ?? "nobody else"}.`,
      ], about);
      if (!said) throw new Error("refused by the person");
    }
    this.#standing(); // ⛔ last, whatever was awaited: nothing is triggered once the meeting is over
    this.runs++;
    this.running = this.run(offer, {
      says: offer.says, expected: offer.expected, question: asked.sentence, layers: layers.map(({ name, text }) => ({ name, text })),
      previous: before ? { question: before.question, answer: before.reply.expected, sentence: before.reply.sentence } : null,
      deeper: next !== undefined,
    }, limits);
    let out;
    try {
      out = await this.running.done;
    } finally {
      this.running = undefined;
    }
    if (typeof out !== "object" || out === null || Object.keys(out).sort().join() !== "answer,more,sentence" ||
      !offer.expected.includes(out.answer) || typeof out.more !== "boolean" ||
      (out.sentence !== null && (typeof out.sentence !== "string" || out.sentence === ""))) throw new Error("its answer is not one of the mandate's");
    if (out.sentence !== null && bytes(out.sentence) > limits.text_bytes) throw new Error("its sentence is too long");
    const reply = this.#reply(asked, {
      outcome: "accept", expected: out.answer, codes: out.more && next ? { more: next.name } : {}, sentence: out.sentence,
      ...(before && { builds_on: [{ id: before.reply.id, fingerprint: await fingerprint(before.reply), as: "continues" }] }),
    });
    if (bytes(toWire(reply)) > MATTER) throw new Error("its answer does not fit an envelope");
    if (kept.length) {
      const said = await this.#yes(`This answer leaves, after "${kept.map((l) => l.name).join(", ")}" was opened`, [
        { of: `${out.answer}${reply.codes.more ? `, and it would need "${reply.codes.more}"` : ""}`, text: out.sentence ?? "(no sentence)" },
      ], about);
      if (!said) throw new Error("kept by the person");
    }
    this.given.set(reply.id, { depth, question: asked.sentence, asked: asked.id });
    return reply;
  }

  /** A second pass is about the same object: the very answer that said it needed more, once. */
  async #before(asked) {
    if (asked.follows === null && !asked.builds_on) return undefined;
    const [mention, ...others] = asked.builds_on ?? [];
    const before = mention && this.given.get(mention.id);
    if (!before?.reply || others.length || mention.as !== "continues" || before.asked !== asked.follows) throw new Error("it continues no answer given here");
    if (!(await mentionHolds(mention, before.reply))) throw new Error("the answer it names is not the one given");
    if (!before.reply.codes.more) throw new Error("that answer needed nothing more");
    if (before.continued) throw new Error("that answer was already continued");
    before.continued = true;
    return before;
  }

  // ---- what this side asks

  /** Gives the call at once; it changes as things happen. */
  call(name, question) {
    return this.#ask(name, question);
  }

  again(ref, question) {
    const before = this.calls.find((c) => c.ref === ref);
    if (!before || before.state !== "answered" || !before.more) throw new Error("that answer did not ask for more");
    if (before.continued) throw new Error("that answer was already continued");
    return this.#ask(before.function, question, before);
  }

  #ask(name, question, before) {
    const c = this.mandate.calls.find((x) => x.name === name);
    if (!this.ready || this.over) throw new Error("no meeting under way");
    if (!c) throw new Error("the mandate does not call this function");
    if (typeof question !== "string" || question === "" || bytes(question) > this.mandate.limits.text_bytes) {
      throw new Error(`a question holds 1 to ${this.mandate.limits.text_bytes} bytes`);
    }
    if (this.calls.some((x) => x.state.startsWith("waiting"))) throw new Error("one question at a time: another one is waiting");
    if (this.calls.length >= 100) throw new Error("too many questions for one meeting");
    if (this.person.stopped(name)) throw new Error("the person stopped this function");
    if (before) before.continued = true;
    const call = { ref: `call-${this.calls.length + 1}`, function: name, question, state: "waiting for your person", depth: before ? before.depth + 1 : 1 };
    this.calls.push(call);
    call.settled = this.#asked(c, call, before).catch((e) => {
      call.state = this.over ? "ended" : `not sent: ${["refused by your person", "too long"].includes(e.message) ? e.message : "it could not leave"}`;
    });
    return call;
  }

  async #asked(c, call, before) {
    const asked = {
      kind: "solicitation", id: id("s"), space: c.name, recipient: { role: this.mandate.peer.role }, reason: "your_function", expected: c.expected,
      codes: { more: MORE_MAX }, expiry: { deadline: this.until, lapse: "remind" }, sentence: call.question, answer: hex(16),
      follows: before ? before.asked.id : null, salt: hex(32),
      ...(before && { builds_on: [{ id: before.reply.id, fingerprint: await fingerprint(before.reply), as: "continues" }] }),
    };
    const text = toWire(asked);
    if (bytes(text) > MATTER) throw new Error("too long");
    const said = await this.#yes(`Your AI wants to send this to ${this.mandate.peer.role}, for "${c.name}"`, [
      { of: "The whole text:", text: call.question },
      `It would also be read by: ${c.provider ?? "nobody else"}.`,
      ...(before ? [`It asks the other side to open more: "${before.more}".`] : []),
    ], c.name);
    if (!said) throw new Error("refused by your person");
    call.asked = asked;
    const answered = new Promise((done) => (call.done = done));
    await this.#send(text);
    call.state = "waiting for the other side";
    this.changed({ asked: call.ref });
    await answered;
  }

  async #answered(call, reply) {
    if (!call || call.reply) throw new Error("NOT_ASKED");
    checkExpected(reply, call.asked);
    const before = this.calls.find((c) => c.asked?.id === call.asked.follows && c !== call);
    if (reply.answer !== call.asked.answer || reply.provenance !== "generated") throw new Error("NOT_AN_ANSWER");
    if (reply.outcome === "accept" && before) {
      const [mention, ...others] = reply.builds_on ?? [];
      if (!mention || others.length || !(await mentionHolds(mention, before.reply))) throw new Error("NOT_THE_SAME_OBJECT");
    } else if (reply.builds_on) throw new Error("NOT_AN_ANSWER");
    call.reply = reply;
    if (reply.outcome === "accept") {
      Object.assign(call, { answer: reply.expected, sentence: reply.sentence, state: "answered" });
      // It comes from a stranger: the layer expected next, or nothing.
      const next = this.mandate.calls.find((c) => c.name === call.function).layers[call.depth];
      if (reply.salt && reply.codes.more !== undefined && reply.codes.more === next) call.more = next;
    } else call.state = "declined";
    call.done();
    this.changed({ answered: call.ref });
  }

  // ---- the end

  async leave() {
    if (this.over || !this.member) return this.end("you left");
    const gesture = this.member.withdraw(this.agreement, "", now());
    this.view.receive(gesture, now());
    await this.#carry(gesture).catch(() => {}); // it says the end, so it leaves after it
    this.end("you left");
  }

  end(why) {
    if (this.over) return;
    this.over = true;
    clearTimeout(this.clock);
    this.running?.stop();
    for (const call of this.calls) {
      if (!call.state.startsWith("waiting")) continue;
      call.state = "ended";
      call.done?.();
    }
    this.person.tell(`\nEnded: ${why}.`);
    this.changed({ ended: why });
  }
}
