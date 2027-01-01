#!/bin/sh
# Does the CI still hold what it promises? — A113
#
# ⚠️ `.github/workflows/verify.yml` was read by **no guard**. Yet it carries two promises whose
#    disappearance would be **silent**:
#
#      ① `VERIFY_STRICT=1` — without it, a SKIPPED step becomes tolerable again on the runner, and
#         the whole mechanism of A78 goes dark without a single line turning red;
#      ② `workflow_dispatch` **alone** — the return of an `on: push` would undo A106's decision.
#
# 🔑 And the CI now runs only **on request** (A106). A broken or weakened file would therefore wait
#    for the next manual launch to be seen.
#
#    *What runs only on request must be guarded by something other than its own pass.*
#
# 📌 This guard does not validate the YAML — and does not claim to. It checks the **contract**, that
#    is to say what this file was written to hold. *A guard announcing more than it measures is a
#    guard people will take on trust.*
#
# Usage: sh tools/check-ci-contract.sh   (0 if the contract holds, 1 otherwise)

set -u
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root" || exit 2
fault=0
file=".github/workflows/verify.yml"

if [ ! -f "$file" ]; then
  printf '\n[CONTRACT BROKEN] %s is gone.\n' "$file"
  printf '  The chain would run on this machine only, and nothing would say so.\n'
  exit 1
fi

# ── The witness: does the guard really read this file? ──────────────────────────
# *A guard proving its patterns without proving its reading demonstrates that it would know how to
#  search* (A85).
if ! grep -q 'runs-on' "$file"; then
  printf '\n[GUARD IN DEFAULT] the `runs-on` witness is missing: this file does not read.\n'
  exit 1
fi

# ── ① strict mode ──────────────────────────────────────────────────────────────
# ⚠️ We look for the DECLARATION, not the mention. The first pattern — `VERIFY_STRICT` on its own —
#    found this workflow's COMMENT, which explains why strict mode exists: the clause did not bite,
#    and the witness arm showed it first time.
#
#    *Everything that speaks of a prohibition ends up containing it* (A69, A86) — and a guard looking
#    for a word rather than a declaration finds the prose about it first.
if ! grep -qE '^[[:space:]]+VERIFY_STRICT:[[:space:]]*"1"' "$file"; then
  printf '\n[CONTRACT BROKEN] `VERIFY_STRICT` is gone from the workflow.\n'
  printf '  A skipped step would become tolerable again on a fresh runner - and the whole\n'
  printf '  mechanism would go dark without a single line turning red.\n'
  fault=1
fi

# ── ② the trigger, and it alone ────────────────────────────────────────────────
triggers=$(sed -n '/^on:/,/^[a-z]/p' "$file" | grep -E '^  [a-z_]+:' | tr -d ' :')
for d in $triggers; do
  if [ "$d" != "workflow_dispatch" ]; then
    printf '\n[CONTRACT BROKEN] trigger `%s`: CI was to run ONLY on request (A106).\n' "$d"
    fault=1
  fi
done
if [ -z "$triggers" ]; then
  printf '\n[CONTRACT BROKEN] no trigger at all: this workflow can no longer be run.\n'
  fault=1
fi

# ── ③ the floors are READ, never copied ────────────────────────────────────────
if grep -qE 'rustup toolchain install [0-9]' "$file"; then
  printf '\n[CONTRACT BROKEN] a Rust floor is HARD-WRITTEN in the workflow.\n'
  printf '  The chain reads them from the manifests; copying them here makes a second place\n'
  printf '  to keep. A number written twice ends up differing.\n'
  fault=1
fi

# ── ④ does the workflow INVOKE the chain? ──────────────────────────────────────
#
# ⛔ The three clauses above tried strict mode, the single trigger and the absence of a copied
#    floor. None tried that the workflow LAUNCHES anything. A workflow keeping all three and
#    executing NOTHING passed for held — and the CI is the only place proving that the chain runs
#    somewhere other than on my machine (A169).
#
#        A contract describing how the thing would be done does not oblige anyone to do it.
#
# ⛳ Neither a COMMENT nor a `name:` counts: a mention is not an invocation (A165).
#    ⚠️ The first filter read `^[[:space:]]*name:` and missed `- name:`, the form YAML uses for the
#    FIRST field of a list item — that is to say every step.
invocations=$(grep -vE '^[[:space:]]*#' "$file" | grep -vE '^[[:space:]]*(-[[:space:]]*)?name:' \
              | grep -cE 'tools/verify[.]sh')
if [ "$invocations" -eq 0 ]; then
  printf '\n[CONTRACT BROKEN] the workflow does not RUN `tools/verify.sh`.\n'
  printf '  It may keep strict mode, a single trigger and no copied floor - and still prove\n'
  printf '  nothing at all. A contract describing how the thing would be done does not\n'
  printf '  oblige anyone to do it.\n'
  fault=1
fi
if [ "$fault" -eq 0 ]; then
  printf 'CI contract: held - strict mode, a single trigger, no copied floor, the chain run\n'
  exit 0
fi
printf '\nCI contract: BROKEN\n'
exit 1
