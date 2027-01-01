// A desk: one participant, started by its person in a terminal opened outside the AI's application.
//   node --experimental-strip-types desk.mjs mandate.json open
//   node --experimental-strip-types desk.mjs mandate.json join CODE
import { existsSync, mkdirSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { load } from "./mandate.mjs";
import { serve } from "./mcp.mjs";
import { Person, realTerminal } from "./person.mjs";
import { road } from "./road.mjs";
import { Room } from "./room.mjs";
import { run } from "./run.mjs";
import { Spent } from "./spent.mjs";

/** Where the names of the invitations and the token stay: never in a repository, never in a folder copied elsewhere. */
export function homeOf(path = join(homedir(), ".ad-hoc-ab-ante")) {
  const home = resolve(path);
  if (/dropbox|onedrive|google ?drive|icloud|nextcloud|syncthing/i.test(home)) throw new Error(`A synchronised folder: ${home}`);
  for (let at = home; ; at = dirname(at)) {
    if (existsSync(join(at, ".git")) && at !== homedir()) throw new Error(`Inside a repository: ${home}`);
    if (at === dirname(at)) break;
  }
  mkdirSync(home, { recursive: true, mode: 0o700 });
  return home;
}

/** The token files of desks that were killed: theirs is erased when they stop, not when they are cut. One whose process lives stays. */
export function sweep(home) {
  for (const name of readdirSync(home)) {
    const pid = Number(/^mcp-([1-9][0-9]*)\.json$/.exec(name)?.[1]);
    if (!pid) continue;
    try {
      process.kill(pid, 0); // asks, and stops nothing
    } catch (e) {
      if (e.code === "ESRCH") rmSync(join(home, name), { force: true });
    }
  }
}

async function main() {
  const [path, how, code] = process.argv.slice(2);
  if (!path || !(how === "open" || (how === "join" && /^[A-Z0-9]{6}$/.test(code ?? "")))) {
    throw new Error("Usage: desk.mjs mandate.json open | desk.mjs mandate.json join CODE");
  }
  let room, door, file;
  const clean = () => {
    room?.running?.stop();
    if (file) rmSync(file, { force: true });
  };
  const quit = async (status = 0) => {
    await room?.leave().catch(() => {});
    door?.close();
    process.exit(status);
  };
  process.on("exit", clean);
  for (const signal of ["SIGINT", "SIGTERM", "SIGHUP", "SIGBREAK"]) process.on(signal, () => void quit());
  const person = new Person(realTerminal(() => void quit()));
  const mandate = load(path);
  const home = homeOf();
  sweep(home);
  room = new Room({ mandate, person, road: road(mandate.relay), spent: new Spent(home), run, changed: (what) => what.ended && void quit() });
  await (how === "open" ? room.host() : room.join(code));
  if (mandate.calls.length) {
    door = await serve(room);
    file = join(home, `mcp-${process.pid}.json`);
    writeFileSync(file, JSON.stringify({ mcpServers: { "open-functions": {
      type: "http", url: `http://localhost:${door.port}/mcp`, headers: { Authorization: `Bearer ${door.token}` },
    } } }), { mode: 0o600, flag: "wx" });
    person.tell(`Your AI asks through this file, erased when this window closes:\n${file}`);
  }
}

if (import.meta.main ?? process.argv[1] === import.meta.filename) {
  main().catch((e) => {
    console.error(`\r\nStopped: ${String(e.message).replace(/[^ -~]/g, "?")}`);
    process.exit(1);
  });
}
