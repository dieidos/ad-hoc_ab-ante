// Invitations already used: one serves once. What every store of them does alike, and the one in this program's memory.
import { clock, INVITE } from "./agreed.js";
import { Refused } from "./protocol.js";

/** How far ahead an invitation may end: its fifteen minutes, and two for clocks apart. */
export const AHEAD = INVITE + 120;

/** Refuses an invitation that ended, by the clock or by the floor. **The floor** is the latest end among the lines erased: a clock set back does not
 *  bring an invitation to life again. Too far ahead, it says that the clock was wrong before, or is now. */
export function inTime(until, floor, now = clock()) {
  if (!Number.isSafeInteger(until)) throw new Refused("Malformed");
  if (floor > now + AHEAD) throw new Refused("ClockWentBack");
  if (until <= Math.max(floor, now)) throw new Refused("InvitationEnded");
}
/** A line: 64 hexadecimal digits, and nothing else, since it may become the name of a file. */
export function named(line) {
  if (typeof line !== "string" || !/^[0-9a-f]{64}$/.test(line)) throw new Refused("Malformed");
}

/** A store in this program's memory. It is the one used unless you give another, and it forgets with the program. */
export function usedHere() {
  const lines = new Map();
  let floor = 0;
  return {
    /** All that was kept, one a line. Refuses an invitation that ended. */
    read(until) {
      if (until !== undefined) inTime(until, floor);
      return [...lines.keys()].join("\n");
    },
    /** Looks for this line and keeps it, in one go: true when it was not there yet. */
    add(line, until) {
      named(line);
      inTime(until, floor);
      this.sweep();
      if (lines.has(line)) return false;
      lines.set(line, until);
      return true;
    },
    /** Erases the lines whose hour has come. */
    sweep() {
      for (const [line, until] of lines) {
        if (until > clock()) continue;
        floor = Math.max(floor, until);
        lines.delete(line);
      }
    },
    /** After `ClockWentBack`, **once a person has checked the hour of this device**. Nothing already erased serves again, so an invitation must
     *  be new: one of fifteen minutes, made two minutes from now. */
    clockChecked() {
      floor = clock() + AHEAD;
    },
  };
}
