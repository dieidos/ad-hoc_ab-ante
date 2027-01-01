# 09 — Depending on this repository

> **State: held.** Anybody can read this repository, and depend on it by pinning a commit.

---

## Pin a commit

```toml
ad-hoc-ab-ante-core = { git = "https://github.com/dieidos/ad-hoc_ab-ante", rev = "<commit>" }
```

**The commit is the version.** The number stays `1.0.0` and is corrected in place (A76), so it names several
behaviours. A branch moves under a manifest, and a tag ages under a number that does not (A129).

- Commit the lock file. It records what was really built.
- Moving the pin is a gesture of its own, with what changed read first.
- **All the parts of one product pin the same commit**: the engine, the page and the image. Three revisions side
  by side give three readings of one message.

A port written from the specification notes the commit it was read at, and that of the vectors it replays.

## Reading it

The repository is public: neither an account nor a token is needed, on a computer or in a build chain. No token
enters this repository, and `tools/check-forbidden.sh` looks for the shape of one.

<!-- This line is READ by `tools/check-spec-surface.py`. Only two forms are accepted:
     a `YYYY-MM-DD` date, or the word `none`. Any other spelling puts the guard IN DEFAULT. -->

**expiration: none**

`none` says that no token is used, so none can expire.

The dependency is compiled in: a repository that cannot be reached turns a build chain red, not a running product.

## A local copy instead of the network

```toml
# .cargo/config.toml — not committed. The source block repeats the manifest's own form.
[source.ab-ante-remote]
git = "https://github.com/dieidos/ad-hoc_ab-ante"
rev = "<commit>"
replace-with = "ab-ante-local"

[source.ab-ante-local]
git = "file:///path/to/ad-hoc-ab-ante"
rev = "<commit>"
```

**Lock first, this file second**: cargo refuses to create a lock while a source is replaced. It reads the
committed state of the copy, never the working tree. `[patch]` does not do for this: it still goes to the
network, and it changes the lock.

## Where to take it from

- **From this repository only.** No crate and no package is on a registry yet. One found there under one of our names does not come from us.
- **What it may say of itself** is the table *What has been proven* of [`11`](11-rhizome.md), and nothing more.
