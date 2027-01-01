// Invitations already used, kept by a page: `connect(invite, { used: await usedPage("my-links"), … })`.
//
// Everything is in one transaction of the browser's own base, so two tabs never use the same invitation.
import { clock } from "./agreed.js";
import { AHEAD, inTime, named } from "./used.js";

const FLOOR = "floor";
const done = (asked) => new Promise((yes, no) => {
  asked.onsuccess = () => yes(asked.result);
  asked.onerror = () => no(asked.error);
});

/** A store in the base of this name. The same words as in memory; `add`, `sweep` and `clockChecked` give a promise. */
export async function usedPage(name = "ad-hoc-ab-ante-used") {
  const asked = indexedDB.open(name, 1);
  asked.onupgradeneeded = () => void asked.result.createObjectStore("lines");
  const base = await done(asked);
  base.onversionchange = () => base.close();
  let [seen, lowest] = [new Map(), 0]; // as it was the last time: it refuses early, and `add` alone decides

  /** One step, whole or not at all. `act` gets what is there, and writes; its answer comes once all is on the disk. */
  const step = (act) => new Promise((yes, no) => {
    const all = base.transaction("lines", "readwrite", { durability: "strict" });
    const lines = all.objectStore("lines");
    let [said, wrong] = [undefined, null];
    const [names, values] = [lines.getAllKeys(), lines.getAll()];
    values.onsuccess = () => {
      const there = new Map(names.result.map((n, i) => [n, values.result[i]]));
      let floor = there.get(FLOOR) ?? 0;
      there.delete(FLOOR);
      const write = {
        line: (line, until) => void (there.set(line, until), lines.put(until, line)),
        floor: (at) => void ((floor = at), lines.put(at, FLOOR)),
      };
      try {
        said = act(there, floor, write);
        const now = clock();
        for (const [line, until] of there) {
          if (!(until <= now)) continue;
          if (until > floor) write.floor(until);
          lines.delete(line);
          there.delete(line);
        }
        [seen, lowest] = [there, floor];
      } catch (e) {
        wrong = e;
        all.abort();
      }
    };
    all.oncomplete = () => yes(said);
    all.onabort = () => no(wrong ?? all.error);
  });

  await step(() => {});
  return {
    read(until) {
      if (until !== undefined) inTime(until, lowest);
      return [...seen.keys()].join("\n");
    },
    add: async (line, until) => {
      named(line);
      return step((there, floor, write) => {
        inTime(until, floor);
        if (there.has(line)) return false;
        write.line(line, until);
        return true;
      });
    },
    sweep: () => step(() => {}),
    clockChecked: () => step((_, floor, write) => write.floor(clock() + AHEAD)),
  };
}
