// The invitations this person's desks used, and the doors they opened: names only, on the disk, so that they hold after a restart
// (chapter 14). Two desks may be open at once, so reading and writing are one gesture, under a lock.
import { closeSync, fsyncSync, openSync, readFileSync, rmSync, writeSync } from "node:fs";
import { join } from "node:path";

const LINE = /^(spent|opened) [0-9a-f]{64}$/;
const wait = (ms) => Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, ms);

export class Spent {
  #file;
  #lock;

  constructor(home) {
    this.#file = join(home, "invitations");
    this.#lock = join(home, "invitations.lock");
  }

  /** `use(names)` gets the names already there, for this kind, and gives the one to add, or nothing. */
  once(kind, use) {
    let lock;
    for (let i = 0; lock === undefined; i++) {
      try {
        lock = openSync(this.#lock, "wx", 0o600);
      } catch (e) {
        // Windows says EPERM for a lock being removed.
        if (!["EEXIST", "EPERM"].includes(e.code) || i >= 40) {
          throw new Error(`The list of invitations is held by another desk. If none is open, remove ${this.#lock}`);
        }
        wait(50);
      }
    }
    try {
      const lines = this.#read();
      const name = use(lines.filter((l) => l.startsWith(`${kind} `)).map((l) => l.slice(kind.length + 1)));
      if (name === undefined) return;
      const line = `${kind} ${name}`;
      if (!LINE.test(line)) throw new Error("NOT_A_NAME");
      if (lines.includes(line)) throw new Error("Spent");
      const file = openSync(this.#file, "a", 0o600);
      try {
        writeSync(file, `${line}\n`);
        fsyncSync(file);
      } finally {
        closeSync(file);
      }
    } finally {
      closeSync(lock);
      rmSync(this.#lock);
    }
  }

  /** What cannot be read whole is a refusal, never an empty list. */
  #read() {
    let text;
    try {
      text = readFileSync(this.#file, "utf8");
    } catch (e) {
      if (e.code === "ENOENT") return [];
      throw e;
    }
    const lines = text.split("\n");
    if (lines.pop() !== "" || !lines.every((l) => LINE.test(l))) throw new Error(`Not a list of invitations: ${this.#file}`);
    return lines;
  }
}
