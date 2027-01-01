// Invitations already used, kept in a folder: `connect(invite, { used: usedFolder("…/used"), … })`.
//
// No lock, so nothing stays locked when a program dies: one file for each invitation, which the system lets only one program create. The folder is on
// this device's own disk: neither a network, nor a folder kept the same elsewhere, nor a copy put back.
import { closeSync, fsyncSync, mkdirSync, openSync, readdirSync, readFileSync, unlinkSync, writeSync } from "node:fs";
import { join } from "node:path";
import { clock } from "./agreed.js";
import { AHEAD, inTime, named } from "./used.js";

const WINDOWS = process.platform === "win32";
const OLD = 3_600; // how long a former floor stays, in seconds: another program may be reading the folder

function stored(path, flags, text) {
  const file = openSync(path, flags, 0o600);
  try {
    if (text !== undefined) writeSync(file, text);
    fsyncSync(file);
  } finally {
    closeSync(file);
  }
}

/** Creates a file, or says that it was there. Once it returns, it is on the disk; on Windows, a power cut was not tried. */
function create(folder, name, text) {
  try {
    stored(join(folder, name), "wx", text);
  } catch (e) {
    if (e.code === "EEXIST") return false;
    throw e;
  }
  if (!WINDOWS) stored(folder, "r");
  return true;
}

function erase(path) {
  try {
    unlinkSync(path);
  } catch (e) {
    // Gone already, or held by another program, which Windows refuses: the next time erases it.
    if (!["ENOENT", "EPERM", "EBUSY", "EACCES"].includes(e.code)) throw e;
  }
}

/** When a line ends. Empty or unreadable, it stays, and refuses. */
function ends(path) {
  try {
    const text = readFileSync(path, "utf8");
    return /^\d{1,16}$/.test(text) ? Number(text) : Infinity;
  } catch {
    return Infinity;
  }
}

/** A store in this folder, made if needed. The same words as in memory: `read`, `add`, `sweep`, `clockChecked`. */
export function usedFolder(folder) {
  mkdirSync(folder, { recursive: true, mode: 0o700 });
  const floors = () => readdirSync(folder).filter((n) => /^floor-\d{1,16}$/.test(n)).map((n) => Number(n.slice(6)));
  const floor = () => Math.max(0, ...floors());
  const lines = () => readdirSync(folder).filter((n) => /^[0-9a-f]{64}$/.test(n));
  const store = {
    read(until) {
      if (until !== undefined) inTime(until, floor());
      return lines().join("\n");
    },
    add(line, until) {
      named(line);
      inTime(until, floor());
      if (!create(folder, line, String(until))) return false;
      // Another program may have erased this very line just before: its floor was written first, so it is seen now.
      inTime(until, floor());
      store.sweep();
      return true;
    },
    sweep() {
      const now = clock();
      const over = lines().map((n) => [join(folder, n), ends(join(folder, n))]).filter(([, until]) => until <= now);
      if (!over.length) return;
      const top = Math.max(floor(), ...over.map(([, until]) => until));
      create(folder, `floor-${top}`);
      for (const [path] of over) erase(path);
      for (const f of floors()) if (f < top - OLD) erase(join(folder, `floor-${f}`));
    },
    clockChecked() {
      const top = clock() + AHEAD;
      create(folder, `floor-${top}`);
      for (const f of floors()) if (f > top) erase(join(folder, `floor-${f}`));
    },
  };
  store.sweep();
  return store;
}
