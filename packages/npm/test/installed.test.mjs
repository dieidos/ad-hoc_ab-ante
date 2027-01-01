// The packages as a program receives them: packed, installed in an empty folder without any network, then tried there by the trials of
// `http` and `host` themselves, whose imports name the packages. `node packages/npm/build.mjs` has run before.

import { after, test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const HERE = fileURLToPath(new URL("..", import.meta.url));
const ROOT = join(HERE, "../..");
const HTTP = "ad-hoc-ab-ante-http", HOST = "ad-hoc-ab-ante-host";
const folder = mkdtempSync(join(tmpdir(), "ab-ante-npm-"));
after(() => rmSync(folder, { recursive: true, force: true }));
// On Windows, `npm` is a script that only a shell opens: its own program is run instead.
const npm = (...given) => {
  const at = process.env["npm_execpath"] ?? join(process.execPath, process.platform === "win32" ? "../node_modules/npm/bin/npm-cli.js" : "../../lib/node_modules/npm/bin/npm-cli.js");
  return execFileSync(process.execPath, [at, ...given, "--offline", "--ignore-scripts", "--no-audit", "--no-fund"], { cwd: folder, encoding: "utf8", stdio: ["ignore", "pipe", "inherit"] });
};
const run = (...given) => {
  const env = { ...process.env };
  delete env["NODE_TEST_CONTEXT"];
  return spawnSync(process.execPath, given, { cwd: folder, encoding: "utf8", env });
};

test("both packages pack, and install without a network", () => {
  writeFileSync(join(folder, "package.json"), '{ "name": "a-program", "private": true, "type": "module" }\n');
  const packed = [HTTP, HOST].map((name) => JSON.parse(npm("pack", "--json", join(ROOT, "target/npm", name)))[0]);
  for (const { files } of packed) {
    for (const { path } of files) assert.match(path, /^(package\.json|LICENSE|dist\/[a-z-]+(\.d\.ts|\.js))$/);
  }
  npm("install", ...packed.map(({ filename }) => `./${filename}`));
});

/** What a file takes from elsewhere: Node, a file beside it, or for `host` the package of the messages. In JavaScript nothing is taken later. */
function stays(text, name, file) {
  if (file.endsWith(".js")) assert.doesNotMatch(text, /\bimport\s*\(|\brequire\s*\(|\bcreateRequire\b/, `${name}/${file}`);
  for (const [, at] of text.matchAll(/(?<!["'])\b(?:from|import)\s*\(?\s*["']([^"']*)["']/g)) {
    assert.ok(/^(node:[a-z]+|\.\/[a-z-]+\.(js|ts))$/.test(at) || (name === HOST && at === HTTP), `${name}/${file}: ${at}`);
  }
}

test("the JavaScript leaves for nothing but Node and the other package", () => {
  for (const name of [HTTP, HOST]) {
    const dist = join(folder, "node_modules", name, "dist");
    for (const file of readdirSync(dist)) stays(readFileSync(join(dist, file), "utf8"), name, file);
  }
  const ways = ['import x from "unknown";', 'import{x}from"unknown";', 'export * from "unknown";', 'import "unknown";', 'await import("unknown");', "await import(name);",
    'require("unknown");', 'import { createRequire } from "node:module";', 'import { x } from "../unknown.js";', `import { x } from "${HTTP}";`];
  for (const way of ways) assert.throws(() => stays(`const a = 1;\n${way}\n`, HTTP, "index.js"), assert.AssertionError, way);
  assert.throws(() => stays('export declare const x: import("unknown").X;', HTTP, "index.d.ts"), assert.AssertionError);
});

const NAMES = {
  http: { "../src/index.ts": HTTP, "../src/client.ts": `${HTTP}/client`, "../src/destination.ts": `${HTTP}/destination`, "../src/zone.ts": `${HTTP}/zone` },
  host: { "../src/index.ts": HOST, "../src/sqlite.ts": `${HOST}/sqlite`, "../../../http/node/src/index.ts": HTTP, "../../../http/node/src/client.ts": `${HTTP}/client` },
};
const conformity = pathToFileURL(join(ROOT, "conformity")).href;

/** The trials of a folder, whose imports name the packages. Nothing of the sources may be reached from them. */
function trials(from) {
  mkdirSync(join(folder, from), { recursive: true });
  const names = readdirSync(join(ROOT, "packages", from, "node/test")).filter((name) => name === "fake-signer.ts" || (name.endsWith(".test.ts") && name !== "two-languages.test.ts"));
  for (const name of names) {
    let text = readFileSync(join(ROOT, "packages", from, "node/test", name), "utf8");
    for (const [path, called] of Object.entries(NAMES[from])) text = text.replaceAll(`"${path}"`, `"${called}"`);
    text = text.replaceAll("../../../../conformity", conformity);
    // One trial reads the text of the program itself: here, the JavaScript.
    text = text.replaceAll("`../src/${name}`", `\`../node_modules/${HTTP}/dist/\${name}\``).replaceAll('["index.ts", "client.ts"]', '["index.js", "client.js"]');
    assert.equal(/["'`][./]*\/src\//.test(text), false, `${name} still reaches the sources`);
    writeFileSync(join(folder, from, name), text);
  }
  return names.filter((name) => name.endsWith(".test.ts")).map((name) => join(from, name));
}

for (const [from, floor] of [["http", 121], ["host", 68]]) {
  test(`the trials of ${from} pass on what is installed`, () => {
    const files = trials(from);
    const { status, stdout } = run("--experimental-strip-types", "--no-warnings", "--test", "--test-reporter=tap", ...files);
    assert.equal(status, 0, stdout);
    assert.ok(Number(/^# pass (\d+)$/m.exec(stdout)?.[1]) >= floor, `fewer trials than ${floor}`);
  });
}

test("a program in TypeScript reads their types", () => {
  const program = `import { type Message, toWire, Refused } from "${HTTP}";
import { attachByKey } from "${HTTP}/client";
import { destinationAllowed } from "${HTTP}/destination";
import { covered } from "${HTTP}/zone";
import { Host, MemoryStore, type HostOptions } from "${HOST}";
import { SqliteStore } from "${HOST}/sqlite";
export const wire: (message: Message) => string = toWire;
export const stores = [MemoryStore, SqliteStore];
export type Options = HostOptions;
export const all = [Refused, attachByKey, destinationAllowed, covered, Host];
`;
  writeFileSync(join(folder, "program.ts"), program);
  writeFileSync(join(folder, "wrong.ts"), `import { toWire } from "${HTTP}";\ntoWire(7);\n`);
  const tsc = createRequire(join(HERE, "build.mjs")).resolve("typescript/bin/tsc");
  const check = (file) => run(tsc, "--noEmit", "--strict", "--target", "ES2022", "--module", "nodenext", "--types", "node", "--typeRoots", join(HERE, "node_modules/@types"), file);
  const good = check("program.ts");
  assert.equal(good.status, 0, good.stdout);
  assert.match(check("wrong.ts").stdout, /wrong\.ts\(2,8\): error TS2345/);
});
