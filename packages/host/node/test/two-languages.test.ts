// The first proof of chapter 11, on one machine: a host in one language, a participant in TypeScript, two processes. The host
// is killed in the middle and started again on its file: no message twice, none lost, and one answer recorded once. The last
// trial starts it again **in another language** each time: the three hosts write the same file, and keep the same rules.
//
// The Rust host is built before: `cargo build -p ad-hoc-ab-ante-host-sqlite --example serve_host`. Its path is given in
// `AB_ANTE_RUST_HOST`; without it, the trials that need it are skipped, and say so. The Rust participant likewise:
// `cargo build -p ad-hoc-ab-ante-http --features client --example participant`, then `AB_ANTE_RUST_PARTICIPANT`.

import { after, test } from "node:test";
import assert from "node:assert/strict";
import { spawn, type ChildProcessWithoutNullStreams } from "node:child_process";
import { once } from "node:events";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";
import { Answered, attachByKey, detachByKey, read, readHeld, reply, type StreamFetch } from "../../../http/node/src/client.ts";

const here = (path: string): string => fileURLToPath(new URL(path, import.meta.url));
const RUST = process.env["AB_ANTE_RUST_HOST"] ?? "";
const PARTICIPANT = process.env["AB_ANTE_RUST_PARTICIPANT"] ?? "";
type Language = "Python" | "TypeScript" | "Rust";
const STARTS: Record<Language, string[]> = {
  Python: [process.env["PYTHON"] ?? "python", here("../../python/tests/serve_host.py")],
  TypeScript: [process.execPath, "--experimental-strip-types", "--no-warnings", here("./serve-host.ts")],
  Rust: [RUST],
};
const folder = mkdtempSync(join(tmpdir(), "ab-ante-"));
const now = (): number => Math.floor(Date.now() / 1000);
type Said = Record<string, unknown>;

/** The host's process: each line it writes is kept, and `until` waits for the one that carries a word. */
class HostProcess {
  readonly #process: ChildProcessWithoutNullStreams;
  readonly said: Said[] = [];
  #waiting: (() => void)[] = [];
  error = "";

  constructor(language: Language, port: number, file: string) {
    const [program, ...given] = STARTS[language];
    this.#process = spawn(program!, [...given, String(port), join(folder, file)]);
    this.#process.stderr.on("data", (d) => (this.error += String(d)));
    createInterface({ input: this.#process.stdout }).on("line", (line) => {
      this.said.push(JSON.parse(line) as Said);
      this.#waiting.splice(0).forEach((again) => again());
    });
    this.#process.on("exit", () => this.#waiting.splice(0).forEach((again) => again()));
  }

  async until(word: string, value?: unknown): Promise<Said> {
    for (;;) {
      const found = this.said.find((s) => word in s && (value === undefined || s[word] === value));
      if (found) return found;
      assert.equal(this.#process.exitCode ?? this.#process.signalCode, null, `the host stopped: ${this.error}`);
      await new Promise<void>((again) => this.#waiting.push(again));
    }
  }

  order(order: Said): void {
    this.#process.stdin.write(`${JSON.stringify(order)}\n`);
  }

  /** Not asked to stop: killed. */
  async kill(): Promise<void> {
    if (this.#process.exitCode !== null || this.#process.signalCode !== null) return;
    this.#process.kill("SIGKILL");
    await once(this.#process, "exit");
  }
}

const running = new Set<HostProcess>();
after(async () => {
  for (const host of running) await host.kill();
  rmSync(folder, { recursive: true, force: true });
});

/** @param lives the language of the host at first, after the first cut, and after the second */
async function throughTwoCuts(lives: [Language, Language, Language]): Promise<void> {
  const file = `${lives.join("-")}.db`;
  const start = (life: number, port: number): HostProcess => {
    const started = new HostProcess(lives[life]!, port, file);
    running.add(started);
    return started;
  };
  let host = start(0, 0);
  const port = Number((await host.until("port"))["port"]);
  host.order({ invite: true });
  const { key, participant } = await host.until("key");
  const base = `http://localhost:${port}`;
  const wanted = { platform: "webhook", endpoint: null, spaces: ["board"], ab_ante: "pull", ad_hoc: "pull" } as const;
  const ticket = await attachByKey(fetch, base, String(key), wanted);

  // A stranger, then somebody who holds a key. Each host refuses, goes on, and keeps nothing the next one could not read.
  const post = async (path: string, body: string, accept = "application/json"): Promise<number> =>
    (await fetch(`${base}/${path}`, { method: "POST", headers: { accept, "x-ab-ante-key": String(key) }, body })).status;
  const hostile = async (): Promise<void> => {
    for (const body of ['{"ticket":{"toString":null,"valueOf":null}}', '{"ticket":[]}', '{"ticket":{}}', "null", "{"]) {
      assert.equal(await post("key/detach", body), 400);
      assert.equal(await post("read", body, "text/event-stream"), 400);
    }
    assert.equal(await post("key/attach", JSON.stringify({ ...wanted, spaces: ["board.\ud800"] })), 400);
  };
  await hostile();

  for (let n = 1; n <= 5; n += 1) host.order({ say: `m-${n}` });
  host.order({ ask: "q-1", to: participant });
  await host.until("asked");

  // The caller of chapter 13: it keeps the last cursor, and opens again from it when the network failed.
  const heard: string[] = [];
  let failures = 0;
  const hear = async (cursor: string | null): Promise<void> => {
    try {
      for await (const h of readHeld(fetch as StreamFetch, ticket, "ad_hoc", cursor, now)) {
        assert.ok(h.kind === "message" && h.message.kind === "statement");
        cursor = h.cursor;
        heard.push(h.message.id);
        if (heard.length === 3) await host.kill(); // while others wait behind it
        if (heard.length === 8) return;
      }
    } catch (e) {
      if (!(e instanceof TypeError)) throw e; // `fetch` says a cut by a TypeError
      failures += 1;
      await new Promise((r) => setTimeout(r, 100));
      return hear(cursor);
    }
  };
  const reading = hear(null);
  while (failures === 0) await new Promise((r) => setTimeout(r, 20));
  host = start(1, port);
  await host.until("port");
  for (let n = 6; n <= 8; n += 1) host.order({ say: `m-${n}` });
  await reading;
  assert.deepEqual(heard, [1, 2, 3, 4, 5, 6, 7, 8].map((n) => `m-${n}`));

  // The question survived the cut. The answer to its reply is lost: sent again, it gets the same, and counts once.
  await hostile();
  const page = await read(fetch, ticket, "ab_ante", null, now());
  const asked = page.messages[0]!;
  assert.ok(asked.kind === "solicitation" && asked.answer);
  const yes = {
    id: "r-1", solicitation: asked.id, answer: asked.answer, outcome: "accept", expected: "yes", codes: {}, sentence: null,
    provenance: "dictated",
  } as const;
  const first = await reply(fetch, ticket, yes, now());
  await host.kill();
  const recorded = host.said.filter((s) => "recorded" in s);
  host = start(2, port);
  await host.until("port");
  assert.deepEqual(await reply(fetch, ticket, yes, now()), first);
  assert.deepEqual([...recorded, ...host.said.filter((s) => "recorded" in s)], [{ recorded: "r-1", value: "yes" }]);

  assert.ok(await detachByKey(fetch, base, String(key), ticket.attachment));
  await assert.rejects(read(fetch, ticket, "ad_hoc", null, now()), Answered);
}

const SAME: Language[] = ["Python", "TypeScript", "Rust"];
for (const language of SAME) {
  test(`a ${language} host and a TypeScript participant, through two cuts`, { timeout: 60_000, skip: language === "Rust" && !RUST && "AB_ANTE_RUST_HOST is not given" },
    () => throughTwoCuts([language, language, language]));
}
const TURNS: [Language, Language, Language][] = [["Python", "TypeScript", "Rust"], ["TypeScript", "Rust", "Python"], ["Rust", "Python", "TypeScript"]];
for (const lives of TURNS) {
  test(`one file, three hosts in turn: ${lives.join(", then ")}`, { timeout: 60_000, skip: !RUST && "AB_ANTE_RUST_HOST is not given" }, () => throughTwoCuts(lives));
}

/** The participant in Rust, in its own process: it subscribes, hears through one cut, answers twice, and leaves. */
async function rustParticipant(language: Language): Promise<void> {
  const file = `${language}-rust-participant.db`;
  const start = (port: number): HostProcess => {
    const started = new HostProcess(language, port, file);
    running.add(started);
    return started;
  };
  let host = start(0);
  const port = Number((await host.until("port"))["port"]);
  host.order({ invite: true });
  const { key, participant } = await host.until("key");
  const there = spawn(PARTICIPANT, [`http://localhost:${port}`, String(key), "8"]);
  const said: Said[] = [];
  let error = "";
  there.stderr.on("data", (d) => (error += String(d)));
  createInterface({ input: there.stdout }).on("line", (line) => said.push(JSON.parse(line) as Said));
  const done = once(there, "close");
  const until = async (count: number, word: string): Promise<void> => {
    while (said.filter((s) => word in s).length < count) {
      assert.equal(there.exitCode, null, `the participant stopped: ${error}`);
      await new Promise((r) => setTimeout(r, 10));
    }
  };
  try {
    await until(1, "attached");
    for (let n = 1; n <= 5; n += 1) host.order({ say: `m-${n}` });
    host.order({ ask: "q-1", to: participant });
    await host.until("asked");
    await until(5, "heard");
    await host.kill();
    await until(1, "cut");
    host = start(port);
    await host.until("port");
    for (let n = 6; n <= 8; n += 1) host.order({ say: `m-${n}` });
    assert.deepEqual(await done, [0, null], error);
    assert.deepEqual(said.filter((s) => "heard" in s).map((s) => s["heard"]), [1, 2, 3, 4, 5, 6, 7, 8].map((n) => `m-${n}`));
    assert.deepEqual(said.slice(-2), [{ replied: true }, { detached: true }]);
    assert.deepEqual(host.said.filter((s) => "recorded" in s), [{ recorded: "r-1", value: "yes" }]);
  } finally {
    there.kill();
    await host.kill();
  }
}
for (const language of SAME) {
  const missing = !PARTICIPANT ? "AB_ANTE_RUST_PARTICIPANT is not given" : language === "Rust" && !RUST && "AB_ANTE_RUST_HOST is not given";
  test(`a ${language} host and a Rust participant, through one cut`, { timeout: 60_000, skip: missing }, () => rustParticipant(language));
}
