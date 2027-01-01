# Types

**What it is for.** Giving a TypeScript program the exact shape of what crosses: `Outgoing`, four fields and not one more.

**What does not go here.** Anything written by hand. `Outgoing.ts` is generated from the Rust source, and the check chain refuses a copy that differs.

**Start here.** `import type { Outgoing } from "./Outgoing";`. The Rust side is in [`ad-hoc-ab-ante-mcp`](../../crates/ad-hoc-ab-ante-mcp/).
