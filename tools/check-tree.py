#!/usr/bin/env python3
"""Is the root still the one that was decided, and does every folder say what it is for? (A228)

Usage: python tools/check-tree.py   (0 if the tree holds, 1 otherwise)

It asks git what the repository holds, filed or not yet, and never the disk: a build left there is nobody's folder. It does not judge
whether a file is in the RIGHT folder: the README of each folder says that, and a person reads it.
"""
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FOLDERS = ("quickstart", "examples", "packages", "integrations", "spec", "conformity", "crates", "tools")
FILES = {".gitattributes", ".gitignore", "Cargo.lock", "Cargo.toml", "LICENSE", "README.md", "README.fr.md", "CONTRIBUTING.md",
         "SECURITY.md", "CHANGELOG.md"}
NEEDED = ("LICENSE", "README.md", "CONTRIBUTING.md", "SECURITY.md", "CHANGELOG.md")
SAYS = ("**What it is for.**", "**What does not go here.**", "**Start here.**")


def main():
    asked = subprocess.run(["git", "ls-files", "-z", "-co", "--exclude-standard"], cwd=ROOT, capture_output=True)
    names = [n for n in asked.stdout.decode("utf-8").split("\0") if n and os.path.exists(os.path.join(ROOT, *n.split("/")))]
    folders = {n.split("/")[0] for n in names if "/" in n}
    files = {n for n in names if "/" not in n}
    allowed = set(FOLDERS) | {".github"}

    faults = ["the folder `%s` is not one of the %d" % (f, len(FOLDERS)) for f in sorted(folders - allowed)]
    faults += ["the file `%s` does not belong at the root" % f for f in sorted(files - FILES)]
    faults += ["the folder `%s` is gone" % f for f in FOLDERS if f not in folders]
    faults += ["the file `%s` is gone" % f for f in NEEDED if f not in files]

    def read(name):
        if name not in names:
            return None
        with open(os.path.join(ROOT, *name.split("/")), encoding="utf-8") as f:
            return f.read()

    where = read("CONTRIBUTING.md") or ""
    table = re.findall(r"^\| \[`([\w-]+)`\]\(", where, re.M)
    if table != list(FOLDERS):
        faults.append("the table of CONTRIBUTING.md names %s" % (", ".join(table) or "no folder"))
    for folder in FOLDERS:
        page = read(folder + "/README.md")
        if page is None:
            faults.append("`%s` has no README.md" % folder)
            continue
        faults += ["`%s/README.md` does not say: %s" % (folder, s) for s in SAYS if s not in page]
    if faults:
        print("[REFUSED] the tree is not the one that was decided\n  " + "\n  ".join(faults))
        return 1
    print("tree: clean - %d folders, %d files at the root" % (len(folders - {".github"}), len(files)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
