// ad hoc & ab ante: a private link between two programs, over any road that carries text.
//
//   const a = listen({ terms: ["chat"], send, confirm });    // a.invite: give it to the other side
//   const b = connect(invite, { send, confirm });            // terms(invite) says what it allows
//   a.subscribe("chat", (data) => …);  b.publish("chat", data);  a.close();
//   a.subscribe("sum", (list) => …, { answers: true });  await b.call("sum", [1, 2]);
//   const next = b.reversible();                           // over, and from the other end this time: next.invite
//
// `send(text)` takes a text to carry to the other side, in order, and throws if it cannot; give `receive(text)` what comes from it. `confirm(digits)` asks the person
// whether the other side reads the same six digits, and gives true or false.
// A road that was cut and carries again calls `back()`: what the other side did not read is given again.
import { agreement, clock, facts, factsOf, INVITE, invitation, read, waits } from "./agreed.js";
import { hex, randomBytes, utf8 } from "./module.js";
import { agreementCites, agreementFingerprint, Guest, Host, Refused, View } from "./protocol.js";
import { usedHere } from "./used.js";

export { long, short, terms } from "./agreed.js";
export { Broken, Refused } from "./protocol.js";
export { usedHere } from "./used.js";

const LETTER = 900; // how long a sealed text may take on the road
const MATTER = 2_048; // the longest text to seal, in bytes: all are filled up to it, so that no size says anything
const WAITING = 1_000; // the most texts that wait for the link to open
const MOST = Number.MAX_SAFE_INTEGER; // the greatest number the three languages read alike
const DEEP = 100; // the most levels, one inside the other
const PIECES = 64; // the most letters one message may take
const UNREAD = 12; // the most letters given to the road that the other side has not read yet
const MANY = 6; // the letters read after which the other side is told so
// In milliseconds:
const SOON = 2_000; // after the last letter read, the other side is told so
const EVERY = 1_000; // the least time between two service words, unless so many letters were read, and between two answers of the meeting given again
const TWICE = 5_000; // the least time before the same letter is given again, unless the road came back
const ASKS = [5_000, 10_000, 20_000, 40_000, 60_000]; // how long what is not read waits before the other side is asked, then asked again
const compact = JSON.stringify;

/** What came from outside, as an object, or a refusal: nothing is read in it before its shape is known. */
function shape(text) {
  let read;
  try {
    read = typeof text === "string" ? JSON.parse(text) : null;
  } catch {
    throw new Refused("Malformed");
  }
  if (read === null || typeof read !== "object" || Array.isArray(read)) throw new Refused("Malformed");
  return read;
}
/** What you give, as the three languages all read it, or a refusal: nothing is ever rounded on the way. */
function common(value, deep = 0) {
  if (typeof value === "number" && !(Math.abs(value) <= MOST)) throw new Refused("BadNumber");
  if (typeof value === "string" && /\p{Surrogate}/u.test(value)) throw new Refused("Malformed"); // half a character
  if (value === null || typeof value !== "object") return;
  if (deep === DEEP) throw new Refused("TooDeep");
  for (const [name, inside] of Object.entries(value)) {
    common(name);
    common(inside, deep + 1);
  }
}
/** As text. What is not a number would become `null` in silence. */
const written = (content) =>
  JSON.stringify(content, (_, v) => {
    if (typeof v === "number") common(v);
    return v;
  });
/** One of the four forms of a content, and nothing between two of them. A name that says nothing here is left aside. */
function formed(content) {
  const [call, reply, error] = ["call", "reply", "error"].map((k) => k in content);
  const wrong = (call && (reply || error || !isId(content.call))) || (reply && !isId(content.reply)) ||
    (error && (!reply || "data" in content || content.error !== true));
  if (wrong) throw new Refused("Malformed");
}
const counts = (n, least) => Number.isSafeInteger(n) && n >= least;
const named = (said, ...names) => Object.keys(said).length === names.length && names.every((name) => name in said);
const isPiece = (v) => Array.isArray(v) && v.length === 2 && v.every(Number.isSafeInteger) && v[0] >= 1 && v[0] <= v[1] && v[1] <= PIECES;
const isId = (v) => typeof v === "string" && /^[0-9a-f]{32}$/.test(v);

/** How many bytes too long a message is for one letter, whatever its number. Below zero, what is left. */
const beyond = (message) => utf8(compact({ no: MOST, heard: MOST, message })).length - MATTER;
/** Bytes as letters that cost nothing once inside a text, and back: one way to write each. */
const lettered = (bytes) => btoa(Array.from(bytes, (b) => String.fromCharCode(b)).join("")).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
function unlettered(text) {
  let bytes = null;
  if (/^[A-Za-z0-9_-]+$/.test(text) && text.length % 4 !== 1) bytes = Uint8Array.from(atob(text.replace(/-/g, "+").replace(/_/g, "/")), (c) => c.charCodeAt(0));
  if (!bytes || lettered(bytes) !== text) throw new Refused("Malformed");
  return bytes;
}

const here = usedHere();

/** Ends a link at its hour, though nobody uses it. The timer holds neither the link nor the program, and looks again at least every
 *  hour: a computer sleeps, and its clock may be set. */
function watch(link, until) {
  const held = new WeakRef(link);
  const look = () => {
    const left = until() * 1000 - Date.now();
    const wait = left > 0 ? Math.min(left + 20, 3_600_000) : 1_000;
    timer = setTimeout(() => {
      const link = held.deref();
      if (!link) return;
      try {
        if (link.state !== "closed") look();
      } catch (e) {
        link.onerror?.(e);
      }
    }, wait);
    timer.unref?.(); // a page has no such thing
  };
  let timer;
  look();
  return () => clearTimeout(timer);
}

class Link {
  /** The six digits to compare by voice, once known. */
  code = null;
  /** Without a `confirm` function: called with the six digits. Ask the person, then call `confirm(true)` or `confirm(false)`. */
  oncode = null;
  onopen = null;
  /** Called once it is over, with `ended`. */
  onclose = null;
  /** Why it is over: `left` (this side), `other` (the other side signed that it leaves), `hour` (the one both signed), `unopened` (the invitation ended
   *  first), `road` (the meeting could not go on, for a text did not leave) or `broken` (this side could not open, or go on). Null while it lives. */
  ended = null;
  /** What came and was refused, and what your own subscribed functions threw. The link goes on. Without it, both stay silent. */
  onerror = null;
  /** The other side, once open: `{ key, person }`. */
  peer = null;
  #send;
  #text;
  #side;
  #meeting;
  #used;
  #who = null; // the guest this host is comparing digits with
  #asking = null; // the letter whose answer waits for the store of used invitations
  #served = false; // the guest wrote there that this one is used
  #asked = false; // the six digits were shown
  #yes = false;
  #sure = false; // the guest said yes
  #member = null;
  #view = null;
  #over = false;
  #ask;
  #waiting = []; // said before it opens: the topic, what was said, and whom to tell if it cannot leave
  #steps = []; // to send before all the rest: the letters of the meeting, and the goodbye
  #out = []; // to send, in order: what you said, and whom to tell if the road fails
  #carrying = false;
  #said = 0; // the number of the last letter given to the road
  #heard = 0; // and of the last one read here, with all those before it
  // A road may be cut, and come back. What the other side may not have is kept until it says so, in memory only.
  #last = null; // the last letter of the meeting that left
  #opener = null; // the one that opens the other side, until something comes from there
  #met = null; // the text that opened this side: it may come again
  #shown = null; // the answer that unveils this side's value
  #echoes = []; // answers of the meeting to give again
  #echoAt = 0;
  #kept = []; // the letters given, that the other side has not read
  #from = 1; // nothing before this number will be given again
  #told = 0; // the last number the other side says it read
  #words = 0; // the number of the last service word given, and of the last one that came
  #wordsHeard = 0;
  #due = null; // a service word to give, and why
  #wordAt = 0; // not before
  #unsaid = 0; // letters read, that the other side does not know of
  #readAt = 0;
  #asks = 0;
  #askAt = 0;
  #wake;
  #part = null; // a long message that is coming
  #skip = false; // the rest of one that was lost
  #gone = false; // the other side left
  #until; // a link nobody opened ends too
  #unwatch;
  #topics = new Map();
  #calls = new Map();
  #given;
  #facts;
  #invited; // the invitation's own hour

  constructor(side, meeting, text, given, ends) {
    const { send, confirm, used = here } = given;
    if (typeof send !== "function") throw new TypeError("send: a function that carries a text to the other side");
    Object.defineProperty(this, "agreement", { value: text, enumerable: true });
    Object.defineProperty(this, "terms", { value: Object.freeze(JSON.parse(text).spaces), enumerable: true });
    [this.#side, this.#meeting, this.#text, this.#send] = [side, meeting, text, send];
    this.#used = used;
    this.#given = given;
    this.#facts = factsOf(text);
    this.#invited = ends;
    this.#ask = confirm;
    const at = { is: Math.min(clock() + INVITE, ends, JSON.parse(text).ends.deadline) }; // `ends`: the invitation's own hour, the same on both sides
    this.#until = at;
    this.#unwatch = watch(this, () => at.is);
  }

  /** `connecting`, `open` or `closed`. */
  get state() {
    if (!this.#over && (this.#member ? this.#view.holds().closed : clock() >= this.#until.is)) this.#end(!this.#member ? "unopened" : this.#gone ? "other" : "hour");
    return this.#over ? "closed" : this.#member ? "open" : "connecting";
  }

  /** Give it every text that comes from the other side. What is not right is refused, told to `onerror`, and changes nothing. */
  receive(text) {
    if (this.state === "closed") return;
    try {
      this.#do((failed) => {
        if (this.#member) return this.#hear(text);
        return this.#side === "host" ? this.#host(text, failed) : this.#guest(text, failed);
      });
    } catch (e) {
      this.#tell(e);
    }
  }

  #tell(e) {
    if (this.onerror) this.onerror(e);
    else if (!(e instanceof Refused)) throw e;
  }

  /** One step: first all of it here, then what it sends, then your functions. So a road may deliver at once, and call this link again
   *  meanwhile. What the road throws for this step is thrown here; when this step's text leaves later, `later` is told. */
  #do(step, later = (e) => this.#tell(e)) {
    let [now, own, then, wrong] = [true, null];
    try {
      then = step((e) => (now ? void (own ??= { e }) : later(e)));
    } catch (e) {
      wrong = { e }; // what is due leaves all the same
    }
    const other = this.#carry();
    now = false;
    if (wrong ?? own) throw (wrong ?? own).e;
    then?.();
    if (other) throw other.e;
  }

  /** Sends what may leave, in order, one at a time. A text that fails does not hold back the next ones. */
  #carry() {
    let thrown = null;
    if (this.#carrying) return thrown;
    this.#carrying = true;
    for (;;) {
      let [one, tried] = [null, 0];
      try {
        one = this.#next();
        if (!one) break;
        if (one.call && !one.no && this.#late(one.call)) continue;
        if (one.lost) throw one.lost.e;
        const text = one.text ?? (one.word ? this.#word() : this.#numbered(one));
        if (one.opens) this.#opener = one;
        else if (one.step && !one.tries) this.#last = one;
        tried = one.tries = (one.tries ?? 0) + 1;
        one.given = performance.now();
        const sent = this.#send(text);
        one.given = performance.now();
        // An `async` road is not waited for, but its failure is told like any other.
        if (typeof sent?.then === "function") Promise.resolve(sent).catch((e) => this.#failedLate(one, tried, e)).catch(() => {});
      } catch (e) {
        try {
          if (!one) throw e;
          this.#failed(one, tried, e);
        } catch (e) {
          thrown ??= { e };
        }
      }
    }
    this.#carrying = false;
    this.#arm();
    return thrown;
  }

  /** What leaves now: a step of the meeting, a service word, a letter to give again, then what you said. */
  #next() {
    if (this.state === "closed") this.#steps = this.#steps.filter(({ bye }) => bye); // the hour may have come while the road was busy
    if (this.state === "closed" || this.#steps.length) return this.#steps.shift();
    const now = performance.now();
    if (this.#echoes.length && now >= this.#echoAt) {
      this.#echoAt = now + EVERY;
      return this.#echoes.shift();
    }
    if (!this.#member) return null;
    const hour = clock();
    while (this.#kept.length && (this.#kept[0].lost || this.#kept[0].at + LETTER <= hour)) this.#from = this.#kept.shift().no + 1;
    if (this.#unsaid >= MANY || (this.#unsaid && now >= this.#readAt + SOON)) this.#owe();
    if (this.#kept.length && now >= this.#askAt) {
      this.#owe({ ask: true });
      this.#asks = Math.min(this.#asks + 1, ASKS.length - 1);
      this.#askAt = now + ASKS[this.#asks];
    }
    const again = this.#kept.find((kept) => kept.again);
    // Nothing new while one is to be given again: come too early, it would be given twice too, and so would the next ones, without end.
    const one = (this.#kept.length < UNREAD && !again) || this.#out[0]?.lost ? this.#out[0] : null;
    const only = this.#due && !Object.keys(this.#due).length; // a letter that leaves says as much
    if (this.#due && (now >= this.#wordAt || this.#unsaid >= MANY) && !(only && one?.message)) return { word: true };
    if (again && (again.again === "now" || now >= again.given + TWICE)) {
      again.again = null;
      return again;
    }
    return one && this.#out.shift();
  }

  /** A service word is to be given. It waits for its turn, and is never lost: it says what is so when it leaves. */
  #owe(why) {
    this.#due = { ...this.#due, ...why };
  }

  #word() {
    const { ask = false, far = false } = this.#due;
    [this.#due, this.#unsaid, this.#wordAt] = [null, 0, performance.now() + EVERY];
    return this.#seal({ back: ++this.#words, heard: this.#heard, from: this.#from, far, ask });
  }

  /** Seals a letter as it leaves, so that what was thrown away before leaves no hole in the numbers. Its time counts from when it was said. It is
   *  noted as given before the road has it: a road may bring back at once that it was read. */
  #numbered(one) {
    if (one.at + LETTER <= clock()) throw new Refused("NotSent"); // it waited too long: what it says may no longer be true
    const no = this.#said + 1;
    const text = this.#seal({ no, heard: this.#heard, message: one.message }, one.at);
    Object.assign(one, { no, text, message: null });
    this.#said = no;
    if (!this.#kept.length) this.#patient();
    this.#kept.push(one);
    this.#unsaid = 0;
    if (this.#due && !Object.keys(this.#due).length) this.#due = null;
    return text;
  }

  /** What is not read yet has its time again before the other side is asked. */
  #patient() {
    [this.#asks, this.#askAt] = [0, performance.now() + ASKS[0]];
  }

  /** The road did not carry a text. If it was given again since, or had been before, it may arrive: it stays. */
  #failed(one, tried, e) {
    if ((one.tries ?? 0) !== tried) return;
    if (tried > 1 || one.word) return void this.onerror?.(e);
    if (this.#last === one) this.#last = null;
    if (one.no) Object.assign(one, { lost: true, text: null, again: null }); // its number is closed by the next `from`
    if (one.whole) this.#out = this.#out.filter(({ whole }) => whole !== one.whole); // a piece that did not leave makes the next ones useless
    one.failed(e);
  }

  #failedLate(one, tried, e) {
    try {
      this.#failed(one, tried, e);
    } finally {
      this.#carry();
    }
  }

  /** Looks again when something will be due, though nothing comes and nobody speaks. The timer holds neither the link nor the program. */
  #arm() {
    clearTimeout(this.#wake);
    if (this.#over) return;
    const now = performance.now();
    const at = this.#echoes.length ? [this.#echoAt] : [];
    if (this.#due) at.push(this.#wordAt);
    if (this.#unsaid) at.push(this.#readAt + SOON);
    if (this.#kept.length) {
      at.push(this.#askAt, now + (this.#kept[0].at + LETTER) * 1000 - Date.now());
      const again = this.#kept.find((kept) => kept.again);
      if (again) at.push(again.given + TWICE);
    }
    if (!at.length) return;
    const held = new WeakRef(this);
    this.#wake = setTimeout(() => {
      const link = held.deref();
      try {
        link?.#do(() => {});
      } catch (e) {
        link.onerror?.(e);
      }
    }, Math.max(Math.min(...at) - now, 10));
    this.#wake.unref?.();
  }

  /** For your road: it was cut, and it carries again. What the other side may not have is given again, the same bytes, and the other side is
   *  asked where it is. Put the new connection in place first. Too soon, twice, or once it is over, it breaks nothing. */
  back() {
    this.#do(() => {
      if (this.state === "closed") return;
      const step = this.#member ? this.#opener : this.#last;
      if (step) this.#echo(step);
      if (!this.#member) return;
      for (const one of this.#kept) if (!one.lost) one.again = "now";
      this.#patient();
      this.#owe({ ask: true });
    });
  }

  /** The other side may not have a letter of the meeting: the same again. */
  #echo(one) {
    if (!this.#steps.includes(one) && !this.#echoes.includes(one)) this.#echoes.push(one);
  }

  /** Whether the time of a call is over just before it leaves: a program that was busy had no time to see its timer. */
  #late(id) {
    const asked = this.#calls.get(id);
    if (asked && performance.now() < asked.ends) return false;
    asked?.fail(new Refused("NotSent"));
    return true;
  }

  /** Takes back a call that was not given to the road yet. */
  #takeBack(id) {
    const before = this.#waiting.length + this.#out.length;
    this.#waiting = this.#waiting.filter(({ content }) => content.call !== id);
    this.#out = this.#out.filter(({ call }) => call !== id);
    return this.#waiting.length + this.#out.length < before;
  }

  /** The first text of who joins. If the road does not carry it, nobody will ever answer: the link ends, and says why. */
  static first(link, text) {
    if (link.state !== "connecting") return;
    const alone = (e) => {
      link.#end("road");
      link.onerror?.(e);
    };
    try {
      link.#do((failed) => void link.#steps.push({ step: true, text: text(), failed }), alone);
    } catch (e) {
      alone(e);
    }
  }

  /** The person compared the six digits by voice: the same, or not. */
  confirm(same) {
    if (this.code === null || this.#yes || this.#over) throw new Refused("NothingToConfirm");
    if (same !== true) return this.close();
    this.#yes = true;
    this.#do((failed) => {
      if (this.#side === "guest") return void this.#steps.push({ step: true, text: this.#meeting.confirm(true), failed });
      this.#meeting.confirm(this.#who, true);
      return this.#seat(failed);
    });
  }

  /** Whether a side speaks on a topic. */
  #speaks(side, topic) {
    return this.#facts.both.includes(topic) || this.#facts[side === "host" ? "fromHost" : "fromGuest"].includes(topic);
  }

  /** Sends to who subscribed on the other side. Before the link is open, it waits. */
  publish(topic, data) {
    this.#do((failed) => this.#say(topic, { data }, failed));
  }

  /** Asks the function subscribed to this topic on the other side, if it `answers`, and gives its answer.
   *  @param timeout milliseconds, from now. Past it, `NotSent`: it was not given to `send`, and never will be. Or `Timeout`: it was, and
   *  nobody knows whether the function ran */
  call(topic, data, { timeout = 30_000 } = {}) {
    return new Promise((resolve, reject) => {
      const id = hex(randomBytes(16));
      const fail = (e) => {
        clearTimeout(timer);
        if (this.#calls.delete(id)) reject(e);
      };
      const ends = performance.now() + timeout;
      const timer = setTimeout(() => fail(new Refused(this.#takeBack(id) ? "NotSent" : "Timeout")), timeout);
      this.#calls.set(id, { topic, resolve, reject, timer, ends, fail });
      try {
        this.#do((failed) => this.#say(topic, { call: id, data }, failed), fail);
      } catch (e) {
        fail(e);
      }
    });
  }

  /** What to do with what comes on a topic. Gives the function that undoes it.
   *  @param answers true: the other side may `call` it, and what it returns goes back to them. Without it, nothing does */
  subscribe(topic, fn, { answers = false } = {}) {
    if (!this.terms.includes(topic)) throw new Refused("UnknownTopic");
    if (typeof fn !== "function") throw new TypeError("subscribe: a function");
    if (!this.#speaks(this.#side === "host" ? "guest" : "host", topic) || (answers === true && !this.#facts.both.includes(topic))) throw new Refused("OneWay");
    const held = { fn, answers: answers === true };
    this.#topics.set(topic, held);
    return () => this.#topics.get(topic) === held && this.#topics.delete(topic);
  }

  /** Leaves. The link is over: what comes is no longer read, what was not given to `send` yet never is, and the module erases its keys. At the hour agreed, the link does so by itself. */
  close() {
    this.#leave("left");
  }

  #leave(why) {
    if (this.state === "closed") return;
    let [last, wrong] = [null, null];
    try {
      // If the letter that opens the other side is still here, it stays here, and there is nobody to say goodbye to.
      if (this.#member && !this.#steps.some((one) => one.opens && !one.tries)) last = this.#seal({ no: ++this.#said, gesture: this.#member.withdraw(this.#text) });
    } catch (e) {
      wrong = { e }; // no goodbye, but it ends all the same
    }
    try {
      this.#end(why);
    } finally {
      if (last) this.#do((failed) => void this.#steps.push({ text: last, failed, bye: true })); // whatever your `onclose` and your `onerror` threw
    }
    if (wrong) throw wrong.e;
  }

  /** Begins again once it is over, **from either side**: a new `listen` with the same terms and the same functions, so a new
   *  invitation, a new agreement, new keys, and six digits compared again. When both signed `reversible` and the link did open,
   *  the new terms cite the old ones. Give it what changes: `send`, `confirm`, or anything `listen` takes. */
  reversible(given = {}) {
    if (this.state !== "closed") throw new Refused("NotClosed");
    const { purpose, lasts, both, fromHost, fromGuest, keeps, people, again } = this.#facts;
    // Whoever begins again is the host: what was said of the guest is now said of the host, and the other way round.
    const same = this.#side === "host";
    const other = { host: "guest", guest: "host" };
    const next = listen({
      terms: both, fromHost: same ? fromHost : fromGuest, fromGuest: same ? fromGuest : fromHost, keeps: same ? keeps : keeps.map((k) => ({ ...k, by: other[k.by] })), people,
      purpose, lasts, reversible: again, ...(again && this.peer && { cites: this.agreement }), ...this.#given, ...given,
    });
    for (const [topic, { fn, answers }] of this.#topics) {
      if (!next.#speaks("guest", topic)) continue;
      next.subscribe(topic, fn, { answers: answers && next.#facts.both.includes(topic) });
    }
    for (const on of ["oncode", "onopen", "onclose", "onerror"]) next[on] = this[on];
    return next;
  }

  #end(why) {
    if (this.#over) return;
    this.#over = true;
    this.ended = why;
    this.#part = null;
    this.#unwatch();
    for (const held of [this.#meeting, this.#member, this.#view]) held?.forget();
    for (const { reject, timer } of this.#calls.values()) {
      clearTimeout(timer);
      reject(new Refused("Closed"));
    }
    this.#calls.clear();
    this.#waiting = [];
    clearTimeout(this.#wake);
    // What was not given to the road stays here, the letters of the meeting too, and nothing is given again.
    [this.#steps, this.#out, this.#kept, this.#echoes] = [[], [], [], []];
    this.#last = this.#opener = this.#met = this.#shown = this.#due = null;
    this.#arrived.clear();
    try {
      this.onclose?.(why);
    } catch (e) {
      this.onerror?.(e);
    }
  }

  #compare(digits) {
    if (this.#asked) return; // the same letter came again: a person is asked once
    this.#asked = true;
    this.code = digits;
    this.oncode?.(digits);
    if (!this.#ask) return;
    (async () => this.#ask(digits))()
      .catch((e) => void this.onerror?.(e)) // no answer is a no
      .then((same) => this.state === "connecting" && !this.#yes && this.confirm(same === true))
      .catch((e) => this.#tell(e));
  }

  #host(text, failed) {
    const who = shape(text).sender;
    if (typeof who !== "string") throw new Refused("Malformed");
    // One guest at a time: once digits are shown, they are those of this guest and of no other.
    if (this.#who !== null && who !== this.#who) throw new Refused("Taken");
    const arrived = this.#arrived.get(who);
    if (!arrived) {
      const welcome = { step: true, text: this.#meeting.arrive(text).envelope, failed };
      this.#arrived.set(who, { text, welcome });
      return void this.#steps.push(welcome);
    }
    if (arrived.text === text) return this.#echo(arrived.welcome);
    const step = this.#meeting.receive(text);
    if (step.next === "compare") {
      if (this.#who !== null) return this.#echo(this.#shown);
      this.#who = who;
      this.#echoes = [];
      this.#steps.push((this.#shown = { step: true, text: step.envelope, failed }));
      return () => this.#compare(step.digits);
    }
    if (step.next === "confirmed") {
      [this.#sure, this.#met, this.#last, this.#echoes] = [true, text, null, []];
      return this.#seat(failed);
    }
  }
  #arrived = new Map(); // who came: their first text, and its answer

  #seat(failed) {
    if (!this.#yes || !this.#sure) return;
    const seated = this.#meeting.seat(this.#who);
    const meeting = this.#meeting;
    this.#meeting = null;
    // Without this letter, the other side never opens: neither does this one.
    const alone = (e) => {
      this.#end("road");
      failed(e);
    };
    this.#steps.push({ step: true, text: seated.envelope, failed: alone, opens: true });
    return this.#open(() => meeting.member(seated.guest), seated);
  }

  #guest(text, failed) {
    // Until the store has answered, nothing is opened nor shown: the same letter has its answer coming, and any other is out of its turn.
    if (this.#asking !== null) {
      if (text === this.#asking) return;
      throw new Refused("Refused");
    }
    const step = this.#meeting.receive(text, { spent: this.#used.read(this.#invited) });
    if (step.next === "spend") {
      if (this.#served) return this.#echo(this.#shown); // the same letter again gets the same answer, and marks nothing more
      this.#asking = text;
      const unveils = (failed) => void this.#steps.push((this.#shown = { step: true, text: step.envelope, failed }));
      // Kept before the answer leaves, or it does not leave, and this link is of no more use.
      const kept = (sure) => {
        if (sure !== true) throw new Refused("Spent");
        [this.#asking, this.#served] = [null, true];
      };
      let sure;
      try {
        sure = this.#used.add(step.spent, this.#invited);
        if (typeof sure?.then !== "function") kept(sure);
      } catch (e) {
        return this.#broken(e);
      }
      if (typeof sure?.then !== "function") return unveils(failed);
      // The base of a page answers later.
      (async () => kept(await sure))()
        .then(() => this.#do(unveils), (e) => this.state !== "closed" && this.#broken(e))
        .catch((e) => this.#tell(e));
    } else if (step.next === "compare") {
      if (this.#asked) return this.#last && this.#echo(this.#last); // it does not have this side's yes, if there is one
      [this.#last, this.#echoes] = [null, []]; // it has what this side sent
      return () => this.#compare(step.digits);
    } else if (step.next === "seated") {
      const meeting = this.#meeting;
      this.#met = text;
      this.#meeting = null;
      return this.#open(() => meeting.member(), step);
    }
  }

  /** This side cannot go on. */
  #broken(e) {
    this.#end("broken");
    throw e;
  }

  #open(enter, seated) {
    try {
      const member = enter();
      const view = new View(this.#text, member.key());
      for (const k of ["admit", "guest", "host"]) view.receive(seated[k]);
      const other = view.holds().members.find((m) => m.key !== member.key());
      this.peer = Object.freeze({ key: other.key, person: other.nature === "person" });
      [this.#member, this.#view, this.#last, this.#echoes] = [member, view, null, []];
    } catch (e) {
      return this.#broken(e);
    }
    this.#until.is = JSON.parse(this.#text).ends.deadline;
    const waiting = this.#waiting;
    this.#waiting = [];
    for (const { topic, content, failed, at } of waiting) {
      try {
        this.#say(topic, content, failed, at);
      } catch (e) {
        this.#out.push({ lost: { e }, failed }); // told in its turn, and the next ones leave
      }
    }
    return () => this.state === "open" && this.onopen?.();
  }

  #seal(said, at = clock()) {
    return this.#member.seal(compact(said), at + LETTER);
  }

  #statement(topic, content, author = this.#side) {
    return compact({ spec: "ad-hoc-ab-ante-http/1", kind: "statement", id: hex(randomBytes(16)), session_id: this.#facts.zone, author, content, space: topic });
  }

  /** A content as the letters that carry it: one, or as many pieces as it takes, all full but the last. One piece
   *  may be enough for what a letter writes at length, such as many line ends. */
  #letters(topic, text) {
    const message = this.#statement(topic, text);
    if (beyond(message) <= 0) return [message];
    const [bytes, room] = [utf8(text), this.#room(topic, this.#side)];
    const over = bytes.length - PIECES * room;
    if (over > 0) throw Object.assign(new Refused("TooLong"), { over });
    const of = Math.ceil(bytes.length / room);
    return Array.from({ length: of }, (_, i) => this.#statement(topic, compact({ piece: [i + 1, of], text: lettered(bytes.subarray(i * room, (i + 1) * room)) })));
  }

  /** How many bytes of a long content one piece holds, on this topic and from this side: the same number for who reads it. */
  #room(topic, author) {
    return Math.floor(-beyond(this.#statement(topic, compact({ piece: [PIECES, PIECES], text: "" }), author)) / 4) * 3;
  }

  /** Puts it among what leaves, or among what waits for the link to open. `failed` is told if it cannot leave. `early`: when it was said, if it waited. */
  #say(topic, content, failed, early = null) {
    const state = this.state;
    if (state === "closed") throw new Refused("Closed");
    if (!this.terms.includes(topic)) throw new Refused("UnknownTopic");
    // An answer would go the other way: on a topic of one side only, nothing is asked.
    if (!this.#speaks(this.#side, topic) || ("call" in content && !this.#facts.both.includes(topic))) throw new Refused("OneWay");
    const text = written(content);
    const said = JSON.parse(text); // as it is now, whatever becomes of it
    common(said.data);
    const letters = this.#letters(topic, text);
    if (state === "connecting") {
      if (this.#waiting.reduce((n, one) => n + one.letters, letters.length) > WAITING) throw new Refused("Full");
      return void this.#waiting.push({ topic, content: said, failed, letters: letters.length, at: clock() });
    }
    if (this.#out.length + letters.length > WAITING && early === null) throw new Refused("Full"); // the road is slower than what is said
    for (const message of letters) this.#view.allowed(this.#member.key(), message, this.peer.key);
    const whole = letters.length > 1 && {}; // the pieces of one message
    for (const message of letters) this.#out.push({ message, at: early ?? clock(), failed, call: content.call, whole });
  }

  /** One text of the other side, once the link is open: a letter, or a service word. The number of a letter that comes in its turn counts as soon as it
   *  opens, whatever becomes of what it says. */
  #hear(text) {
    if (text === this.#met) {
      // The road brings again what opened this side. Here at a host, its guest may not have the answer.
      if (this.#opener) this.#echo(this.#opener), this.#again();
      return;
    }
    const said = shape(this.#member.hear(text));
    if ("back" in said) return this.#service(said);
    const { no } = said;
    const leaves = typeof said.gesture === "string" && named(said, "no", "gesture");
    const known = leaves || (typeof said.message === "string" && counts(said.heard, 0) && named(said, "no", "heard", "message"));
    if (no === undefined) {
      // A letter of the meeting opens too, when somebody sends it again: it is none of these.
      if (!["message", "gesture"].some((name) => typeof said[name] === "string" && named(said, name))) throw new Refused("Malformed");
      this.#leave("broken");
      throw new Refused("OtherVersion"); // it numbers nothing: what it lost would not be seen
    }
    if (!counts(no, 1)) throw new Refused("Malformed");
    this.#opener = null; // the other side is open
    if (no <= this.#heard) return this.#owe(); // it came again: the other side does not know that it was read
    const missing = no - this.#heard - 1;
    if (missing && !leaves) return this.#owe({ far: true }); // neither read nor counted: it will come again in its turn
    this.#unsaid += 1;
    this.#readAt = performance.now();
    return this.#upTo(no, missing, (part) => {
      if (!known || said.heard > this.#said) throw new Refused("Malformed");
      if (!leaves) this.#knows(said.heard);
      return this.#read(leaves ? "gesture" : "message", said, part);
    });
  }

  /** Everything is read up to this number, but so many letters that never will be: told first. */
  #upTo(no, missing, then) {
    this.#heard = no;
    const part = missing ? null : this.#part;
    if (this.#part || missing) this.#skip = true;
    this.#part = null;
    if (!missing) return then(part);
    return this.#first(Object.assign(new Refused("Lost"), { missing }), () => then(part));
  }

  /** A service word: where the other side is, and what it lacks. */
  #service(said) {
    const { back, heard, from, far, ask } = said;
    const known = named(said, "back", "heard", "from", "far", "ask") && counts(back, 1) && counts(heard, 0) && counts(from, 1) && [far, ask].every((v) => typeof v === "boolean");
    if (!known) throw new Refused("Malformed");
    this.#opener = null;
    if (back <= this.#wordsHeard) return;
    if (heard > this.#said) throw new Refused("Malformed"); // it cannot have read what was not given: nothing is forgotten here
    this.#wordsHeard = back;
    this.#knows(heard);
    if (far || ask) this.#again();
    if (ask) this.#owe();
    if (from > this.#heard + 1) return this.#upTo(from - 1, from - 1 - this.#heard, () => {});
  }

  /** The other side read everything up to this number. An older one says nothing. */
  #knows(heard) {
    if (heard > this.#told) {
      this.#told = heard;
      this.#kept = this.#kept.filter(({ no }) => no > heard);
      this.#patient();
    }
    if (this.#told < this.#from - 1) this.#owe({ from: true }); // it waits for what will not come
  }

  /** What is not read is to be given again, each letter once its time has passed. */
  #again() {
    for (const one of this.#kept) if (!one.lost) one.again ??= "soon";
  }

  /** Tells this first, and goes on whatever your `onerror` throws, if the link still lives. */
  #first(e, next) {
    let wrong = null;
    try {
      this.#tell(e);
    } catch (e) {
      wrong = { e };
    }
    const then = this.state === "closed" ? null : next();
    if (!wrong) return then;
    return () => {
      then?.();
      throw wrong.e;
    };
  }

  #read(name, said, part) {
    if (name === "gesture") {
      this.#view.receive(said.gesture);
      this.#gone = clock() < this.#until.is;
      return void this.state; // the other left: this one ends too
    }
    this.#view.allowed(this.peer.key, said.message, this.#member.key());
    const { space: topic, content: inside } = shape(said.message);
    const content = shape(inside);
    const piece = "piece" in content;
    if (piece && !isPiece(content.piece)) throw new Refused("Malformed");
    if (part && (!piece || content.piece[0] === 1)) return this.#first(new Refused("GivenUp"), () => this.#content(topic, content, null));
    return this.#content(topic, content, part);
  }

  #content(topic, content, part) {
    if ("piece" in content) {
      const all = this.#piece(topic, content, part);
      if (all === undefined) return;
      content = shape(all);
      if ("piece" in content) throw new Refused("Malformed");
    } else {
      this.#skip = false;
    }
    formed(content);
    if ("call" in content && !this.#facts.both.includes(topic)) throw new Refused("OneWay");
    let bad = null;
    try {
      common(content.data);
    } catch (e) {
      bad = e;
    }
    if ("reply" in content) {
      const asked = this.#calls.get(content.reply);
      if (!asked || asked.topic !== topic) throw new Refused("NotAsked");
      if (performance.now() >= asked.ends) {
        asked.fail(new Refused("Timeout")); // a program that was busy had no time to see its timer
        throw new Refused("NotAsked");
      }
      clearTimeout(asked.timer);
      this.#calls.delete(content.reply);
      if (content.error) return void asked.reject(new Refused("Failed"));
      return void (bad ? asked.reject(bad) : asked.resolve(content.data ?? null));
    }
    if (bad && content.call === undefined) throw bad;
    const held = this.#topics.get(topic);
    return () => void this.#run(held, topic, content, bad);
  }

  /** One piece of a long message. Gives the whole text once all came, and never a part of it. */
  #piece(topic, { piece, text, ...more }, part) {
    if (typeof text !== "string" || Object.keys(more).length) throw new Refused("Malformed");
    const [rank, of] = piece;
    if (rank === 1) {
      part = { topic, of, bytes: [] };
    } else if (!part && this.#skip) return; // what came before it was lost, and told
    if (!part || part.topic !== topic || part.of !== of || part.bytes.length !== rank - 1) throw new Refused("Malformed");
    this.#skip = true; // until all is there
    const bytes = unlettered(text);
    const room = this.#room(topic, this.#side === "host" ? "guest" : "host");
    if (rank < of ? bytes.length !== room : bytes.length > room) throw new Refused("Malformed");
    part.bytes.push(bytes);
    if (rank < of) return void (this.#part = part);
    this.#skip = false;
    const all = new Uint8Array(part.bytes.reduce((n, b) => n + b.length, 0));
    part.bytes.reduce((at, b) => (all.set(b, at), at + b.length), 0);
    let whole;
    try {
      whole = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(all);
    } catch {
      throw new Refused("Malformed");
    }
    if (beyond(this.#statement(topic, whole, this.#side === "host" ? "guest" : "host")) <= 0) throw new Refused("Malformed"); // one letter was enough
    return whole;
  }

  /** Runs a subscribed function. Its failure goes to `onerror` here; the other side learns that it failed, never why. */
  async #run(held, topic, { call, data = null }, bad) {
    const reply = (content) => this.state === "open" && this.#do((failed) => this.#say(topic, { reply: call, ...content }, failed));
    try {
      if (call === undefined) return void (await held?.fn(data));
      if (!held) throw new Refused("NoSubscriber");
      if (!held.answers) throw new Refused("AnswersNothing");
      if (bad) throw bad;
      reply({ data: (await held.fn(data)) ?? null });
    } catch (e) {
      try {
        if (call !== undefined) reply({ error: true });
      } catch {
        // nothing leaves any more: `onerror` learns the first reason
      }
      this.onerror?.(e);
    }
  }
}

/** Waits for one other side. Give it `invite`; compare the six digits by voice; then it is open.
 *  @param terms the topics on which something may pass, in both directions, and nothing else
 *  @param fromHost the topics on which only this side speaks: it publishes, and nobody calls  @param fromGuest those of the other side only
 *  @param lasts seconds, 31 days at most  @param enter how long the invitation waits, 60 to 900 seconds
 *  @param keeps what stays after the end, signed by both: `{ what, by, use, until }`, `by` being `"host"` or `"guest"`, and `until` an hour in seconds
 *  since 1970, not before the end, or null for no end date. Eight at most. It is a promise, not a proof
 *  @param person true only when a person speaks here, and not a program  @param people true: a person is asked for on both sides, this one included
 *  @param reversible true: once it is over, a later invitation may cite this agreement. `terms(invite)` says so to the other side
 *  @param cites the text of an agreement that is over (`link.agreement`) and allowed it. Whoever saw that agreement, or the
 *  invitation that carried it, can then tell that the two go together: say it to the person before they choose it */
export function listen({ terms: topics, fromHost, fromGuest, purpose = "Talk together.", lasts = 3600, enter, keeps, people, reversible = false, cites, ...given }) {
  const host = new Host();
  const now = clock();
  const known = facts({
    zone: host.zone, key: host.key(), exchange: host.exchange(), purpose, terms: topics, fromHost, fromGuest, lasts, ends: now + lasts, keeps, people,
    again: reversible === true, cites: cites && agreementFingerprint(cites),
  });
  if (known.people && given.person !== true) throw new Refused("PersonNeeded");
  const text = agreement(known);
  if (cites && !agreementCites(text, cites)) throw new Refused("NotCitable");
  const until = now + waits(enter, lasts);
  const invite = invitation(text, until);
  agreementFingerprint(text);
  const link = new Link("host", host, text, given, until);
  host.open(invite, now + lasts, { nature: given.person === true ? "person" : "program" });
  return Object.defineProperty(link, "invite", { value: invite, enumerable: true });
}

/** Joins who gave this invitation. Calling it is the yes to `terms(invite)`. An invitation serves once.
 *  @param person true only when a person speaks here  @param used where used invitations are kept, `{ read(until), add(line, until) }`: this program's
 *  memory unless given, `usedFolder` or `usedPage` to keep them beyond it. `add` looks for the line and keeps it in one go, and gives `true`, now or as a
 *  promise, when it was not there yet. Anything else, and the answer does not leave */
export function connect(invite, given = {}) {
  const { text, lasts, until, people } = read(invite);
  if (people && given.person !== true) throw new Refused("PersonNeeded");
  const nature = given.person === true ? "person" : "program";
  const guest = new Guest(invite, "guest", clock() + lasts, { nature, spent: (given.used ?? here).read(until) });
  const link = new Link("guest", guest, text, given, until);
  queueMicrotask(() => Link.first(link, () => guest.first()));
  return link;
}
