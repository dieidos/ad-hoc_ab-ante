// The whole protocol, from Node. What it offers is in `protocol.js`; a page takes `browser.js`.
import { readFileSync } from "node:fs";
import { start } from "./module.js";

const code = new WebAssembly.Module(readFileSync(new URL("./ad_hoc_ab_ante.wasm", import.meta.url)));
start(new WebAssembly.Instance(code, {}).exports);

export * from "./protocol.js";
