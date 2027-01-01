#!/bin/sh
# Fifth guard — what does each guard do when its input is taken away? — A133
#
# ⛔ **The repository claimed its guards cry on emptiness. It had never measured it.**
#    `05-conformity.md` has carried since A132 the rule *"every universal claim carries its
#    non-vacuity witness"*, with four bites behind it. I had DEDUCED that the four guards held it —
#    each has a witness, a canary, an expected count.
#
#    ⚠️ **Deduced, not measured.** And it is exactly the word a sister session refused to keep that
#    day: she had written "tried" on two checks by inference, then measured them before letting the
#    word stand. *A right inference and a measurement return the same sentence, and only the second
#    survives a change one has not seen.*
#
# 🔑 **The principle, borrowed from her `check:void` probe**: for each guard, remove its input and
#    **require it to cry**. A guard that congratulates on the void keeps the name of a property it no
#    longer holds.
#
# 📌 **On a copy, never on this repository.** A82's witness arms mutate the tree and restore it; they
#    therefore require that nothing else run meanwhile. This probe touches nothing: it builds a
#    skeleton in a temporary folder and runs the guards there.
#    *Two mechanisms, two risks, two tools — mixing them would give a harness half of which requires
#    the machine's silence, and it is the dangerous half that would make the rule.*
#
# ⚠️ **The copy carries the WORKING tree, not `git archive HEAD`.** The same sister session was
#    bitten there: `.gitattributes` normalises line endings, so the git object and the file on disk
#    do not have the same size — *a probe measuring a version of the repository other than the one
#    running measures another repository.* Here we copy `tools/` as it is, including what is not yet
#    committed: otherwise this probe would not measure itself on the day it is written.
#
# Usage: sh tools/check-void.sh   (0 if all cry, 1 otherwise)

# ⛔ **AND IT DOES NOT CALL ITSELF.** `check-guards.sh` carries an arm that launches this probe; this
#    probe runs `check-guards.sh` on the void; without this lock, each relaunches the other and the
#    machine goes into recursion — measured, and costly.
#
#    *Two guards trying each other form a cycle, and a cycle does not show in the file where one
#    writes it: it shows in the machine that heats up.*
#
# 📌 The lock is an ENVIRONMENT VARIABLE, not a depth test: the probe builds a copy and changes
#    directory into it, so it cannot recognise itself by its path.
if [ "${ABANTE_IN_THE_VOID:-0}" = "1" ]; then
  printf 'void probe: not replayed inside the void (the cycle would be endless)\n'
  exit 0
fi
export ABANTE_IN_THE_VOID=1

set -u
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root" || exit 2

# ── Without python, this guard CANNOT conclude ────────────────────────────────
#
# 📌 The whole motive — why neither red nor green, why a FUNCTIONAL probe rather than a presence
#    one, why exit code 3 — is written **once only**, at the head of `check-guards.sh` (A172).
#    *An explanation copied is a second place to keep.*
if ! python -c '' >/dev/null 2>&1; then
  printf '[NOT MEASURED] python does not work here - %s cannot conclude.\n' "$(basename "$0")"
  printf '  This is not a repository fault: it is a missing tool, and it is named.\n'
  printf '  NOT measured: the arms going through the surface guard and the names guard.\n'
  exit 3
fi
fault=0
crying=0

void=$(mktemp -d 2>/dev/null || mktemp -d -t abante)
cleanup() { [ -n "${void:-}" ] && rm -rf "$void"; }
trap cleanup EXIT INT TERM

# ── The skeleton: the guards, and NOTHING to guard ─────────────────────────────
mkdir -p "$void/tools" "$void/crates" "$void/spec" "$void/conformity" "$void/.github/workflows"
cp tools/check-*.sh tools/check-*.py "$void/tools/" 2>/dev/null
# The guards question `git ls-files`: without a repository they would fail for the wrong reason.
# *A guard turning red because its tool is missing has not bitten, it has fallen.*
(cd "$void" && git init -q 2>/dev/null && git add -A 2>/dev/null && \
   git -c user.email=v@v -c user.name=v commit -qm void 2>/dev/null) || true

if [ ! -f "$void/tools/check-forbidden.sh" ]; then
  printf '\n[PROBE IN DEFAULT] the skeleton carries no guard: nothing would be tried.\n'
  exit 1
fi

# ── The probe's own witness: it must first prove SILENCE ──────────────────────
#
# 🔑 *A probe waiting for a cry must first prove it knows how to hear silence.* On THIS repository —
#    complete — the same guards must stay quiet. Without this arm, a probe making everybody cry for
#    a reason foreign to the void would return the same green.
for g in check-forbidden.sh check-ci-contract.sh; do
  if ! sh "tools/$g" >/dev/null 2>&1; then
    printf '\n[PROBE IN DEFAULT] `%s` already cries on the COMPLETE repository.\n' "$g"
    printf '  Its cry on the void would then prove nothing: it would not come from the void.\n'
    exit 1
  fi
done
if ! python tools/check-spec-surface.py >/dev/null 2>&1; then
  printf '\n[PROBE IN DEFAULT] the surface guard already cries on the COMPLETE repository.\n'
  exit 1
fi

# ── Each guard, on the void ────────────────────────────────────────────────────
cries() {
  tried=$((tried + 1))
  name="$1"
  command_line="$2"
  lost="$3"
  if (cd "$void" && eval "$command_line" >/dev/null 2>&1); then
    printf '  FAIL   %s CONGRATULATES on the void\n' "$name"
    printf '         what was lost unseen: %s\n' "$lost"
    fault=1
  else
    printf '  ok     %s cries on the void\n' "$name"
    crying=$((crying + 1))
  fi
}

tried=0
class_fault=0
printf 'the guards, on a removed input:\n\n'
cries "repository forbidden " "sh tools/check-forbidden.sh" \
     "a secret, a machine path or a French identifier could reach the public surface"
cries "public surface     " "python tools/check-spec-surface.py" \
     "a public item the specification names nowhere, so a consumer cannot implement it"
cries "CI contract         " "sh tools/check-ci-contract.sh" \
     "strict mode, the single trigger and the ban on copying a floor"
cries "tree                " "python tools/check-tree.py" \
     "a folder too many at the root, or one that no longer says what it is for"
cries "witness arm         " "sh tools/check-guards.sh" \
     "the proof that the guards bite AND release"


# ── The class, closed: TRIED ON THE VOID, or EXEMPTED IN WRITING ─────────────
#
# ⛔ `check-names.py`'s exemption lived in a COMMENT of `check-guards.sh`. A new guard could
#    therefore be neither tried here nor exempted anywhere, and nobody would have known.
#
#        A list one can forget to keep holds nothing; the one one cannot forget is the one the
#        code refuses to bypass (A148).
#
# ⛳ Exempting stays LEGITIMATE: a guard one forces to cry over a void that does not concern it lies
#    as surely as a mute guard (A157). But the exemption is DECLARED, with its reason.

exempted() {
  case "$1" in
    check-void.sh)
      printf 'this is the probe itself: it cannot remove its own input'
      ;;
    check-names.py)
      printf 'it reads neither crates nor spec - the skeleton carries copies of tools, it would stay green THERE RIGHTLY'
      ;;
    *) return 1 ;;
  esac
}

for g in tools/check-*.sh tools/check-*.py; do
  name=$(basename "$g")
  if grep -E '^cries ' tools/check-void.sh | grep -qF "$name"; then
    continue
  fi
  if reason=$(exempted "$name"); then
    printf '  exempt %s - %s\n' "$name" "$reason"
    continue
  fi
  printf '\n[PROBE IN DEFAULT] guard `%s` is neither tried on the void nor exempted in writing.\n' "$name"
  printf '  Adding a guard without asking is adding a green nobody measured.\n'
  class_fault=1
done
printf '\n'
if [ "$fault" -eq 0 ] && [ "$class_fault" -eq 0 ]; then
  # ⛔ This line said "%s out of %s" with the SAME counter TWICE: a number that can never diverge
  #    from itself measures nothing (A161).
  printf 'void probe: %s guards out of %s tried cry when their input is removed\n' \
    "$crying" "$tried"
  exit 0
fi
# ⛔ The summary ALWAYS said "a guard congratulates on the void", even when the fault was quite
#    other — a guard neither tried nor exempted. *Whoever reads only the last line then goes looking
#    in the wrong place*: it is requirement ⑦ broken by the SUMMARY, under a fault correctly named
#    ten lines above (A161).
if [ "$fault" -ne 0 ]; then
  printf 'void probe: at least one guard congratulates on the void\n'
  printf '\nA guard that congratulates on the void keeps the NAME of a property it no longer holds.\n'
fi
if [ "$class_fault" -ne 0 ]; then
  printf 'void probe: a guard is neither tried on the void nor exempted in writing\n'
  printf '\nThis is not a lost green: it is a green NEVER MEASURED, and nothing said so.\n'
fi
exit 1
