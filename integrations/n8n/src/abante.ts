// The ab-ante HTTP binding, embedded: a verified n8n community node carries no runtime dependency, so the few
// functions it needs are written here, held by the same vector as the crate (`conformity/http-vectors.txt`, replayed by
// `test/abante.test.ts`). The full binding lives in `packages/http/node`.

import { createHmac, randomBytes, timingSafeEqual } from "node:crypto";

export const SPEC = "ad-hoc-ab-ante-http/1";
export const TOLERANCE_S = 300;

/** The secret's bytes from `whsec_<base64>`: strict base64, 24 to 64 bytes once decoded (A215). */
export function secretFromText(text: string): Buffer {
  const b64 = text.startsWith("whsec_") ? text.slice("whsec_".length) : "";
  if (!/^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/][AQgw]==|[A-Za-z0-9+/]{2}[AEIMQUYcgkosw048]=)?$/.test(b64)) throw new Error("malformed secret");
  const secret = Buffer.from(b64, "base64");
  if (secret.length < 24 || secret.length > 64) throw new Error("malformed secret");
  return secret;
}

/** A221 — one spelling each: an id is visible ASCII without a dot, a timestamp has no sign, no leading zero, no point. */
function signed(id: string, timestamp: string): void {
  if (!/^[\x21-\x2d\x2f-\x7e]+$/.test(id)) throw new Error("malformed id");
  if (!/^(0|[1-9][0-9]{0,15})$/.test(timestamp) || !Number.isSafeInteger(Number(timestamp))) throw new Error("malformed timestamp");
}

export function sign(secret: Buffer, id: string, timestamp: number, body: string): string {
  signed(id, String(timestamp));
  return "v1," + createHmac("sha256", secret).update(`${id}.${timestamp}.${body}`).digest("base64");
}

/** Verifies a push as received; throws a message that names what failed, never the data. */
export function verify(secret: Buffer, id: string, timestamp: string, signatures: string, body: string, now: number): void {
  signed(id, timestamp);
  if (!(Math.abs(now - Number(timestamp)) <= TOLERANCE_S)) throw new Error("stale");
  const expected = createHmac("sha256", secret).update(`${id}.${timestamp}.${body}`).digest();
  for (const c of signatures.split(" ")) {
    if (!c.startsWith("v1,")) continue;
    const given = Buffer.from(c.slice(3), "base64");
    if (given.toString("base64") === c.slice(3) && given.length === expected.length && timingSafeEqual(given, expected)) return;
  }
  throw new Error("unsigned");
}

/** The headers of a signed call through the conventional door. */
export function signedHeaders(attachment: string, secret: string, body: string, now: number): Record<string, string> {
  const id = `msg_${randomBytes(12).toString("hex")}`;
  return {
    "content-type": "application/json",
    "x-ab-ante-attachment": attachment,
    "webhook-id": id,
    "webhook-timestamp": String(now),
    "webhook-signature": sign(secretFromText(secret), id, now, body),
  };
}

/** A214, A218 — a key of any codes: an ASCII letter or digit, then printable ASCII without a space. */
const CODE_KEY = /^[A-Za-z0-9][\x21-\x7e]*$/;
/** A214 — a code's value: printable ASCII without a space. */
const CODE_VALUE = /^[\x21-\x7e]+$/;

/** A reply, as the crate writes it. Its codes (A214) go between `expected` and `sentence`, keys ascending, and are
 *  absent when there are none: a reply without codes is the reply of before, byte for byte. A key or a value the
 *  protocol refuses is refused here, before anything is signed; the bounds are the solicitation's, read by the
 *  consumer. */
export function replyBody(r: {
  id: string;
  solicitation: string;
  answer: string;
  outcome: string;
  expected: string | null;
  codes?: Record<string, string>;
}): string {
  const entries = Object.entries(r.codes ?? {}).map(([k, val]) => [k, String(val)] as const);
  for (const [k, val] of entries) {
    if (!CODE_KEY.test(k) || !CODE_VALUE.test(val)) throw new Error("malformed codes");
  }
  const codes = entries
    .sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))
    .map(([k, val]) => `${JSON.stringify(k)}:${JSON.stringify(val)}`)
    .join(",");
  return (
    `{"spec":"${SPEC}","kind":"reply","id":${JSON.stringify(r.id)},"solicitation":${JSON.stringify(r.solicitation)},` +
    `"answer":${JSON.stringify(r.answer)},"outcome":"${r.outcome}",` +
    `"expected":${r.expected === null ? "null" : JSON.stringify(r.expected)},` +
    (codes ? `"codes":{${codes}},` : "") +
    `"sentence":null,"provenance":"dictated"}`
  );
}

/** A218 — one rule for the keys of every `codes`: a key the rule refuses is refused before anything is signed. */
function keysHeld(codes: Record<string, string>): Record<string, string> {
  if (!Object.keys(codes).every((k) => CODE_KEY.test(k))) throw new Error("malformed codes");
  return codes;
}

export function askBody(q: { id: string; space: string; request: string; codes: Record<string, string> }): string {
  const codes = Object.keys(keysHeld(q.codes))
    .sort()
    .map((k) => `${JSON.stringify(k)}:${JSON.stringify(String(q.codes[k]))}`)
    .join(",");
  return (
    `{"spec":"${SPEC}","kind":"ask","id":${JSON.stringify(q.id)},"space":${JSON.stringify(q.space)},` +
    `"request":${JSON.stringify(q.request)},"codes":{${codes}},"sentence":null,"provenance":"dictated"}`
  );
}

/** The half of a kind: what was prepared for someone, or what is situated. */
export function halfOf(kind: string): "ab_ante" | "ad_hoc" {
  return kind === "notice" || kind === "solicitation" ? "ab_ante" : "ad_hoc";
}

/** Keeps at most `max` seen ids, oldest out first: a push sent again after a cut is emitted once. */
export function firstTime(seen: string[], id: string, max = 500): boolean {
  if (seen.includes(id)) return false;
  seen.push(id);
  while (seen.length > max) seen.shift();
  return true;
}

export const join = (base: string, path: string): string => `${base.replace(/\/+$/, "")}/${path}`;

/** An observation, codes in ascending key order, as the crate writes it; never by hand. */
export function observationBody(o: { id: string; space: string; codes: Record<string, string>; provenance: "dictated" | "generated" }): string {
  const codes = Object.keys(keysHeld(o.codes))
    .sort()
    .map((k) => `${JSON.stringify(k)}:${JSON.stringify(String(o.codes[k]))}`)
    .join(",");
  return (
    `{"spec":"${SPEC}","kind":"observation","id":${JSON.stringify(o.id)},"space":${JSON.stringify(o.space)},` +
    `"codes":{${codes}},"provenance":"${o.provenance}"}`
  );
}

/** Where an observation goes (A204): the path the attachment named, resolved against the base; none, no door. */
export function observationUrl(base: string, path: unknown): string {
  if (typeof path !== "string" || !path) throw new Error("NO_OBSERVATION_DOOR");
  return new URL(path, `${base.replace(/\/+$/, "")}/`).href;
}
