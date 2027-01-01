# Tools

**What it is for.** Checking this repository before a change is accepted.

**What does not go here.** Anything a user of the protocol needs.

**Start here.** `sh tools/verify.sh`, from the root: it runs every check, and names each one it could not run.

What each check protects is in [`GUARDS.md`](GUARDS.md).

`requirements.txt` names, by their fingerprints, the Python tools that the online check installs.
