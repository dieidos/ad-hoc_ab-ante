// A222 — what a message builds on: the bytes, the fingerprint, and what is refused.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { fingerprint, fromWire, mentionHolds, Refused, toWire, type Message } from "../src/index.ts";

const V = new Map(
  readFileSync(new URL("../../../../conformity/http-vectors.txt", import.meta.url), "utf8")
    .split("\n")
    .filter((l) => l.includes("=") && !l.startsWith("#"))
    .map((l) => [l.slice(0, l.indexOf("=")), l.slice(l.indexOf("=") + 1)] as const),
);
const v = (k: string): string => V.get(k) ?? assert.fail(`the vector ${k} is missing`);

test("A222 — the link has the bytes and the fingerprints of the file", async () => {
  for (const name of ["a", "b", "reply", "statement"]) {
    const m = fromWire(v(`link.${name}`));
    assert.equal(toWire(m), v(`link.${name}`));
    assert.equal(await fingerprint(m), v(`link.${name}.fingerprint`));
  }
  assert.equal(v("link.a.fingerprint"), v("link.b.fingerprint"));
});

test("A222 — what is refused is refused by its name", () => {
  for (const [k, line] of V) {
    if (!k.startsWith("link.refused.")) continue;
    const [what, text] = JSON.parse(line) as [string, string];
    assert.throws(
      () => fromWire(text),
      (e) => e instanceof Refused && JSON.stringify(e.reason) === JSON.stringify({ refusal: "Malformed", what }),
      k,
    );
  }
});

test("A222 — one byte changed in the message mentioned shows; without a salt nothing is mentioned", async () => {
  const said = fromWire(v("link.statement")) as Extract<Message, { kind: "statement" }>;
  const mention = { id: said.id, fingerprint: await fingerprint(said), as: "supports" as const };
  assert.equal(await mentionHolds(mention, said), true);
  assert.equal(await mentionHolds(mention, { ...said, content: `${said.content}!` }), false);
  const { salt: _, ...bare } = said;
  assert.equal(await mentionHolds(mention, bare), false);
  await assert.rejects(fingerprint(bare), Refused);
});
