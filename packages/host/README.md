# Hosting others

**What it is for.** Standing behind the door: who has a seat, what waits for each, which questions are open, what was already seen. The rules are in [chapter 18](../../spec/18-hosting.md).

**What does not go here.** The messages and the participant, which are in [`http`](../http/README.md): each host stands on them. A web framework: you give the path, the headers and the raw body, and it gives a status and a body.

**Start here.** In Python, from the root: `python -m pip install ./packages/http/python ./packages/host/python`, together, never `host` alone. In TypeScript, import [`src/index.ts`](node/src/index.ts), with Node 22.6 or newer, and leave the `http` folder beside this one, or [build the two packages](../README.md).

| | Python | TypeScript | Rust |
|---|---|---|---|
| the host | [`ad_hoc_ab_ante_host`](python/ad_hoc_ab_ante_host/__init__.py) | [`index.ts`](node/src/index.ts) | [`ad-hoc-ab-ante-host`](../../crates/ad-hoc-ab-ante-host/) |
| its store in one file | in it, `SqliteStore` | [`sqlite.ts`](node/src/sqlite.ts), with Node 22.13 or newer | [`ad-hoc-ab-ante-host-sqlite`](../../crates/ad-hoc-ab-ante-host-sqlite/) |

The three write the same file: what one kept, another goes on with, once the first has stopped.
