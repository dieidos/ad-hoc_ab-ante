#!/bin/sh
# The repository's local guards — register A30, A31, A68, A69.
#
# ⚠️ This guard names NO forbidden vocabulary, and that is deliberate: a guard describes what it
#    protects with more precision than the protected code. It looks for SHAPES.
#
# 🔑 **Every pattern carries a probe it MUST find.** Before reading anything of the repository, the
#    guard puts itself to the test. A pattern that does not find its probe puts the guard in
#    FAILURE, never in green. *A guard that fails and a guard that finds nothing return the same
#    silence.*
#
# 🔑 **The probes are BUILT, never written.** A literal probe is a specimen of what the guard
#    forbids — so every correctly tried guard would pour into the repository the very exemplar it
#    refuses. Built, the sequence exists in no byte of the file: it exists only in memory, for the
#    length of the trial.
#
# 🔑 **No file is exempted.** This guard reads itself and reads its witness arm. *An exemption for
#    the trial file is a second door* — and it is exactly the one that had been opened here.
#
# 🔑 **Illegible is not clean.** An exit code ≥ 2 puts the guard in FAILURE.
#
# 🔑 **AND EMPTY IS NOT CLEAN EITHER.** A pattern can find its probe in memory while the SEARCH
#    reads nothing: an exclusion too wide, a wrong path, a call visiting no file. The guard then
#    returned "clean — no file exempted" **while having excluded `spec/`, `crates/` and `tools/`**.
#    The message was false, not merely the verdict.
#
#    Three CANARIES therefore go through the same search machinery, one per territory. Each must be
#    found. *A guard proving its patterns without proving its coverage demonstrates that it would
#    know how to search, not that it has searched.*
#
# Usage: sh tools/check-forbidden.sh   (0 if clean, 1 otherwise)

set -u
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root" || exit 2
patterns=0
canaries=0
fault=0

# ── The bricks, to build without ever writing ───────────────────────────────────
US=$(printf '_')
DOT=$(printf '.')
LT=$(printf '<')
DASH=$(printf '-')
BT=$(printf '\140')        # backtick
EACUTE=$(printf '\303\251')
# ⛳ The specification's canary followed its text: A184 translated its former formula into English.
#    A canary one forgets to move puts the guard IN DEFAULT rather than leaving it green — *the text
#    and what reads it move in the same gesture.*
TIC=$(printf 'tic')

# ── The patterns ───────────────────────────────────────────────────────────────
# ⚠️ **No pattern must recognise itself**, or the guard denounces itself by reading itself — and
#    that is the price of exempting no file. Two places require it:
#      · the character class for the path separator, rather than a generic dot;
#      · a letter in brackets inside a literal key — inert for the meaning, enough for the pattern's
#        text to stop being a specimen.
#    *A guard that reads itself must be written so as not to recognise itself.*

M_VALUES='BEGIN [A-Z ]*PRIVATE KEY|"kid"[[:space:]]*:|[^A-Za-z]k[i]d=|Bearer [A-Za-z0-9_.-]{20,}|(SECRET|TOKEN|PASSWORD|PRIVATE_KEY|API_KEY)[A-Za-z0-9_]*[[:space:]]*='
M_INFRA='([0-9]{1,3}[.]){3}[0-9]{1,3}|[a-z0-9-]+[.](internal|local|lan|ts[.]net)|C:[\\/]Users|/home/[a-z]|/var/lib/[a-z]'
M_MAPPING="${BT}"'[A-Za-z_][A-Za-z0-9_]*'"${BT}"'[[:space:]]*(←|<-|=>|→|->|: *ex-|\(ex-)'
M_ACCENTS='^[[:space:]]*pub[[:space:]].*[àâäéèêëîïôöùûüçÀÂÄÉÈÊËÎÏÔÖÙÛÜÇ]'

# ⚠️ **The accents catch only accented French.** `espace`, `mots`, `graine`, `valeur`, `duree`
#    crossed the UniFFI and wasm frontier without any guard flinching — and an exported function's
#    parameter names **are part of the generated bindings**.
#
#    *A guard looking for a sign rather than for a thing catches only the cases that carry the sign.*
#
# The list is short and unambiguous: none of these words is an English word. It does not claim to
# detect French — it catches the faults already committed and those of their family.
F='acteur|auteur|chaine|chose|duree|entree|espace|essai|faute|fichier|graine'
F="$F"'|liste|mots|niveau|preuve|regle|reponse|requete|sonde|sortie|temoin|valeur'
M_FRENCH="^[[:space:]]*pub[[:space:]].*\\b($F)\\b"

# ── A read token, and only its REAL SHAPE ──────────────────────────────────────
#
# ⛳ `spec/09-access.md` promises that no token enters this repository. **A promise is measured.**
#
# ⛔ **The pattern requires a COMPLETE VALUE, never a prefix.** `ghp_` followed by thirty-six signs,
#    `github_pat_` followed by its own. That is what lets `spec/09` **name those prefixes in prose**
#    without being bitten — and therefore exempt **no file** (A31).
#
#    *A guard requiring an exemption for its own documentation guards the thing badly and the
#    document badly.*
#
# ⛔ **AND ITS NAME IS `M_PAT`, NOT `M_TOKEN`** — a personal access token. Translating it to
#    `M_TOKEN` made its own declaration line a **specimen** of the values pattern, which catches
#    that word followed by an equals sign: the guard refused itself, on its own line, at the first
#    run after the rename. The French name avoided it by accident of language, not by design (A186).
#
#    ⛳ And this very comment had to be rewritten for the same reason: naming the fault with its
#    literal shape reproduced the fault. *Everything that names what it searches for ends up
#    containing it* (A69, A86).
#
#        A guard that reads itself must be written so as not to recognise itself — and a rename
#        moves what a name looks like, never what it means.
M_PAT="(ghp${US}[A-Za-z0-9]{36}|github${US}pat${US}[A-Za-z0-9${US}]{50,})"

# ── The probes, built ──────────────────────────────────────────────────────────
S_VALUES="API${US}KEY = a-shape"
S_INFRA="seen at 192${DOT}168${DOT}1${DOT}10"
S_MAPPING="${BT}a_name${BT} ${LT}${DASH} ${BT}another${BT}"
S_ACCENTS="    pub demo${EACUTE}: u8,"
# 📌 This probe is written in clear, and it is reasoned: the others are built because a literal
#    probe would be a SPECIMEN of what the guard refuses — a secret's value, a machine path. An
#    ordinary French word is the specimen of nothing. *Building a probe is an answer to a danger, not
#    a rite.*
S_FRENCH="    pub fn f(graine: u64) {}"
# 📌 Built, like the others that must be: the prefix is assembled and the body is filler. A literal
#    probe would be a **specimen** of what the guard refuses — here, the recognisable shape of a
#    secret.
S_PAT="ghp${US}$(printf 'x%.0s' 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6)"

# ── The self-trial ─────────────────────────────────────────────────────────────
self_trial() {
  name="$1"; pattern="$2"; probe="$3"
  patterns=$((patterns + 1))
  if printf '%s\n' "$probe" | grep -qE -e "$pattern" 2>/dev/null; then
    return 0
  fi
  printf '\n[GUARD IN DEFAULT] pattern `%s` does not find its own probe.\n' "$name"
  printf '  The guard therefore searches for nothing. A green from here would mean nothing.\n'
  fault=1
}

self_trial "values"         "$M_VALUES"  "$S_VALUES"
self_trial "infrastructure" "$M_INFRA"   "$S_INFRA"
self_trial "mapping"        "$M_MAPPING" "$S_MAPPING"
self_trial "accents"        "$M_ACCENTS" "$S_ACCENTS"
self_trial "french"         "$M_FRENCH"  "$S_FRENCH"
self_trial "token"          "$M_PAT"   "$S_PAT"

if [ "$fault" -ne 0 ]; then
  printf '\nlocal guards: IN DEFAULT - they do not search for what they announce\n'
  exit 1
fi

# ── The canaries: has the search READ anything? ────────────────────────────────
#
# ⚠️ One per territory, and **unique to that territory**: excluding a single one of the three is
#    enough to kill one. The first three written here did not have that property — they were found
#    in TWO territories, so they survived the fault they were meant to catch.
#
#    *A witness that would also survive the fault one is looking for is not a witness: it is
#    scenery.*
#
# 🔑 **And they are BUILT, like the probes.** Written in clear, they would exist in this file — hence
#    in the tooling's territory — and **the guard would find itself**. That is precisely what
#    happened: the first three canaries were all "found" here, and the coverage proven was only the
#    guard reading itself.
#
#    *Everything that names what it searches for ends up containing it.*
EXCLUDE='--exclude-dir=.git --exclude-dir=target --exclude-dir=node_modules'

COLON=$(printf ':')

C_CRATES="Provenance${COLON}${COLON}Hypothesis"
C_SPEC="Determinis${TIC} replay"
C_TOOLS="CODE${US}WITNESSES"

canary() {
  territory="$1"; pattern="$2"
  canaries=$((canaries + 1))
  # shellcheck disable=SC2086
  seen=$(grep -rlE $EXCLUDE -e "$pattern" . 2>/dev/null | head -1)
  if [ -n "$seen" ]; then
    return 0
  fi
  printf '\n[BLIND GUARD] nothing found in `%s`, though that territory holds some.\n' \
    "$territory"
  printf '  The search does not read what it claims to read. Empty is not clean.\n'
  fault=1
}

canary "the crates"        "$C_CRATES"
canary "the specification" "$C_SPEC"
canary "the tooling"       "$C_TOOLS"

if [ "$fault" -ne 0 ]; then
  printf '\nlocal guards: IN DEFAULT - the search is blind on at least one territory\n'
  exit 1
fi

# ── Searching: ONE SINGLE grep per layer ───────────────────────────────────────
#
# ⚠️ Neither a loop nor `xargs`, for two different reasons. `xargs` returns 123 as soon as a command
#    exits with 1 — the NORMAL case of "found nothing" — so grep's code does not survive. A loop per
#    file would keep the code but pays one process per file per layer.
#
# 📌 No file exemption. The perimeter is deliberately wider than the tracked files: *for a guard, too
#    wide a perimeter costs noise, too narrow a perimeter costs the find.*
#
# ⛔ **AND THERE IS NOW ONE SINGLE PATH.** The identifiers layer had its own — a loop that greps a
#    file list — and the loop read `$pattern`, a leftover of this function, instead of its own
#    variable: it searched the token's shape twice and **never looked for a French identifier**
#    (A186). *An improvement made through the common path does not reach what has its own path*
#    (A164); merging them is the only fix that does not leave a second path to keep.
#
#    An optional third argument gives the file list; without it, the whole repository is walked.

search() {
  name="$1"; pattern="$2"; files="${3:-}"
  if [ -n "$files" ]; then
    # shellcheck disable=SC2086
    output=$(grep -InE -e "$pattern" $files 2>/dev/null); code=$?
  else
    # shellcheck disable=SC2086
    output=$(grep -rInE $EXCLUDE -e "$pattern" . 2>/dev/null); code=$?
  fi
  if [ "$code" -ge 2 ]; then
    printf '\n[GUARD IN DEFAULT] layer `%s` could not read (code %s).\n' "$name" "$code"
    printf '  Unreadable is not clean: what was not read is not made green.\n'
    fault=1
    return
  fi
  if [ -n "$output" ]; then
    printf '\n[REFUSED] %s\n%s\n' "$name" "$output"
    fault=1
  fi
}

search "secret value or name (A31)"           "$M_VALUES"
search "host, address or machine path (A31)"  "$M_INFRA"
search "shape of a vocabulary mapping (A31)"  "$M_MAPPING"
search "real shape of a read token (A142)"    "$M_PAT"

# ── The identifiers layer reads the RUST, not the prose ────────────────────────
#
# The specification's code blocks carry French comments, and that is intended: "prose in French,
# public identifiers in English" speaks of the identifiers, not of what surrounds them.
#
# 📌 The list is given as ARGUMENTS: a file pattern passed through an unprotected variable is taken
#    up by the shell as a path to expand, and disappears silently.
rs_files=$(git ls-files --cached --others --exclude-standard '*.rs' 2>/dev/null)
if [ -n "$rs_files" ]; then
  search "non-English public identifier (A26, A67, A88)" "$M_ACCENTS" "$rs_files"
  search "non-English public identifier (A26, A67, A88)" "$M_FRENCH"  "$rs_files"
else
  printf 'note: no .rs file - the identifiers guard has no object for now\n'
fi

# ── The class closes: EVERY declared pattern must SEARCH somewhere ─────────────
#
# ⛔ The token pattern was added, it passed its self-trial, and **it searched nowhere**: the probe
#    planted in the repository was not seen. One line was missing, and nothing said so (A143).
#
#    *A guard proving it knows how to search does not prove it has searched* — that is A85, and its
#    canaries cover the TERRITORIES, not the PATTERNS. One more pattern was therefore one more blind
#    spot, silent.
#
# ⟹ Every `M_*` must appear in a call to `search`. Adding a pattern now obliges one to wire it.
#    *A closed class reminds one all by itself.*
#
# ⛔ **AND THE ANCHOR IS THE CALL, not a mention.** The former one accepted `for pattern in …` — a
#    loop HEADER — and was therefore satisfied by a loop whose body searched something else
#    entirely. *A closure that reads the text and not the program is satisfied with what looks like
#    it* (A165, A186). It now requires a line that BEGINS with `search `.
for v in $(grep -oE "^M_[A-Z0-9_]+=" "$0" | tr -d "="); do
  n=$(grep -cE "^[[:space:]]*search .*[$]\{?$v\}?" "$0")
  if [ "$n" -eq 0 ]; then
    printf '\n[GUARD IN DEFAULT] pattern `%s` is declared and searches NOWHERE.\n' "$v"
    printf '  It passes its self-trial and reads nothing: a green from here would mean nothing.\n'
    fault=1
  fi
done

# ── Are all the DECLARED patterns TRIED? ──────────────────────────────────────
#
# ⛔ The success line said "%s patterns, as many probes" — and `$patterns` is incremented INSIDE
#    `self_trial`. It therefore printed the count of the PROBES under the name of the patterns, and
#    asserted an equality true by construction. A pattern declared without a trial would have
#    lowered the number in silence, and the sentence would have stayed "true" (A162).
#
#        An equality asserted between a counter and itself is never verified: it merely is the same
#        thing written twice.
#
# ⛳ The declarations are counted at the SOURCE, independently of execution — as the patterns'
#    closure already does, rereading `$0`.
declared=$(grep -cE '^M_[A-Z0-9_]+=' "$0")
if [ "$declared" -ne "$patterns" ]; then
  printf '\n[GUARD IN DEFAULT] %s patterns declared, only %s tried.\n' "$declared" "$patterns"
  printf '  A pattern without a self-trial does not prove it can search, and nothing said so.\n'
  fault=1
fi
if [ "$fault" -eq 0 ]; then
#
# ⛔ **The numbers on this line are COUNTED, never written** (A131) — and clause ⑩ of
#    `check-guards.sh`, which carries the whole motive, refuses any number written in a success line.
  printf 'local guards: clean - %s patterns declared, %s tried, %s canaries, no file exempted
' "$declared" "$patterns" "$canaries"
  exit 0
fi
printf '\nlocal guards: in default\n'
exit 1
