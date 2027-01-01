// The TypeScript port replays `conformity/http-vectors.txt` — the same bytes as the crate, both ways.

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import {
  SPEC, TOLERANCE_S, Refused, checkExpected, comesIn, fromWire, half, heldEvent, importSecret, pageFromWire,
  pageToWire, secretFromText, sign, toWire, verify, type Message, type Reply, type Solicitation,
} from "../src/index.ts";
import { destinationAllowed } from "../src/destination.ts";

const file = fileURLToPath(new URL("../../../../conformity/http-vectors.txt", import.meta.url));
const vectors = new Map<string, string>();
for (const line of readFileSync(file, "utf8").split(/\r?\n/)) {
  if (line.startsWith("#") || line.trim() === "") continue;
  const i = line.indexOf("=");
  vectors.set(line.slice(0, i), line.slice(i + 1));
}
const v = (k: string): string => {
  const x = vectors.get(k);
  assert.ok(x !== undefined, `the vector ${k} is missing`);
  return x;
};

const refusalOf = (f: () => unknown): unknown => {
  try {
    f();
  } catch (e) {
    if (e instanceof Refused) return e.reason;
    throw e;
  }
  return undefined;
};

const refusalOfAsync = async (p: Promise<unknown>): Promise<unknown> => {
  try {
    await p;
  } catch (e) {
    if (e instanceof Refused) return e.reason;
    throw e;
  }
  return undefined;
};

test("the Standard Webhooks example is signed and verified as the standard says", async () => {
  const secret = secretFromText(v("sig.secret"));
  const ts = Number(v("sig.timestamp"));
  assert.equal(await sign(secret, v("sig.id"), ts, v("sig.body")), v("sig.signature"));
  await verify(secret, v("sig.id"), v("sig.timestamp"), v("sig.signature"), v("sig.body"), ts);
});

test("a rotated header verifies; a tampered body does not; a stale timestamp is refused", async () => {
  const secret = secretFromText(v("sig.secret"));
  const ts = Number(v("sig.timestamp"));
  const header = `v1,AAAA ${v("sig.signature")}`;
  await verify(secret, v("sig.id"), v("sig.timestamp"), header, v("sig.body"), ts);
  assert.deepEqual(await refusalOfAsync(verify(secret, v("sig.id"), v("sig.timestamp"), header, "{}", ts)), {
    refusal: "Unsigned",
  });
  for (const now of [ts + TOLERANCE_S + 1, ts - TOLERANCE_S - 1]) {
    assert.deepEqual(
      await refusalOfAsync(verify(secret, v("sig.id"), v("sig.timestamp"), v("sig.signature"), v("sig.body"), now)),
      { refusal: "Stale" },
    );
  }
});

test("A213 — a candidate that is not base64, or not 32 bytes, never matches; a bad secret is named", async () => {
  const secret = secretFromText(v("sig.secret"));
  const ts = Number(v("sig.timestamp"));
  const signature = v("sig.signature");
  for (const header of ["v1,!!!", `v1,${signature.slice(3, -4)}`, `v2,${signature.slice(3)}`, ""]) {
    assert.deepEqual(await refusalOfAsync(verify(secret, v("sig.id"), v("sig.timestamp"), header, v("sig.body"), ts)), {
      refusal: "Unsigned",
    }, header);
  }
  for (const text of ["whsec_", "whsec_!!!", "nope"]) {
    assert.deepEqual(refusalOf(() => secretFromText(text)), { refusal: "Malformed", what: "secret" }, text);
  }
});

test("A215 — a secret is 24 to 64 bytes once decoded: the file's 23 and 65 are refused, the bounds pass", () => {
  for (const key of ["refuse.secret_short", "refuse.secret_long"]) {
    assert.deepEqual(refusalOf(() => secretFromText(v(key))), { refusal: "Malformed", what: "secret" }, key);
  }
  assert.equal(secretFromText(v("sig.secret")).length, 24);
  const written = (n: number): string => "whsec_" + btoa(String.fromCharCode(...new Uint8Array(n).fill(7)));
  for (const [n, ok] of [[23, false], [24, true], [64, true], [65, false]] as const) {
    if (ok) assert.equal(secretFromText(written(n)).length, n);
    else assert.deepEqual(refusalOf(() => secretFromText(written(n))), { refusal: "Malformed", what: "secret" }, String(n));
  }
});

test("N1 — without WebCrypto (a page outside a secure context), sign and verify refuse by name, with no fallback", async () => {
  const secret = secretFromText(v("sig.secret"));
  const ts = Number(v("sig.timestamp"));
  const real = Object.getOwnPropertyDescriptor(globalThis, "crypto");
  assert.ok(real?.configurable, "the test needs to take WebCrypto away");
  for (const absent of [undefined, { getRandomValues: () => new Uint8Array(0) }]) {
    Object.defineProperty(globalThis, "crypto", { value: absent, configurable: true, writable: true });
    try {
      assert.deepEqual(await refusalOfAsync(sign(secret, v("sig.id"), ts, v("sig.body"))), { refusal: "CryptoUnavailable" });
      assert.deepEqual(
        await refusalOfAsync(verify(secret, v("sig.id"), v("sig.timestamp"), v("sig.signature"), v("sig.body"), ts)),
        { refusal: "CryptoUnavailable" },
      );
    } finally {
      Object.defineProperty(globalThis, "crypto", real as PropertyDescriptor);
    }
  }
  assert.equal(await sign(secret, v("sig.id"), ts, v("sig.body")), v("sig.signature"));
});

test("A213 — the message, its wire and its signature need no `node:` module (one port for a page and Node)", () => {
  for (const name of ["index.ts", "client.ts"]) {
    const text = readFileSync(fileURLToPath(new URL(`../src/${name}`, import.meta.url)), "utf8")
      .split("\n")
      .filter((line) => !/^\s*(\/\/|\*|\/\*)/.test(line))
      .join("\n");
    assert.equal(/from\s+["']node:|require\(|\bBuffer\b/.test(text), false, name);
  }
});

const KINDS = [
  ["wire.notice", "ab_ante", false],
  ["wire.solicitation", "ab_ante", false],
  ["wire.solicitation_role", "ab_ante", false],
  ["wire.solicitation_codes", "ab_ante", false],
  ["wire.statement", "ad_hoc", false],
  ["wire.reply", "ad_hoc", true],
  ["wire.reply_codes", "ad_hoc", true],
  ["wire.observation", "ad_hoc", true],
  ["wire.ask", "ad_hoc", true],
] as const;

test("every kind has the bytes of the file both ways, its half and its direction", () => {
  for (const [key, h, incoming] of KINDS) {
    const m = fromWire(v(key));
    assert.ok(v(key).startsWith(`{"spec":"${SPEC}",`), key);
    assert.equal(toWire(m), v(key), key);
    assert.equal(half(m), h, key);
    assert.equal(comesIn(m), incoming, key);
  }
});

test("a page has the bytes of the file both ways", () => {
  assert.equal(pageToWire(pageFromWire(v("wire.page"))), v("wire.page"));
});

test("strict reading names what is wrong", () => {
  const cases: [string, string][] = [
    ["refuse.extra_key", "wire keys"],
    ["refuse.other_spec", "spec"],
    ["refuse.unknown_kind", "kind"],
    ["refuse.by_hand", "provenance"],
    ["refuse.ask_generated", "provenance"],
    ["refuse.reply_empty_codes", "codes"],
    ["refuse.solicitation_empty_codes", "codes"],
    ["refuse.solicitation_zero_bound", "codes"],
    ["refuse.reply_codes_key_underscore", "codes"],
    ["refuse.observation_codes_key_underscore", "codes"],
    ["refuse.ask_codes_key_underscore", "codes"],
  ];
  for (const [key, what] of cases) {
    assert.deepEqual(refusalOf(() => fromWire(v(key))), { refusal: "Malformed", what }, key);
  }
});

const asked = (): Solicitation => {
  const m = pageFromWire(v("wire.page")).messages.find((x) => x.kind === "solicitation");
  assert.ok(m && m.kind === "solicitation");
  return m;
};

test("a reply is read against the solicitation it answers", () => {
  const reply = fromWire(v("wire.reply")) as Reply;
  assert.deepEqual(reply.codes, {});
  checkExpected(reply, asked());
  assert.deepEqual(refusalOf(() => checkExpected({ ...reply, expected: "maybe" }, asked())), { refusal: "Unexpected" });
  assert.deepEqual(refusalOf(() => checkExpected({ ...reply, outcome: "decline" }, asked())), { refusal: "Unexpected" });
  checkExpected({ ...reply, outcome: "decline", expected: null }, asked());
});

test("A214 — a reply's codes go only under the keys and bounds the solicitation named", () => {
  const reply = fromWire(v("wire.reply_codes")) as Reply;
  assert.deepEqual(reply.codes, { idea: "i-12", path: "3-7-9", reaction: "joy" });
  assert.ok(reply.expected !== null);
  const bounded: Solicitation = { ...asked(), expected: [reply.expected], codes: { idea: 8, path: 5, reaction: 3 } };
  checkExpected(reply, bounded);
  assert.deepEqual(refusalOf(() => checkExpected(reply, { ...bounded, codes: {} })), { refusal: "Unexpected" }, "no key named");
  const invalidCodes: Reply["codes"][] = [
    { idea: "i-12", path: "3-7-9-1" }, // longer than its bound
    { idea: "i 12" }, // a space
    { idea: "i-é" }, // not ASCII
    { idea: "i\u0007" }, // not printable
    { other: "x" }, // a key not named
    { toString: "x" }, // a key not named, whatever the prototype holds
  ];
  for (const codes of invalidCodes) {
    assert.deepEqual(refusalOf(() => checkExpected({ ...reply, codes }, bounded)), { refusal: "Unexpected" }, JSON.stringify(codes));
  }
});

test("A214 — a solicitation names its codes between expected and expiry, absent when empty, bounds ≥ 1", () => {
  const base = asked();
  assert.equal(toWire(base).includes('"codes"'), false);
  const named: Solicitation = { ...base, codes: { reaction: 3, idea: 8 } };
  const wire = toWire(named);
  assert.ok(wire.includes('"expected":["yes","no"],"codes":{"idea":8,"reaction":3},"expiry":'), wire);
  assert.deepEqual(fromWire(wire), named);
  for (const bad of ['{}', '{"idea":0}', '{"idea":-1}', '{"idea":1.5}', '{"idea":"8"}', '{"":8}', '[]', 'null']) {
    const text = wire.replace('"codes":{"idea":8,"reaction":3}', `"codes":${bad}`);
    assert.deepEqual(refusalOf(() => fromWire(text)), { refusal: "Malformed", what: "codes" }, bad);
  }
});

test("A212 — a held event per kind that goes out has the bytes of the file; its signature is the push's", async () => {
  const secret = secretFromText(v("sig.secret"));
  const ts = Number(v("sig.timestamp"));
  for (const kind of ["notice", "solicitation", "statement"]) {
    const message = kind === "solicitation" ? asked() : fromWire(v(`wire.${kind}`));
    const event = await heldEvent(secret, v("sig.id"), ts, message, "c-41");
    assert.equal(event, JSON.parse(v(`held.${kind}`)) as string, kind);
    const data = JSON.parse(event.split("\n")[2]!.slice("data: ".length)) as Record<string, string>;
    await verify(secret, data["webhook-id"]!, data["webhook-timestamp"]!, data["webhook-signature"]!, data["body"]!, ts);
  }
});

test("A214 — the file's replies are read against wire.solicitation_codes: one holds, each check.* is Unexpected", () => {
  const asked = fromWire(v("wire.solicitation_codes")) as Solicitation;
  checkExpected(fromWire(v("wire.reply_codes")) as Reply, asked);
  for (const key of ["check.unexpected_key", "check.too_long", "check.not_printable"]) {
    assert.deepEqual(refusalOf(() => checkExpected(fromWire(v(key)) as Reply, asked)), { refusal: "Unexpected" }, key);
  }
});

test("A214 — a key of codes begins with a letter or a digit", () => {
  for (const key of ["_x", "-x", "x y", "é"]) {
    const wire = v("wire.solicitation_codes").replace('"codes":{', `"codes":{${JSON.stringify(key)}:3,`);
    assert.deepEqual(refusalOf(() => fromWire(wire)), { refusal: "Malformed", what: "codes" }, key);
  }
});

test("A218 — every reader refuses a key of codes the rule refuses, an observation's and an ask's too", () => {
  for (const name of ["wire.observation", "wire.ask"]) {
    for (const key of ["__proto__", "_x", "-x", "x y", "é", ""]) {
      const wire = v(name).replace('"codes":{', `"codes":{${JSON.stringify(key)}:"x",`);
      assert.deepEqual(refusalOf(() => fromWire(wire)), { refusal: "Malformed", what: "codes" }, `${name} ${key}`);
    }
    const read = fromWire(v(name)) as Message & { codes: Record<string, string> };
    assert.equal(Object.getPrototypeOf(read.codes), Object.prototype, `${name} reads as before`);
  }
});

test("A212 — the file's cursors with CR and NUL are refused", async () => {
  const secret = secretFromText(v("sig.secret"));
  const notice = fromWire(v("wire.notice"));
  for (const key of ["refuse.cursor_cr", "refuse.cursor_nul"]) {
    const cursor = JSON.parse(v(key)) as string;
    assert.deepEqual(await refusalOfAsync(heldEvent(secret, "w-1", 1, notice, cursor)), { refusal: "Malformed", what: "cursor" }, key);
  }
});

test("A212 — a held event refuses an empty cursor, a line break in it, and an empty id: never cleaned", async () => {
  const secret = secretFromText(v("sig.secret"));
  const notice = fromWire(v("wire.notice"));
  for (const [id, cursor, what] of [
    ["w-1", "", "cursor"], ["w-1", "c-41\nid: c-0", "cursor"], ["w-1", "c-41\r", "cursor"], ["", "c-41", "id"],
  ] as const) {
    assert.deepEqual(await refusalOfAsync(heldEvent(secret, id, 1, notice, cursor)), { refusal: "Malformed", what }, cursor);
  }
});

test("chapter 12, the secret in a page — the imported key signs alike and cannot be exported", async () => {
  const key = await importSecret(v("sig.secret"));
  const ts = Number(v("sig.timestamp"));
  assert.equal(key.extractable, false);
  assert.deepEqual([...key.usages].sort(), ["sign", "verify"]);
  await assert.rejects(crypto.subtle.exportKey("raw", key));
  assert.equal(await sign(key, v("sig.id"), ts, v("sig.body")), v("sig.signature"));
  await verify(key, v("sig.id"), v("sig.timestamp"), v("sig.signature"), v("sig.body"), ts);
});

test("the destinations of the file are allowed or refused as it says", () => {
  // An IPv4 address is written with dashes in the vector (A31); `-` reads as `.`.
  const read = (ip: string): string => ip.replaceAll("-", ".");
  for (const ip of v("dest.allowed").split(",")) assert.equal(destinationAllowed(read(ip)), true, ip);
  for (const ip of v("dest.refused").split(",")) assert.equal(destinationAllowed(read(ip)), false, ip);
});

test("A218 — every writer refuses a key the rule refuses, before anything is written, whatever the kind", () => {
  const kinds = ["wire.solicitation_codes", "wire.reply_codes", "wire.observation", "wire.ask"];
  for (const name of kinds) {
    const m = fromWire(v(name)) as Message & { codes: Record<string, unknown> };
    assert.equal(toWire(m), v(name), `${name} as it was`);
    const value = m.kind === "solicitation" ? 3 : "x";
    for (const key of ["__proto__", "_x", "-x", "x y", "é", ""]) {
      const codes = Object.fromEntries([...Object.entries(m.codes), [key, value]]);
      assert.deepEqual(refusalOf(() => toWire({ ...m, codes } as Message)), { refusal: "Malformed", what: "codes" }, `${name} ${key}`);
    }
  }
});
