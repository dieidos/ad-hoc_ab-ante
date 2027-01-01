// What both sides sign, and the invitation that carries it: written from a few facts, read back into them, and no other text is accepted.
import { hex, randomBytes, utf8 } from "./module.js";
import { agreementCites, invitationTerms, Refused } from "./protocol.js";

export const INVITE = 900; // how long an invitation waits, at most
const SOONEST = 60; // and at least, when you say how long
const CLOCKS = 120; // how far apart the clocks of the two sides may be
const KEEPS = 8; // the most lines about what stays
const LATEST = 253_402_300_799; // the last second of the year 9999: a later one has no date to show
const MARK = "ABANTE1:"; // what a short invitation begins with
const SHORT = 2_000; // its longest text
const WAY = 200; // the longest way, in bytes
const LETTERS = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567"; // those a QR code packs tightly
const BINDINGS = ["ad-hoc-ab-ante-http/1", "ad-hoc-ab-ante-link/1"]; // without the second, the other side numbers nothing
const SIDES = ["host", "guest"];
const HIDES = /[\p{Cc}\u061c\u200b\u200e\u200f\u2028-\u202e\u2060-\u206f\ufeff\u{e0000}-\u{e007f}\p{Surrogate}]/u;
export const clock = () => Math.floor(Date.now() / 1000);
const compact = JSON.stringify;
const whole = (n, least, most) => Number.isSafeInteger(n) && n >= least && n <= most;
const refuse = (reason) => {
  throw new Refused(reason);
};

/** The order of the protocol: byte by byte. JavaScript's own order differs beyond U+FFFF. */
function byBytes(a, b) {
  const [x, y] = [utf8(a), utf8(b)];
  const at = x.findIndex((v, i) => v !== y[i]);
  return at < 0 ? x.length - y.length : x[at] - (y[at] ?? -1);
}
const ordered = (topics) => [...new Set(topics)].sort(byBytes);

/** The facts of an agreement, as you give them: each topic in one list only, each line about what stays with its hour, or a refusal. */
export function facts({ terms, fromHost = [], fromGuest = [], keeps = [], people = false, ...rest }) {
  const both = ordered(terms ?? (fromHost.length || fromGuest.length ? [] : ["message"]));
  const [host, guest] = [ordered(fromHost), ordered(fromGuest)];
  const all = ordered([...both, ...host, ...guest]);
  if (!all.length || all.length !== both.length + host.length + guest.length) refuse("Malformed");
  if (!Array.isArray(keeps) || keeps.length > KEEPS) refuse("Malformed");
  const lines = keeps.map(({ what, by, use, until = null }) => {
    if (!SIDES.includes(by) || (until !== null && !whole(until, rest.ends, LATEST))) refuse("Malformed");
    return { what, by, use, until };
  });
  return { ...rest, both, fromHost: host, fromGuest: guest, all, keeps: lines, people: people === true };
}

/** What both sides sign: two places, what each may say, an end, what stays, nobody else. */
export function agreement({ zone, key, exchange, purpose, both, fromHost, fromGuest, all, lasts, ends, keeps, people, again, cites }) {
  const pass = (from, to, own) => ({ from, to: [to], kind: "statement", spaces: ordered([...both, ...own]), codes: [], mentions: [] });
  const place = (role) => ({ role, places: 1, nature: people ? "person" : "any", needed: true });
  return compact({
    spec: "ad-hoc-ab-ante-zone/1", zone, revision: 1, follows: null, purpose,
    host: { key, exchange, role: "host", successor: null },
    members: [place("guest"), place("host")], spaces: all,
    passes: [pass("host", "guest", fromHost), pass("guest", "host", fromGuest)].filter((p) => p.spaces.length),
    onward: [], reads: "after", renewal: lasts, ends: { deadline: ends, event: null, closed_by: "any" },
    ends_without: ["guest", "host"], keeps, clear: "everything",
    ...(again && { again }), ...(cites && { cites }),
  });
}

/** An invitation, whole. `secret`: 64 hexadecimal digits, drawn unless given. */
export const invitation = (text, until, secret = hex(randomBytes(32))) =>
  `{"spec":"ad-hoc-ab-ante-meeting/1","host":"http://localhost/","offer":${text},"offer_at":null,"bindings":${compact(BINDINGS)},"deadline":${until},"key":"${secret}"}`;

/** The facts a text of an agreement is made of. They say nothing until the text they give is the same. */
export function factsOf(text) {
  const t = JSON.parse(text);
  const says = (from) => t.passes.find((p) => p.from === from)?.spaces ?? [];
  const [host, guest] = SIDES.map(says);
  return facts({
    zone: t.zone, key: t.host.key, exchange: t.host.exchange, purpose: t.purpose, lasts: t.renewal, ends: t.ends.deadline,
    terms: host.filter((s) => guest.includes(s)), fromHost: host.filter((s) => !guest.includes(s)), fromGuest: guest.filter((s) => !host.includes(s)),
    keeps: t.keeps, people: t.members[0]?.nature === "person", again: t.again ?? false, cites: t.cites ?? null,
  });
}

/** An invitation, or a refusal: what is shown must be all there is, so the whole text must be the one written from these few facts. */
export function read(invite) {
  const text = invitationTerms(invite);
  const { bindings, deadline: until, key: secret } = JSON.parse(invite);
  if (!bindings.includes(BINDINGS[1])) refuse("OtherVersion");
  if (text === null) refuse("OtherTerms");
  let known;
  try {
    known = factsOf(text);
  } catch {
    refuse("OtherTerms");
  }
  if (text !== agreement(known) || invite !== invitation(text, until, secret)) refuse("OtherTerms");
  const now = clock();
  if (known.ends - known.lasts > now + CLOCKS || until > Math.min(known.ends, now + INVITE + CLOCKS)) refuse("OtherTerms");
  return { ...known, text, until, secret };
}

const hour = (s) => new Date(s * 1000).toISOString().replace(".000Z", "Z");

/** What an invitation allows. Show it before `connect`, which is the yes: `says` is the whole of it in sentences. The other names are the same, to say
 *  it your own way: `purpose`, `topics`, `fromHost` and `fromGuest` (those of one side only), `people`, `ends`, `keeps`, `reversible`, `cites`.
 *  @param kept the texts of agreements that are over (`link.agreement`), if some were kept: `cites` is then looked for among them */
export function terms(invite, { kept = [] } = {}) {
  const { text, purpose, all, both, fromHost, fromGuest, people, ends, keeps, again, cites } = read(invite);
  const says = [`Purpose: ${purpose}`, "Two sides, and nobody else."];
  if (both.length) {
    says[1] += ` Each may send to the other on: ${compact(both)}.`;
    says.push("On these topics, each may also run a function that the other has opened there, and get its answer.");
  }
  if (fromHost.length) says.push(`Only the host, who invites, speaks on: ${compact(fromHost)}.`);
  if (fromGuest.length) says.push(`Only the guest, who joins, speaks on: ${compact(fromGuest)}.`);
  if (people) says.push("A person says yes on each side. Each program declares it: nothing proves it.");
  says.push(`It ends at ${hour(ends)} at the latest. Either side may leave before.`);
  for (const { what, by, use, until } of keeps) {
    says.push(`After the end, the ${by} keeps ${compact(what)}, for ${compact(use)}, ${until === null ? "with no end date" : `until ${hour(until)}`}.`);
  }
  says.push(`Both agree to keep nothing ${keeps.length ? "else " : ""}of what passes, once it ends. That is a promise: nobody can make the other side erase.`);
  if (again) says.push("Reversible: once it is over, a later invitation may cite it. Whoever saw this one can then tell that the two go together.");
  if (cites) {
    const old = kept.map(String).find((k) => agreementCites(text, k));
    const ended = old && JSON.parse(old);
    says.push(old
      ? `It cites an agreement kept here, "${ended.purpose}", that ended at ${hour(ended.ends.deadline)} at the latest.`
      : "It cites an agreement that is not known here.");
    says.push("That does not prove who invites: compare the six digits.");
  }
  return { purpose, topics: all, fromHost, fromGuest, people, ends, keeps, reversible: again, cites, says };
}

/** How long the invitation waits, from what you asked. */
export function waits(enter, lasts) {
  if (enter !== undefined && !whole(enter, SOONEST, INVITE)) refuse("Malformed");
  return Math.min(enter ?? INVITE, lasts);
}

// The short form, for a QR code: what changes from one invitation to another, and nothing that the protocol always writes alike.

const unhex = (text) => Uint8Array.from(text.match(/../g) ?? [], (two) => parseInt(two, 16));
/** A number, in `n` bytes, the greatest first. */
const number = (value, n) => Uint8Array.from({ length: n }, (_, i) => Math.floor(value / 256 ** (n - 1 - i)) % 256);
/** A text of 1 to 256 bytes: its length less one, then itself. */
const worded = (text) => [number(utf8(text).length - 1, 1), utf8(text)];
const listed = (texts) => [number(texts.length, 1), ...texts.flatMap(worded)];

/** An invitation as a short text, for a QR code. **Whoever sees it has the whole invitation.**
 *  @param way what your program needs to reach you, 200 bytes at most: the link neither reads it nor signs it */
export function short(invite, way = "") {
  const f = read(invite);
  const on = utf8(way);
  if (HIDES.test(way)) refuse("Malformed");
  if (on.length > WAY) refuse("TooLong");
  const parts = [
    [1, (f.again ? 1 : 0) + (f.cites ? 2 : 0) + (f.people ? 4 : 0)], ...[f.zone, f.key, f.exchange, f.secret, f.cites ?? ""].map(unhex),
    number(f.until, 6), number(f.ends, 6), number(f.lasts, 4), ...worded(f.purpose), ...[f.both, f.fromHost, f.fromGuest].flatMap(listed),
    number(f.keeps.length, 1), ...f.keeps.flatMap((k) => [[SIDES.indexOf(k.by)], number(k.until ?? 0, 6), ...worded(k.what), ...worded(k.use)]),
    number(on.length, 1), on,
  ];
  let [text, held, bits] = [MARK, 0, 0];
  for (const byte of parts.flatMap((p) => [...p])) {
    held = (held << 8) | byte;
    for (bits += 8; bits >= 5; held &= (1 << bits) - 1) text += LETTERS[held >> (bits -= 5)];
  }
  if (bits) text += LETTERS[held << (5 - bits)];
  if (text.length > SHORT) refuse("TooLong");
  return text;
}

/** What `short` wrote: `{ invite, way }`. Anything else is refused, `NotAnInvitation`. **The way comes from a stranger**: follow it only when it is
 *  one your program already knows, never an address as it stands. */
export function long(text) {
  const no = () => refuse("NotAnInvitation");
  if (typeof text !== "string" || text.length > SHORT || !text.startsWith(MARK)) no();
  const bytes = [];
  let [held, bits] = [0, 0];
  for (const letter of text.slice(MARK.length)) {
    const five = LETTERS.indexOf(letter);
    if (five < 0) no();
    held = (held << 5) | five;
    if ((bits += 5) >= 8) {
      bytes.push(held >> (bits -= 8));
      held &= (1 << bits) - 1;
    }
  }
  if (held || bits >= 5) no();
  let at = 0;
  const take = (n) => (at + n > bytes.length ? no() : Uint8Array.from(bytes.slice(at, (at += n))));
  const count = (n) => take(n).reduce((sum, b) => sum * 256 + b, 0);
  const string = (n) => {
    try {
      return new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(take(n));
    } catch {
      return no();
    }
  };
  const word = () => string(count(1) + 1);
  const many = (one) => Array.from({ length: count(1) }, one);
  const [version, flags] = take(2);
  if (version !== 1 || flags > 7) no();
  const [zone, key, exchange, secret] = [16, 32, 32, 32].map((n) => hex(take(n)));
  const cites = flags & 2 ? hex(take(32)) : null;
  const [until, ends, lasts, purpose] = [count(6), count(6), count(4), word()];
  const [both, fromHost, fromGuest] = [many(word), many(word), many(word)];
  const keeps = many(() => ({ by: SIDES[count(1)], until: count(6) || null, what: word(), use: word() }));
  const way = string(count(1));
  if (at !== bytes.length || HIDES.test(way)) no();
  let invite;
  try {
    const known = facts({ zone, key, exchange, purpose, terms: both, fromHost, fromGuest, keeps, people: Boolean(flags & 4), again: Boolean(flags & 1), cites, lasts, ends });
    invite = invitation(agreement(known), until, secret);
    if (short(invite, way) !== text) no(); // one way to write each
  } catch (e) {
    if (["OtherTerms", "InvitationEnded"].includes(e.reason)) throw e; // an hour that does not hold: that, and not its shape
    no();
  }
  return { invite, way };
}
