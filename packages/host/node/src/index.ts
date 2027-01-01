// What stands behind the door (`spec/18-hosting.md`): seats, queues, open questions, and what was already seen.
//
// It knows no web framework: give `Host.handle` the path, the headers and the raw body of a `POST`, and send back the
// status and the body it returns. It calls nobody, so it offers `pull` and held reads, and no `push`. It serves no TLS
// and counts nothing per network address: what stands in front of it does (H3, H15).
//
// Everything a call checks and changes is one transaction of a `Store`, and **a transaction never waits**: `record` and
// `allowed` answer at once, not with a promise. That is what keeps a seat from being taken twice (H1). Nothing is kept
// of a key, a ticket or an identifier but its fingerprint (A210).
//
// **Whoever reads the store can speak for every participant, and read what waits**: the attachments' secrets and the
// messages are in it as they are. Let its owner alone read it, and keep it out of backups and synchronised folders.
//
// One process at a time: a held read hears what this process receives, and not what another writes in the same file.
// The file is the one the Python and Rust hosts write: what one kept, another goes on with, once the first has stopped.

import { createHash, randomBytes, timingSafeEqual } from "node:crypto";
import {
  MESSAGE_MAX, Refused, TOLERANCE_S, checkExpected, fromWire, heldEvent, pageToWire, toWire, verify,
  type Half, type Message, type Solicitation,
} from "./http.ts";

/** A held read says it is alive more often than the shortest idle limit on its path. */
const KEEP_ALIVE_S = 15;
/** The most messages of one page: with the longest ones, a page stays under its bound. */
const PAGE_MESSAGES = 100;
/** What one participant may make the host keep. Beyond `RECEIVED_MAX` the oldest answer is forgotten, and nobody refused. */
const CALLS_MAX = 2_000, RECEIVED_MAX = 256, QUEUE_MAX = 1_000;
/** An invitation that ended is still known for a day, to say so to whoever shows its key. */
const ENDED_KNOWN_S = 86_400;
/** What a language of the three could not read back is never kept: a larger integer, or an answer nested deeper. */
const INTEGER_MAX = Number.MAX_SAFE_INTEGER, DEEPEST = 32;
const HALVES = ["ab_ante", "ad_hoc"] as const;

/** A refusal said by its name, to whoever has proven something: a valid ticket, or a genuine key. */
class Named extends Error {
  readonly status: number;
  constructor(status: number, code: string) {
    super(code);
    this.status = status;
  }
}

/** The store or the application did not answer: nothing was recorded, and nothing leaves (H8, H13). */
export class Unavailable extends Error {}

const refused = (): Refused => new Refused({ refusal: "Malformed", what: "call" });

// ── The store ───────────────────────────────────────────────────────────────────────────────────────────────────────

/** What a transaction reads and writes: keys are texts, values are JSON values. */
export interface Kept {
  get<T>(table: string, key: string): T | null;
  put(table: string, key: string, value: unknown): void;
  drop(table: string, key: string): void;
  /** The keys that begin with `start`, ascending, and their values. */
  all<T>(table: string, start?: string): [string, T][];
}

/** `open` runs `work` in a transaction that keeps everything or, when `work` throws, nothing. Opened again from inside, it
 *  goes on within the same one. A store that cannot answer throws `Unavailable`. */
export interface Store {
  open<T>(work: (kept: Kept) => T): T;
}

/** Keeps nothing across a stop. */
export class MemoryStore implements Store, Kept {
  #kept = new Map<string, Map<string, string>>();

  open<T>(work: (kept: Kept) => T): T {
    const before = new Map([...this.#kept].map(([table, rows]) => [table, new Map(rows)]));
    try {
      return work(this);
    } catch (e) {
      this.#kept = before;
      throw e;
    }
  }

  get<T>(table: string, key: string): T | null {
    const found = this.#kept.get(table)?.get(key);
    return found === undefined ? null : (JSON.parse(found) as T);
  }

  put(table: string, key: string, value: unknown): void {
    if (!this.#kept.has(table)) this.#kept.set(table, new Map());
    this.#kept.get(table)!.set(key, JSON.stringify(value));
  }

  drop(table: string, key: string): void {
    this.#kept.get(table)?.delete(key);
  }

  all<T>(table: string, start = ""): [string, T][] {
    const found = [...(this.#kept.get(table) ?? [])].filter(([key]) => key.startsWith(start));
    return found.sort(([a], [b]) => (a < b ? -1 : 1)).map(([key, value]) => [key, JSON.parse(value) as T]);
  }
}

// ── The rules ───────────────────────────────────────────────────────────────────────────────────────────────────────

type PerHalf = { ab_ante: number; ad_hoc: number };
type Invitation = { spaces: string[]; seats: number; many: boolean; until: number };
type Participant = { spaces: string[]; until: number; next: PerHalf; lost: PerHalf };
type Ticket = {
  invitation: string; participant: string; spaces: string[]; secret: string; until: number; since: number; used: boolean;
  tag: string; past: PerHalf;
};
type Question = { wire: string; until: number; closed: boolean };
type Waiting = { wire: string; until: number; question: string | null };
type Received = { same: string; answer: Answer; until: number; rank: number };

/** A JSON object, given back to whoever sent the message. */
export type Answer = Record<string, unknown>;
export type Headers = Readonly<Record<string, string | string[] | undefined>>;

/** A space covers itself and its own levels, never its look-alikes (H7). */
export const covers = (space: string, asked: string): boolean =>
  asked === space || asked.startsWith(`${space}.`) || asked.startsWith(`${space}:`);

/** The fingerprint of an identifier or a key (A210). Each part is preceded by its length. */
function print(...parts: string[]): string {
  const hash = createHash("sha256");
  for (const part of parts) {
    const said = Buffer.from(part);
    const length = Buffer.alloc(4);
    length.writeUInt32BE(said.length);
    hash.update(length).update(said);
  }
  return hash.digest("hex");
}

/** Whether two texts are the same, in a time that does not say where they differ. */
function same(a: string, b: string): boolean {
  const [x, y] = [Buffer.from(a), Buffer.from(b)];
  return x.length === y.length && timingSafeEqual(x, y);
}

const isObject = (v: unknown): v is Record<string, unknown> => typeof v === "object" && v !== null && !Array.isArray(v);
/** A text that UTF-8 can write: half of a surrogate pair is none, and Rust could not read the row that holds it. */
const isText = (v: unknown): v is string => typeof v === "string" && !/\p{Surrogate}/u.test(v);
const isWhole = (v: unknown, least: number): v is number => Number.isSafeInteger(v) && (v as number) >= least;

/** Whether the three languages read this JSON value back as it is. */
function fits(v: unknown, deep = 0): boolean {
  if (typeof v === "string") return isText(v);
  if (typeof v === "number") return !Number.isInteger(v) || Math.abs(v) <= INTEGER_MAX;
  if (typeof v !== "object" || v === null) return true;
  return deep < DEEPEST && Object.entries(v).every(([k, one]) => isText(k) && fits(one, deep + 1));
}

function objectOf(raw: string, ...keys: string[]): Record<string, unknown> {
  const said: unknown = JSON.parse(raw);
  if (!isObject(said) || Object.keys(said).length !== keys.length || !keys.every((k) => Object.hasOwn(said, k))) throw refused();
  return said;
}

const newParticipant = (spaces: string[], until: number): Participant =>
  ({ spaces, until, next: { ab_ante: 1, ad_hoc: 1 }, lost: { ab_ante: 0, ad_hoc: 0 } });

const rankOf = (name: string): number => Number(name.slice(name.lastIndexOf("/") + 1));

function forget(kept: Kept, participant: string): void {
  kept.drop("participants", participant);
  for (const table of ["queues", "questions", "received"]) {
    for (const [name] of kept.all(table, `${participant}/`)) kept.drop(table, name);
  }
}

function release(kept: Kept, name: string, ticket: Ticket): void {
  kept.drop("tickets", name);
  for (const [call] of kept.all("seen", `${name}/`)) kept.drop("seen", call);
  if (ticket.participant === name) forget(kept, name);
}

export type HostOptions = {
  /** The first part of the keys and of the tickets. */
  name: string;
  /** Keeps a reply (with its question), an ask or an observation, and gives a JSON object, or throws. Called inside the
   *  transaction. If the process stops between it and the end of the transaction the same message comes again:
   *  **recognise it by its `id`**. A promise is refused as no answer, and so is an answer the other languages could not read:
   *  an integer beyond 2^53 - 1, half a character, more than 32 levels. It may `publish` and `address`, and nothing else. */
  record(participant: string, message: Message, question: Solicitation | null): Answer;
  /** May this message still pass, at the instant it leaves or is received (H14)? If it throws, nothing passes (H13). A
   *  promise is refused as no answer. It asks nothing of the host: called from here, the host refuses. */
  allowed(participant: string, message: Message): boolean;
  /** How long a message, or the answer to one, is kept: a day unless given. */
  keepS?: number;
  /** After how long a seat nobody used is freed (H4). */
  unusedS?: number;
  /** Whether participants may send observations. */
  observations?: boolean;
  clock?: () => number;
  /** Told of a fault nobody foresaw. Whoever called is refused like any other, nothing is kept, and the host goes on. */
  onerror?: (fault: unknown) => void;
};

export class Host {
  readonly #store: Store;
  readonly #name: string;
  readonly #application: Pick<HostOptions, "record" | "allowed">;
  readonly #keepS: number;
  readonly #unusedS: number;
  readonly #observations: boolean;
  readonly #clock: () => number;
  readonly #onerror: (fault: unknown) => void;
  readonly #streams = new Map<string, object>();
  #count = 0;
  /** What the application is answering, inside the transaction. */
  #asking: "allowed" | "record" | null = null;
  #listening = new Set<() => void>();

  constructor(store: Store, options: HostOptions) {
    this.#store = store;
    this.#name = options.name;
    this.#application = options;
    this.#keepS = options.keepS ?? 86_400;
    this.#unusedS = options.unusedS ?? 60;
    this.#observations = options.observations ?? false;
    this.#clock = options.clock ?? (() => Date.now() / 1000);
    this.#onerror = options.onerror ?? (() => undefined);
    if (!isText(this.#name) || !isWhole(this.#keepS, 0) || !isWhole(this.#unusedS, 0)) throw new RangeError("options");
  }

  /** The hour, in whole seconds. A clock that gives none does not answer. */
  #now(): number {
    const now = Math.floor(this.#clock());
    if (!isWhole(now, 0)) throw new Unavailable("the clock did not answer");
    return now;
  }

  /** One transaction, for the application or for a call. From inside its own, the host refuses, but `publish` and `address`
   *  from `record`: what a seat or a right became there would be undone, or written over, by what follows. */
  #open<T>(work: (kept: Kept) => T, fromRecord = false): T {
    if (this.#asking !== null && !(fromRecord && this.#asking === "record")) throw new Unavailable("called from inside its own transaction");
    return this.#store.open(work);
  }

  // — What the application does —

  /** An invitation: its key, shown once, and the participant it is for.
   *
   *  One participant may hold several seats, one per tool they use: what they were asked, and what they answered, belongs
   *  to them and not to a ticket. With `many`, each seat is somebody else, known once it attaches. */
  invite(spaces: string[], given: { until: number; seats?: number; many?: boolean }): { key: string; participant: string } {
    const { until, seats = 1, many = false } = given;
    if (!Array.isArray(spaces) || spaces.length === 0 || !spaces.every(isText) || !isWhole(seats, 1) || !isWhole(until, this.#now() + 1)) throw new RangeError("invitation");
    const key = `${this.#name}/dk_${randomBytes(24).toString("hex")}`;
    const participant = print(key);
    this.#open((kept) => {
      kept.put("invitations", participant, { spaces, seats, many: many === true, until } satisfies Invitation);
      if (many !== true) kept.put("participants", participant, newParticipant(spaces, until));
    });
    return { key, participant };
  }

  /** Ends an invitation, everything it attached, and what waited. */
  revoke(participant: string): void {
    this.#open((kept) => {
      for (const [name, ticket] of kept.all<Ticket>("tickets")) {
        if (participant === ticket.invitation || participant === ticket.participant) release(kept, name, ticket);
      }
      forget(kept, participant);
      kept.drop("invitations", participant);
    });
    this.#tell();
  }

  participants(): string[] {
    return this.#open((kept) => kept.all("participants").map(([name]) => name));
  }

  /** A question to one participant. It waits for them, attached or not, until it is answered or lapses. */
  address(participant: string, question: Solicitation): void {
    const wire = toWire(question);
    this.#open((kept) => {
      const who = kept.get<Participant>("participants", participant);
      const place = `${participant}/${print(question.id)}`;
      if (who === null || question.expiry.deadline <= this.#now() || kept.get("questions", place) !== null) throw new RangeError("question");
      kept.put("questions", place, { wire, until: question.expiry.deadline, closed: false } satisfies Question);
      this.#queue(kept, participant, who, "ab_ante", wire, place);
    }, true);
    this.#tell();
  }

  /** A notice, or a statement, to everybody whose invitation covers its space, from now on. */
  publish(message: Message): void {
    if (message.kind !== "notice" && message.kind !== "statement") throw new RangeError("message");
    const wire = toWire(message);
    this.#open((kept) => {
      for (const [name, who] of kept.all<Participant>("participants")) {
        if (who.spaces.some((s) => covers(s, message.space))) {
          this.#queue(kept, name, who, message.kind === "notice" ? "ab_ante" : "ad_hoc", wire, null);
        }
      }
    }, true);
    this.#tell();
  }

  /** Erases what has ended. Called now and then: every reading judges by itself what has lapsed. */
  sweep(): void {
    this.#open((kept) => {
      const now = this.#now();
      for (const [name, ticket] of kept.all<Ticket>("tickets")) if (!this.#holds(ticket, now)) release(kept, name, ticket);
      for (const [name, who] of kept.all<Participant>("participants")) {
        if (now >= who.until) forget(kept, name);
        else this.#trim(kept, name, now);
      }
      for (const table of ["seen", "questions", "received"]) {
        for (const [name, one] of kept.all<{ until: number }>(table)) if (now >= one.until) kept.drop(table, name);
      }
      for (const [name, one] of kept.all<Invitation>("invitations")) if (now >= one.until + ENDED_KNOWN_S) kept.drop("invitations", name);
    });
  }

  // — The door —

  /** Answers one `POST`: the path under the base address, and the body as received. */
  async handle(path: string, headers: Headers, raw: string): Promise<{ status: number; body: string }> {
    const door = String(path).replace(/^\/+/, "");
    const { status, answer } = await this.#guarded(async () => {
      const said = lowered(headers);
      bounded(raw);
      if (door === "key/attach") return this.#open((kept) => this.#attach(kept, said, raw));
      if (door === "key/detach") return this.#open((kept) => this.#detach(kept, said, raw));
      if (!["read", "reply", "ask"].includes(door) && !(this.#observations && door === "observations")) throw refused();
      return this.#signed(said, raw, (kept, name, ticket, now) =>
        door === "read" ? this.#read(kept, raw, name, ticket, now)
          : door === "reply" ? this.#reply(kept, raw, ticket, now)
            : this.#incoming(kept, raw, ticket, door === "ask" ? "ask" : "observation"));
    });
    if (status === 200 && door !== "read") this.#tell();
    return { status, body: JSON.stringify(answer) };
  }

  /** A `read` kept open (`accept: text/event-stream`): 200 and the pieces to send as they come, each flushed; or a
   *  refusal's status and its body. Leave the loop, or call `return()` on `pieces`, when the reader has left. */
  async hold(headers: Headers, raw: string): Promise<{ status: 200; pieces: AsyncGenerator<string, void> } | { status: number; body: string }> {
    const { status, answer } = await this.#guarded(async () => {
      const said = lowered(headers);
      bounded(raw);
      return this.#signed(said, raw, (kept, name, ticket, now) => {
        const half = halfOf(objectOf(raw, "half")["half"]);
        const cursor = said.get("last-event-id") ?? null;
        this.#waiting(kept, ticket, half, cursor, now); // refused, or lapsed, before anything is answered
        return { name, half, cursor, now };
      });
    });
    if (status !== 200) return { status, body: JSON.stringify(answer) };
    const { name, half, cursor, now } = answer as { name: string; half: Half; cursor: string | null; now: number };
    const mine = {};
    this.#streams.set(name, mine); // one stream per ticket: this one takes the other's place (H6)
    this.#tell();
    return { status: 200, pieces: this.#events(name, mine, half, cursor, now + TOLERANCE_S) };
  }

  async *#events(name: string, mine: object, half: Half, cursor: string | null, end: number): AsyncGenerator<string, void> {
    try {
      for (;;) {
        const heard = this.#count; // read before the store: what comes meanwhile is news
        let piece = ": \n";
        let more = false;
        try {
          const next = this.#open((kept) => {
            // Asked again at every event and every line: a stream never outlives what admitted it (D24).
            const now = this.#now();
            const ticket = kept.get<Ticket>("tickets", name);
            if (now >= end || this.#streams.get(name) !== mine || !this.#holds(ticket, now)) return null;
            return { now, secret: ticket.secret, first: this.#waiting(kept, ticket, half, cursor, now)[0] };
          });
          if (next === null) return;
          if (next.first) {
            more = true;
            cursor = next.first.cursor;
            const message = next.first.message;
            const known = `msg_${print(name, message.kind, message.id).slice(0, 24)}`; // the same, written again
            piece = await heldEvent(Buffer.from(next.secret, "base64"), known, next.now, message, cursor);
          }
        } catch (e) {
          this.#unforeseen(e);
          return; // the next opening says why
        }
        yield piece;
        if (!more && this.#count === heard) await this.#news();
      }
    } finally {
      if (this.#streams.get(name) === mine) this.#streams.delete(name);
    }
  }

  /** Waits for something new, or for the time to say that the stream is alive. */
  #news(): Promise<void> {
    return new Promise((resolve) => {
      const done = (): void => {
        clearTimeout(timer);
        this.#listening.delete(done);
        resolve();
      };
      const timer = setTimeout(done, KEEP_ALIVE_S * 1000);
      this.#listening.add(done);
    });
  }

  #tell(): void {
    this.#count += 1;
    for (const wake of [...this.#listening]) wake();
  }

  async #guarded(call: () => Promise<unknown>): Promise<{ status: number; answer: unknown }> {
    try {
      return { status: 200, answer: await call() };
    } catch (e) {
      if (e instanceof Named) return { status: e.status, answer: { code: e.message } };
      if (e instanceof Unavailable) return { status: 503, answer: { code: "UNAVAILABLE" } };
      // One refusal, the same for every cause (A211), a fault of ours included: no call may stop the host.
      this.#unforeseen(e);
      return { status: 400, answer: { code: "ATTACHMENT_REFUSED" } };
    }
  }

  #unforeseen(e: unknown): void {
    if (e instanceof Refused || e instanceof SyntaxError || e instanceof Named || e instanceof Unavailable) return;
    try {
      this.#onerror(e);
    } catch {
      // Its own fault changes nothing for whoever called.
    }
  }

  /** Whatever the application throws, and a promise in place of an answer, is no answer. */
  #ask<T>(asking: "allowed" | "record", call: () => T): T {
    let said: T;
    this.#asking = asking;
    try {
      said = call();
    } catch (cause) {
      throw new Unavailable("the application did not answer", { cause });
    } finally {
      this.#asking = null;
    }
    if (typeof (said as { then?: unknown } | null)?.then === "function") {
      Promise.resolve(said).catch(() => undefined);
      throw new Unavailable("the application answered with a promise");
    }
    return said;
  }

  // — Seats —

  /** A ticket nobody has used within a short time lapses, and its seat with it (H4). */
  #holds(ticket: Ticket | null, now: number): ticket is Ticket {
    return ticket !== null && now < ticket.until && (ticket.used || now < ticket.since + this.#unusedS);
  }

  #attach(kept: Kept, headers: Map<string, string>, raw: string): Answer {
    const now = this.#now();
    const name = print(need(headers, "x-ab-ante-key"));
    const invitation = kept.get<Invitation>("invitations", name);
    if (invitation === null) throw refused();
    const said = objectOf(raw, "platform", "endpoint", "spaces", "ab_ante", "ad_hoc");
    if (now >= invitation.until) throw new Named(410, "INVITATION_ENDED");
    const asked = said["spaces"];
    if (!["webhook", "n8n", "zapier", "make"].includes(said["platform"] as string) || said["endpoint"] !== null
      || said["ab_ante"] !== "pull" || said["ad_hoc"] !== "pull" || !Array.isArray(asked) || !asked.every(isText)) throw refused();
    const spaces = asked.filter((s) => invitation.spaces.some((given) => covers(given, s)));
    if (spaces.length === 0) throw refused();
    // The seats are counted from the tickets that hold, in the transaction that adds one: none is taken twice (H1), and
    // none stays taken by nobody (H2).
    let taken = 0;
    for (const [n, t] of kept.all<Ticket>("tickets")) {
      if (t.invitation !== name) continue;
      if (this.#holds(t, now)) taken += 1;
      else release(kept, n, t);
    }
    if (taken >= invitation.seats) throw new Named(409, "SESSION_FULL");
    const attachment = `${this.#name}/${randomBytes(16).toString("hex")}`;
    const secret = randomBytes(32).toString("base64");
    const held = print(attachment);
    if (invitation.many) kept.put("participants", held, newParticipant(invitation.spaces, invitation.until));
    kept.put("tickets", held, {
      invitation: name, participant: invitation.many ? held : name, spaces, secret, until: invitation.until, since: now,
      used: false, tag: randomBytes(8).toString("hex"), past: { ab_ante: 0, ad_hoc: 0 },
    } satisfies Ticket);
    return { attachment, secret: `whsec_${secret}`, ...(this.#observations && { observe: "observations" }) };
  }

  #detach(kept: Kept, headers: Map<string, string>, raw: string): Answer {
    const said = objectOf(raw, "ticket")["ticket"];
    if (!isText(said)) throw refused();
    const name = print(`${this.#name}/${said}`);
    const ticket = kept.get<Ticket>("tickets", name);
    if (!this.#holds(ticket, this.#now()) || ticket.invitation !== print(need(headers, "x-ab-ante-key"))) throw refused();
    release(kept, name, ticket);
    return { detached: true };
  }

  /** A signed call, accepted once (H12): remembered for twice the tolerance, its time being good before and after.
   *
   *  The signature is checked outside the transaction, since that check waits. What it was checked against is read again
   *  inside, and nothing is awaited from there to the end. */
  async #signed<T>(headers: Map<string, string>, raw: string, then: (kept: Kept, name: string, ticket: Ticket, now: number) => T): Promise<T> {
    const name = print(need(headers, "x-ab-ante-attachment"));
    const before = this.#open((kept) => kept.get<Ticket>("tickets", name));
    if (!this.#holds(before, this.#now())) throw refused();
    const call = need(headers, "webhook-id");
    await verify(Buffer.from(before.secret, "base64"), call, need(headers, "webhook-timestamp"), need(headers, "webhook-signature"),
      raw, this.#now());
    return this.#open((kept) => {
      const now = this.#now();
      const ticket = kept.get<Ticket>("tickets", name);
      if (!this.#holds(ticket, now) || ticket.secret !== before.secret) throw refused();
      let calls = 0;
      for (const [known, seen] of kept.all<{ until: number }>("seen", `${name}/`)) {
        if (now >= seen.until) kept.drop("seen", known);
        else calls += 1;
      }
      const place = `${name}/${print(call)}`;
      if (kept.get("seen", place) !== null || calls >= CALLS_MAX) throw refused();
      kept.put("seen", place, { until: now + 2 * TOLERANCE_S });
      if (!ticket.used) {
        ticket.used = true;
        kept.put("tickets", name, ticket);
      }
      return then(kept, name, ticket, now);
    });
  }

  // — Queues —

  #queue(kept: Kept, participant: string, who: Participant, half: Half, wire: string, question: string | null): void {
    const rank = who.next[half];
    who.next[half] = rank + 1;
    kept.put("participants", participant, who);
    kept.put("queues", `${participant}/${half}/${String(rank).padStart(16, "0")}`,
      { wire, until: this.#now() + this.#keepS, question } satisfies Waiting);
    this.#trim(kept, participant, this.#now());
  }

  /** Drops what everybody read, and what the window no longer keeps: the second is a loss, and is said. */
  #trim(kept: Kept, participant: string, now: number): void {
    const who = kept.get<Participant>("participants", participant);
    if (who === null) throw refused();
    const tickets = kept.all<Ticket>("tickets").map(([, t]) => t).filter((t) => t.participant === participant && this.#holds(t, now));
    for (const half of HALVES) {
      const past = tickets.length === 0 ? 0 : Math.min(...tickets.map((t) => t.past[half]));
      const entries = kept.all<Waiting>("queues", `${participant}/${half}/`);
      entries.forEach(([name, entry], n) => {
        const rank = rankOf(name);
        let done = rank <= past;
        let lost = !done && (now >= entry.until || n < entries.length - QUEUE_MAX);
        if (entry.question !== null) {
          const question = kept.get<Question>("questions", entry.question);
          done = question === null || question.closed || now >= question.until; // it waits for its answer
          lost = false;
        }
        if (done || lost) kept.drop("queues", name);
        if (lost) who.lost[half] = Math.max(who.lost[half], rank);
      });
    }
    kept.put("participants", participant, who);
  }

  /** What follows a cursor. The cursor is this ticket's, and of no use to another. */
  #waiting(kept: Kept, ticket: Ticket, half: Half, cursor: string | null, now: number): { cursor: string; message: Message }[] {
    this.#trim(kept, ticket.participant, now);
    const who = kept.get<Participant>("participants", ticket.participant)!;
    const after = cursor === null ? 0 : rankAfter(ticket, cursor);
    if (cursor !== null && !(who.lost[half] <= after && after < who.next[half])) throw new Named(410, "READ_LAPSED");
    const out: { cursor: string; message: Message }[] = [];
    for (const [name, entry] of kept.all<Waiting>("queues", `${ticket.participant}/${half}/`)) {
      const rank = rankOf(name);
      if (rank <= after) continue;
      const message = fromWire(entry.wire);
      // Judged now, and not when it was queued (H14).
      if (ticket.spaces.some((s) => covers(s, (message as { space: string }).space))
        && this.#ask("allowed", () => this.#application.allowed(ticket.participant, message)) === true) {
        out.push({ cursor: `${ticket.tag}-${rank}`, message });
        if (out.length === PAGE_MESSAGES) break;
      }
    }
    return out;
  }

  #read(kept: Kept, raw: string, name: string, ticket: Ticket, now: number): Answer {
    const said = objectOf(raw, "half", "cursor");
    const half = halfOf(said["half"]);
    const cursor = said["cursor"];
    if (cursor !== null && !isText(cursor)) throw refused();
    const waiting = this.#waiting(kept, ticket, half, cursor, now);
    if (cursor !== null) { // coming back with it says that what came before was applied (H5)
      ticket.past[half] = Math.max(ticket.past[half], rankAfter(ticket, cursor));
      kept.put("tickets", name, ticket);
    }
    const oldest = kept.get<Participant>("participants", ticket.participant)!.lost[half];
    const last = waiting.at(-1)?.cursor ?? cursor ?? `${ticket.tag}-${oldest}`;
    return { page: pageToWire({ messages: waiting.map((w) => w.message), cursor: last }) };
  }

  // — What comes in —

  /** The answer given to the same message before, if any. It is known by its own `id`, within its participant (H9). */
  #known(kept: Kept, place: string, raw: string): Answer | null {
    const before = kept.get<Received>("received", place);
    if (before === null) return null;
    if (!same(before.same, print(raw))) throw refused();
    return before.answer;
  }

  #keep(kept: Kept, place: string, participant: string, message: Message, raw: string, question: Solicitation | null): Answer {
    if (this.#ask("allowed", () => this.#application.allowed(participant, message)) !== true) throw refused();
    const answer = this.#ask("record", () => {
      const given: unknown = this.#application.record(participant, message, question);
      if (typeof (given as { then?: unknown } | null)?.then === "function") return given as Answer; // refused by `#ask`
      const said: unknown = JSON.parse(JSON.stringify(given) ?? "null");
      if (!isObject(said) || !fits(said)) throw new TypeError("record gives a JSON object");
      return said;
    });
    const now = this.#now();
    const former = kept.all<Received>("received", `${participant}/`).sort(([, a], [, b]) => a.rank - b.rank);
    former.forEach(([name, one], n) => {
      if (now >= one.until || n <= former.length - RECEIVED_MAX) kept.drop("received", name);
    });
    kept.put("received", place, { same: print(raw), answer, until: now + this.#keepS, rank: (former.at(-1)?.[1].rank ?? 0) + 1 } satisfies Received);
    return answer;
  }

  #reply(kept: Kept, raw: string, ticket: Ticket, now: number): Answer {
    const reply = fromWire(raw);
    if (reply.kind !== "reply") throw refused();
    const { participant } = ticket;
    const place = `${participant}/${print(reply.kind, reply.id)}`;
    const before = this.#known(kept, place, raw);
    if (before !== null) return before;
    const name = `${participant}/${print(reply.solicitation)}`;
    const asked = kept.get<Question>("questions", name);
    if (asked === null) throw refused();
    const question = fromWire(asked.wire) as Solicitation;
    if (asked.closed || now >= asked.until || question.answer === null || !same(reply.answer, question.answer)) throw refused();
    checkExpected(reply, question);
    const answer = this.#keep(kept, place, participant, reply, raw, question);
    // After the record, in the same transaction (H8). Cancelling decides nothing (H10).
    if (reply.outcome !== "cancel") kept.put("questions", name, { ...asked, closed: true } satisfies Question);
    return answer;
  }

  #incoming(kept: Kept, raw: string, ticket: Ticket, kind: "ask" | "observation"): Answer {
    const message = fromWire(raw);
    if (message.kind !== kind || !ticket.spaces.some((s) => covers(s, message.space))) throw refused();
    const place = `${ticket.participant}/${print(message.kind, message.id)}`;
    return this.#known(kept, place, raw) ?? this.#keep(kept, place, ticket.participant, message, raw, null);
  }
}

function lowered(headers: Headers): Map<string, string> {
  return new Map(Object.entries(headers).filter((h): h is [string, string] => typeof h[1] === "string").map(([k, v]) => [k.toLowerCase(), v]));
}

function need(headers: Map<string, string>, name: string): string {
  const said = headers.get(name);
  if (said === undefined) throw refused();
  return said;
}

/** Looked at before anything is read. What stands in front should refuse it sooner, before receiving it all. */
function bounded(raw: string): void {
  if (typeof raw !== "string" || raw.length > MESSAGE_MAX || Buffer.byteLength(raw) > MESSAGE_MAX) throw refused();
}

function halfOf(said: unknown): Half {
  if (said !== "ab_ante" && said !== "ad_hoc") throw refused();
  return said;
}

/** The rank in a cursor of this ticket, or -1. */
function rankAfter(ticket: Ticket, cursor: string): number {
  const found = /^([0-9a-f]+)-([0-9]{1,16})$/.exec(cursor);
  return found !== null && found[1] === ticket.tag ? Number(found[2]) : -1;
}
