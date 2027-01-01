# The core in a page

**What it is for.** Seeing the two regimes in a few clicks: what comes up now, and what was prepared.

**What does not go here.** A link between two devices: that is [`two-devices`](../two-devices/README.md). Here, everything stays in one page.

**Start here.** From the root, with Rust and `wasm-pack`:

```sh
python packages/build.py --browser examples/browser-demo/pkg
python -m http.server 8000 --bind localhost --directory examples/browser-demo
```

Then open `http://localhost:8000`. If the build never ends, look at the disk: `wasm-pack` 0.15.0 was seen turning in circles when it writes to an
exFAT one. Give a folder on another disk.
