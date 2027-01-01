// Builds what npm would carry, from the TypeScript sources of `http` and `host`: JavaScript, and its types. Node does not read a `.ts`
// file inside `node_modules`. Once: `npm ci --ignore-scripts` in this folder. Then: `node packages/npm/build.mjs`.
//
// Each package is written whole in `target/npm/<its name>`. Nothing is published from here, and each manifest stays private.

import { execFileSync } from "node:child_process";
import { copyFileSync, cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = fileURLToPath(new URL(".", import.meta.url));
const ROOT = join(HERE, "../..");
const HTTP = "ad-hoc-ab-ante-http";
const require = createRequire(import.meta.url);
const TSC = require.resolve("typescript/bin/tsc");
const compiled = (path, end) => path.replace(/^\.\/src\/(.+)\.ts$/, `./dist/$1${end}`);

export const OUT = join(ROOT, "target", "npm");

function build(folder) {
  const from = join(ROOT, "packages", folder, "node");
  const { scripts: _, ...manifest } = JSON.parse(readFileSync(join(from, "package.json"), "utf8"));
  const to = join(OUT, manifest.name);
  const work = join(OUT, "work", folder);
  for (const old of [to, work]) rmSync(old, { recursive: true, force: true });
  mkdirSync(to, { recursive: true });
  cpSync(join(from, "src"), work, { recursive: true });
  // In this repository `host` takes the messages in the folder beside. Installed, it takes them from their package.
  if (folder === "host") writeFileSync(join(work, "http.ts"), `export * from "${HTTP}";\n`);
  const config = {
    compilerOptions: {
      target: "ES2022", lib: ["ES2022", "DOM"], module: "nodenext", moduleResolution: "nodenext",
      strict: true, noUncheckedIndexedAccess: true, erasableSyntaxOnly: true, verbatimModuleSyntax: true,
      rewriteRelativeImportExtensions: true, declaration: true, newLine: "lf",
      types: ["node"], typeRoots: [join(HERE, "node_modules", "@types")],
      paths: folder === "host" ? { [HTTP]: [join(OUT, HTTP, "dist", "index.d.ts")] } : {},
      rootDir: ".", outDir: join(to, "dist"),
    },
    include: ["*.ts"],
  };
  writeFileSync(join(work, "package.json"), '{ "type": "module" }\n');
  writeFileSync(join(work, "tsconfig.json"), JSON.stringify(config));
  execFileSync(process.execPath, [TSC, "-p", work], { stdio: "inherit" });
  manifest.exports = Object.fromEntries(
    Object.entries(manifest.exports).map(([name, path]) => [name, { types: compiled(path, ".d.ts"), default: compiled(path, ".js") }]),
  );
  manifest.files = ["dist"];
  writeFileSync(join(to, "package.json"), `${JSON.stringify(manifest, null, 2)}\n`);
  copyFileSync(join(ROOT, "LICENSE"), join(to, "LICENSE"));
  console.log(`${manifest.name}: ${Object.keys(manifest.exports).join(" ")}`);
}

build("http");
build("host");
