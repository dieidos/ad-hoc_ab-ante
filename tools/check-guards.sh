#!/bin/sh
# The witness arm of the guards themselves — A68, A69.
#
# ⚠️ **A guard tried only on sound code proves nothing.** This one plants real faults and checks two
#    things, not one:
#
#      ① the guard **BITES** — it denounces the planted fault;
#      ② the guard **RELEASES** — it turns green again once the fault is removed.
#
#    It is the second that catches the leaks. *A guard that never releases is as broken as a guard
#    that never bites* — and it is harder to see, because it looks severe.
#
#
# 🔑 **The probes are BUILT, never written**, and it is this file's costliest lesson. To prove that
#    a guard bites, one must present it with a specimen of what it forbids — so **every correctly
#    tried guard would introduce into the repository the very exemplar it refuses**. Built, the
#    sequence exists in no byte of this file: it exists only in memory, for the length of a trial.
#
#
#    ⛔ And above all: **no exemption for this file.** The guard reads it like the others. An
#    exemption would have been a second door — the one one opens believing one protects the trial.
#
# 🔑 **And it tries a second thing, which the first does not cover.** A guard can bite perfectly on
#    a planted fault **and read nothing of the repository**: an exclusion too wide, a wrong path. It
#    then returns "clean" over a territory it never opened.
#
#    We therefore make the guard BLIND, one territory at a time, and require it to refuse.
#
#    *A guard proving its patterns without proving its coverage demonstrates that it would know how
#    to search, not that it has searched.*
#
# Usage: sh tools/check-guards.sh

set -u
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root" || exit 2

# ── Without python, this guard CANNOT conclude ────────────────────────────────
#
# ⛔ It returned a FAILURE — indistinguishable from a real defect, and it sends one looking for a
#    fault that does not exist. ⛳ It cannot return green either: it measured nothing (A172).
#
#        Between the green that lies and the red that misleads, there is the state one most often
#        refuses to write: "I could not measure", with what one did not measure.
#
# ⛳ FUNCTIONAL probe: under Windows, a Microsoft Store shortcut occupies the name `python`,
#    satisfies `command -v`, and exits with 49 on every invocation.
# 📌 Code 3, distinct from 0 and 1: the chain translates it into a SKIPPED step and NAMES it.
if ! python -c '' >/dev/null 2>&1; then
  printf '[NOT MEASURED] python does not work here - %s cannot conclude.\n' "$(basename "$0")"
  printf '  This is not a repository fault: it is a missing tool, and it is named.\n'
  printf '  NOT measured: the arms going through the surface guard and the names guard.\n'
  exit 3
fi
failed=0
# ⛳ Declared here: `set -u` would fell the reason judge before any arm (A164).
arm_output=""

# ── The judge of the REASON ───────────────────────────────────────────────────
#
# ⛔ The TWENTY arms of this file tried only the EXIT CODE. An arm requiring only that the guard
#    turn red is green as soon as it turns red — FOR ANY REASON AT ALL.
#
# ⟹ A163 showed it in the act: a new clause placed before `C26`'s arm took its work, and the arm
#    stayed green on a proof it no longer made.
#
#        An arm that no longer proves anything looks exactly like an arm that proves.
#
# ⛳ Every biting arm names the FRAGMENT the output must carry — an extract from THE GUARD's
#    message, written at its place, and not a duplicate of the arm's own label.
because() {
  case "$arm_output" in
    *"$1"*)
      printf '  ok     %s\n' "$2"
      ;;
    *)
      printf '  FAIL   %s\n' "$2"
      printf '         it refuses, but NOT FOR THAT REASON - `%s` absent from its output.\n' "$1"
      printf '         A clause placed before may have taken its work (A163).\n'
      failed=1
      ;;
  esac
}

# ── The INVERSE DIRECTION, and it was missing: the ORPHAN arm ─────────────────
#
# ⚠️ The class closure, further down, enumerates the guards that EXIST and requires each to be
#    named here. It does not see the other direction: **an arm that stays when its guard has
#    disappeared**. A guardian pointed it out to me as the best attack on this file; I played it,
#    and what it returned is finer than what it announced.
#
# 📌 Measured, with the contract guard removed: the file does turn red — but **through the release
#    arm**, "it no longer releases", and **after** having printed
#
#        ok     contract - strict mode removed is refused
#
#    ⛔ That line is FALSE. Nothing bit: there was nothing left to bite.
#
# 🔑 *An arm concluding from its guard's redness does not tell "it bit" from "it is no longer
#    there".* The final verdict was right; the line leading to the verdict was not — and it is a
#    line one reads, cites, and believes.
#
#    One therefore does not correct the verdict, which was sound. One corrects **what has the right
#    to print before it**: no absent guard can any longer be credited with a refusal.
for path in $(grep -o 'tools/check-[a-z-]*[.]sh' tools/check-guards.sh; \
                grep -o 'tools/check-[a-z-]*[.]py' tools/check-guards.sh); do
  [ "$path" = "tools/check-guards.sh" ] && continue
  if [ ! -f "$path" ]; then
    printf '  FAIL   ORPHAN arm - `%s` is tried here, and the file DOES NOT EXIST\n' "$path"
    printf '         an arm without its guard credits a refusal to what refused nothing\n'
    failed=1
    orphan=1
  fi
done
if [ "${orphan:-0}" = "1" ]; then
  printf '\nwitness arms: at least one arm tries a guard that no longer exists\n'
  exit 1
fi

probe="crates/ad-hoc-ab-ante-core/src/_temp_probe.rs"

cleanup() { rm -f "$probe"; }
trap cleanup EXIT INT TERM

# ── The bricks ─────────────────────────────────────────────────────────────────
BS=$(printf '\\')
US=$(printf '_')
DOT=$(printf '.')
LT=$(printf '<')
DASH=$(printf '-')
BT=$(printf '\140')

forbidden_guard() { arm_output=$(sh tools/check-forbidden.sh 2>&1); }

# ⛳ The third argument is the FRAGMENT the guard's output must carry. Without it, these arms tried
#    only the exit code: green as soon as the guard turns red, FOR ANY REASON AT ALL (A164,
#    requirement ⑫). Each fragment is an extract from THE GUARD's message.
try_arm() {
  name="$1"
  content="$2"
  fragment="$3"

  printf '%s\n' "$content" > "$probe"
  if forbidden_guard; then
    printf '  FAIL   %s - the guard DID NOT BITE on the planted fault\n' "$name"
    failed=1
    cleanup
    return
  fi
  because "$fragment" "$name - bites for the right reason"

  cleanup
  if forbidden_guard; then
    printf '  ok     %s - releases\n' "$name"
  else
    printf '  FAIL   %s - the guard bit but NO LONGER RELEASES\n' "$name"
    failed=1
  fi
}

printf 'witness arms of the repository guards:\n'

try_arm "secret value" \
  "// API${US}KEY = this-is-a-shape-not-a-value" \
  "secret value or name"

try_arm "key fingerprint" \
  "// \"kid\" : a-shape" \
  "secret value or name"

try_arm "machine address" \
  "// seen at 192${DOT}168${DOT}1${DOT}10" \
  "host, address or machine path"

try_arm "machine path" \
  "// written from C:${BS}Users${BS}somebody${BS}elsewhere" \
  "host, address or machine path"

try_arm "vocabulary mapping table" \
  "// ${BT}new_name${BT} ${LT}${DASH} ${BT}old_name${BT}" \
  "shape of a vocabulary mapping"

# ⛔ THE ARM THAT WAS MISSING, and its absence cost six days of blindness (A186). The identifiers
#    layer grepped `$pattern` — a leftover of the `search` function — instead of its own loop
#    variable: it searched the shape of a token TWICE, and never a French identifier. No arm
#    planted that fault, so nothing could say so.
#
#        A layer without an arm is a layer one does not know still searches.
try_arm "non-English public identifier" \
  "pub fn f(graine: u64) -> u8 { 0 }" \
  "non-English public identifier"

# The negative control of the negative control: sound code must stay green.
printf '%s\n' '// an ordinary comment, hiding nothing' > "$probe"
if forbidden_guard; then
  printf '  ok     healthy code - the guard stays green\n'
else
  printf '  FAIL   healthy code - the guard bites on clean code\n'
  failed=1
fi
cleanup

# ── Second arm: does the guard still see when one blinds it? ──────────────────
copy="tools/_blind_arm.sh"
cleanup_copy() { rm -f "$copy"; }
trap 'cleanup; cleanup_copy' EXIT INT TERM

EXCLUDES_LINE="EXCLUDE='--exclude-dir=.git --exclude-dir=target --exclude-dir=node_modules'"
if ! grep -qF "$EXCLUDES_LINE" tools/check-forbidden.sh; then
  printf '  FAIL   the blinding mutation CANNOT apply - it would prove nothing\n'
  failed=1
else
  for territory in crates spec tools; do
    sed "s|$EXCLUDES_LINE|${EXCLUDES_LINE%\'} --exclude-dir=$territory'|" \
      tools/check-forbidden.sh > "$copy"
    if sh "$copy" >/dev/null 2>&1; then
      printf '  FAIL   blinded on `%s` - the guard still returns CLEAN\n' "$territory"
      failed=1
    else
      printf '  ok     blinded on `%s` - the guard refuses\n' "$territory"
    fi
    cleanup_copy
  done
fi


# ── Third arm: the SURFACE guard — the most elaborate, and the least tried ─────────────
#
# ⚠️ This file tried only one guard in two. The surface one carries three extractors, seven
#    witnesses and two pairings — and **nobody replayed it**: its witness arms lived by hand,
#    outside the repository.
#
#    *A tool that runs only because one thinks of it runs on the days one did not need it* (A80) —
#    and that is true of a witness arm as much as of a guard.

surface_guard() { arm_output=$(python tools/check-spec-surface.py 2>&1); }

# ⛔ This branch said `FAIL python missing` — a REPOSITORY defect where there was only a missing
#    tool, and a PRESENCE probe where a functional one was needed (A172). It has moreover become
#    unreachable: this file's header exits with 3 before coming to it.
#    ⛳ Kept nonetheless, and rectified: *a dead branch carrying a false verdict is a trap for
#    whoever will one day remove what made it dead.*
if ! python -c '' >/dev/null 2>&1; then
  printf '[NOT MEASURED] python stopped working partway through.\n'
  exit 3
else
  probe_rs="crates/ad-hoc-ab-ante-core/src/_surface_probe.rs"
  probe_refusal="crates/ad-hoc-ab-ante-core/tests/refusals/_surface_probe.rs"
  five="tools/GUARDS.md"
  saved="tools/_saved_05.txt"
  cleanup_surface() { rm -f "$probe_rs" "$probe_refusal" "$saved"; }
  trap 'cleanup; cleanup_copy; cleanup_surface' EXIT INT TERM

  # ① a public item the corpus does not name
  printf 'pub fn item_the_corpus_does_not_name() {}\n' > "$probe_rs"
  if surface_guard; then
    printf '  FAIL   surface - an unnamed public item WAS NOT SEEN\n'
    failed=1
  else
    because "names nowhere" "surface - an unnamed public item is refused"
  fi
  rm -f "$probe_rs"

  # ② a refusal program the corpus does not cite
  printf 'fn main() { let _: u8 = "not an integer"; }\n' > "$probe_refusal"
  if surface_guard; then
    printf '  FAIL   surface - an uncited refusal WAS NOT SEEN\n'
    failed=1
  else
    because "cites nowhere" "surface - an uncited refusal is refused"
  fi
  rm -f "$probe_refusal"

  # ③ a requirement whose trial has disappeared
  # ⛔ THE INPUT IS NAMED BEFORE BEING MUTATED (A149).
  #
  #    Removed, this arm returned two raw tool errors — `cp: cannot stat`, `grep: No such file` —
  #    then "the mutation CANNOT apply". The refusal was right; the CAUSE appeared only in the
  #    noise, and the noise reads as a broken tool.
  #
  #    *Falling and refusing return the same exit code, and only the second says what to do*
  #    (A148) — written for the surface guard, and true here too.
  if [ ! -f "$five" ]; then
    printf '  FAIL   surface - input `%s` is gone: nothing to mutate, nothing to prove\n' "$five"
    failed=1
  else
  cp "$five" "$saved"
  # ⛔ This arm pinned its target by its FIRST LETTER - `| **C26** | l`, the French article of the
  #    proofs table. The text moved to English, the mutation no longer applied, and the arm
  #    returned CANNOT apply rather than passing (A184).
  #
  #        An arm that recognises its target by a letter of its prose dies with the prose.
  #
  # ⛳ It now aims at the STRUCTURE: the `C26` row situated AFTER the proofs table's heading - the
  #    same heading `requirements_and_trials` reads, so the two move together - and it PROVES it
  #    removed exactly ONE row, without which it proves nothing: *an empty set satisfies every
  #    universal claim* (⑨).
  awk '/^## Where each requirement is proven/ { after = 1 }
       after && /^[|] [*][*]C26[*][*] [|]/ { next }
       { print }' "$saved" > "$five"
  removed=$(( $(wc -l < "$saved") - $(wc -l < "$five") ))
  if [ "$removed" -eq 1 ]; then
    if surface_guard; then
      printf '  FAIL   surface - a requirement without a trial WAS NOT SEEN\n'
      failed=1
    else
      # ⛔ ASCII fragment: Python's output goes through cp1252 under Windows and replaces the
      #    accents. An accented fragment is never found in what one captures (A164).
      because "requirement(s) without a trial" "surface - a requirement without a trial is refused"
    fi
  else
    printf '  FAIL   mutation (3) CANNOT apply - %s proof row(s) removed instead of 1\n' "$removed"
    failed=1
  fi
  cp "$saved" "$five"
  fi
  cleanup_surface

  # ④ a FAMILY count that no longer concords
  #
  # ⚠️ The steps' concordance was guarded; the bench families' was not, and the corpus announced
  #    SIX families when the vectors carry SEVEN — `purge` was named nowhere (A127). *Closing one
  #    case of a class and leaving the class open is moving the next turn.*
  #
  readme="spec/overview.md"
  saved_readme="tools/_saved_readme.txt"
  # ⛔ Same rule as the arm above, and for the same reason (A148, A149): the input is NAMED before
  #    being mutated, so that a missing file reads as a missing file and not as a broken tool.
  if [ ! -f "$readme" ]; then
    printf '  FAIL   surface - input `%s` is gone: nothing to mutate, nothing to prove\n' "$readme"
    failed=1
  else
  cp "$readme" "$saved_readme"
  if grep -q 'Seven families' "$readme"; then
    sed 's/Seven families/Six families/' "$saved_readme" > "$readme"
    if surface_guard; then
      printf '  FAIL   surface - a WRONG family count WAS NOT SEEN
'
      failed=1
    else
      because "family(ies)" "surface - a wrong family count is refused"
    fi
  else
    printf '  FAIL   mutation (4) CANNOT apply - it would prove nothing
'
    failed=1
  fi
  cp "$saved_readme" "$readme"
  rm -f "$saved_readme"
  fi

  # ⑤ and it releases
  if surface_guard; then
    printf '  ok     surface - all restored, it releases\n'
  else
    printf '  FAIL   surface - it no longer releases\n'
    failed=1
  fi
fi


# ── Fourth arm: the CI's CONTRACT ──────────────────────────────────────────────
#
# ⚠️ Fourth guard added, fourth time it arrives **without a witness arm**. At every turn, the new
#    object is the one nothing tries.

ci_contract() { arm_output=$(sh tools/check-ci-contract.sh 2>&1); }

workflow=".github/workflows/verify.yml"
saved_workflow="tools/_saved_workflow.txt"
cleanup_workflow() { rm -f "$saved_workflow"; }
trap 'cleanup; cleanup_copy; cleanup_surface; cleanup_workflow' EXIT INT TERM

if [ ! -f "$workflow" ]; then
  printf '  FAIL   contract - the CI file is gone\n'
  failed=1
elif ! grep -q 'VERIFY_STRICT:' "$workflow"; then
  printf '  FAIL   the contract mutation CANNOT apply - it would prove nothing\n'
  failed=1
else
  cp "$workflow" "$saved_workflow"
  sed 's/VERIFY_STRICT:/SOMETHING_ELSE:/' "$saved_workflow" > "$workflow"
  if ci_contract; then
    printf '  FAIL   contract - strict mode removed WAS NOT SEEN\n'
    failed=1
  else
    because "is gone from the workflow" "contract - strict mode removed is refused"
  fi
  cp "$saved_workflow" "$workflow"
  cleanup_workflow
  if ci_contract; then
    printf '  ok     contract - restored, it releases\n'
  else
    printf '  FAIL   contract - it no longer releases\n'
    failed=1
  fi
fi

# ── And the class closes here: EVERY guard must have its arm ──────────────────
#
# ⛔ Four times in a row, a new guard arrived with nothing trying it — and each time the gap was
#    found by chance, by asking the question. Adding a fifth arm by hand would only have moved the
#    next turn.
#
#    *What repeats four times is not a series of oversights: it is a class one has not closed.*
#
#
# 📌 This file excludes itself, and it must say why rather than keep quiet: it is the terminal
#    object. What tries it is the chain — if it fails, `verify` turns red — and the control of the
#    control played under A112, which showed that it does detect a neutralised guard.
#    *An exemption one explains is not an exemption one hides.*
# ── Fifth arm: the VOID PROBE, and its witness of silence ─────────────────────
#
# ⛳ Fifth guard, and **the first to arrive with its arm** — A114's class closure required it before
#    it was written. *A closed class reminds one all by itself.*
#
# 🔑 What is tried here is not that it finds a mute guard — for that one would have to make a guard
#    mute, hence lie for the length of the measurement. It is its **witness of silence**: it refuses
#    to conclude anything at all if a guard ALREADY cries on the complete repository.
#
#    *A probe waiting for a cry must first prove it knows how to hear silence* — failing which a cry
#    from elsewhere reads as a cry from the void.

void_probe() { arm_output=$(sh tools/check-void.sh 2>&1); }

if [ ! -f "$workflow" ]; then
  printf '  FAIL   void probe - the CI file is gone, the mutation is impossible\n'
  failed=1
else
  cp "$workflow" "$saved_workflow"
  sed 's/VERIFY_STRICT:/SOMETHING_ELSE:/' "$saved_workflow" > "$workflow"
  if ! sh tools/check-ci-contract.sh >/dev/null 2>&1; then
    if void_probe; then
      printf '  FAIL   void probe - a guard ALREADY crying on the full repository WAS NOT SEEN\n'
      failed=1
    else
      because "already cries on the COMPLETE repository" "void probe - it refuses to conclude when the silence is not proven"
    fi
  else
    printf '  FAIL   the void-probe mutation CANNOT apply - it would prove nothing\n'
    failed=1
  fi
  cp "$saved_workflow" "$workflow"
  rm -f "$saved_workflow"
  if void_probe; then
    printf '  ok     void probe - all restored, the guards cry on the void and stay silent here\n'
  else
    printf '  FAIL   void probe - it no longer releases\n'
    failed=1
  fi
fi


# ── The guards' names: does it bite, and does it release? ────────────────────
#
# ⛔ WHAT IT GUARDS (A157). A guard runs, in normal running, only on its SILENT path. A wrong name
#    in its alarm branch compiles, passes every green run, and bursts only on the first run where
#    it had something to say.
#
#        Its faults live exactly where nobody looks: in what it would say.
#
# ⛳ WHY NOT IN `check-void.sh`. The void probe REMOVES an input and requires a cry. This guard
#    reads neither `crates` nor `spec`: it reads `tools/*.py`, and the skeleton carries copies of
#    them. It would stay green there RIGHTLY. *A guard one forces to cry over a void that does not
#    concern it lies as surely as a mute guard.* Its own non-vacuity is elsewhere: it refuses if it
#    does not read itself.

names_guard() { arm_output=$(python tools/check-names.py 2>&1); }
saved_names="tools/_saved_names.txt"
cleanup_names() { [ -f "$saved_names" ] && cp "$saved_names" tools/check-spec-surface.py;                   rm -f "$saved_names"; }
trap 'cleanup; cleanup_copy; cleanup_surface; cleanup_workflow; cleanup_names' EXIT INT TERM

if ! names_guard; then
  printf '  FAIL   names - the guard ALREADY cries on the healthy repository; its bite would prove nothing
'
  failed=1
else
  printf '  ok     names - the guard stays green on the healthy repository
'
  cp tools/check-spec-surface.py "$saved_names"
  # ⚠️ We inject the faulty name INTO A BRANCH NEVER TAKEN — that is the whole point: a witness laid
  #    on the silent path would be caught by any run at all, and would not prove that the clause can
  #    see what execution does not visit.
  printf '

def _branch_never_taken():
    if False:
        return NOM_QUI_NEXISTE_PAS
    return 0
'     >> tools/check-spec-surface.py
  if names_guard; then
    printf '  FAIL   names - a name not found in a dead branch PASSES
'
    failed=1
  else
    because "name not found" "names - a name not found in a dead branch is refused"
  fi
  cleanup_names
  if names_guard; then
    printf '  ok     names - restored, it releases
'
  else
    printf '  FAIL   names - it no longer releases
'
    failed=1
  fi
fi

# ── Does every DETACHED manifest bring its floor? ────────────────────────────
#
# ⛔ `conformity/consumer` has its own `[workspace]` table — that is the whole point of its step.
#    Its ten trials therefore escaped `--workspace`'s floor, and `cargo test` returns green on zero
#    trials: emptied, the bench left the step green (A170).
#
#        The workspace's floor does not cover what is detached from the workspace — and what one
#        detaches is precisely what proves the most.
#
# ⚠️ WHAT THIS CLOSURE DOES NOT PROVE: that each floor be attached to the RIGHT step. It counts,
#    and requires the count to follow. *A closure that counts shuts the door; it does not say what
#    one has put behind it.*

detached=0
for m in $(git ls-files '*Cargo.toml'); do
  [ "$m" = "Cargo.toml" ] && continue
  grep -q "^\[workspace\]" "$m" || continue
  detached=$((detached + 1))
  d=$(dirname "$m")
  if ! grep -vE '^[[:space:]]*#' tools/verify.sh | grep -qF "$d"; then
    printf '  FAIL   detached - `%s` has its own [workspace] table and the chain does NOT run it\n' "$d"
    failed=1
  fi
done
floors=$(grep -cE '^[A-Z_]+_FLOOR=' tools/verify.sh)
# ⛳ One floor more: what is behind the option `client` of `http` escapes `--workspace` as well.
if [ "$floors" -ne "$((detached + 2))" ]; then
  printf '  FAIL   detached - %s detached manifest(s) + the workspace + the option client, but %s floor(s)\n' "$detached" "$floors"
  printf '         A set no floor holds can empty itself without turning red.\n'
  failed=1
else
  printf '  ok     detached - every detached manifest is run, and carries its floor\n'
fi

# ── The token's expiry: the two states that had NEVER run ────────────────────
#
# ⛔ The `expiration:` line has always carried `none`: the branch that READS A DATE had never been
#    taken. It will run for the first time **the day the owner acts**. And `2026-02-30` satisfies
#    the shape pattern and made the guard FALL; while a past date returned "near" with a negative
#    number of days (A174).
#
#        A shape pattern says how a thing is written, never whether it exists.

acces="spec/09-access.md"
saved_access="tools/_saved_access.txt"
cleanup_access() { if [ -f "$saved_access" ]; then cp "$saved_access" "$acces"; fi; rm -f "$saved_access"; }
trap 'cleanup; cleanup_copy; cleanup_surface; cleanup_workflow; cleanup_names; cleanup_walk; cleanup_forbidden; cleanup_five; cleanup_played; cleanup_workflow2; cleanup_access' EXIT INT TERM

if [ ! -f "$acces" ]; then
  printf '  FAIL   expiry - `%s` is gone: nothing to mutate\n' "$acces"
  failed=1
elif ! grep -q "[*][*]expiration: none[*][*]" "$acces"; then
  # ⛳ The day a real date is there, this arm will have to be rewritten — and it SAYS so rather than
  #    mutating blindly a line it does not recognise.
  printf '  FAIL   expiry - the `expiration: none` line changed shape: this arm no longer\n'
  printf '         nothing left to mutate, and mutating at random would prove nothing\n'
  failed=1
else
  cp "$acces" "$saved_access"
  yesterday=$(python -c "import datetime;print((datetime.date.today()-datetime.timedelta(days=5)).isoformat())")
  sed "s|[*][*]expiration: none[*][*]|**expiration: 2026-02-30**|" "$saved_access" > "$acces"
  if surface_guard; then
    printf '  FAIL   expiry - a date THAT DOES NOT EXIST passes\n'
    failed=1
  else
    because "THAT DOES NOT EXIST" "expiry - an impossible date is named, not suffered"
  fi
  sed "s|[*][*]expiration: none[*][*]|**expiration: $yesterday**|" "$saved_access" > "$acces"
  if surface_guard; then
    printf '  FAIL   expiry - an EXPIRED token passes\n'
    failed=1
  else
    because "EXPIRED for" 'expiry - an expired token is not called near'
  fi
  cleanup_access
  if surface_guard; then
    printf '  ok     expiry - the line restored, the guard releases\n'
  else
    printf '  FAIL   expiry - it no longer releases\n'
    failed=1
  fi
fi

# ── Is a workflow that executes NOTHING seen? ────────────────────────────────
#
# ⛔ The contract tried strict mode, the single trigger and the absence of a copied floor. No clause
#    tried that the workflow LAUNCHES anything (A169).
#
#        A contract describing how the thing would be done does not oblige anyone to do it.

saved_workflow2="tools/_sauvegarde_flux2.txt"
cleanup_workflow2() { if [ -f "$saved_workflow2" ]; then cp "$saved_workflow2" "$workflow"; fi; rm -f "$saved_workflow2"; }
trap 'cleanup; cleanup_copy; cleanup_surface; cleanup_workflow; cleanup_names; cleanup_walk; cleanup_forbidden; cleanup_five; cleanup_played; cleanup_workflow2' EXIT INT TERM

if [ ! -f "$workflow" ]; then
  printf '  FAIL   workflow - the CI file is gone: nothing to mutate\n'
  failed=1
else
  cp "$workflow" "$saved_workflow2"
  # ⛳ We keep ALL the rest — strict mode, trigger, floors — and remove the only thing that
  #    executes. It is the "perfectly conformant and perfectly useless" workflow.
  sed 's|^        run: sh tools/verify.sh$|        run: echo nothing|' "$saved_workflow2" > "$workflow"
  if ci_contract; then
    printf '  FAIL   workflow - a workflow running NOTHING passes the contract\n'
    failed=1
  else
    because "does not RUN" "workflow - a workflow running nothing is refused"
  fi
  cleanup_workflow2
  if ci_contract; then
    printf '  ok     workflow - the chain restored, the contract releases\n'
  else
    printf '  FAIL   workflow - it no longer releases\n'
    failed=1
  fi
fi

# ── Is a public item that nothing PLAYS seen? ────────────────────────────────
#
# ⛔ The guard required an item to be NAMED by the specification, never that it be PLAYED.
#    Twenty-six therefore were, named and never played (A166).
#
#        An item named but never played gives the consumer a sentence where it needs a gesture.
#

lib_c="crates/ad-hoc-ab-ante-core/src/lib.rs"
core_c="spec/02-core.md"
saved_lib="tools/_saved_lib.txt"
saved_core="tools/_saved_core.txt"
cleanup_played() { if [ -f "$saved_lib" ]; then cp "$saved_lib" "$lib_c"; fi; if [ -f "$saved_core" ]; then cp "$saved_core" "$core_c"; fi; rm -f "$saved_lib" "$saved_core"; }
trap 'cleanup; cleanup_copy; cleanup_surface; cleanup_workflow; cleanup_names; cleanup_walk; cleanup_forbidden; cleanup_five; cleanup_played' EXIT INT TERM

if [ ! -f "$lib_c" ] || [ ! -f "$core_c" ]; then
  printf '  FAIL   played - an input is gone: nothing to mutate, nothing to prove\n'
  failed=1
else
  cp "$lib_c" "$saved_lib"
  cp "$core_c" "$saved_core"
  # ⛳ NAMED in the specification, and played by nobody: that is the only case this clause must
  #    catch, so the name MUST be in the corpus, or it is the other clause that would refuse
  #    (A163).
  printf '\npub struct ItemPlayedByNothingHere;\n' >> "$lib_c"
  printf '\nThe probe `ItemPlayedByNothingHere` is named here.\n' >> "$core_c"
  if surface_guard; then
    printf '  FAIL   played - an item nothing tries PASSES\n'
    failed=1
  else
    because "NO trial touches" "played - an item nothing tries is refused"
  fi
  cleanup_played
  if surface_guard; then
    printf '  ok     played - the probe removed, the guard releases\n'
  else
    printf '  FAIL   played - it no longer releases\n'
    failed=1
  fi
fi

# ── Is a requirement missing from BOTH tables at once seen? ──────────────────
#
# ⛔ The pairing does not see it: it escapes both, the sets stay equal, and the green holds. *Two
#    wrong counts of the same amount agree as well as two right ones.* ⟹ The contiguity of the
#    sequence catches it (A163).
#
# ⛳ This arm removes `C30` from BOTH tables — `C26`'s arm removes it from only ONE, and therefore
#    tries the pairing. The two mutations are distinct ON PURPOSE.

five_c="tools/GUARDS.md"
saved_five="tools/_saved_five.txt"
cleanup_five() { if [ -f "$saved_five" ]; then cp "$saved_five" "$five_c"; fi; rm -f "$saved_five"; }
trap 'cleanup; cleanup_copy; cleanup_surface; cleanup_workflow; cleanup_names; cleanup_walk; cleanup_forbidden; cleanup_five' EXIT INT TERM

if [ ! -f "$five_c" ]; then
  printf '  FAIL   contiguity - input `%s` is gone: nothing to mutate, nothing to prove\n' "$five_c"
  failed=1
else
  cp "$five_c" "$saved_five"
  grep -v '^| [*][*]C30[*][*] ' "$saved_five" > "$five_c"
  if surface_guard; then
    printf '  FAIL   contiguity - a requirement missing from BOTH tables PASSES\n'
    failed=1
  else
    because "gap(s) in the sequence" "contiguity - a requirement missing from both tables is refused"
  fi
  cleanup_five
  if surface_guard; then
    printf '  ok     contiguity - the requirement restored, the guard releases\n'
  else
    printf '  FAIL   contiguity - it no longer releases\n'
    failed=1
  fi
fi

# ── Is a DECLARED but untried pattern seen? ─────────────────────────────────
#
# ⛔ The forbidden guard's success line said "%s patterns, as many probes" — and the pattern counter
#    is incremented INSIDE the self-trial. It asserted an equality true by construction.
#    ⛳ This clause's witness moreover discovered that the patterns' closure read `^M_[A-Z]+=`,
#    blind to digits AND to the underscore: `M_JETON_LONG` escaped it entirely (A162).

saved_forbidden="tools/_saved_forbidden.txt"
cleanup_forbidden() { if [ -f "$saved_forbidden" ]; then cp "$saved_forbidden" tools/check-forbidden.sh; fi; rm -f "$saved_forbidden"; }
trap 'cleanup; cleanup_copy; cleanup_surface; cleanup_workflow; cleanup_names; cleanup_walk; cleanup_forbidden' EXIT INT TERM

cp tools/check-forbidden.sh "$saved_forbidden"
python - <<'PATTERN'
import io, sys
# ⛳ THE ANCHOR IS STRUCTURAL, no longer a section heading: it aimed at `# -- L`, the article of a
#    French subheading, and A184 translated it. *An arm that recognises its target by a letter of
#    its prose dies with the prose* — the same fault as C26's arm, one day earlier.
P = 'tools/check-forbidden.sh'
s = io.open(P, encoding='utf-8', newline='').read()
i = s.find(chr(10) + 'M_')
if i < 0:
    sys.exit('no M_ declaration found in check-forbidden.sh: nothing to insert before')
i += 1
io.open(P, 'w', encoding='utf-8', newline='').write(s[:i] + 'M_ARM_A162="x"' + chr(10) + chr(10) + s[i:])
PATTERN
if [ "$?" -ne 0 ]; then
  printf '  FAIL   patterns - mutation CANNOT apply - it would prove nothing
'
  failed=1
fi
if forbidden_guard; then
  printf '  FAIL   patterns - a DECLARED and untried pattern passes\n'
  failed=1
else
  # ⛔ This arm ANNOUNCED itself on the self-trial and proved the CLOSURE: its mutation declares a
#    pattern neither tried NOR WIRED, and "searches NOWHERE" refuses first. The label now says what
#    the arm really proves (A164).
because "searches NOWHERE" "patterns - a declared and UNWIRED pattern is refused"
fi
cleanup_forbidden
if forbidden_guard; then
  printf '  ok     patterns - the pattern removed, the guard releases\n'
else
  printf '  FAIL   patterns - it no longer releases\n'
  failed=1
fi

# ── Requirement ① for the names guard: does it know HOW MUCH it looked at? ────
#
# ⛔ Its walk is HAND-WRITTEN. A node kind I did not think of, and it visits less, finds nothing,
#    and returns the same green as a sound file.
#
#        A guard that does not know how much it looked at does not know whether it looked.
#
# ⛳ It therefore compares itself with `ast.walk`, exhaustive and sharing not one line with it. This
#    arm bores a REAL hole — the walk no longer enters the loops — and requires it to see it.

saved_walk="tools/_saved_walk.txt"
cleanup_walk() { if [ -f "$saved_walk" ]; then cp "$saved_walk" tools/check-names.py; fi; rm -f "$saved_walk"; }
trap 'cleanup; cleanup_copy; cleanup_surface; cleanup_workflow; cleanup_names; cleanup_walk' EXIT INT TERM

cp tools/check-names.py "$saved_walk"
python - <<'HOLE'
import io, sys
# ⛳ THE ANCHOR IS CHECKED BEFORE THE MUTATION (A149). It carries the name of one of the guard's
#    variables: A184 translated it, and an arm mutating blindly would have concluded from the green
#    of a mutation that does not apply. *A witness that fails to plant the fault is indistinguishable
#    from a guard that does not see it* (A169).
P = 'tools/check-names.py'
s = io.open(P, encoding='utf-8', newline='').read()
A = '        for e in ast.iter_child_nodes(node):'
if A not in s:
    sys.exit('the anchor of the walk arm is gone from check-names.py')
s = s.replace(A, '        if isinstance(node, ast.For):' + chr(10) + '            return' + chr(10) + A, 1)
io.open(P, 'w', encoding='utf-8', newline='').write(s)
HOLE
if [ "$?" -ne 0 ]; then
  printf '  FAIL   (1) - mutation CANNOT apply - it would prove nothing\n'
  failed=1
fi
if names_guard; then
  printf '  FAIL   (1) - a HOLE in its walk PASSES: it does not know how much it looked at\n'
  failed=1
else
  because "HOLE IN MY WALK" "(1) - a hole in its walk is seen and named"
fi
cleanup_walk
if names_guard; then
  printf '  ok     (1) - the hole filled, it releases\n'
else
  printf '  FAIL   (1) - it no longer releases after the hole is filled\n'
  failed=1
fi

# ── Requirement ⑩, MEASURED: no success line carries a written number ────────
#
# ⛔ The corpus STATED this rule (A131) with nothing holding it. *A stated rule is the best place to
#    hide its own breach: the reader who has just read it believes it held, and it is the very
#    proximity of the statement that persuades them* (A159).
#
# ⛳ A SUBSTITUTED number (`%s`, `%d`) is legitimate — it is a measurement. A WRITTEN number
#    survives the addition it should count, and yet reads as a measurement.

green_pattern='(printf|print)[^#]*(clean|cry when)'
number_pattern='[^%A-Za-z_0-9.:-][0-9]+'
written_numbers() {
  grep -nE "$green_pattern" tools/check-*.sh tools/check-*.py tools/verify.sh 2>/dev/null     | grep -E "$number_pattern" || true
}

found=$(written_numbers)
if [ -n "$found" ]; then
  printf '  FAIL   (10) - a success line carries a WRITTEN number:
'
  printf '%s
' "$found" | sed -e 's/^/         /' | head -5
  failed=1
else
  printf '  ok     (10) - no success line carries a written number
'
fi

# ⚠️ And its arm: does the clause know how to bite? The witness is built in PIECES, or this very
#    line would trigger the clause it tries.
probe_ten=$(mktemp 2>/dev/null || mktemp -t abdix)
green_word=clean
echo "printf 'probe: $green_word - 4 guards'" > "$probe_ten"
if grep -nE "$green_pattern" "$probe_ten" | grep -qE "$number_pattern"; then
  printf '  ok     (10) - a planted written number is seen
'
else
  printf '  FAIL   (10) - the clause DOES NOT SEE a planted written number: its green is worthless
'
  failed=1
fi
echo "printf 'probe: $green_word - %s guards' \$n" > "$probe_ten"
if grep -nE "$green_pattern" "$probe_ten" | grep -qE "$number_pattern"; then
  printf '  FAIL   (10) - the clause accuses a SUBSTITUTED number, which is a legitimate measure
'
  failed=1
else
  printf '  ok     (10) - a substituted number leaves it silent
'
fi
rm -f "$probe_ten"
# ── The tree: a folder too many, a folder that no longer says what it is for ──
#
# ⛔ A repository gathers folders one by one, each with its good reason, until nobody can find the way (A228).
tree_guard() { arm_output=$(python tools/check-tree.py 2>&1); }
stray_folder="_stray_folder"
saved_limit="tools/_saved_limit.txt"
cleanup_tree() { rm -f "$stray_folder/a.md"; rmdir "$stray_folder" 2>/dev/null; if [ -f "$saved_limit" ]; then cp "$saved_limit" crates/README.md; fi; rm -f "$saved_limit"; }
trap 'cleanup; cleanup_copy; cleanup_surface; cleanup_workflow; cleanup_names; cleanup_walk; cleanup_forbidden; cleanup_five; cleanup_played; cleanup_tree' EXIT INT TERM
if ! tree_guard; then
  printf '  FAIL   tree - the guard ALREADY cries on the healthy repository; its bite would prove nothing\n'
  failed=1
else
  mkdir -p "$stray_folder" && echo x > "$stray_folder/a.md"
  if tree_guard; then
    printf '  FAIL   tree - a folder nobody decided PASSES\n'
    failed=1
  else
    because "is not one of the" "tree - a folder nobody decided is refused"
  fi
  cleanup_tree
  cp crates/README.md "$saved_limit"
  sed 's/What does not go here/Remarks/' "$saved_limit" > crates/README.md
  if tree_guard; then
    printf '  FAIL   tree - a folder that no longer says its limit PASSES\n'
    failed=1
  else
    because "does not say" "tree - a folder that no longer says its limit is refused"
  fi
  cleanup_tree
  if tree_guard; then
    printf '  ok     tree - all restored, it releases\n'
  else
    printf '  FAIL   tree - it no longer releases\n'
    failed=1
  fi
fi

# ── The overview diagram: an invented name, a call that does not exist ──────────
#
# ⛔ Two faults in the drawing, found by four questions and by nobody else: an arrow towards
#    `project` the code did not have, a crystallization taking an identifier where the code takes an
#    entry. *Without a guard, a drawing drifts* (A178, C75).

saved_diagram="tools/_sauvegarde_diag.txt"
cleanup_diagram() { if [ -f "$saved_diagram" ]; then cp "$saved_diagram" spec/overview.md; fi; rm -f "$saved_diagram"; }
trap 'cleanup; cleanup_copy; cleanup_surface; cleanup_workflow; cleanup_names; cleanup_walk; cleanup_forbidden; cleanup_five; cleanup_played; cleanup_diagram' EXIT INT TERM

plant_in_the_diagram() {
  python - "$1" <<'PLANT'
import io, sys
P = 'spec/overview.md'
s = io.open(P, encoding='utf-8', newline='').read()
A = 'flowchart TD'
assert A in s
s = s.replace(A, A + chr(10) + '  ' + sys.argv[1], 1)
io.open(P, 'w', encoding='utf-8', newline='').write(s)
PLANT
}

cp spec/overview.md "$saved_diagram"
plant_in_the_diagram 'Auth -->|"Foo::bar(x)"| Tick'
if surface_guard; then
  printf '  FAIL   diagram - an INVENTED type in a label PASSES\n'
  failed=1
else
  because "is declared nowhere" "diagram - an invented type in a label is refused"
fi
cleanup_diagram

cp spec/overview.md "$saved_diagram"
plant_in_the_diagram 'Auth -->|".tickle(x)"| Tick'
if surface_guard; then
  printf '  FAIL   diagram - a labelled call to a method that does not exist PASSES\n'
  failed=1
else
  because "is not a function of" "diagram - a labelled call to a missing method is refused"
fi
cleanup_diagram
if surface_guard; then
  printf '  ok     diagram - the arrow removed, the guard releases\n'
else
  printf '  FAIL   diagram - it no longer releases\n'
  failed=1
fi

# ⛳ And the mangled fence: this is not a green, it is the guard saying it read nothing (⑨).
cp spec/overview.md "$saved_diagram"
python - <<'MUTILE'
import io
P = 'spec/overview.md'
s = io.open(P, encoding='utf-8', newline='').read()
A = '```mermaid'
assert A in s
io.open(P, 'w', encoding='utf-8', newline='').write(s.replace(A, '```mermaide', 1))
MUTILE
if surface_guard; then
  printf '  FAIL   diagram - the mangled fence PASSES: a green on nothing\n'
  failed=1
else
  because "missing or mangled" "diagram - a mangled fence is a named default, not a green"
fi
cleanup_diagram
if surface_guard; then
  printf '  ok     diagram - the fence restored, the guard releases\n'
else
  printf '  FAIL   diagram - it no longer releases after the fence is restored\n'
  failed=1
fi

# ── Is a proof that NAMES what does not exist seen? ───────────────────────────
#
# ⛔ The surface guard read in ONE direction only: every public item had to be named, but nothing
#    required what the corpus names to exist. A whole requirement survived the deletion of its
#    subject for six days, contiguous and paired (A182).
#
#        A proof naming what does not exist proves nothing — and reads exactly like a proof.
#

saved_citation="tools/_saved_citations.txt"
cleanup_citation() { if [ -f "$saved_citation" ]; then cp "$saved_citation" spec/05-conformity.md; fi; rm -f "$saved_citation"; }
trap 'cleanup; cleanup_copy; cleanup_surface; cleanup_workflow; cleanup_names; cleanup_walk; cleanup_forbidden; cleanup_five; cleanup_played; cleanup_diagram; cleanup_citation' EXIT INT TERM

citation_becomes() {
  python - "$1" <<'CIT'
import io, sys
P = 'spec/05-conformity.md'
s = io.open(P, encoding='utf-8', newline='').read()
A = 'projection::tests::four_fields_not_one_more'
assert A in s, 'the witness citation has vanished from the corpus'
io.open(P, 'w', encoding='utf-8', newline='').write(s.replace(A, sys.argv[1], 1))
CIT
}

cp spec/05-conformity.md "$saved_citation"
citation_becomes 'projection::tests::une_epreuve_qui_n_a_jamais_existe'
if surface_guard; then
  printf '  FAIL   cited - a proof naming a NON-EXISTENT trial passes\n'
  failed=1
else
  because "exists NOWHERE AT ALL" "cited - a proof naming what does not exist is refused"
fi
cleanup_citation

# ⛳ And the case the split really produces: the right name, the wrong module.
cp spec/05-conformity.md "$saved_citation"
citation_becomes 'journal::tests::four_fields_not_one_more'
if surface_guard; then
  printf '  FAIL   cited - a proof filed in the WRONG module passes\n'
  failed=1
else
  because "it lives in" "cited - a proof cited outside its module is refused"
fi
cleanup_citation
if surface_guard; then
  printf '  ok     cited - the citation restored, the guard releases\n'
else
  printf '  FAIL   cited - it no longer releases\n'
  failed=1
fi

for g in tools/check-*.sh tools/check-*.py; do
  nom=$(basename "$g")
  [ "$nom" = "check-guards.sh" ] && continue
  # ⛔ COMMENTS are excluded. This closure was satisfied by a SENTENCE: a new guard named only in a
  #    comment passed for having an arm (A165).
  #    *A closure that reads the text and not the program is satisfied with what looks like it.*
  if ! grep -vE "^[[:space:]]*#" tools/check-guards.sh | grep -q "$nom"; then
    printf '  FAIL   guard `%s` has NO witness arm here\n' "$nom"
    failed=1
  fi
done

# ── And the SECOND half of the class: a guard the chain does NOT INVOKE ───────
#
# ⛔ A port found at its place a verifier **that had been right for six days** — it named two real
#    faults — and that **no script called**. It is neither an absent guard, nor a guard one stops
#    from speaking, nor a guard looking beside the point, nor an empty set.
#
#    *It is a check crying in a room nobody entered.*
#
# 🔑 This loop required a guard to have its **arm**. It did not require it to have a **caller** —
#    and a tried guard that nothing launches is exactly as mute as an absent guard, with the added
#    appearance of being held (A136).
# ── Does a table that DECLARES itself surface name emptiness unseen? ──────────
#
# ⛔ The guard read the code towards the prose: every public item had to be named. Nothing read the
#    prose towards the code, and FIVE stale entries in three days named types removed in A176 —
#    `agreement_degree`, `Agreement::MAXIMUM`, `Agreement::value` (A185).
#
#        A guard reading the code towards the prose lets the prose age in the other direction.
#
# ⛳ TWO mutations, because the clause has two outcomes that must not be conflated: a false claim is
#    a REFUSAL, a vanished heading is a GUARD IN DEFAULT. *A clause returning the same thing for
#    both would accuse the corpus of its own blindness* (A154).

claim="spec/02-core.md"
saved_claim="tools/_saved_claim.txt"
cleanup_claim() { if [ -f "$saved_claim" ]; then cp "$saved_claim" "$claim"; fi; rm -f "$saved_claim"; }
trap 'cleanup; cleanup_copy; cleanup_surface; cleanup_workflow; cleanup_names; cleanup_walk; cleanup_forbidden; cleanup_five; cleanup_played; cleanup_diagram; cleanup_citation; cleanup_claim' EXIT INT TERM

# ⛳ THE INPUT IS NAMED BEFORE BEING MUTATED (A149), and every mutation PROVES that it landed:
#    without which the arm would conclude from a text it did not change.
claim_mutation() {
  python - "$1" "$2" <<'CLM'
import io, sys
P = 'spec/02-core.md'
s = io.open(P, encoding='utf-8', newline='').read()
if sys.argv[1] not in s:
    sys.exit('the anchor `%s` is gone from the corpus' % sys.argv[1])
io.open(P, 'w', encoding='utf-8', newline='').write(s.replace(sys.argv[1], sys.argv[2], 1))
CLM
}

if [ ! -f "$claim" ]; then
  printf '  FAIL   claim - input `%s` is gone: nothing to mutate, nothing to prove\n' "$claim"
  failed=1
else
  cp "$claim" "$saved_claim"

  # ① a name the code carries nowhere, INSIDE a table row
  # ⛳ The mutation ADDS a name; it does not REPLACE one. My first version swapped `is_empty` for
  #    the invented name, and the `because` judge caught it: removing an item from the corpus makes
  #    it UNNAMED, and the older clause refused BEFORE this one (A163).
  #
  #        A mutation that removes proves the clause guarding removals, not its own.
  if ! claim_mutation '`Evidence::none` · `is_empty`' '`Evidence::none` · `is_empty` · `NameNothingCarries`'; then
    printf '  FAIL   claim - mutation (1) CANNOT apply - it would prove nothing\n'
    failed=1
  elif surface_guard; then
    printf '  FAIL   claim - an invented name in a SURFACE row PASSES\n'
    failed=1
  else
    because "the code carries it NOWHERE" "claim - a surface row naming what does not exist is refused"
  fi
  cp "$saved_claim" "$claim"

  # ② the heading of a section declared surface, renamed: the clause reads nothing any more
  #    ⛳ And it must SAY so: *a guard that no longer finds its section guards one table fewer, in
  #       silence.*
  if ! claim_mutation '## The callable surface, named' '## The callable surface'; then
    printf '  FAIL   claim - mutation (2) CANNOT apply - it would prove nothing\n'
    failed=1
  elif surface_guard; then
    printf '  FAIL   claim - a RENAMED declared heading passes, and one table goes unread\n'
    failed=1
  else
    because "DECLARED surface is gone, or renamed" "claim - a renamed surface heading is a named default, not a green"
  fi
  cleanup_claim

  if surface_guard; then
    printf '  ok     claim - all restored, it releases\n'
  else
    printf '  FAIL   claim - it no longer releases\n'
    failed=1
  fi
fi


for g in tools/check-*.sh tools/check-*.py; do
  nom=$(basename "$g")
  # ⛔ Likewise: the chain EXPLAINS its steps in comments, and a guard cited in the explanation
  #    passed for invoked. It is the fault closest to the one A136 closes — a guard with the
  #    appearance of being held (A165).
  if ! grep -vE "^[[:space:]]*#" tools/verify.sh | grep -q "$nom"; then
    printf '  FAIL   guard `%s` is INVOKED BY NOTHING in the chain
' "$nom"
    printf '         it can be right without anyone hearing it
'
    failed=1
  fi
done


printf '\n'
if [ "$failed" -eq 0 ]; then
#
# ⛔ **The numbers on this line are COUNTED, never written** (A131). A sister session formulated it
#    while finding the same fault at her place: *a success line asserting more than the check
#    measured is a green that is not green.* A number written in the success sentence survives the
#    addition it should count, and **it is read as a measurement**.
  gardees=$(ls tools/check-*.sh tools/check-*.py 2>/dev/null | grep -cv 'check-guards[.]sh')
  printf 'witness arms: the %s guards bite, release, and refuse to call clean what they have not read
' "$gardees"
  exit 0
fi
printf 'witness arms: at least one guard does not do what it promises\n'
exit 1
