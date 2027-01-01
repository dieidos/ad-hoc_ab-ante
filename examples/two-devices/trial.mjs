// What the trials of this folder share: the real browser module, one relay started for the file, and a whole meeting.
import { spawn } from "node:child_process";
import { readFileSync } from "node:fs";
import { after, before } from "node:test";
import init from "./pkg/ad_hoc_ab_ante_wasm.js";
import { invite, join, relay } from "./meet.js";

const here = (name) => new URL(name, import.meta.url);
export let base;
/** The memory of the browser module. */
export let memory;
let server;
before(async () => {
  ({ memory } = await init({ module_or_path: readFileSync(here("pkg/ad_hoc_ab_ante_wasm_bg.wasm")) }));
  server = spawn(process.env.PYTHON ?? "python", [here("serve.py").pathname.replace(/^\/([A-Z]:)/, "$1"), "0"]);
  base = await new Promise((said) => server.stdout.once("data", (d) => said(String(d).trim())));
});
export let finished = false; // no read goes on once everything is played
after(() => { finished = true; server.kill(); });

export const list = () => {
  let kept = "";
  return { read: () => kept, add: (p) => { kept += ` ${p}`; } };
};

/** Both sides at once. `road` is what each uses, `says` what each person answers to the digits. */
export function meet({ host = relay(base), guest = relay(base), says = [true, true], refused } = {}) {
  const digits = [], spent = list();
  let over = false;
  const stopped = () => over || finished;
  let known;
  const room = new Promise((r) => { known = r; });
  const person = (n) => ({ refused, room: known, accept: async (t) => t.members.length === 2, same: async (d) => { digits[n] = d; return says[n]; } });
  const sides = Promise.allSettled([
    invite(host, person(0), "A trial.", stopped).catch((e) => { over = true; throw e; }),
    room.then((r) => join(guest, person(1), r, spent, stopped)).catch((e) => { over = true; throw e; }),
  ]);
  return sides.then(([a, b]) => ({ a, b, digits, spent, room }));
}
