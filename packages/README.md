# Packages

**What it is for.** Installing the protocol in your program. Nothing is on a registry yet: install from this folder.

**What does not go here.** Demonstrations, which are in [`examples`](../examples/README.md), and the Rust source, which is in [`crates`](../crates/README.md).

**Start here.** [`link/node`](link/node/README.md) or [`link/python`](link/python/README.md): twelve words, the same in both.

| Folder | What it is |
|---|---|
| [`link/node`](link/node/README.md) | the link between two programs, for Node |
| [`link/python`](link/python/README.md) | the same link, for Python |
| [`http`](http/README.md) | signed HTTP messages, for a program with a server or without one |
| [`host`](host/README.md) | hosting others: seats, queues, open questions |
| [`types`](types/README.md) | the TypeScript type of what crosses, generated from the Rust source |

`npm/build.mjs` builds what npm would carry of `http` and `host`: JavaScript, and its types. In that folder, once: `npm ci --ignore-scripts`. Then, from the
root: `node packages/npm/build.mjs`. Each package is written in `target/npm`. In your program, install the two together, copied and not
linked: `npm install --install-links <this repository>/target/npm/ad-hoc-ab-ante-http <this repository>/target/npm/ad-hoc-ab-ante-host`. Never `host`
alone: it needs `http`, and does not declare it while nobody holds that name on npm, where a stranger could put a program under it.

`build.py` builds the one WebAssembly file that both `link` packages carry.
