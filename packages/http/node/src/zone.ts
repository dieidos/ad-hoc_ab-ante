// The zone (A222), in TypeScript: the agreement, its signed gestures, and the judgement each member makes alone — and
// what a meeting computes without an exchange key. Written apart from the Rust crate, and held to the same file,
// `conformity/zone-vectors.txt`. Sealing, and every secret, stay in the browser module.
//
// Signatures are verified by WebCrypto's Ed25519. Where it is absent (a page outside a secure context), nothing is
// verified and nothing is read: `CryptoUnavailable`, without a fallback. The browser module does not need it.
//
// ⚠ An agreement whose host key is no point of the curve is read here, and refused by the Rust crate, which computes the
// curve. No gesture of such a key verifies: nothing it says ever stands.
import { type Link, type Message, type Solicitation } from "./index.ts";

export const ZONE_SPEC = "ad-hoc-ab-ante-zone/1";
const INTEGER_MAX = Number.MAX_SAFE_INTEGER;
const encoder = new TextEncoder();

/** Why something of a zone is refused: the names of the crate, for example `Malformed("role")`, `Lapsed("sender")`. */
export class ZoneRefused extends Error {
  readonly refusal: string;
  constructor(refusal: string) {
    super(refusal);
    this.refusal = refusal;
  }
}
const malformed = (what: string): ZoneRefused => new ZoneRefused(`Malformed("${what}")`);
const held = (yes: boolean, what: string): void => {
  if (!yes) throw malformed(what);
};

export type Nature = "person" | "program" | "any";
export type Kind = Message["kind"];
export type Pass = { from: string; to: string[]; kind: Kind; spaces: string[]; codes: string[]; mentions: Link[] };
export type Agreement = {
  spec: typeof ZONE_SPEC;
  zone: string;
  revision: number;
  follows: string | null;
  purpose: string;
  host: { key: string; exchange: string; role: string; successor: string | null };
  members: { role: string; places: number; nature: Nature; needed: boolean }[];
  spaces: string[];
  passes: Pass[];
  onward: string[];
  reads: "after" | "state" | { since: number };
  renewal: number;
  ends: { deadline: number; event: string | null; closed_by: "any" | "host" | "majority" };
  ends_without: string[];
  /** `until: null` means no end date, and the person sees it said so before their yes. */
  keeps: { what: string; by: string; use: string; until: number | null }[];
  clear: "nothing" | "codes" | "everything";
  /** Unwritten when a later meeting may not cite this agreement. */
  again?: true;
  /** The fingerprint of an agreement that is over, in a first revision. It proves nothing about who invites. */
  cites?: string;
};

type Common = {
  spec: typeof ZONE_SPEC;
  zone: string;
  revision: number;
  agreement: string;
  key: string;
  number: number;
};
export type Gesture = Common &
  (
    | { do: "propose" | "decline" | "close" }
    | {
        do: "accept";
        exchange: string;
        role: string;
        nature: "person" | "program";
        for: string | null;
        until: number;
      }
    | { do: "admit"; accept: string }
    | { do: "renew"; until: number; rights: string[] }
    | { do: "withdraw"; rights: string[] }
    | { do: "takeover"; address: string }
  );
export type SignedGesture = { gesture: Gesture; signature: string };

type Obj = Record<string, unknown>;
type Check = (v: unknown, what: string) => void;

const name = (v: unknown): v is string => typeof v === "string" && /^[A-Za-z0-9][\x21-\x7e]{0,63}$/.test(v);
const size = (s: string): number => encoder.encode(s).length;
/** Control characters, a surrogate alone, and what shows nothing or turns around what is shown. */
const HIDES =
  /[\p{Cc}\p{Surrogate}\u061c\u200b\u200e\u200f\u2028-\u202e\u2060-\u206f\ufeff\u{e0000}-\u{e007f}]/u;
const free = (v: unknown, longest = 256): v is string =>
  typeof v === "string" && v !== "" && !HIDES.test(v) && size(v) <= longest;
const hex = (v: unknown, bytes: number): v is string =>
  typeof v === "string" && v.length === bytes * 2 && /^[0-9a-f]*$/.test(v);
const whole = (v: unknown, least = 0, most = INTEGER_MAX): v is number =>
  typeof v === "number" && Number.isSafeInteger(v) && v >= least && v <= most;
const oneOf = (v: unknown, words: readonly string[]): boolean => typeof v === "string" && words.includes(v);

/** By code point, which is the order of the bytes in UTF-8; `<` alone compares UTF-16 units. */
function before(a: string, b: string): boolean {
  const [x, y] = [encoder.encode(a), encoder.encode(b)];
  for (let i = 0; i < x.length && i < y.length; i++) if (x[i] !== y[i]) return x[i]! < y[i]!;
  return x.length < y.length;
}
const ascending = (all: string[]): boolean => all.every((s, i) => i === 0 || before(all[i - 1]!, s));

/** The keys that prove nothing: every encoding of a point of small order, whatever its sign bit. */
const P = (1n << 255n) - 19n;
const Y8 = 0x05fc536d880238b13933c6d305acdfd5f098eff289f4c345b027b2c28f95e826n;
const WEAK_SIGNING = new Set([0n, 1n, P - 1n, P, P + 1n, Y8, P - Y8]);
const WEAK_EXCHANGE = new Set([
  0n,
  1n,
  P - 1n,
  P,
  P + 1n,
  0x00b8495f16056286fdb1329ceb8d09da6ac49ff1fae35616aeb8413b7c7aebe0n,
  0x57119fd0dd4e22d8868e1c58c45c44045bef839c55b1d0b1248c50a3bc959c5fn,
]);
const point = (key: string): bigint =>
  BigInt(`0x${key.match(/../g)!.reverse().join("")}`) & ((1n << 255n) - 1n);

function shaped(v: unknown, keys: string[], what: string): Obj {
  if (typeof v !== "object" || v === null || Array.isArray(v)) throw malformed(what);
  const own = Object.keys(v);
  held(own.length === keys.length && keys.every((k) => own.includes(k)), what);
  return v as Obj;
}

function each(o: Obj, k: string, one: Check): unknown[] {
  const all = o[k];
  if (!Array.isArray(all)) throw malformed(k);
  all.forEach((v) => one(v, k));
  return all;
}
function set(o: Obj, k: string, good: (v: unknown) => boolean): string[] {
  const all = each(o, k, (v) => held(good(v), k)) as string[];
  held(ascending(all), k);
  return all;
}

/** The value with its keys in the order of `keys`, so that `JSON.stringify` writes the one text there is. */
const order = (o: Obj, keys: string[]): Obj => Object.fromEntries(keys.map((k) => [k, o[k]]));

const TOP = [
  "spec", "zone", "revision", "follows", "purpose", "host", "members", "spaces", "passes", "onward", "reads",
  "renewal", "ends", "ends_without", "keeps", "clear",
];
/** Written only when they serve: an agreement without them keeps its bytes. */
const topOf = (o: object): string[] => [...TOP, ...["again", "cites"].filter((k) => Object.hasOwn(o, k))];
const HOST = ["key", "exchange", "role", "successor"];
const PLACE = ["role", "places", "nature", "needed"];
const PASS = ["from", "to", "kind", "spaces", "codes", "mentions"];
const ENDS = ["deadline", "event", "closed_by"];
const KEEP = ["what", "by", "use", "until"];
const KINDS = ["notice", "solicitation", "statement", "reply", "observation", "ask"];
const LINKS = ["answers", "supports", "contests", "verifies", "continues", "outcome_of"];

function agreementOf(v: unknown): Agreement {
  const o = shaped(v, typeof v === "object" && v !== null ? topOf(v) : TOP, "wire keys");
  if ("again" in o) held(o["again"] === true, "again");
  if ("cites" in o) held(hex(o["cites"], 32), "cites");
  held(o["spec"] === ZONE_SPEC, "spec");
  const host = shaped(o["host"], HOST, "host");
  held(hex(host["key"], 32), "key");
  held(hex(host["exchange"], 32), "exchange");
  held(name(host["role"]), "role");
  held(host["successor"] === null || name(host["successor"]), "successor");
  each(o, "members", (m) => {
    const p = shaped(m, PLACE, "members");
    held(name(p["role"]), "role");
    held(whole(p["places"], 0, 64), "places");
    held(oneOf(p["nature"], ["person", "program", "any"]), "nature");
    held(typeof p["needed"] === "boolean", "needed");
  });
  each(o, "passes", (m) => {
    const p = shaped(m, PASS, "passes");
    held(name(p["from"]), "from");
    set(p, "to", name);
    held(oneOf(p["kind"], KINDS), "kind");
    set(p, "spaces", (s) => free(s));
    set(p, "codes", name);
    each(p, "mentions", (l) => held(oneOf(l, LINKS), "mentions"));
  });
  const reads = o["reads"];
  if (reads !== "after" && reads !== "state")
    held(whole(shaped(reads, ["since"], "reads")["since"]), "since");
  const ends = shaped(o["ends"], ENDS, "ends");
  each(o, "keeps", (m) => {
    const k = shaped(m, KEEP, "keeps");
    held(free(k["what"]), "what");
    held(name(k["by"]), "by");
    held(free(k["use"]), "use");
    held(k["until"] === null || whole(k["until"]), "until");
  });
  held(hex(o["zone"], 16), "zone");
  held(whole(o["revision"]), "revision");
  held(o["follows"] === null || hex(o["follows"], 32), "follows");
  held(free(o["purpose"]), "purpose");
  set(o, "spaces", (s) => free(s));
  set(o, "onward", (s) => free(s));
  held(whole(o["renewal"], 0, 2_678_400), "renewal");
  held(whole(ends["deadline"]), "deadline");
  held(ends["event"] === null || free(ends["event"]), "event");
  held(oneOf(ends["closed_by"], ["any", "host", "majority"]), "closed_by");
  set(o, "ends_without", name);
  held(oneOf(o["clear"], ["nothing", "codes", "everything"]), "clear");
  const a = o as unknown as Agreement;
  coherent(a);
  return a;
}

function coherent(a: Agreement): void {
  const place = (role: string) => a.members.find((m) => m.role === role);
  const single = (role: string): boolean => place(role)?.places === 1;
  held(a.revision >= 1 && (a.revision === 1) === (a.follows === null), "revision");
  held(a.cites === undefined || a.revision === 1, "cites");
  held(!WEAK_SIGNING.has(point(a.host.key)), "key");
  held(!WEAK_EXCHANGE.has(point(a.host.exchange)), "exchange");
  held(
    a.members.length >= 1 && a.members.length <= 64 && ascending(a.members.map((m) => m.role)) &&
      a.members.every((m) => m.places >= 1),
    "members",
  );
  held(single(a.host.role), "role");
  held(a.host.successor === null || (single(a.host.successor) && a.host.successor !== a.host.role), "successor");
  held(a.spaces.length <= 64, "spaces");
  held(a.onward.length <= 64, "onward");
  held(a.renewal >= 1, "renewal");
  held(a.passes.length <= 64, "passes");
  const once = (all: unknown[]): boolean => new Set(all.map((v) => JSON.stringify(v))).size === all.length;
  for (const p of a.passes)
    held(
      place(p.from) !== undefined && p.to.length > 0 && p.to.every((r) => place(r)) && p.spaces.length > 0 &&
        p.spaces.every((s) => a.spaces.includes(s)) && p.codes.length <= 64 && ascending(p.mentions),
      "passes",
    );
  held(once(a.passes.map((p) => order(p, PASS))), "passes");
  held(a.ends_without.every((r) => place(r)), "ends_without");
  held(a.keeps.length <= 64 && a.keeps.every((k) => place(k.by)) && once(a.keeps.map((k) => order(k, KEEP))), "keeps");
}

function agreementWritten(a: Agreement): string {
  return JSON.stringify({
    ...order(a, topOf(a)),
    host: order(a.host, HOST),
    members: a.members.map((m) => order(m, PLACE)),
    passes: a.passes.map((p) => order(p, PASS)),
    ends: order(a.ends, ENDS),
    keeps: a.keeps.map((k) => order(k, KEEP)),
  });
}

function parse(text: string, longest: number): unknown {
  held(size(text) <= longest, "size");
  try {
    return JSON.parse(text);
  } catch {
    throw malformed("wire");
  }
}

/** Reads an agreement, strictly: one agreement has one text. */
export function agreementFromWire(text: string): Agreement {
  const a = agreementOf(parse(text, 32_000));
  held(agreementWritten(a) === text, "wire form");
  return a;
}

/** The agreement's one text. It refuses what its reader refuses. */
export function agreementToWire(a: Agreement): string {
  const text = agreementWritten(a);
  agreementFromWire(text);
  return text;
}

function subtle(): SubtleCrypto {
  const s = globalThis.crypto?.subtle;
  if (!s) throw new ZoneRefused("CryptoUnavailable");
  return s;
}

async function print(label: string, text: string): Promise<string> {
  const hash = await subtle().digest("SHA-256", encoder.encode(`${label}\n${text}`));
  return Array.from(new Uint8Array(hash), (b) => b.toString(16).padStart(2, "0")).join("");
}

/** The fingerprint two people compare. */
export const agreementFingerprint = async (a: Agreement): Promise<string> =>
  print("ad-hoc-ab-ante agreement v1", agreementToWire(a));

const BASE = ["spec", "do", "zone", "revision", "agreement", "key", "number"];
const MORE: Record<Gesture["do"], string[]> = {
  propose: [],
  accept: ["exchange", "role", "nature", "for", "until"],
  admit: ["accept"],
  decline: [],
  renew: ["until", "rights"],
  withdraw: ["rights"],
  close: [],
  takeover: ["address"],
};
const gestureWritten = (g: Gesture): string => JSON.stringify(order(g, [...BASE, ...MORE[g.do]]));

/** What names a gesture elsewhere. */
export const gestureFingerprint = async (g: Gesture): Promise<string> =>
  print("ad-hoc-ab-ante gesture v1", gestureWritten(g));

/** An address a device may go to: `https`; `http` only towards the machine itself. */
function address(v: unknown): boolean {
  if (typeof v !== "string" || v.length > 512 || !/^[\x21-\x5b\x5d-\x7e]+$/.test(v)) return false;
  const secure = /^https:\/\/([^/?#]+)/.exec(v);
  if (secure) return !secure[1]!.includes("@");
  const own = /^http:\/\/localhost(?::(\d+))?(?=[/?#]|$)/.exec(v);
  return own !== null && Number(own[1] ?? 80) <= 65_535;
}

function gestureOf(v: unknown): Gesture {
  const act = typeof v === "object" && v !== null ? (v as Obj)["do"] : undefined;
  if (typeof act !== "string" || !Object.hasOwn(MORE, act)) throw malformed("do");
  const o = shaped(v, [...BASE, ...MORE[act as Gesture["do"]]], "wire keys");
  held(o["spec"] === ZONE_SPEC, "spec");
  if (act === "accept") {
    held(hex(o["exchange"], 32) && !WEAK_EXCHANGE.has(point(o["exchange"])), "exchange");
    held(name(o["role"]), "role");
    held(oneOf(o["nature"], ["person", "program"]), "nature");
    held(o["for"] === null || free(o["for"], 128), "for");
  }
  if (act === "admit") held(hex(o["accept"], 32), "accept");
  if (act === "takeover") held(address(o["address"]), "address");
  if ("until" in o) held(whole(o["until"]), "until");
  if ("rights" in o)
    each(o, "rights", (r) => {
      const n = typeof r === "string" ? /^(?:send|receive):(0|[1-9]\d*)$/.exec(r) : null;
      held(n !== null && BigInt(n[1]!) < 1n << 64n, "rights");
    });
  held(hex(o["zone"], 16), "zone");
  held(whole(o["revision"], 1), "revision");
  held(hex(o["agreement"], 32), "agreement");
  held(hex(o["key"], 32), "key");
  held(whole(o["number"], 1), "number");
  return o as unknown as Gesture;
}

const bytes = (text: string): Uint8Array<ArrayBuffer> =>
  Uint8Array.from(text.match(/../g) ?? [], (b) => Number.parseInt(b, 16));

/** What `gestureFromWire` gave, and nothing else: a type says nothing of a signature once the program runs. */
const verified = new WeakSet<SignedGesture>();

function frozen<T extends object>(o: T): T {
  for (const v of Object.values(o)) if (typeof v === "object" && v !== null) frozen(v);
  return Object.freeze(o);
}

/** Reads a gesture, strictly, and verifies its signature. What it gives cannot be changed any more. */
export async function gestureFromWire(text: string): Promise<SignedGesture> {
  const o = shaped(parse(text, 8_192), ["gesture", "signature"], "wire keys");
  const gesture = gestureOf(o["gesture"]);
  const signature = o["signature"];
  if (!hex(signature, 64)) throw malformed("signature");
  held(!WEAK_SIGNING.has(point(gesture.key)), "key");
  const ordered = "rights" in gesture ? ascending(gesture.rights) : true;
  const signed = encoder.encode(`ad-hoc-ab-ante gesture ${gesture.do} v1\n${gestureWritten(gesture)}`);
  // One spelling is looked at first here: a text spelled otherwise says so, whatever its signature.
  held(ordered && gestureToWire({ gesture, signature }) === text, "wire form");
  let good = false;
  try {
    const key = await subtle().importKey("raw", bytes(gesture.key), "Ed25519", false, ["verify"]);
    good = await subtle().verify("Ed25519", key, bytes(signature), signed);
  } catch (e) {
    if (e instanceof ZoneRefused) throw e;
  }
  if (!good) throw new ZoneRefused("Unsigned");
  const read = frozen({ gesture, signature });
  verified.add(read);
  return read;
}

export const gestureToWire = (s: SignedGesture): string =>
  `{"gesture":${gestureWritten(s.gesture)},"signature":"${s.signature}"}`;

/** The rights a role holds under these terms, by the rank of each entry of `passes`. */
export function rightsOf(a: Agreement, role: string): string[] {
  const all = a.passes.flatMap((p, n) => [
    ...(p.from === role ? [`send:${n}`] : []),
    ...(p.to.includes(role) ? [`receive:${n}`] : []),
  ]);
  return all.sort((x, y) => (before(x, y) ? -1 : 1));
}

export type Seat = {
  key: string;
  exchange: string;
  role: string;
  until: number;
  rights: string[];
  left: boolean;
  stopped: boolean;
  number: number;
  order: [number, number, number];
};

/** Present is not the same as having rights: a host may send nothing and be there. */
export const present = (s: Seat, now: number): boolean => !s.left && !s.stopped && now < s.until;

type Accept = Extract<Gesture, { do: "accept" }>;
type Kept = { gesture: Gesture; print: string; at: number };
type Terms = {
  agreement: Agreement;
  print: string;
  stood: { at: number; leftOut: string[] } | null;
  taken: { key: string; at: number; address: string } | null;
};

/** A zone as one device knows it. The signatures it takes were verified by `gestureFromWire`. */
export class Zone {
  readonly #own: string;
  readonly #terms: Terms[];
  readonly #kept: Kept[] = [];
  /** The renewals no longer held, by key then by number. */
  readonly #seen = new Map<string, Map<number, string>>();
  readonly #stopped = new Set<string>();
  #closed = false;

  private constructor(first: Terms, own: string) {
    this.#terms = [first];
    this.#own = own;
  }

  /** The zone as judged by the device of `own`, its public signing key. While nothing stands, no later revision stands
   *  here without this key's yes. */
  static async of(first: Agreement, own: string): Promise<Zone> {
    held(first.revision === 1, "revision");
    held(hex(own, 32), "own");
    return new Zone({ agreement: first, print: await agreementFingerprint(first), stood: null, taken: null }, own);
  }

  async learn(agreement: Agreement): Promise<void> {
    const fingerprint = await agreementFingerprint(agreement);
    if (agreement.zone !== this.#terms[0]!.agreement.zone) throw new ZoneRefused("OtherZone");
    if (this.#find(fingerprint)) return;
    const former = this.#find(agreement.follows);
    if (!former) throw new ZoneRefused("UnknownTerms");
    held(agreement.revision > former.agreement.revision, "revision");
    const trusted = this.#trusted();
    const unsupported = this.#terms.filter((t, n) => n > 0 && !t.stood && !this.#supported(t.print, trusted)).length;
    if (this.#terms.length >= 256 || (unsupported >= 16 && !this.#supported(fingerprint, trusted)))
      throw new ZoneRefused("Full");
    this.#terms.push({ agreement, print: fingerprint, stood: null, taken: null });
  }

  /** Takes a gesture first received at `now`: `new`, or `known` when it was already there. Only what `gestureFromWire`
   *  gave is taken: anything else is `Unsigned`. */
  async receive(signed: SignedGesture, now: number): Promise<"new" | "known"> {
    if (!verified.has(signed)) throw new ZoneRefused("Unsigned");
    const { gesture } = signed;
    const fingerprint = await gestureFingerprint(gesture);
    if (gesture.zone !== this.#terms[0]!.agreement.zone) throw new ZoneRefused("OtherZone");
    const twin = this.#kept.find((k) => k.gesture.key === gesture.key && k.gesture.number === gesture.number);
    const known = twin?.print ?? this.#seen.get(gesture.key)?.get(gesture.number);
    if (known === fingerprint) return "known";
    const another = ({ gesture: g }: Kept): boolean =>
      gesture.do === "accept" && g.do === "accept" && g.key === gesture.key &&
      g.revision === gesture.revision && g.agreement !== gesture.agreement;
    if (known !== undefined || this.#kept.some(another)) {
      this.#stopped.add(gesture.key);
      this.settle(now);
      throw new ZoneRefused("TwoTexts");
    }
    if (!this.#hasRoom(gesture, fingerprint)) throw new ZoneRefused("Full");
    if (gesture.do === "takeover") this.#takeOver(gesture, now);
    this.#kept.push({ gesture, print: fingerprint, at: now });
    if (gesture.do === "renew") this.#forgetRenewed(gesture);
    this.settle(now);
    return "new";
  }

  /** The keys that have a place: this device's, the first host's, and every seat under terms that count. */
  #trusted(): Set<string> {
    const counted = this.#terms.filter((t, n) => n === 0 || t.stood);
    const seats = counted.flatMap((t) => this.#seats(t).map((s) => s.key));
    return new Set([this.#own, this.#terms[0]!.agreement.host.key, ...seats]);
  }

  #supported(fingerprint: string, trusted: Set<string>): boolean {
    return this.#kept.some(
      ({ gesture: g }) =>
        g.agreement === fingerprint && (g.do === "propose" || g.do === "accept") && trusted.has(g.key),
    );
  }

  /** Each key has its own room; those without a place share a small one. Nobody fills somebody else's. */
  #hasRoom(g: Gesture, fingerprint: string): boolean {
    const parting = g.do === "withdraw" || g.do === "close";
    const ofKey = this.#kept.filter((k) => k.gesture.key === g.key).length;
    if (ofKey >= (parting ? 256 : 248)) return false;
    if (this.#kept.length < 16) return true;
    const trusted = this.#trusted();
    const admitted =
      g.do === "accept" &&
      this.#kept.some((k) => k.gesture.do === "admit" && k.gesture.accept === fingerprint && trusted.has(k.gesture.key));
    if (admitted || trusted.has(g.key)) return parting || this.#kept.length < 4_096;
    const strangers = this.#kept.filter((k) => !trusted.has(k.gesture.key)).length;
    return ofKey < 16 && strangers < 256 && this.#kept.length < 4_096;
  }

  /** A renewal followed by another that gives no more adds nothing to the judgement. */
  #forgetRenewed(last: Gesture): void {
    const renewals = this.#kept.flatMap(({ gesture: g }) =>
      g.do === "renew" && g.key === last.key && g.agreement === last.agreement ? [g] : [],
    );
    const useless = renewals.filter((g) =>
      renewals.some((n) => n.number > g.number && n.rights.every((r) => g.rights.includes(r))),
    );
    if (useless.length === 0) return;
    const seen = this.#seen.get(last.key) ?? new Map<number, string>();
    this.#seen.set(last.key, seen);
    for (const g of useless) {
      const [gone] = this.#kept.splice(this.#kept.findIndex((k) => k.gesture === g), 1);
      seen.set(g.number, gone!.print);
    }
    const oldest = [...seen.keys()].sort((a, b) => a - b).slice(0, Math.max(0, seen.size - 64));
    for (const number of oldest) seen.delete(number);
  }

  #find(fingerprint: string | null): Terms | undefined {
    return this.#terms.find((t) => t.print === fingerprint);
  }

  #departed(key: string, after: number, until: number): boolean {
    return this.#kept.some(
      ({ gesture: g }) =>
        g.key === key && g.do === "withdraw" && g.rights.length === 0 && g.number > after && g.number < until,
    );
  }

  #seats(terms: Terms): Seat[] {
    const former = this.#find(terms.agreement.follows);
    const carried = former ? this.#seats(former) : [];
    const keys = new Set(this.#kept.filter((k) => k.gesture.do === "accept").map((k) => k.gesture.key));
    const seats = [...keys].flatMap((key) => this.#seat(terms, key, carried) ?? []);
    seats.sort((a, b) => a.order[0] - b.order[0] || a.order[1] - b.order[1] || a.order[2] - b.order[2]);
    const taken = new Map<string, number>();
    return seats.filter((s) => {
      if (s.left) return true;
      const count = (taken.get(s.role) ?? 0) + 1;
      taken.set(s.role, count);
      return count <= terms.agreement.members.find((m) => m.role === s.role)!.places;
    });
  }

  #seat(terms: Terms, key: string, carried: Seat[]): Seat | undefined {
    const accepts = this.#kept
      .filter((k) => k.gesture.key === key && k.gesture.do === "accept")
      .filter((k) => k.gesture.revision === terms.agreement.revision)
      .sort((a, b) => a.gesture.number - b.gesture.number);
    const seats = accepts
      .filter((k) => k.gesture.agreement === terms.print)
      .flatMap((kept) => {
        const order = this.#order(terms, kept, carried);
        return order ? [{ kept, order }] : [];
      });
    const chosen = seats.at(-1);
    if (!chosen) return undefined;
    const accept = chosen.kept.gesture as Accept;
    let rights = rightsOf(terms.agreement, accept.role);
    let last = { number: accept.number, until: accept.until, at: chosen.kept.at };
    for (const { gesture: g, at } of this.#kept) {
      if (g.key !== key || g.agreement !== terms.print || g.number <= accept.number) continue;
      if (g.do === "renew" || g.do === "withdraw") rights = rights.filter((r) => g.rights.includes(r));
      if (g.do === "renew" && g.number > last.number) last = { number: g.number, until: g.until, at };
    }
    return {
      key,
      exchange: accept.exchange,
      role: accept.role,
      until: Math.min(last.until, last.at + terms.agreement.renewal),
      rights,
      left: this.#departed(key, accept.number, Infinity),
      stopped: this.#stopped.has(key),
      number: accept.number,
      order: chosen.order,
    };
  }

  #order(terms: Terms, kept: Kept, carried: Seat[]): [number, number, number] | undefined {
    const accept = kept.gesture as Accept;
    const { host, members } = terms.agreement;
    const place = members.find((m) => m.role === accept.role);
    if (!place || (place.nature !== "any" && place.nature !== accept.nature)) return undefined;
    if (accept.key === host.key || accept.role === host.role) {
      const own = accept.key === host.key && accept.role === host.role && accept.exchange === host.exchange;
      return own ? [0, 0, 0] : undefined;
    }
    const rank = carried.findIndex(
      (s) =>
        s.key === accept.key && s.role === accept.role && s.exchange === accept.exchange &&
        s.number < accept.number && !this.#departed(s.key, s.number, accept.number),
    );
    if (rank >= 0) return [1, rank, 0];
    const { taken } = terms;
    const admits = this.#kept.flatMap(({ gesture: g, at }): [number, number, number][] => {
      if (g.do !== "admit" || g.accept !== kept.print || g.agreement !== terms.print) return [];
      if (taken && g.key === taken.key && at >= taken.at) return [[2, 1, g.number]];
      if (g.key === host.key && (!taken || at < taken.at)) return [[2, 0, g.number]];
      return [];
    });
    return admits.sort((a, b) => a[1] - b[1] || a[2] - b[2])[0];
  }

  #force(): Terms | undefined {
    return this.#terms
      .filter((t) => t.stood)
      .reduce<Terms | undefined>((a, t) => (a && a.agreement.revision >= t.agreement.revision ? a : t), undefined);
  }

  /** A later revision may replace the one in force if it follows it, or one of its ancestors. */
  #mayReplace(next: Terms, force: Terms): boolean {
    if (next.agreement.revision <= force.agreement.revision) return false;
    for (let t: Terms | undefined = force; t; t = this.#find(t.agreement.follows))
      if (next.agreement.follows === t.print) return true;
    return false;
  }

  /** Writes down what must not depend on the hour it is looked at. */
  settle(now: number): void {
    if (this.#closed) return;
    for (;;) {
      const force = this.#force();
      const next = this.#terms.find((t) => {
        if (t.stood || (force && !this.#mayReplace(t, force))) return false;
        const here = this.#seats(t).filter((s) => present(s, now));
        // While nothing stands, a later revision answers to the one it follows, and to this device's own yes.
        const before = force ?? this.#find(t.agreement.follows);
        const former = before ? this.#seats(before) : [];
        const own = force !== undefined || t.agreement.revision === 1 || here.some((s) => s.key === this.#own);
        return (
          own &&
          t.agreement.members.every((m) => !m.needed || here.some((s) => s.role === m.role)) &&
          former.every((s) => !present(s, now) || here.some((h) => h.key === s.key))
        );
      });
      if (!next) break;
      const seats = this.#seats(next);
      const leftOut = (force ? this.#seats(force) : []).filter((s) => !s.left && !seats.some((n) => n.key === s.key && !n.left));
      next.stood = { at: now, leftOut: leftOut.map((s) => s.key) };
    }
    const force = this.#force();
    if (force) this.#closed = this.#gone(force) || this.#agreedToClose(force);
  }

  #gone(terms: Terms): boolean {
    const seats = this.#seats(terms);
    return terms.agreement.ends_without.some((role) => {
      const here = seats.filter((s) => s.role === role);
      return here.length > 0 && here.every((s) => s.left);
    });
  }

  #agreedToClose(terms: Terms): boolean {
    // Said before leaving, it still counts, whichever of the two arrived first.
    const closes = (key: string, after = Infinity): boolean =>
      !this.#stopped.has(key) &&
      this.#kept.some(
        ({ gesture: g }) => g.key === key && g.do === "close" && !this.#departed(key, after, g.number),
      );
    const seats = this.#seats(terms);
    const members = seats.filter((s) => !s.left);
    const closers = members.filter((s) => closes(s.key, s.number)).length;
    switch (terms.agreement.ends.closed_by) {
      case "any":
        return seats.some((s) => closes(s.key, s.number));
      case "host":
        return closes(terms.taken?.key ?? terms.agreement.host.key);
      case "majority":
        return closers * 2 > members.length;
    }
  }

  #takeOver(g: Extract<Gesture, { do: "takeover" }>, now: number): void {
    const force = this.#force();
    if (!force) throw new ZoneRefused("NotStanding");
    const { host } = force.agreement;
    const here = this.#seats(force).filter((s) => present(s, now));
    const entitled = g.agreement === force.print && here.some((s) => s.key === g.key && s.role === host.successor);
    if (!entitled || force.taken || here.some((s) => s.key === host.key)) throw new ZoneRefused("NotYet");
    force.taken = { key: g.key, at: now, address: g.address };
  }

  /** The terms in force, or null while nothing stands. */
  inForce(): Agreement | null {
    return this.#force()?.agreement ?? null;
  }

  members(): Seat[] {
    return this.#seats(this.#force() ?? this.#terms[0]!);
  }

  leftOut(): string[] {
    return this.#force()?.stood?.leftOut ?? [];
  }

  host(): { key: string; address: string | null } {
    const terms = this.#force() ?? this.#terms[0]!;
    return { key: terms.taken?.key ?? terms.agreement.host.key, address: terms.taken?.address ?? null };
  }

  closed(now: number): "Deadline" | "Members" | "Role" | null {
    const terms = this.#force() ?? this.#terms[0]!;
    if (this.#closed) return this.#gone(terms) ? "Role" : "Members";
    return now >= terms.agreement.ends.deadline ? "Deadline" : null;
  }

  /** Whether the agreement allows it — one of three answers: the person's yes and the address stay the application's.
   *  A reply is judged in the space of the question it answers, which the application received in this zone. Throws
   *  the refusal. */
  allowed(sender: string, message: Message, answered: Solicitation | null, recipients: string[], now: number): void {
    const force = this.#force();
    if (!force) throw new ZoneRefused("NotStanding");
    if (this.closed(now)) throw new ZoneRefused("Closed");
    const here = this.members().filter((s) => present(s, now));
    const from = here.find((s) => s.key === sender);
    if (!from) throw new ZoneRefused('Lapsed("sender")');
    const to = recipients.map((r) => {
      const seat = here.find((s) => s.key === r);
      if (!seat) throw new ZoneRefused('Lapsed("recipient")');
      return seat;
    });
    if (to.length === 0) throw new ZoneRefused('NotAllowed("recipient")');
    let space: string;
    if (message.kind === "reply") {
      if (answered?.id !== message.solicitation) throw new ZoneRefused('NotAllowed("solicitation")');
      space = answered.space;
    } else space = message.space;
    const codes = "codes" in message ? Object.keys(message.codes) : [];
    const mentions = message.kind === "notice" ? [] : (message.builds_on ?? []);
    const fits = force.agreement.passes.flatMap((p, n) =>
      p.from === from.role && p.kind === message.kind && p.spaces.includes(space) &&
      codes.every((c) => p.codes.includes(c)) && mentions.every((m) => p.mentions.includes(m.as)) &&
      from.rights.includes(`send:${n}`)
        ? [n]
        : [],
    );
    const passes = (n: number): boolean => to.every((s) => s.rights.includes(`receive:${n}`));
    if (!fits.some(passes)) throw new ZoneRefused(`NotAllowed("${fits.length ? "recipient" : "passes"}")`);
  }
}

/** What the digits of a meeting vouch for: the zone, the terms and the four public keys. */
export const covered = async (a: Agreement, guestKey: string, guestExchange: string): Promise<string> =>
  [a.zone, await agreementFingerprint(a), a.host.key, a.host.exchange, guestKey, guestExchange].join("\n");

/** One side's commitment to its value. */
export const commitment = (k: string, side: "host" | "guest", value: string): Promise<string> =>
  print("ad-hoc-ab-ante meeting commit v1", `${k}\n${side}\n${value}`);

/** The six digits both screens show. */
export async function digits(k: string, hostValue: string, guestValue: string): Promise<string> {
  const hash = await print("ad-hoc-ab-ante meeting digits v1", `${k}\n${hostValue}\n${guestValue}`);
  return (BigInt(`0x${hash.slice(0, 16)}`) % 1_000_000n).toString().padStart(6, "0");
}

/** 32 bytes both sides have in common. Never a key. */
export const seed = (k: string, hostValue: string, guestValue: string): Promise<string> =>
  print("ad-hoc-ab-ante meeting seed v1", `${k}\n${hostValue}\n${guestValue}`);

