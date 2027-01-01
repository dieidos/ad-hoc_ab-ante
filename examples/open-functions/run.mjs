// One run of a function, in a process of its own: the bytes read at the start, an environment made from nothing, no console, a
// deadline on both sides. It does not lock a hostile program in: the person chooses the function (DESIGN.md).
import { spawn, spawnSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

/** What the process runs first, given on its input. The function comes by the channel: nothing is read from the disk, nothing is an
 *  argument. Its deadline is in a thread, so that a function that never yields is stopped too, even when the desk was killed. */
const FIRST = `
import { registerHooks } from "node:module";
import { Worker } from "node:worker_threads";
registerHooks({ resolve(name, from, next) {
  if (!name.startsWith("node:") && !name.startsWith("data:")) throw new Error("only the modules built into Node");
  return next(name, from);
} });
process.once("disconnect", () => process.exit(4));
process.stdout.on("error", () => process.exit(4));
process.once("message", async ({ source, input, ms }) => {
  new Worker("setTimeout(() => process.kill(process.pid, 'SIGKILL'), " + Number(ms) + ")", { eval: true });
  const { default: run } = await import("data:text/javascript;base64," + Buffer.from(source).toString("base64"));
  process.stdout.write(JSON.stringify(await run(input)) + "\\n");
});
process.send("ready");
`;

/** Stops a process and all it started. */
function stopTree({ pid, exitCode, signalCode }) {
  if (process.platform === "win32") {
    if (exitCode !== null || signalCode !== null) return; // its number may already be another's
    spawnSync(join(process.env.SystemRoot ?? "C:\\Windows", "System32", "taskkill.exe"), ["/PID", String(pid), "/T", "/F"], {
      stdio: "ignore", windowsHide: true,
    });
  } else {
    try {
      process.kill(-pid, "SIGKILL");
    } catch {
      // already gone
    }
  }
}

/** Gives `{ done, stop }`: `done` is what the function returned, or throws the reason, for the owner's eyes only. */
export function run(offer, input, { seconds, output_bytes }) {
  const env = {};
  for (const name of offer.env) {
    if (process.env[name] === undefined) return { done: Promise.reject(new Error(`${name} is not set`)), stop() {} };
    env[name] = process.env[name];
  }
  const folder = mkdtempSync(join(tmpdir(), "open-function-"));
  const child = spawn(process.execPath, ["--input-type=module", "-"], {
    cwd: folder, env, detached: true, windowsHide: true, shell: false, stdio: ["pipe", "pipe", "pipe", "ipc"],
  });
  let stop;
  const done = new Promise((answer, failed) => {
    let out = Buffer.alloc(0), errors = 0, over = false;
    // The tree is stopped before anything is given back: a late answer has nobody to come from.
    const end = (error, value) => {
      if (over) return;
      over = true;
      clearTimeout(timer);
      if (child.pid !== undefined) stopTree(child);
      try {
        rmSync(folder, { recursive: true, force: true, maxRetries: 5, retryDelay: 50 });
      } catch {
        // an empty folder in the temporary one
      }
      if (error) failed(new Error(errors ? `${error} (${errors} bytes on its error output)` : error));
      else answer(value);
    };
    const timer = setTimeout(() => end("too long"), seconds * 1000);
    stop = () => end("stopped");
    child.on("error", () => end("did not start"));
    child.on("exit", () => end("ended without an answer"));
    child.stdin.on("error", () => {});
    child.stderr.on("data", (d) => (errors += d.length));
    child.stdout.on("data", (d) => {
      out = Buffer.concat([out, d]);
      const at = out.indexOf(10);
      if ((at < 0 ? out.length : at) > output_bytes) return end("too much output");
      if (at < 0) return;
      try {
        end(null, JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(out.subarray(0, at))));
      } catch {
        end("its output is not JSON");
      }
    });
    child.once("message", () => child.send({ source: offer.source, input, ms: (seconds + 2) * 1000 }, () => {}));
    child.stdin.end(FIRST);
  });
  return { done, stop };
}
