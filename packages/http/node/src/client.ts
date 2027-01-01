// The two sides a receiver needs, over the conventional door of spec/12:
//
// - calling a consumer: subscribe and unsubscribe with the authority's key (`key/attach`, `key/detach`), read
//   (`read`), reply (`reply`) and ask (`ask`) with a ticket, every call signed in the Standard Webhooks shape;
// - observing at the path the attachment named (A204), signed the same way;
// - receiving a push: the headers and the body as received, verified, deduplicated by the caller, read strictly.
//
// `fetch` and the clock are given, so that nothing here depends on a platform: n8n, Zapier, Make, a script or a page
// (A213: WebCrypto only, no `node:` module).

import {
  EVENT_MAX, Refused, TOLERANCE_S, fromWire, half as halfOf, importSecret, pageFromWire, secretFromText, sign, toWire, verify,
  checkExpected, type Half, type Message, type Page, type Reply, type Solicitation,
} from "./index.ts";

export type Fetch = (url: string, init: { method: string; headers: Record<string, string>; body: string }) => Promise<{
  status: number;
  text(): Promise<string>;
}>;

export type Attachment = {
  /** The consumer's base address, e.g. https://api.example/api/zdr/sortie */
  base: string;
  /** `<consumer>/<ticket>`, as the consumer gave it. */
  attachment: string;
  /** `whsec_<base64>`, said once at attachment — for a relay or a script. A page keeps `key` instead (`keyed`). */
  secret?: string;
  /** The secret imported, not exportable: a page's form of it in a secure context (chapter 12, "The secret in a page"). */
  key?: CryptoKey;
  /** The browser target's `Signer` (A213), for a page outside a secure context: it holds the secret, which never
   *  enters this port. Its page builds it and closes it; an attachment carries it alone, without `secret` or `key`. */
  signer?: Signer;
  /** Where the consumer takes observations, relative to the base (A204); none, and it takes none from a receiver. */
  observe?: string | null;
};

/** The second form of A213, as `ad-hoc-ab-ante-wasm` exposes it (its `u64` are `bigint`): the crate's own `sign`, and
 *  its `verify` in constant time, which throws `Stale` or `Unsigned` by those messages. */
export type Signer = {
  sign(id: string, timestamp: bigint, body: string): string;
  verify(id: string, timestamp: string, signatures: string, body: string, now: bigint): void;
};

const isSigner = (s: unknown): s is Signer =>
  typeof s === "object" && s !== null && typeof (s as Signer).sign === "function" && typeof (s as Signer).verify === "function";

/** Verifies by a `Signer`: its refusals, by their exact messages, become this port's; anything else it throws is
 *  thrown again as it is, never renamed. */
function verifyBySigner(signer: Signer, id: string, timestamp: string, signatures: string, body: string, now: number): void {
  try {
    signer.verify(id, timestamp, signatures, body, BigInt(now));
  } catch (e) {
    const said = e instanceof Error ? e.message : "";
    if (said === "Stale" || said === "Unsigned") throw new Refused({ refusal: said });
    const malformed = /^Malformed\("([a-z ]+)"\)$/.exec(said);
    if (malformed) throw new Refused({ refusal: "Malformed", what: malformed[1] as string });
    throw e;
  }
}

/** One form per attachment (chapter 12, "Two forms, and not three"): a `Signer` alone, or a secret and its key. */
function signerOf(a: Attachment): Signer | null {
  if (a.signer === undefined) return null;
  if (!isSigner(a.signer) || a.secret !== undefined || a.key !== undefined) throw new Refused({ refusal: "Malformed", what: "signer" });
  return a.signer;
}

/** A call's `webhook-id`, and the signature of its body. With a `Signer`, only `getRandomValues` is needed (it exists
 *  outside a secure context) and nothing falls back on WebCrypto; without one, WebCrypto is required (N1: no id, no
 *  call, no fallback). */
async function signedHeaders(a: Attachment, now: number, body: string): Promise<{ id: string; signature: string }> {
  const signer = signerOf(a);
  const random = (globalThis as { crypto?: Crypto }).crypto;
  if (typeof random?.getRandomValues !== "function" || (!signer && !random.subtle)) throw new Refused({ refusal: "CryptoUnavailable" });
  const id = `msg_${Array.from(random.getRandomValues(new Uint8Array(12)), (b) => b.toString(16).padStart(2, "0")).join("")}`;
  const signature = signer ? signer.sign(id, BigInt(now), body) : await sign(signingKey(a), id, now, body);
  return { id, signature };
}

export class Answered extends Error {
  readonly status: number;
  readonly code: string;
  constructor(status: number, code: string) {
    super(`${status} ${code}`);
    this.status = status;
    this.code = code;
  }
}

/** Where a call may go: HTTPS, or this same computer. Elsewhere in clear, whoever is on the way reads the key and the secret, and changes
 *  a page read. The text itself is judged, the same in the three languages (`conformity/addresses.txt`). */
function allowed(url: string): string {
  const goes = /^(?:https:\/\/[^/?#@]+|http:\/\/(?:localhost|127\.0\.0\.1|\[::1\])(?::[0-9]*)?)(?:[/?#]|$)/i;
  if (/[\x00-\x20\x7f\\]/.test(url) || !goes.test(url)) throw new Refused({ refusal: "Malformed", what: "address" });
  return url;
}

const join = (base: string, path: string): string => allowed(`${base.replace(/\/+$/, "")}/${path}`);

async function answer(res: { status: number; text(): Promise<string> }): Promise<Record<string, unknown>> {
  const text = await res.text();
  let body: Record<string, unknown> = {};
  try {
    const read: unknown = text ? JSON.parse(text) : {};
    if (typeof read === "object" && read !== null && !Array.isArray(read)) body = read as Record<string, unknown>;
  } catch {
    body = {};
  }
  if (res.status < 200 || res.status >= 300) {
    throw new Answered(res.status, String(body["code"] ?? body["error"] ?? "refused"));
  }
  return body;
}

/** Subscribes with the authority's key (`<consumer>/<dk_…>`): returns the attachment and its secret, said once. */
export async function attachByKey(
  fetch: Fetch,
  base: string,
  credential: string,
  wanted: {
    platform: "n8n" | "zapier" | "make" | "webhook";
    endpoint: string | null;
    spaces: string[];
    ab_ante: "push" | "pull";
    ad_hoc: "push" | "pull";
  },
): Promise<Attachment> {
  const res = await fetch(join(base, "key/attach"), {
    method: "POST",
    headers: { "content-type": "application/json", "x-ab-ante-key": credential },
    body: JSON.stringify(wanted),
  });
  const body = await answer(res);
  const observe = typeof body["observe"] === "string" && body["observe"] ? (body["observe"] as string) : null;
  return { base, attachment: String(body["attachment"]), secret: String(body["secret"]), observe };
}

/** The page's form of an attachment: the secret imported as a key that cannot be exported, its text left out of
 *  what is returned. The caller drops the attachment it gave, so that the text is kept in no variable (W3). */
export async function keyed(a: Attachment): Promise<Attachment> {
  if (a.key) return { base: a.base, attachment: a.attachment, observe: a.observe ?? null, key: a.key };
  if (!a.secret) throw new Refused({ refusal: "Malformed", what: "secret" });
  return { base: a.base, attachment: a.attachment, observe: a.observe ?? null, key: await importSecret(a.secret) };
}

/** The key that signs for this attachment: the imported one, or the secret's bytes for this call only. */
function signingKey(a: Attachment): Uint8Array | CryptoKey {
  if (a.key) return a.key;
  if (!a.secret) throw new Refused({ refusal: "Malformed", what: "secret" });
  return secretFromText(a.secret);
}

/** Unsubscribes what the key attached. */
export async function detachByKey(fetch: Fetch, base: string, credential: string, attachment: string): Promise<boolean> {
  const ticket = attachment.split("/").slice(1).join("/");
  const res = await fetch(join(base, "key/detach"), {
    method: "POST",
    headers: { "content-type": "application/json", "x-ab-ante-key": credential },
    body: JSON.stringify({ ticket }),
  });
  return (await answer(res))["detached"] === true;
}

async function signed(
  fetch: Fetch,
  a: Attachment,
  path: "read" | "reply" | "ask" | { url: string },
  body: string,
  now: number,
): Promise<Record<string, unknown>> {
  const { id, signature } = await signedHeaders(a, now, body);
  const res = await fetch(typeof path === "string" ? join(a.base, path) : path.url, {
    method: "POST",
    headers: {
      "content-type": "application/json",
      "x-ab-ante-attachment": a.attachment,
      "webhook-id": id,
      "webhook-timestamp": String(now),
      "webhook-signature": signature,
    },
    body,
  });
  return answer(res);
}

/** Reads what the ticket keeps of one half since `cursor` (pull). The signed body is `{"half","cursor"}`, both always
 *  there, the ticket in the header alone. A lapsed cursor answers 410 READ_LAPSED: start again from null. */
export async function read(fetch: Fetch, a: Attachment, half: Half, cursor: string | null, now: number): Promise<Page> {
  const body = await signed(fetch, a, "read", JSON.stringify({ half, cursor }), now);
  return pageFromWire(String(body["page"]));
}

/** Local approval for an authenticated request. The policy must bind the original peer
 * and audience to the exact outgoing body. The body contains a sensitive answer token. */
export async function checkedReply(
  fetch: Fetch, attachment: Attachment, asked: Solicitation, proposed: Reply,
  authorize: (url: string, ticket: string, body: string) => boolean | Promise<boolean>,
  clock: () => number,
): Promise<Record<string, unknown>> {
  const a = { ...attachment };
  const url = join(a.base, "reply");
  const deadline = asked.expiry.deadline;
  const current = () => {
    const now = clock();
    if (!Number.isSafeInteger(now) || now < 0 || !Number.isSafeInteger(deadline) || now >= deadline)
      throw new Refused({ refusal: "Unexpected" });
    return now;
  };
  const body = toWire(proposed);
  const parsed = fromWire(body);
  if (asked.kind !== "solicitation" || !asked.answer || parsed.kind !== "reply" ||
      parsed.solicitation !== asked.id || parsed.answer !== asked.answer || toWire(parsed) !== body)
    throw new Refused({ refusal: "Unexpected" });
  checkExpected(parsed, asked);
  current();
  if (await authorize(url, a.attachment, body) !== true) throw new Refused({ refusal: "Unexpected" });
  return signed((target, init) => {
    current();
    const request = { ...init, redirect: "error" as const };
    return fetch(target, request);
  }, a, { url }, body, current());
}

/** Replies to a solicitation, with the token it carried. The value must be one of its expected list; the codes
 *  (A214) only under the keys and bounds the solicitation named — none by default, and then absent on the wire. */
export async function reply(
  fetch: Fetch,
  a: Attachment,
  r: {
    id: string;
    solicitation: string;
    answer: string;
    outcome: "accept" | "decline" | "cancel";
    expected: string | null;
    codes?: Record<string, string>;
  },
  now: number,
): Promise<Record<string, unknown>> {
  const body = toWire({ kind: "reply", ...r, codes: r.codes ?? {}, sentence: null, provenance: "dictated" });
  return signed(fetch, a, "reply", body, now);
}

/** A person asks from their tool (`raised_hand`): nothing opens until they confirm it in the consumer. The codes
 * name whose hand it is (A205), by the token or handle the consumer gave — never a name. */
export async function ask(
  fetch: Fetch,
  a: Attachment,
  q: { id: string; space: string; request: string; codes: Record<string, string> },
  now: number,
) {
  return signed(fetch, a, "ask", toWire({ kind: "ask", ...q, sentence: null }), now);
}

/** Observes (A204): at the path the attachment named, resolved against the base; codes only, never by hand. */
export async function observe(
  fetch: Fetch,
  a: Attachment,
  o: { id: string; space: string; codes: Record<string, string>; provenance: "dictated" | "generated" },
  now: number,
): Promise<Record<string, unknown>> {
  if (!a.observe) throw new Answered(0, "NO_OBSERVATION_DOOR");
  const url = allowed(new URL(a.observe, `${a.base.replace(/\/+$/, "")}/`).href);
  return signed(fetch, a, { url }, toWire({ kind: "observation", ...o }), now);
}

/** Receives a push: verified as received, then read strictly. The caller deduplicates on `webhook-id`. */
export async function receive(
  headers: Record<string, string | undefined>,
  rawBody: string,
  secret: string | CryptoKey,
  now: number,
): Promise<{
  id: string;
  message: Message;
}> {
  const id = headers["webhook-id"] ?? "";
  await verify(typeof secret === "string" ? secretFromText(secret) : secret, id, headers["webhook-timestamp"] ?? "", headers["webhook-signature"] ?? "", rawBody, now);
  return { id, message: fromWire(rawBody) };
}

// ── The held read (A212, chapter 13) ─────────────────────────────────────────────────────────────────────────────
//
// A receiver that can hold a connection reads by a `read` kept open: `text/event-stream`, read by `fetch` and never by
// `EventSource` (which sets no header, so it could never be admitted). Each event is verified as a push; the order of
// the events is the order this stream wrote them, never an order between messages.

/** One event of the held read, verified: the cursor after it (its SSE `id`), its `webhook-id` for the caller to
 *  deduplicate on, and the message. */
export type HeldMessage = { cursor: string; id: string; message: Message };

const DATA_KEYS = ["webhook-id", "webhook-timestamp", "webhook-signature", "body"];

/** L-2 — what a held read keeps waiting, before any verification: the text of one event not yet closed, and the body
 *  of a refusal read whole. No writer gives a longer event (`EVENT_MAX`, A221); a stream that never ends a line stops
 *  here. */
export const HELD_PENDING_MAX = EVENT_MAX;

/** L-1 — the pause before opening again after an opening that gave nothing verified: doubling from the first, held
 *  at the last. A stream the receiver closed itself at the end of its life is not such an opening. */
export const HELD_PAUSES_MS = [1_000, 2_000, 4_000, 8_000, 16_000, 30_000];

/** A221 — an opening that lived this long and was closed cleanly was quiet, not failing: the next one opens at once. It
 *  is the longest pause, so that no loop of openings goes faster than the pauses allow. */
export const HELD_QUIET_S = 30;

/** Reads a held stream's text as it arrives, in pieces of any size, and gives each event verified. A comment line
 *  (the keep-alive) is skipped; an event that is not one signed `Message` of its `event` kind is refused, by its name,
 *  and never cleaned. Lines end in CRLF, LF or CR, as SSE has them. What waits for its end — a line, an event — is
 *  bounded by `HELD_PENDING_MAX`; beyond it, `Malformed("event")`. */
export class HeldReader {
  #pending = "";
  #afterCr = false;
  #fields: Map<string, string> = new Map();
  #held = 0;
  #now = 0;
  readonly #secret: Uint8Array | CryptoKey | Signer;

  /** A secret, its imported key, or the browser target's `Signer` that holds it (A213). */
  constructor(secret: string | CryptoKey | Signer) {
    this.#secret = typeof secret === "string" ? secretFromText(secret) : secret;
  }

  /** The events completed by `text`; `now` is the clock each signature is held to. */
  async feed(text: string, now: number): Promise<HeldMessage[]> {
    this.#now = now;
    this.#pending += text;
    const out: HeldMessage[] = [];
    for (;;) {
      // A CR ends its line at once; an LF right after it, even in the next piece, is the rest of a CRLF.
      if (this.#afterCr && this.#pending.startsWith("\n")) this.#pending = this.#pending.slice(1);
      if (this.#pending !== "") this.#afterCr = false;
      const m = /\r\n|\n|\r/.exec(this.#pending);
      if (!m) break;
      const line = this.#pending.slice(0, m.index);
      this.#pending = this.#pending.slice(m.index + m[0].length);
      this.#afterCr = m[0] === "\r";
      if (line === "") {
        if (this.#fields.size > 0) out.push(await this.#event());
        this.#fields = new Map();
        this.#held = 0;
        continue;
      }
      if (line.startsWith(":")) continue; // the keep-alive comment
      const colon = line.indexOf(":");
      const name = colon < 0 ? line : line.slice(0, colon);
      let value = colon < 0 ? "" : line.slice(colon + 1);
      if (value.startsWith(" ")) value = value.slice(1);
      if (!["id", "event", "data"].includes(name) || this.#fields.has(name)) throw new Refused({ refusal: "Malformed", what: "event" });
      this.#held += line.length;
      if (this.#held > HELD_PENDING_MAX) throw new Refused({ refusal: "Malformed", what: "event" });
      this.#fields.set(name, value);
    }
    if (this.#held + this.#pending.length > HELD_PENDING_MAX) throw new Refused({ refusal: "Malformed", what: "event" });
    return out;
  }

  async #event(): Promise<HeldMessage> {
    const cursor = this.#fields.get("id");
    const kind = this.#fields.get("event");
    const data = this.#fields.get("data");
    if (cursor === undefined || cursor === "" || cursor.includes("\0")) throw new Refused({ refusal: "Malformed", what: "cursor" });
    if (kind === undefined || data === undefined) throw new Refused({ refusal: "Malformed", what: "event" });
    let fields: unknown;
    try {
      fields = JSON.parse(data);
    } catch {
      throw new Refused({ refusal: "Malformed", what: "data" });
    }
    if (typeof fields !== "object" || fields === null || Array.isArray(fields)) throw new Refused({ refusal: "Malformed", what: "data" });
    const f = fields as Record<string, unknown>;
    const keys = Object.keys(f);
    if (keys.length !== DATA_KEYS.length || !DATA_KEYS.every((k) => typeof f[k] === "string")) {
      throw new Refused({ refusal: "Malformed", what: "data" });
    }
    const [id, timestamp, signature, body] = DATA_KEYS.map((k) => f[k] as string) as [string, string, string, string];
    if (isSigner(this.#secret)) verifyBySigner(this.#secret, id, timestamp, signature, body, this.#now);
    else await verify(this.#secret, id, timestamp, signature, body, this.#now);
    const message = fromWire(body);
    if (message.kind !== kind) throw new Refused({ refusal: "Malformed", what: "event" });
    return { cursor, id, message };
  }
}

/** A `fetch` whose answer is read as it arrives. */
export type StreamFetch = (
  url: string,
  init: { method: string; headers: Record<string, string>; body: string; signal?: AbortSignal },
) => Promise<{ status: number; body: ReadableStream<Uint8Array> | null; text(): Promise<string> }>;

/** What the held read gives: a message, or the word that what followed the cursor is no longer kept — said, never
 *  skipped in silence; the read then starts again from no cursor. */
export type Held = ({ kind: "message" } & HeldMessage) | { kind: "lapsed" };

/** L-2 — a refusal's body, read up to `HELD_PENDING_MAX` and no further, then named as `answer` names it. */
async function refusalOf(res: { status: number; body: ReadableStream<Uint8Array> | null }): Promise<never> {
  let text = "";
  if (res.body !== null) {
    const bytes = res.body.getReader();
    const decoder = new TextDecoder();
    try {
      for (;;) {
        const next = await bytes.read();
        if (next.done) break;
        text += decoder.decode(next.value, { stream: true });
        if (text.length > HELD_PENDING_MAX) break; // what is past the bound is never read: the status names it
      }
    } finally {
      await bytes.cancel().catch(() => undefined);
    }
  }
  await answer({ status: res.status, text: async () => (text.length > HELD_PENDING_MAX ? "" : text) });
  throw new Answered(res.status, "refused");
}

const pause = (ms: number, signal?: AbortSignal): Promise<void> =>
  new Promise((done) => {
    const t = setTimeout(done, ms);
    signal?.addEventListener("abort", () => (clearTimeout(t), done()), { once: true });
  });

/** Holds the read of one half open, and gives what comes, verified, in the order the stream wrote it.
 *
 *  - Each opening is signed anew, so that no admission is older than a signature may be: the stream is closed and
 *    opened again after `maxS` (at most `TOLERANCE_S`).
 *  - A stream the consumer closes cleanly is opened again with `Last-Event-ID` the last cursor read. A connection
 *    that fails — before the headers (no network, a refused host) or during the stream (a read that throws) — ends
 *    the read by that error: the caller decides whether to start it again.
 *  - L-1: an opening that gave nothing verified and lived less than `HELD_QUIET_S` — an empty stream, a proxy that
 *    cuts, a lapsed cursor — is followed by a pause before the next (`HELD_PAUSES_MS`, `sleep` given for trials);
 *    every reconnection counts against the consumer's bound of reads.
 *  - A cursor the consumer no longer keeps (410 `READ_LAPSED`) is said by a `lapsed`, then the read starts again from
 *    none; a 410 again with no cursor sent ends the read by its name. Every other refusal ends it, by its name.
 *  - `signal` ends it from outside. Deduplicating on `id` is the caller's. */
export async function* readHeld(
  fetch: StreamFetch,
  a: Attachment,
  half: Half,
  cursor: string | null,
  clock: () => number,
  options: { signal?: AbortSignal; maxS?: number; sleep?: (ms: number) => Promise<void> } = {},
): AsyncGenerator<Held> {
  const maxS = Math.min(options.maxS ?? TOLERANCE_S, TOLERANCE_S);
  const sleep = options.sleep ?? ((ms: number) => pause(ms, options.signal));
  const url = join(a.base, "read");
  let last = cursor;
  let idle = 0; // the openings in a row that gave nothing verified
  while (!options.signal?.aborted) {
    if (idle > 0) {
      await sleep(HELD_PAUSES_MS[Math.min(idle, HELD_PAUSES_MS.length) - 1] as number);
      if (options.signal?.aborted) return;
    }
    // a part of an event left by a cut is dropped
    const reader = new HeldReader(signerOf(a) ?? a.key ?? (a.secret as string));
    const opened = clock();
    const body = JSON.stringify({ half });
    const { id, signature } = await signedHeaders(a, opened, body);
    const headers: Record<string, string> = {
      "content-type": "application/json",
      accept: "text/event-stream",
      "x-ab-ante-attachment": a.attachment,
      "webhook-id": id,
      "webhook-timestamp": String(opened),
      "webhook-signature": signature,
    };
    const sent = last;
    if (sent !== null) headers["last-event-id"] = sent;
    const limit = new AbortController();
    let ended = false; // closed by the receiver at the end of its life
    const stop = (): void => limit.abort();
    const end = (): void => ((ended = true), limit.abort());
    options.signal?.addEventListener("abort", stop, { once: true });
    const lifetime = setTimeout(end, maxS * 1000);
    let verified = false;
    try {
      const res = await fetch(url, { method: "POST", headers, body, signal: limit.signal })
        .catch((e: unknown) => {
          if (limit.signal.aborted) return null; // closed from this side before the headers came
          throw e;
        });
      if (res === null) {
        idle = ended ? 0 : idle;
        continue;
      }
      if (res.status === 410) {
        await res.body?.cancel().catch(() => undefined);
        if (sent === null) throw new Answered(410, "READ_LAPSED"); // lapsed with no cursor: nothing to start again from
        last = null;
        idle += 1;
        yield { kind: "lapsed" };
        continue;
      }
      if (res.status < 200 || res.status >= 300 || res.body === null) await refusalOf(res);
      const bytes = (res.body as ReadableStream<Uint8Array>).getReader();
      const decoder = new TextDecoder();
      try {
        for (;;) {
          const next = await bytes.read().catch((e: unknown) => {
            if (limit.signal.aborted) return { done: true as const, value: undefined };
            throw e;
          });
          if (next.done) break;
          for (const held of await reader.feed(decoder.decode(next.value, { stream: true }), clock())) {
            if (halfOf(held.message) !== half) throw new Refused({ refusal: "Malformed", what: "half" });
            last = held.cursor;
            verified = true;
            yield { kind: "message", ...held };
          }
        }
      } finally {
        bytes.releaseLock();
      }
      const quiet = clock() - opened >= HELD_QUIET_S;
      idle = verified || ended || quiet ? 0 : idle + 1;
    } finally {
      clearTimeout(lifetime);
      options.signal?.removeEventListener("abort", stop);
      limit.abort();
    }
  }
}
