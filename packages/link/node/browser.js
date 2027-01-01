// The twelve words, from a page: `const { connect, listen, terms } = await load();`
//
// It fetches the WebAssembly file beside it, once, and asks nothing else of the network.
import { start } from "./module.js";
import * as steps from "./protocol.js";
import * as words from "./words.js";

let loading;

async function fetched(from) {
  const got = await fetch(from);
  if (!got.ok) throw new Error(`the WebAssembly file was not found (${got.status})`);
  start((await WebAssembly.instantiate(await got.arrayBuffer(), {})).instance.exports);
  return { ...words, steps };
}

/** Gives the words, once the module is there, and `steps`: the whole protocol. After a failure, it may be asked again.
 *  @param from where the WebAssembly file is, if your tools moved it */
export default function load(from = new URL("./ad_hoc_ab_ante.wasm", import.meta.url)) {
  return (loading ??= fetched(from).catch((e) => {
    loading = undefined;
    throw e;
  }));
}
