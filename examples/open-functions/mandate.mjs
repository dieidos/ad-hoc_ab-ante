// What a person allows, read once: the mandate, its layers and its functions. Then the terms that follow from it, and the
// judgement of the terms somebody else proposes. Nothing here is ever given to the AI.
import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";

const NAME = /^[a-z0-9][a-z0-9_-]{0,31}$/;
const HIDDEN = /[\p{Cc}\p{Cf}\p{Zl}\p{Zp}\p{Cs}\p{Co}\p{Cn}\p{Default_Ignorable_Code_Point}]/u;
// What would change how the function's process runs, or where it goes, is never handed to it.
const NOT_AN_ENV = /^(NODE|LD_|DYLD|SSL|PATH$|UV_)|PROXY/;
const LAYER_MAX = 20_000, SOURCE_MAX = 200_000;
export const CLOCKS = 120;
/** The longest name `more` may carry: a layer's. */
export const MORE_MAX = 32;
export const bytes = (text) => Buffer.byteLength(text, "utf8");

const wrong = (what) => new Error(`MANDATE ${what}`);
function keys(object, what, wanted, optional = []) {
  if (typeof object !== "object" || object === null || Array.isArray(object)) throw wrong(what);
  for (const k of wanted) if (!Object.hasOwn(object, k)) throw wrong(`${what}: ${k} is missing`);
  for (const k of Object.keys(object)) if (![...wanted, ...optional].includes(k)) throw wrong(`${what}: ${k} is unknown`);
  return object;
}
const line = (v, what, max = 120) => {
  if (typeof v !== "string" || v === "" || bytes(v) > max || HIDDEN.test(v)) throw wrong(what);
  return v;
};
const name = (v, what) => {
  if (typeof v !== "string" || !NAME.test(v)) throw wrong(what);
  return v;
};
const names = (v, what) => {
  if (!Array.isArray(v) || v.length < 1 || v.length > 16 || new Set(v).size !== v.length) throw wrong(what);
  return v.map((x) => name(x, what));
};
const whole = (v, what, min, max) => {
  if (!Number.isInteger(v) || v < min || v > max) throw wrong(what);
  return v;
};
const text = (path, max, what) => {
  const read = readFileSync(path);
  if (read.length > max) throw wrong(`${what} is too long`);
  return new TextDecoder("utf-8", { fatal: true }).decode(read);
};

/** This computer only, compared once parsed: `http://localhost@elsewhere` is elsewhere. */
export function relayOf(address) {
  const url = new URL(address);
  if (url.protocol !== "http:" || url.hostname !== "localhost" || url.username || url.password ||
    url.pathname !== "/" || url.search || url.hash) throw wrong("relay: this computer only, http://localhost:<port>");
  return url;
}

export function load(path) {
  const file = resolve(path);
  const at = (p) => resolve(dirname(file), line(p, "a path", 1000));
  const m = keys(JSON.parse(text(file, 100_000, "the mandate")), "file",
    ["role", "for", "purpose", "relay", "minutes", "asker_provider", "peer", "offers", "calls", "limits"]);
  const provider = (v, what) => (v === null ? null : line(v, what, 60));
  const peer = keys(m.peer, "peer", ["role", "asker_provider"]);
  const limits = keys(m.limits, "limits", ["runs", "text_bytes", "output_bytes", "seconds"]);
  const offers = Object.entries(keys(m.offers, "offers", [], Object.keys(m.offers))).map(([n, o]) => {
    keys(o, n, ["says", "provider", "function", "env", "expected", "layers"]);
    if (!Array.isArray(o.env) || !o.env.every((e) => /^[A-Z][A-Z0-9_]*$/.test(e) && !NOT_AN_ENV.test(e))) throw wrong(`${n}: env`);
    if (!Array.isArray(o.layers) || o.layers.length < 1 || o.layers.length > 8) throw wrong(`${n}: layers`);
    const path = at(o.function);
    const layers = o.layers.map((l) => {
      keys(l, `${n}: layer`, ["name", "file", "yes"]);
      if (!["given", "ask"].includes(l.yes)) throw wrong(`${n}: yes`);
      return { name: name(l.name, `${n}: layer`), yes: l.yes, text: text(at(l.file), LAYER_MAX, "a layer") };
    });
    names(layers.map((l) => l.name), `${n}: layers`);
    return {
      name: name(n, "a function"), says: line(o.says, `${n}: says`, 200), provider: provider(o.provider, `${n}: provider`),
      path, source: text(path, SOURCE_MAX, "a function"), env: [...o.env], expected: names(o.expected, `${n}: expected`), layers,
    };
  });
  const calls = Object.entries(keys(m.calls, "calls", [], Object.keys(m.calls))).map(([n, c]) => {
    keys(c, n, ["says", "provider", "expected", "layers"]);
    return {
      name: name(n, "a function"), says: line(c.says, `${n}: says`, 200), provider: provider(c.provider, `${n}: provider`),
      expected: names(c.expected, `${n}: expected`), layers: names(c.layers, `${n}: layers`),
    };
  });
  if (offers.length + calls.length < 1) throw wrong("nothing offered, nothing called");
  if (calls.some((c) => offers.some((o) => o.name === c.name))) throw wrong("one name, offered and called");
  if (m.role === peer.role) throw wrong("the two roles are the same");
  return {
    role: name(m.role, "role"), for: line(m.for, "for", 100), purpose: line(m.purpose, "purpose", 200), relay: relayOf(m.relay),
    minutes: whole(m.minutes, "minutes", 1, 720), asker_provider: provider(m.asker_provider, "asker_provider"),
    peer: { role: name(peer.role, "peer"), asker_provider: provider(peer.asker_provider, "peer: asker_provider") }, offers, calls,
    limits: {
      runs: whole(limits.runs, "runs", 1, 100), text_bytes: whole(limits.text_bytes, "text_bytes", 1, 1200),
      output_bytes: whole(limits.output_bytes, "output_bytes", 64, 65_536), seconds: whole(limits.seconds, "seconds", 1, 600),
    },
  };
}

/** Who else receives something, in words: a model's provider reads what its model reads. */
function providers(m) {
  const runs = (f, role) => f.provider && `${f.provider}, whose model runs ${f.name} for ${role}`;
  const asks = (p, role) => p && `${p}, whose model asks for ${role}`;
  return [
    ...m.offers.map((f) => runs(f, m.role)), ...m.calls.map((f) => runs(f, m.peer.role)),
    asks(m.asker_provider, m.role), asks(m.peer.asker_provider, m.peer.role),
  ].filter(Boolean);
}

/** The terms a mandate leads to: a question to whoever offers, an answer to whoever asked, and nothing else. */
export function terms(m, host, { zone, key, exchange, deadline, seconds, purpose, onward }) {
  const all = [
    ...m.offers.map((f) => [f.name, m.role, m.peer.role]), ...m.calls.map((f) => [f.name, m.peer.role, m.role]),
  ].sort(([a], [b]) => (a < b ? -1 : 1));
  const pass = (kind, from, to, space) => ({ from, to: [to], kind, spaces: [space], codes: ["more"], mentions: ["continues"] });
  const roles = [m.role, m.peer.role].sort();
  return {
    spec: "ad-hoc-ab-ante-zone/1", zone, revision: 1, follows: null, purpose, host: { key, exchange, role: host, successor: null },
    members: roles.map((role) => ({ role, places: 1, nature: "program", needed: true })), spaces: all.map(([f]) => f),
    passes: all.flatMap(([f, owner, asker]) => [pass("solicitation", asker, owner, f), pass("reply", owner, asker, f)]),
    onward: [...new Set(onward ?? providers(m))].sort(), reads: "after", renewal: seconds,
    ends: { deadline, event: null, closed_by: "any" }, ends_without: roles, keeps: [], clear: "everything",
  };
}

const flat = (v) => JSON.stringify(v, (_, x) =>
  x && typeof x === "object" && !Array.isArray(x) ? Object.fromEntries(Object.entries(x).sort(([a], [b]) => (a < b ? -1 : 1))) : x);

/** The terms proposed must be **these**, whatever the invitation carries. Only the zone, the host's keys, the purpose and the hour
 *  may differ, the hour never later than one's own. Gives the lines of `onward` the mandate does not know: shown apart. */
export function judge(t, m, now) {
  const known = providers(m);
  const mine = terms(m, m.peer.role, {
    zone: t.zone, key: t.host?.key, exchange: t.host?.exchange, deadline: t.ends?.deadline, seconds: t.renewal, purpose: t.purpose,
    onward: t.onward,
  });
  const latest = now + m.minutes * 60 + CLOCKS;
  if (flat(t) !== flat(mine) || t.ends.deadline > latest || t.ends.deadline <= now) throw new Error("OTHER_TERMS");
  if (!known.every((p) => t.onward.includes(p))) throw new Error("A_PROVIDER_IS_NOT_SAID");
  return t.onward.filter((p) => !known.includes(p));
}
