# Crates

**What it is for.** Reading or using the core of the protocol, in Rust.

**What does not go here.** The Node and Python packages, which are in [`packages`](../packages/README.md).

**Start here.** [`ad-hoc-ab-ante-link`](ad-hoc-ab-ante-link/README.md), the twelve words. Then [the overview](../spec/overview.md#the-crates), which says what each crate does.

To depend on one, read [chapter 9](../spec/09-access.md).

⚠️ **Before giving away a file you built** from `ad-hoc-ab-ante-ffi`, or any other binary: Rust writes in it the folders of the computer that
built it, your account name included. Build with `--remap-path-prefix`, as [`packages/build.py`](../packages/build.py) does, then search the
file for your name.
