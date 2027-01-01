// The one WebAssembly file, as JavaScript asks it. Nothing here belongs to Node or to a browser.

/** The protocol says no. `reason` says why: `Closed`, `Double`, `NotAllowed("solicitation")`… */
export class Refused extends Error {
  constructor(reason) {
    super(reason);
    this.name = "Refused";
    this.reason = reason;
  }
}

/** The module stopped. What it held is lost, and every later call throws this: start the program again. */
export class Broken extends Error {
  name = "Broken";
}

const read = new TextDecoder();
const write = new TextEncoder();
let wasm;
let broken = false;

/** Said once, by the file that loads the module: `steps.js` from Node, `browser.js` from a page. */
export const start = (exports) => void (wasm ??= exports);
export const stopped = () => broken;

/** Secret bytes, from the system. */
export const randomBytes = (n) => crypto.getRandomValues(new Uint8Array(n));
export const hex = (bytes) => Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
export const utf8 = (text) => write.encode(text);

export function ask(what, on, ...given) {
  if (broken) throw new Broken("the module stopped");
  const asked = { do: what, with: given.map((g) => (g instanceof Uint8Array ? hex(g) : g ?? null)) };
  if (on !== undefined) asked.on = on;
  const text = write.encode(JSON.stringify(asked));
  let said;
  try {
    const to = wasm.take(text.length) >>> 0;
    if (!to) throw new RangeError("a text too long");
    // The memory may move at each call: it is looked up again each time.
    new Uint8Array(wasm.memory.buffer, to, text.length).set(text);
    const both = BigInt.asUintN(64, wasm.call(to, text.length));
    const [at, n] = [Number(both >> 32n), Number(both & 0xffffffffn)];
    said = JSON.parse(read.decode(new Uint8Array(wasm.memory.buffer, at, n)));
    wasm.give(at, n);
  } catch (e) {
    if (!(e instanceof WebAssembly.RuntimeError)) throw e;
    broken = true;
    throw new Broken("the module stopped", { cause: e });
  }
  if ("refused" in said) throw new Refused(said.refused);
  return said.ok;
}
