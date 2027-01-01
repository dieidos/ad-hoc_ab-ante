// The receipt (chapter 17): the bytes of the file, what is refused, and what a reader is told, piece by piece.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { checkReceipt, fingerprint, fromWire, mentionHolds, type Message, NAME_MAX, pieceOf, Refused, SENTENCE_MAX, toWire } from "../src/index.ts";

const V = new Map(
  readFileSync(new URL("../../../../conformity/http-vectors.txt", import.meta.url), "utf8")
    .split("\n")
    .filter((l) => l.startsWith("receipt."))
    .map((l) => [l.slice(0, l.indexOf("=")), l.slice(l.indexOf("=") + 1)] as const),
);
const v = (k: string): string => V.get(k)!;
const statement = (k: string) => fromWire(v(k)) as Extract<Message, { kind: "statement" }>;

test("a receipt has the bytes and the fingerprint of the file, and is part of what a mention holds to", async () => {
  assert.equal(toWire(statement("receipt.joiners")), v("receipt.joiners"));
  for (const name of ["statement", "verifies"]) {
    assert.equal(toWire(statement(`receipt.${name}`)), v(`receipt.${name}`));
    assert.equal(await fingerprint(statement(`receipt.${name}`)), v(`receipt.${name}.fingerprint`));
  }
  const said = statement("receipt.statement");
  const [mention] = statement("receipt.verifies").builds_on!;
  assert.equal(await mentionHolds(mention!, said), true);
  assert.equal(await mentionHolds(mention!, { ...said, receipt: { ...said.receipt!, how: "Otherwise." } }), false);
  const { receipt: _, ...bare } = said;
  assert.equal(await mentionHolds(mention!, bare), false);
});

test("what is refused is refused by its name, at reading and at writing", () => {
  let tried = 0;
  for (const [k, line] of V) {
    if (k.startsWith("receipt.half_")) assert.throws(() => fromWire(line), Refused, k);
    if (!k.startsWith("receipt.refused.")) continue;
    const [what, text] = JSON.parse(line) as [string, string];
    const named = (e: unknown): boolean => e instanceof Refused && JSON.stringify(e.reason) === JSON.stringify({ refusal: "Malformed", what });
    assert.throws(() => fromWire(text), named, k);
    tried += 1;
  }
  assert.equal(tried, 52);
  const said = statement("receipt.statement");
  const named = (name: string, how = "a") => toWire({ ...said, receipt: { of: [{ name, fingerprint: "ab".repeat(32) }], how, with: said.receipt!.with } });
  assert.throws(() => named("../a"), /malformed receipt/);
  assert.ok(named("é".repeat(NAME_MAX / 2), "a".repeat(SENTENCE_MAX)));
});

test("a reader is told what its own bytes say, and nothing held is never the same", async () => {
  const { receipt } = statement("receipt.statement");
  const held = new Map(Object.entries(JSON.parse(v("receipt.held")) as Record<string, string>).map(([k, b]) => [k, new Uint8Array(Buffer.from(b, "base64"))]));
  const flat = (c: Awaited<ReturnType<typeof checkReceipt>>) => [...c.of, ...c.with].map(({ name, seen }) => [name, seen]);
  assert.deepEqual(flat(await checkReceipt(receipt!, held)), JSON.parse(v("receipt.checked")));
  assert.ok(flat(await checkReceipt(receipt!, new Map())).every(([, seen]) => seen === "not_held"));
  assert.deepEqual(await pieceOf("answers.csv", held.get("answers.csv")!), receipt!.of[0]);
});
