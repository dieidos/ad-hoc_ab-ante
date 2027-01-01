// The HTTP binding of ad hoc & ab ante, in TypeScript — the port of `crates/ad-hoc-ab-ante-http` (spec/12).
//
// Both halves, both directions: what was prepared for someone (ab ante: notice, solicitation) and what is situated
// (ad hoc: statement towards the receiver; reply, observation, ask from it). The same bytes as the crate, held by
// `conformity/http-vectors.txt`. No clock (`now` is given), no network, nothing kept: the caller carries.
//
// Written with erasable syntax only, so that Node runs it as is (`--experimental-strip-types`).
//
// A213 — one port, on WebCrypto (`crypto.subtle`), in Node and in a page in a secure context (HTTPS or `localhost`);
// outside one there is no WebCrypto and the port refuses by name (`CryptoUnavailable`), never by a JavaScript HMAC.
// No `node:` module here, so `sign` and `verify` are asynchronous. The bytes on the wire do not move: the signature vectors pass byte for byte. The
// destination guard, which needs `node:net`, is a relay's business: `destination.ts`.

export const SPEC = "ad-hoc-ab-ante-http/1";
export const TOLERANCE_S = 300;
/** A221 — the longest message, page and held event on the wire, in UTF-8 bytes. A message written again inside an
 *  event, where every quote and backslash doubles, still fits: what a pull serves, a held read serves. */
export const MESSAGE_MAX = 32_000;
export const PAGE_MAX = 4_194_304;
export const EVENT_MAX = 65_536;
/** A221 — the longest cursor a consumer may give. */
export const CURSOR_MAX = 256;

export type HttpRefusal =
  | { refusal: "Malformed"; what: string }
  | { refusal: "Unsigned" }
  | { refusal: "Stale" }
  | { refusal: "ReadLapsed" }
  | { refusal: "Unexpected" }
  | { refusal: "DestinationRefused" }
  /** N1 (Security, 13/12) — WebCrypto is absent (a page outside a secure context): nothing is signed nor verified,
   *  and there is no fallback. The port's own refusal, never on the wire. */
  | { refusal: "CryptoUnavailable" };

export class Refused extends Error {
  readonly reason: HttpRefusal;
  constructor(reason: HttpRefusal) {
    super("refusal" in reason && reason.refusal === "Malformed" ? `malformed ${reason.what}` : reason.refusal);
    this.reason = reason;
  }
}

const malformed = (what: string): Refused => new Refused({ refusal: "Malformed", what });

export type Half = "ab_ante" | "ad_hoc";
export type Origin = "dictated" | "generated";
export type Outcome = "accept" | "decline" | "cancel";
export type Lapse = "remind" | "escalate" | "proceed";
export type Recipient = { person: string } | { role: string };

/** A222 — how a message uses the one it mentions: a closed list. */
export type Link = "answers" | "supports" | "contests" | "verifies" | "continues" | "outcome_of";
/** A222 — one earlier message this one builds on: it carries no content and opens no right. `unchecked` says what was NOT
 *  checked, in its author's words: always there with `verifies`, and with no other link. */
export type Mention = { id: string; fingerprint: string; as: Link; unchecked?: string };
/** One thing a receipt names: a label, never a path, and the SHA-256 of its bytes, 64 lowercase hex. It carries none of
 *  them. That of a small file can be found by trying contents. */
export type Piece = { name: string; fingerprint: string };
/** What a result was measured on, how, and with what, ACCORDING TO ITS AUTHOR (chapter 17). It proves neither that the result
 *  is right nor that anything was measured: it lets somebody else do it again, on the same things. `how` is to be shown as its
 *  author's words, neither a finding of the protocol nor an instruction to an agent. Nothing looks for a program of `with`,
 *  nor runs it. */
export type Receipt = { of: Piece[]; how: string; with: Piece[] };
/** What the reader's own bytes say of a piece: these very bytes, others under that name, or none, and nothing was compared. */
export type Seen = "same" | "other" | "not_held";
/** What `checkReceipt` says, piece by piece, in the order of the receipt. It is not a verdict. */
export type Checked = { of: { name: string; seen: Seen }[]; with: { name: string; seen: Seen }[] };
/** A222 — what ties a message to others; each key absent when empty, and then absent on the wire. */
export type Thread = {
  /** 64 lowercase hex, drawn for this message alone. Without it the message cannot be mentioned. */
  salt?: string;
  builds_on?: Mention[];
};

export type Notice = { kind: "notice"; id: string; space: string; fingerprint: string };
export type Solicitation = Thread & {
  kind: "solicitation";
  id: string;
  space: string;
  recipient: Recipient;
  reason: string;
  expected: string[];
  /** A214 — the keys a reply may carry, each with its longest value in bytes (an integer ≥ 1); `{}` when none,
   *  and then absent on the wire. */
  codes: Record<string, number>;
  expiry: { deadline: number; lapse: Lapse };
  sentence: string | null;
  answer: string | null;
  follows: string | null;
};
export type Statement = Thread & {
  kind: "statement";
  id: string;
  session_id: string;
  author: string;
  content: string;
  space: string;
  /** What a result it gives was measured on; absent when there is none, and then absent on the wire. */
  receipt?: Receipt;
};
export type Reply = Thread & {
  kind: "reply";
  id: string;
  solicitation: string;
  answer: string;
  outcome: Outcome;
  expected: string | null;
  /** A214 — what the decision bears, under the keys and bounds the solicitation named; `{}` when none, and then
   *  absent on the wire (the reply of before, byte for byte). */
  codes: Record<string, string>;
  sentence: string | null;
  provenance: Origin;
};
export type Observation = Thread & {
  kind: "observation";
  id: string;
  space: string;
  codes: Record<string, string>;
  provenance: Origin;
};
export type Ask = Thread & {
  kind: "ask";
  id: string;
  space: string;
  request: string;
  /** A205 — the codes the consumer reads whose hand is raised by (a token or handle it gave), ascending keys. */
  codes: Record<string, string>;
  sentence: string | null;
};
export type Message = Notice | Solicitation | Statement | Reply | Observation | Ask;
export type Page = { messages: Message[]; cursor: string };

/** The half a message belongs to. */
export function half(m: Message): Half {
  return m.kind === "notice" || m.kind === "solicitation" ? "ab_ante" : "ad_hoc";
}

/** True for what comes from the receiver. */
export function comesIn(m: Message): boolean {
  return m.kind === "reply" || m.kind === "observation" || m.kind === "ask";
}

/** A string on the wire. Half of a surrogate pair is no text in UTF-8: refused, never escaped (A221). */
const js = (s: string): string => {
  if (typeof s !== "string" || /\p{Surrogate}/u.test(s)) throw malformed("wire form");
  return JSON.stringify(s);
};
const opt = (s: string | null): string => (s === null ? "null" : js(s));
/** An object on the wire, keys ascending (A205, A214); each value written by `value`. */
const ascending = <T>(o: Record<string, T>, value: (v: T) => string): string =>
  Object.keys(o)
    .sort()
    .map((k) => `${js(k)}:${value(o[k] as T)}`)
    .join(",");
/** A218 — one rule for the keys of every `codes`, checked before anything is written: a key the rule refuses is
 *  `Malformed("codes")`, never sent. */
const keysHeld = <T>(o: Record<string, T>): Record<string, T> => {
  if (!Object.keys(o).every((k) => CODE_KEY.test(k))) throw malformed("codes");
  return o;
};
/** A214 — `"codes":{…},` when there are codes, nothing when there are none. */
const codesIfAny = <T>(o: Record<string, T>, value: (v: T) => string): string =>
  Object.keys(keysHeld(o)).length === 0 ? "" : `"codes":{${ascending(o, value)}},`;

/** The message on the wire: one JSON object, keys in a fixed order — the crate's bytes. It refuses what its own reader
 *  refuses, by the same name, and writes nothing (A221): it reads back what it is about to give. */
export function toWire(m: Message): string {
  const text = written(m);
  fromWire(text);
  return text;
}

/** What a mention of this message carries (A222): SHA-256 of a label and of the message as written without its `answer`
 *  and its `recipient`, the two fields that differ from one recipient to another. */
export async function fingerprint(m: Message): Promise<string> {
  toWire(m);
  if (m.kind === "notice" || m.salt === undefined) throw malformed("salt");
  return sha256(encoder.encode(`ad-hoc-ab-ante message v1\n${written(m, true)}`));
}

async function sha256(bytes: Uint8Array): Promise<string> {
  const subtle = globalThis.crypto?.subtle;
  if (!subtle) throw new Refused({ refusal: "CryptoUnavailable" });
  const hash = await subtle.digest("SHA-256", bytes as Uint8Array<ArrayBuffer>);
  return Array.from(new Uint8Array(hash), (b) => b.toString(16).padStart(2, "0")).join("");
}

/** The piece these bytes are. */
export async function pieceOf(name: string, bytes: Uint8Array): Promise<Piece> {
  return { name, fingerprint: await sha256(bytes) };
}

/** Compares each piece with the bytes the application gives under its name. It opens nothing and runs nothing. Doing the
 *  measure again, then saying `verifies` or `contests`, belongs to the application. */
export async function checkReceipt(receipt: Receipt, held: ReadonlyMap<string, Uint8Array>): Promise<Checked> {
  const look = (pieces: Piece[]): Promise<{ name: string; seen: Seen }[]> =>
    Promise.all(
      pieces.map(async ({ name, fingerprint: print }) => {
        const bytes = held.get(name);
        if (bytes === undefined) return { name, seen: "not_held" };
        return { name, seen: (await sha256(bytes)) === print ? "same" : "other" };
      }),
    );
  return { of: await look(receipt.of), with: await look(receipt.with) };
}

/** Whether `m` is the message mentioned: the same id, and the same content for all who received it. */
export async function mentionHolds(mention: Mention, m: Message): Promise<boolean> {
  if (m.id !== mention.id || m.kind === "notice" || m.salt === undefined) return false;
  return (await fingerprint(m)) === mention.fingerprint;
}

/** The two last keys of a message, each absent when empty (A222). */
function threadWire(t: Thread): string {
  const salt = t.salt === undefined ? "" : `,"salt":${js(t.salt)}`;
  if (t.builds_on === undefined || t.builds_on.length === 0) return salt;
  const mentions = t.builds_on.map((b) => {
    const unchecked = b.unchecked === undefined ? "" : `,"unchecked":${js(b.unchecked)}`;
    return `{"id":${js(b.id)},"fingerprint":${js(b.fingerprint)},"as":${js(b.as)}${unchecked}}`;
  });
  return `${salt},"builds_on":[${mentions.join(",")}]`;
}

function receiptWire(r: Receipt | undefined): string {
  if (r === undefined) return "";
  const list = (pieces: Piece[]): string =>
    pieces.map((p) => `{"name":${js(p.name)},"fingerprint":${js(p.fingerprint)}}`).join(",");
  return `,"receipt":{"of":[${list(r.of)}],"how":${js(r.how)},"with":[${list(r.with)}]}`;
}

function written(m: Message, shared = false): string {
  const head = `{"spec":"${SPEC}","kind":"${m.kind}","id":${js(m.id)}`;
  switch (m.kind) {
    case "notice":
      return `${head},"space":${js(m.space)},"fingerprint":${js(m.fingerprint)}}`;
    case "solicitation": {
      const [who, name] = "person" in m.recipient ? ["person", m.recipient.person] : ["role", m.recipient.role];
      return (
        `${head},"space":${js(m.space)}${shared ? "" : `,"recipient":{"${who}":${js(name)}}`},"reason":${js(m.reason)},` +
        `"expected":[${m.expected.map(js).join(",")}],${codesIfAny(m.codes, String)}` +
        `"expiry":{"deadline":${m.expiry.deadline},"lapse":"${m.expiry.lapse}"},` +
        `"sentence":${opt(m.sentence)}${shared ? "" : `,"answer":${opt(m.answer)}`},"follows":${opt(m.follows)}${threadWire(m)}}`
      );
    }
    case "statement":
      return (
        `${head},"session_id":${js(m.session_id)},"author":${js(m.author)},` +
        `"content":${js(m.content)},"space":${js(m.space)}${receiptWire(m.receipt)}${threadWire(m)}}`
      );
    case "reply":
      return (
        `${head},"solicitation":${js(m.solicitation)}${shared ? "" : `,"answer":${js(m.answer)}`},"outcome":"${m.outcome}",` +
        `"expected":${opt(m.expected)},${codesIfAny(m.codes, js)}"sentence":${opt(m.sentence)},` +
        `"provenance":"${m.provenance}"${threadWire(m)}}`
      );
    case "observation": {
      const codes = ascending(keysHeld(m.codes), js);
      return `${head},"space":${js(m.space)},"codes":{${codes}},"provenance":"${m.provenance}"${threadWire(m)}}`;
    }
    case "ask": {
      const codes = ascending(keysHeld(m.codes), js);
      return (
        `${head},"space":${js(m.space)},"request":${js(m.request)},"codes":{${codes}},` +
        `"sentence":${opt(m.sentence)},"provenance":"dictated"${threadWire(m)}}`
      );
    }
  }
}

type Obj = Record<string, unknown>;

function keys(v: unknown, wanted: string[], optional: string[] = []): Obj {
  if (typeof v !== "object" || v === null || Array.isArray(v)) throw malformed("wire");
  const o = v as Obj;
  const ks = Object.keys(o);
  const all = [...wanted, ...optional.filter((k) => ks.includes(k))];
  if (ks.length !== all.length || !all.every((k) => ks.includes(k))) throw malformed("wire keys");
  if (o["spec"] !== SPEC) throw malformed("spec");
  return o;
}

function str(o: Obj, k: string): string {
  const s = o[k];
  if (typeof s !== "string" || s === "") throw malformed(k);
  return s;
}

function nullable(o: Obj, k: string): string | null {
  const s = o[k];
  if (s === null) return null;
  if (typeof s !== "string" || s === "") throw malformed(k);
  return s;
}

function origin(o: Obj): Origin {
  const p = o["provenance"];
  if (p === "dictated" || p === "generated") return p;
  throw malformed("provenance");
}

const KEYS: Record<Message["kind"], string[]> = {
  notice: ["spec", "kind", "id", "space", "fingerprint"],
  solicitation: ["spec", "kind", "id", "space", "recipient", "reason", "expected", "expiry", "sentence", "answer", "follows"],
  statement: ["spec", "kind", "id", "session_id", "author", "content", "space"],
  reply: ["spec", "kind", "id", "solicitation", "answer", "outcome", "expected", "sentence", "provenance"],
  observation: ["spec", "kind", "id", "space", "codes", "provenance"],
  ask: ["spec", "kind", "id", "space", "request", "codes", "sentence", "provenance"],
};
/** A214 — the keys a kind may carry or leave out: `codes` is absent when empty. */
const OPTIONAL: Partial<Record<Message["kind"], string[]>> = {
  solicitation: ["codes", "salt", "builds_on"],
  statement: ["receipt", "salt", "builds_on"],
  reply: ["codes", "salt", "builds_on"],
  observation: ["salt", "builds_on"],
  ask: ["salt", "builds_on"],
};

/** A222 — the most mentions one message carries. */
export const MENTIONS_MAX = 16;
const LINKS: readonly unknown[] = ["answers", "supports", "contests", "verifies", "continues", "outcome_of"];
const HEX32 = /^[0-9a-f]{64}$/;
/** The most pieces in each list of a receipt; the longest name of one, and the longest sentence of `how` and of `unchecked`,
 *  in UTF-8 bytes. */
export const PIECES_MAX = 16;
export const NAME_MAX = 128;
export const SENTENCE_MAX = 512;
/** What would hide something from whoever reads: a control, a line break, a mark that turns the direction of writing or leaves
 *  no trace. Two joiners, U+200C and U+200D, are not there: some scripts need them. */
const HIDING =
  /[\u0000-\u001f\u007f-\u009f\u00ad\u034f\u061c\u115f-\u1160\u17b4-\u17b5\u180b-\u180f\u200b\u200e-\u200f\u2028-\u202e\u2060-\u206f\u2800\u3164\ufe00-\ufe0f\ufeff\uffa0\ufff0-\ufffb\u{1bca0}-\u{1bca3}\u{1d173}-\u{1d17a}\u{e0000}-\u{e0fff}]/u;
const plain = (v: unknown, longest: number): v is string =>
  typeof v === "string" && v !== "" && v.length <= longest && size(v) <= longest && !HIDING.test(v);

function receiptOf(o: Obj): Receipt {
  const r = o["receipt"];
  if (typeof r !== "object" || r === null || Object.keys(r).length !== 3) throw malformed("receipt");
  const names = new Set<string>();
  const list = (pieces: unknown): Piece[] => {
    if (!Array.isArray(pieces) || pieces.length < 1 || pieces.length > PIECES_MAX) throw malformed("receipt");
    return pieces.map((p: unknown) => {
      if (typeof p !== "object" || p === null || Object.keys(p).length !== 2) throw malformed("receipt");
      const { name, fingerprint: print } = p as Obj;
      if (!plain(name, NAME_MAX) || /[/\\:]|^\.\.?$/.test(name) || names.has(name)) throw malformed("receipt");
      if (typeof print !== "string" || !HEX32.test(print)) throw malformed("receipt");
      names.add(name);
      return { name, fingerprint: print };
    });
  };
  const said = r as Obj;
  const [of, how, by] = [list(said["of"]), said["how"], list(said["with"])];
  if (!plain(how, SENTENCE_MAX)) throw malformed("receipt");
  return { of, how, with: by };
}

function threadOf(o: Obj): Thread {
  const thread: Thread = {};
  if ("salt" in o) {
    if (typeof o["salt"] !== "string" || !HEX32.test(o["salt"])) throw malformed("salt");
    thread.salt = o["salt"];
  }
  if ("builds_on" in o) {
    const mentions = o["builds_on"];
    if (!Array.isArray(mentions) || mentions.length < 1 || mentions.length > MENTIONS_MAX) throw malformed("builds_on");
    const seen = new Set<string>();
    thread.builds_on = mentions.map((b: unknown) => {
      if (typeof b !== "object" || b === null) throw malformed("builds_on");
      const { id, fingerprint: print, as, unchecked } = b as Obj;
      // A check says where it stops, or it is read as covering everything.
      const checks = as === "verifies";
      if (Object.keys(b).length !== (checks ? 4 : 3) || (checks && !plain(unchecked, SENTENCE_MAX))) throw malformed("builds_on");
      if (typeof id !== "string" || id === "" || typeof print !== "string" || !HEX32.test(print) || !LINKS.includes(as))
        throw malformed("builds_on");
      const one = JSON.stringify([id, as]);
      if (seen.has(one)) throw malformed("builds_on");
      seen.add(one);
      return { id, fingerprint: print, as: as as Link, ...(checks ? { unchecked: unchecked as string } : {}) };
    });
  }
  return thread;
}

function messageOf(v: unknown): Message {
  const m = bareMessageOf(v);
  return m.kind === "notice" ? m : { ...m, ...threadOf(v as Obj) };
}

function bareMessageOf(v: unknown): Message {
  const kind = typeof v === "object" && v !== null ? (v as Obj)["kind"] : undefined;
  if (typeof kind !== "string" || !Object.hasOwn(KEYS, kind)) throw malformed("kind");
  const o = keys(v, KEYS[kind as Message["kind"]], OPTIONAL[kind as Message["kind"]]);
  const id = str(o, "id");
  switch (kind) {
    case "notice":
      return { kind, id, space: str(o, "space"), fingerprint: str(o, "fingerprint") };
    case "solicitation": {
      const r = o["recipient"];
      if (typeof r !== "object" || r === null || Object.keys(r).length !== 1) throw malformed("recipient");
      const rr = r as Obj;
      let recipient: Recipient;
      if (typeof rr["person"] === "string" && rr["person"] !== "") recipient = { person: rr["person"] };
      else if (typeof rr["role"] === "string" && rr["role"] !== "") recipient = { role: rr["role"] };
      else throw malformed("recipient");
      const ex = o["expected"];
      if (!Array.isArray(ex) || !ex.every((e) => typeof e === "string" && e !== "")) throw malformed("expected");
      const e = o["expiry"];
      if (typeof e !== "object" || e === null || Object.keys(e).length !== 2) throw malformed("expiry");
      const eo = e as Obj;
      const deadline = eo["deadline"];
      if (typeof deadline !== "number" || !Number.isSafeInteger(deadline) || deadline < 0) throw malformed("deadline");
      const lapse = eo["lapse"];
      if (lapse !== "remind" && lapse !== "escalate" && lapse !== "proceed") throw malformed("lapse");
      return {
        kind,
        id,
        space: str(o, "space"),
        recipient,
        reason: str(o, "reason"),
        expected: ex as string[],
        codes: boundsOf(o),
        expiry: { deadline, lapse },
        sentence: nullable(o, "sentence"),
        answer: nullable(o, "answer"),
        follows: nullable(o, "follows"),
      };
    }
    case "statement":
      return {
        kind,
        id,
        session_id: str(o, "session_id"),
        author: str(o, "author"),
        content: str(o, "content"),
        space: str(o, "space"),
        ...("receipt" in o ? { receipt: receiptOf(o) } : {}),
      };
    case "reply": {
      const outcome = o["outcome"];
      if (outcome !== "accept" && outcome !== "decline" && outcome !== "cancel") throw malformed("outcome");
      return {
        kind,
        id,
        solicitation: str(o, "solicitation"),
        answer: str(o, "answer"),
        outcome,
        expected: nullable(o, "expected"),
        codes: "codes" in o ? presentCodes(o) : {},
        sentence: nullable(o, "sentence"),
        provenance: origin(o),
      };
    }
    case "observation":
      return { kind, id, space: str(o, "space"), codes: codesOf(o), provenance: origin(o) };
    default: {
      if (origin(o) !== "dictated") throw malformed("provenance");
      return {
        kind: "ask",
        id,
        space: str(o, "space"),
        request: str(o, "request"),
        codes: codesOf(o),
        sentence: nullable(o, "sentence"),
      };
    }
  }
}

const size = (text: string): number => encoder.encode(text).length;

/** The JSON value of a text within its bound, the bound looked at before anything is parsed (A221). */
function parse(text: string, longest: number): unknown {
  if (text.length > longest || size(text) > longest) throw malformed("size");
  try {
    return JSON.parse(text);
  } catch {
    throw malformed("wire");
  }
}

/** The `codes` of an observation or an ask (A205): an object of non-empty strings, read strictly; each key under the
 *  rule of every `codes` (A218). */
function codesOf(o: Obj): Record<string, string> {
  const c = o["codes"];
  if (typeof c !== "object" || c === null || Array.isArray(c)) throw malformed("codes");
  const entries = Object.entries(c as Obj);
  for (const [k, val] of entries) {
    if (!CODE_KEY.test(k) || typeof val !== "string" || val === "") throw malformed("codes");
  }
  // `fromEntries` defines each key as its own property; no key the rule refuses, `__proto__` included, comes this far.
  return Object.fromEntries(entries) as Record<string, string>;
}

/** A214, A218 — a key of any `codes`: an ASCII letter or digit, then printable ASCII without a space. `__proto__`
 *  is refused, at writing and at reading, whatever the kind. */
const CODE_KEY = /^[A-Za-z0-9][\x21-\x7e]*$/;

/** A214 — a reply's `codes`, when present: never empty (an empty object is written by leaving the key out). */
function presentCodes(o: Obj): Record<string, string> {
  const codes = codesOf(o);
  if (Object.keys(codes).length === 0 || !Object.keys(codes).every((k) => CODE_KEY.test(k))) throw malformed("codes");
  return codes;
}

/** A214 — a solicitation's `codes`: absent, or a non-empty object of integers ≥ 1 (each key's longest value). */
function boundsOf(o: Obj): Record<string, number> {
  if (!("codes" in o)) return {};
  const c = o["codes"];
  if (typeof c !== "object" || c === null || Array.isArray(c) || Object.keys(c).length === 0) throw malformed("codes");
  const entries = Object.entries(c as Obj);
  for (const [k, val] of entries) {
    if (!CODE_KEY.test(k) || typeof val !== "number" || !Number.isSafeInteger(val) || val < 1) throw malformed("codes");
  }
  return Object.fromEntries(entries) as Record<string, number>;
}

/** Reads a message — strictly. Throws `Refused` naming what.
 *
 *  One message has one text (A221): what was read is written again and compared. A key written twice, a number spelled
 *  otherwise, a space, another order, a needless escape are `Malformed("wire form")`. */
export function fromWire(text: string): Message {
  const m = messageOf(parse(text, MESSAGE_MAX));
  if (written(m) !== text) throw malformed("wire form");
  return m;
}

/** A page on the wire, refused as its reader refuses it, and beyond `PAGE_MAX`. */
export function pageToWire(p: Page): string {
  p.messages.forEach(toWire);
  const text = pageWritten(p);
  pageFromWire(text);
  return text;
}

function pageWritten(p: Page): string {
  return `{"spec":"${SPEC}","messages":[${p.messages.map((m) => written(m)).join(",")}],"cursor":${js(p.cursor)}}`;
}

/** Reads a page, strictly, every message included. */
export function pageFromWire(text: string): Page {
  const o = keys(parse(text, PAGE_MAX), ["spec", "messages", "cursor"]);
  const ms = o["messages"];
  if (!Array.isArray(ms)) throw malformed("messages");
  const page = { messages: ms.map(messageOf), cursor: cursorOf(str(o, "cursor")) };
  if (page.messages.some((m) => size(written(m)) > MESSAGE_MAX)) throw malformed("size");
  if (pageWritten(page) !== text) throw malformed("wire form");
  return page;
}

/** The secret's bytes from `whsec_<base64>`. */
export function secretFromText(text: string): Uint8Array {
  if (!text.startsWith("whsec_")) throw malformed("secret");
  const bytes = fromBase64(text.slice("whsec_".length));
  // A215 — 24 to 64 bytes once decoded, the range of Standard Webhooks (its own example is 24).
  if (bytes.length < 24 || bytes.length > 64) throw malformed("secret");
  return bytes;
}

// Base64 without `Buffer` (a page has none), by `atob`/`btoa` over a binary string.
// A221 — base64 has one spelling too: padded, without a space, its last bits at zero. `atob` takes several.
function fromBase64(text: string): Uint8Array {
  if (!/^(?:[A-Za-z0-9+\/]{4})*(?:[A-Za-z0-9+\/][AQgw]==|[A-Za-z0-9+\/]{2}[AEIMQUYcgkosw048]=)?$/.test(text)) return new Uint8Array(0);
  let binary: string;
  try {
    binary = atob(text);
  } catch {
    return new Uint8Array(0);
  }
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
  return bytes;
}

function toBase64(bytes: Uint8Array): string {
  let binary = "";
  for (const b of bytes) binary += String.fromCharCode(b);
  return btoa(binary);
}

/** A221 — a `webhook-id` is visible ASCII without a dot: with one, what is signed could be cut in two ways. */
function signedId(id: string): void {
  if (!/^[\x21-\x2d\x2f-\x7e]+$/.test(id)) throw malformed("id");
}

/** A221 — a `webhook-timestamp` has one spelling: `0`, or a digit from 1 to 9 followed by ASCII digits, 2^53 - 1 at
 *  most. Checked on the text, before any number is made of it. */
function timestampOf(text: string): number {
  if (!/^(0|[1-9][0-9]{0,15})$/.test(text) || !Number.isSafeInteger(Number(text))) throw malformed("timestamp");
  return Number(text);
}

const HMAC = { name: "HMAC", hash: "SHA-256" } as const;
const encoder = new TextEncoder();

/** What is signed. Half of a surrogate pair is no text in UTF-8: the encoder would sign another text in its place. */
function signedBytes(text: string): Uint8Array<ArrayBuffer> {
  if (/\p{Surrogate}/u.test(text)) throw malformed("wire form");
  return encoder.encode(text) as Uint8Array<ArrayBuffer>;
}

/** A cursor travels in a header, in a line of a stream and in JSON: visible ASCII, `CURSOR_MAX` at most, so that each
 *  of the three gives it back as it was (A221). */
function cursorOf(cursor: string): string {
  if (!/^[\x21-\x7e]+$/.test(cursor) || cursor.length > CURSOR_MAX) throw malformed("cursor");
  return cursor;
}

/** WebCrypto's `subtle`, or the named refusal: never a fallback (N1). */
function subtle(): SubtleCrypto {
  const s = (globalThis as { crypto?: { subtle?: SubtleCrypto } }).crypto?.subtle;
  if (!s) throw new Refused({ refusal: "CryptoUnavailable" });
  return s;
}

/** The attachment's secret as a key a page keeps (chapter 12, "The secret in a page"): not exportable, `sign` and
 *  `verify` only. The caller drops the text after this call; the key alone signs from then on. */
export async function importSecret(secret: string | Uint8Array): Promise<CryptoKey> {
  const s = subtle();
  return s.importKey("raw", (typeof secret === "string" ? secretFromText(secret) : secret) as Uint8Array<ArrayBuffer>,
    HMAC, false, ["sign", "verify"]);
}

/** A secret given as bytes is imported for this call only; a key already imported is used as it is. */
function hmacKey(s: SubtleCrypto, secret: Uint8Array | CryptoKey): Promise<CryptoKey> {
  if (!(secret instanceof Uint8Array)) return Promise.resolve(secret);
  return s.importKey("raw", secret as Uint8Array<ArrayBuffer>, HMAC, false, ["sign", "verify"]);
}

/** The Standard Webhooks signature: `v1,<base64(HMAC-SHA256(secret, "{id}.{timestamp}.{body}"))>`. */
export async function sign(secret: Uint8Array | CryptoKey, id: string, timestamp: number, body: string): Promise<string> {
  const s = subtle();
  signedId(id);
  timestampOf(String(timestamp));
  const mac = await s.sign("HMAC", await hmacKey(s, secret), signedBytes(`${id}.${timestamp}.${body}`));
  return "v1," + toBase64(new Uint8Array(mac));
}

/** Verifies a body as received: timestamp within the tolerance, one `v1,` signature matching, in constant time
 *  (`subtle.verify`). Rejects with `Refused`. */
export async function verify(
  secret: Uint8Array | CryptoKey,
  id: string,
  timestamp: string,
  signatures: string,
  body: string,
  now: number,
  toleranceS: number = TOLERANCE_S,
): Promise<void> {
  const s = subtle();
  signedId(id);
  const ts = timestampOf(timestamp);
  // A clock that is no number is stale too.
  if (!(Math.abs(now - ts) <= toleranceS)) throw new Refused({ refusal: "Stale" });
  const key = await hmacKey(s, secret);
  const data = signedBytes(`${id}.${ts}.${body}`);
  for (const candidate of signatures.split(" ")) {
    if (!candidate.startsWith("v1,")) continue;
    const given = fromBase64(candidate.slice(3));
    if (given.length === 32 && (await s.verify("HMAC", key, given as Uint8Array<ArrayBuffer>, data))) return;
  }
  throw new Refused({ refusal: "Unsigned" });
}

/** Printable ASCII without a space: what a code's value may be (A214). */
const CODE_VALUE = /^[\x21-\x7e]+$/;

/** Reads a reply against the solicitation it answers: accept needs one of its expected values, decline and cancel
 *  carry none; and its codes (A214) only under keys the solicitation named, each value within its bound, in printable
 *  ASCII without a space. Anything else is `Unexpected`. */
export function checkExpected(reply: Reply, asked: Solicitation): void {
  const ok =
    (reply.outcome === "accept" && reply.expected !== null && asked.expected.includes(reply.expected)) ||
    (reply.outcome !== "accept" && reply.expected === null);
  if (!ok) throw new Refused({ refusal: "Unexpected" });
  for (const [key, value] of Object.entries(reply.codes)) {
    const bound = Object.hasOwn(asked.codes, key) ? asked.codes[key] : undefined;
    if (bound === undefined || !CODE_VALUE.test(value) || value.length > bound) {
      throw new Refused({ refusal: "Unexpected" });
    }
  }
}

/** One event of the held read (A212, chapter 13): the message as a Server-Sent Event, signed exactly as its push,
 *  its SSE `id` the opaque cursor after it. A cursor or an id that is not one is refused — never
 *  cleaned. */
export async function heldEvent(
  secret: Uint8Array | CryptoKey,
  id: string,
  timestamp: number,
  message: Message,
  cursor: string,
): Promise<string> {
  cursorOf(cursor);
  const body = toWire(message);
  const data =
    `{"webhook-id":${js(id)},"webhook-timestamp":"${timestamp}",` +
    `"webhook-signature":${js(await sign(secret, id, timestamp, body))},"body":${js(body)}}`;
  const event = `id: ${cursor}\nevent: ${message.kind}\ndata: ${data}\n\n`;
  if (size(event) > EVENT_MAX) throw malformed("size");
  return event;
}
