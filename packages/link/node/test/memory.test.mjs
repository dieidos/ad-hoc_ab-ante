// What the module of the Node package holds once a link ends: `node --test packages/link/node/test/memory.test.mjs`. The whole memory is searched.
import assert from "node:assert/strict";
import { test } from "node:test";

// The package keeps its module to itself: the instance and the random bytes are seen as they are made.
let memory;
const drawn = [];
const { Instance } = WebAssembly;
WebAssembly.Instance = function (code, given) {
  const made = new Instance(code, given);
  memory = made.exports.memory;
  return made;
};
const draw = crypto.getRandomValues.bind(crypto);
crypto.getRandomValues = (into) => {
  draw(into);
  drawn.push(Buffer.from(into));
  return into;
};
const { connect, listen } = await import("../index.js");

const SENTENCE = "the orange heron reads at noon";
const PURPOSE = "Two blue kettles, on a boat.";
const lies = (raw) => {
  const all = Buffer.from(memory.buffer);
  return [raw, Buffer.from(raw.toString("hex")), Buffer.from(raw.toString("base64").replace(/=+$/, "").slice(0, -1))].some((form) => all.includes(form));
};
const text = (said) => lies(Buffer.from(said));
/** How many private keys lie there: 32 bytes, at any place they may have been taken from. */
const keys = () => drawn.filter((d) => d.length >= 32)
  .flatMap((d) => Array.from({ length: (d.length - 24) >> 3 }, (_, i) => d.subarray(8 * i, 8 * i + 32))).filter(lies).length;

test("a link that nobody holds is given up, its unread letters with it", async () => {
  drawn.length = 0;
  const left = async () => {
    let b;
    const a = listen({ purpose: PURPOSE, terms: ["ask"], confirm: () => true, send: (t) => queueMicrotask(() => b.receive(t)) });
    b = connect(a.invite, { confirm: () => true, send: (t) => queueMicrotask(() => a.receive(t)) });
    for (let i = 0; i < 100 && b.state !== "open"; i++) await new Promise((r) => setTimeout(r, 10));
    b.publish("ask", SENTENCE);
    assert.equal(keys(), 4);
    return [new WeakRef(a), new WeakRef(b)];
  };
  const sides = await left();
  for (let i = 0; i < 100 && (sides.some((s) => s.deref()) || keys()); i++) {
    await new Promise((r) => setTimeout(r, 20));
    globalThis.gc?.();
  }
  assert.deepEqual([sides.map((s) => s.deref()), keys(), text(PURPOSE)], [[undefined, undefined], 0, false]);
});

for (const [ends, more] of [["a side closes", {}], ["the hour comes", { lasts: 4 }]]) {
  test(`neither a key nor a text stays in the module: ${ends}`, async () => {
    drawn.length = 0;
    let b;
    const a = listen({ purpose: PURPOSE, terms: ["ask"], confirm: () => true, send: (t) => queueMicrotask(() => b.receive(t)), ...more });
    b = connect(a.invite, { confirm: () => true, send: (t) => queueMicrotask(() => a.receive(t)) });
    a.subscribe("ask", (q) => q, { answers: true });
    assert.equal(await b.call("ask", SENTENCE + "\n".repeat(300)), SENTENCE + "\n".repeat(300));
    // Handed over, the text is gone. The control: two keys a side, and the purpose, are found while the link lasts.
    assert.deepEqual([text(SENTENCE), text(PURPOSE), keys()], [false, true, 4]);
    if (more.lasts) await new Promise((r) => setTimeout(r, 4_400)); // and nobody touches the links
    else {
      a.close();
      await new Promise((r) => setTimeout(r, 50));
    }
    assert.deepEqual([text(SENTENCE), text(PURPOSE), keys()], [false, false, 0]);
    assert.deepEqual([a.state, b.state], ["closed", "closed"]);
  });
}
