"""Twelfth guard — does the specification name everything the code exposes?

The repository carries a strong rule: **the specification precedes the code, and when the two
diverge, it is the specification that is right.** Such a rule is dangerous as soon as one stops
comparing: it then speaks with authority for a bygone state, and "correcting the code" amounts to
undoing what one had factored.

⚠️ A public item the specification names nowhere is an item the consumer cannot implement, and that
nobody can reread.

⛔ **No scope chosen so that the guard passes.** It looks at EVERYTHING public — types, traits,
functions, associated constants. Its first version looked only at the capitalised types; it was
green, and **thirty-two public functions out of fifty-nine were named nowhere**, including the whole
surface of the browser and mobile targets.

    A scope narrowed to what already passes is an exemption that dares not say its name.

🔑 **The guard tries itself before searching.** Its two extractors must find WITNESSES known to be
present; an extractor that does not find its witness puts the guard IN DEFAULT, never in green.

    An extractor reading only part of what it believes it reads returns a list nothing
    distinguishes from a true list.

It happened on the day it was written: the first extractor took only the FIRST identifier of each
code segment, and returned thirty-six missing instead of eighteen. Half the list was the
instrument's fault.

Usage: python tools/check-spec-surface.py   (0 if clean, 1 otherwise)
"""

import datetime
import glob
import io
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

# ⛳ The register is named ONCE ONLY. Two clauses wrote it each in their own way — one in full,
#    the other by the fragment `01-registre`. A184 renamed the file, and only the first followed:
#    the register stopped being excluded, IN SILENCE, and the guard refused on a sentence of the
#    register that cites a trial name as an example.
#    *A name written twice in two ways is corrected only one time in two.*
# ⛳ And it is not in this folder: the register is not published. Its keepers have it beside, in `private`; whoever
#    received this folder alone does not, and `spec/README.md` tells them so.
REGISTER = os.path.join(os.path.dirname(ROOT), "private", "01-arbitration-register.md")

# The witnesses: shapes known to be present on both sides. If an extractor misses them, it probably
# misses something else — and its list no longer means anything.
#
# ⚠️ **The last two witnesses of the specification NEVER appear at the head of a code segment in the
# corpus.** That is deliberate, and it is the only thing that makes the trial adversarial: a
# crippled extractor — one taking only the first identifier of each segment — would still find
# `Journal`, and would therefore return green. It cannot find these.
#
#     A witness differing from the fault sought by more than one thing does not say which one saved it.
#
# It is exactly the fault that produced this guard: the first extractor was crippled, and its list —
# thirty-six missing instead of eighteen — had nothing to distinguish it from a true one.
# `notice` is an ADVERSARIAL witness: it is reachable only if the pattern goes through `const fn`.
# `append` and `chain_bytes` are ADVERSARIAL WITNESSES OF THE SECOND KIND: they live in a
# `pub trait` and do NOT carry the word `pub`. An extractor reading only the `pub` declarations
# would miss them — and would return a green of 137 items instead of 154.
# *A witness that would also survive the fault one is looking for is not a witness: it is scenery.*
CODE_WITNESSES = ("Refusal", "Enumerable", "Journal", "notice", "trajectory", "append", "chain_bytes")
SPEC_WITNESSES = ("Journal", "ConsentState", "ProjectionRefusal", "is_compensated")

# A refusal program nobody speaks of is a refusal nobody knows what it guards — nor whether it passes
# because the forbidden path is closed, or because the legitimate one is too.
REFUSAL_WITNESS = "recipient_without_notice"


class InputGone(Exception):
    """A clause's input has disappeared, and the guard must SAY so.

    ⛔ Measured: four inputs removed, four Python stack traces. The guard named nothing — it FELL.
    A stack trace points at the tool's line, so a reader will go and debug the tool instead of
    looking for the missing file (A148).

    The corpus already says it, in `check-void.sh`: *a guard turning red because its tool is
    missing has not bitten, it has fallen.* It was written for the others, and true here.

        Falling and refusing return the same exit code, and only the second says what to do.
    """


# ── What this guard READS, declared once ──────────────────────────────────────
#
# ⛔ With `spec/05-conformity.md` removed, the guard refused for a CONSEQUENCE: "a compile refusal
#    without its positive" — because the document citing the refusals had disappeared. A reader would
#    have gone to add citations INTO A FILE THAT NO LONGER EXISTS (A148).
#
#    It is A147 one notch up: the order of the clauses lets the consequence speak before the cause.
#    *A guard naming a symptom when it has seen the cause sends one to repair the symptom.*
#
# ⟹ The inputs are therefore DECLARED, and checked BEFORE any clause. Writing this list is the price
#   to pay: it is what allows an absence to be named instead of inferred.
INPUTS = (
    ("README.md",),
    ("spec", "overview.md"),
    ("tools", "verify.sh"),
    ("spec", "05-conformity.md"),
    ("spec", "07-three-cousins.md"),
    ("spec", "09-access.md"),
    ("conformity", "vectors.txt"),
    ("conformity", "consumer", "Cargo.toml"),
    ("crates", "ad-hoc-ab-ante-mcp", "examples", "a-session.rs"),
    ("spec", "08-conformity-bench.md"),
    # ⛳ A185's two inputs: the sections that DECLARE themselves surface live there. Declared here,
    #    their absence is NAMED instead of being inferred (A148).
    ("spec", "02-core.md"),
    ("spec", "03-mcp-binding.md"),
    # ⛳ A220: the requirements that concern this repository alone, split from `05`.
    ("tools", "GUARDS.md"),
)


def read_input(*parts):
    """Reads a DECLARED input, or refuses naming it.

    ⛔ AND IT ALSO REFUSES WHAT IS NOT DECLARED. Without that, `INPUTS` would be a second place to
    keep: a new clause would read a new file, the oversight would pass, and that file's absence
    would become INFERRED again instead of named — the very fault A148 closes.

        A list one can forget to keep holds nothing; the one one cannot forget is the one the code
        refuses to bypass.

    ⛳ A WALKED set (the `spec/*.md`, the crates' sources) goes through `read_globbed`: its absence
    is not a missing file but an empty set, and it is the non-vacuity rule that catches it, with
    its witnesses.
    """
    # ⚠ We compare on the PATH, never on the shape of the pieces: the same file is read here in
    #   separate segments and there as a whole path, and the first version refused for that reason
    #   alone. *A comparison of shapes takes a difference of writing for a difference of thing.*
    rel = "/".join(parts)
    if rel not in {"/".join(e) for e in INPUTS}:
        raise InputGone(
            rel + " - read without being DECLARED in INPUTS; its absence would be inferred, not named")
    return read_globbed(*parts)


def read_globbed(*parts):
    """Reads a file of a walked set, or refuses naming it."""
    rel = "/".join(parts)
    path = os.path.join(ROOT, *parts)
    if not os.path.exists(path):
        raise InputGone(rel)
    return io.open(path, encoding="utf-8").read()


def code_surface():
    """Everything the crates expose: `pub struct|enum|trait|type|fn|const`."""
    output = subprocess.run(
        ["git", "ls-files", "--cached", "--others", "--exclude-standard",
         "crates/*/src/*.rs"],
        capture_output=True,
        text=True,
        cwd=ROOT,
    ).stdout.split()
    names = set()
    residue = []
    # ⚠️ `const`, `unsafe` and `async` come between `pub` and the keyword. Without them, the line
    # `pub const fn notice` returned an item named "fn" — and `notice`, the only source of the
    # observation token, stayed invisible. *A pattern that splits badly returns a name nothing
    # distinguishes from a real name.*
    pattern = re.compile(
        r"^\s*pub (?:const |unsafe |async |extern \x22C\x22 )*(?:struct|enum|trait|type|fn|const) "
        r"([A-Za-z_][A-Za-z0-9_]*)",
        re.M,
    )
    for f in output:
        text = read_globbed(f)
        names.update(pattern.findall(text))
        # The members of a `pub trait` are PUBLIC WITHOUT carrying the word `pub`: a guard looking
        # for the word never sees them. Yet they are what a consumer WRITES.
        # *Checking in the wrong artefact returns a clean result, and one believes one has checked.*
        for bloc_trait in TRAIT_PATTERN.finditer(text):
            names.update(MEMBER_PATTERN.findall(bloc_trait.group(1)))
        names.update(FIELD_PATTERN.findall(text))

        # ⛔ THE RESIDUE: every `pub` line that NO pattern claims.
        #
        # The patterns say what one thought to look for. The residue says what one did not think of.
        # It is the property A155 asks one to prefer: it does not depend on the known shapes, it
        # counts them backwards.
        #
        #     A witness per shape guards the known shapes; it does not guard against ignorance of a
        #     shape.
        for n, ligne in enumerate(text.split(chr(10)), 1):
            if not re.match(r"^\s*pub ", ligne):
                continue
            if (pattern.match(ligne) or FIELD_PATTERN.match(ligne)
                    or re.match(r"^\s*pub (mod|use) ", ligne)):
                continue
            residue.append("%s:%d  %s" % (f.replace(chr(92), "/"), n, ligne.strip()[:60]))
    return names, residue


def names_cited_by_the_specification():
    """Every capitalised identifier cited in a code segment of the corpus.

    ⚠️ The whole blocks AND the inline segments, and ALL the identifiers of each — not only the
    first. `Result<Self, Refusal>` must return `Refusal`.
    """
    names = set()
    files = glob.glob(os.path.join(ROOT, "spec", "*.md"))
    files.append(os.path.join(ROOT, "README.md"))
    for f in files:
        text = io.open(f, encoding="utf-8").read()
        segments = re.findall(r"```.*?```", text, re.S)
        segments += re.findall(r"`([^`\n]+)`", text)
        for seg in segments:
            names.update(re.findall(r"\b([A-Za-z_][A-Za-z0-9_]*)\b", seg))
    return names


def counter_reading(missing):
    """Is an item declared NOT NAMED really so, or is it the extractor that is blind?

    ⛔ `names_cited_by_the_specification` splits the corpus into code segments, then reads the
    identifiers of each segment. That split rests on TWO shapes — the triple-backtick fences, and
    the inline segments between single backticks. That is all I thought to look for (A157).
    a chercher (A157).
    ⟹ This counter-reading uses a DIFFERENT METHOD, deliberately stupider: it looks for the name
    between backticks ANYWHERE in the raw text, without splitting. If an item declared missing is
    found there, it is not the corpus keeping quiet — it is the split that did not see it.
        Two methods that agree prove nothing; two methods that diverge designate which one to look
        at.
    ⚠ It does not replace the extractor: it cannot say what IS named, only recognise what the
    extractor missed. It is a counter-call, not a second source.
    """


    if not missing:
        return []
    brut = ""
    for f in sorted(glob.glob(os.path.join(ROOT, "spec", "*.md"))) + [os.path.join(ROOT, "README.md")]:
        rel = os.path.relpath(f, ROOT).replace(chr(92), "/")
        brut += read_globbed(*rel.split("/"))
    seen = []
    for name in missing:
        # between backticks, or in a fence line: two shapes, one single search
        if re.search(chr(96) + r"[^" + chr(96) + chr(10) + r"]*" + chr(92) + "b" + re.escape(name) + chr(92) + "b", brut):
            seen.append(name)
    return seen


def refusal_programs():
    """The programs that must fail to compile, by their file name."""
    output = subprocess.run(
        # ⚠️ `--others --exclude-standard`: a refusal program added and not yet staged is invisible
        # to `git ls-files` alone — so it escaped this guard at the exact moment one writes it.
        # *A guard that sees only what is already filed always arrives too late.*
        ["git", "ls-files", "--cached", "--others", "--exclude-standard",
         "crates/*/tests/refusals/*.rs"],
        capture_output=True,
        text=True,
        cwd=ROOT,
    ).stdout.split()
    return {os.path.splitext(os.path.basename(f))[0] for f in output}


def requirements_and_trials():
    """The `C<n>` stated on one side, proven on the other.

    ⚠️ The corpus carries this rule: *a requirement pointing at no trial is a wish.* A73 added the
    inverse: *a trial without a requirement is an answer to a question nobody asked.* Neither was
    guarded — and both have recurred since.

        A rule one states without guarding it comes back by the same road.
    """
    # ⛳ ONE sequence, TWO files (A220): `05` carries what a consumer relies on, `tools/GUARDS.md` what
    #    only a contributor meets. They are read as one text, so that contiguity, the pairing and a
    #    number written twice are judged across both.
    said, proofs = "", ""
    for parts, start, end in (
        (("spec", "05-conformity.md"), "## What the crate tries", "## Two kinds of consumer"),
        (("tools", "GUARDS.md"), "## What the repository tries", "## " + chr(0x26F3) + " What a guard must hold"),
    ):
        t = read_input(*parts)
        said += t[t.index(start):t.index(end)] + NEWLINE
        proofs += t[t.index("## Where each requirement is proven"):] + NEWLINE
    pattern = re.compile(r"^\| \*\*(C\d+)\*\*", re.M)
    return (set(pattern.findall(said)), set(pattern.findall(proofs)),
            table_faults(said, proofs))


def items_never_played(items):
    """Which public items does NO trial touch?

    ⛔ The surface guard required an item to be NAMED by the specification. It did not require it to
    be PLAYED. Twenty-six therefore were, named and never played (A166).

        An item named but never played gives the consumer a sentence where it needs a gesture. The
        specification says what it should do; only a trial says what it does.

    ⛳ The corpus of trials is WALKED, never enumerated by hand: the files under `tests/`, those of
    `conformity/`, and the sources' `#[cfg(test)]` modules. A new trial enters it by itself.

    ⚠ What this clause does NOT prove: that an item is *well* tried. It proves that it is TOUCHED.
    *A name present in a trial is not proof that the trial puts it to the test* — but a name absent
    is certain proof of the contrary.
    """
    suivis = subprocess.run(
        ["git", "ls-files", "--cached", "--others", "--exclude-standard"],
        capture_output=True, text=True, cwd=ROOT).stdout.split()
    files = [f for f in suivis
                if re.search(r"(tests?/|/tests/|_test|conformity/)", f.replace(chr(92), "/"))
                and f.endswith((".rs", ".txt", ".ts", ".js"))]
    corpus = ""
    for f in files:
        corpus += read_globbed(*f.replace(chr(92), "/").split("/"))
    sources = subprocess.run(
        ["git", "ls-files", "--cached", "--others", "--exclude-standard", "crates/*/src/*.rs"],
        capture_output=True, text=True, cwd=ROOT).stdout.split()
    for f in sources:
        text = read_globbed(*f.replace(chr(92), "/").split("/"))
        i = text.find("#[cfg(test)]")
        if i >= 0:
            corpus += text[i:]
    if not files:
        return None, 0
    never_played = sorted(n for n in items
                    if not re.search(chr(92) + "b" + re.escape(n) + chr(92) + "b", corpus))
    return never_played, len(files)


def table_faults(seg_statements, seg_proofs):
    """Is a requirement written in a shape the pattern does not read seen?

    ⛔ THE PAIRING IS NOT ENOUGH. A badly written requirement escapes BOTH tables at once: the two
    sets stay equal, and the green holds. *Two wrong counts of the same amount agree as well as two
    right ones.*

    ⛳ TWO properties, because neither suffices alone — and it is written here so that one is not
    read as covering the other:

    | CONTIGUITY | catches a gap in the middle; ⛔ **it does not catch a TERMINAL requirement written badly**: the maximum then stays the same, and there is no gap |
    |---|---|
    | the RESIDUE BOUNDED TO THE TABLE | catches every bold line the pattern does not claim, the last one included — ⛔ but only if it is WRITTEN IN the table |

    ⟹ A requirement forgotten **outside** every table still escapes both. That stays held by the
    pairing of the two tables, which requires it to be written twice.
    """
    mC = re.compile(r"^\| \*\*(C\d+)\*\*")
    mG = re.compile(r"^\| \*\*([^*]+)\*\*")
    faults = []

    def blocs(seg):
        cur = []
        for ligne in seg.split(chr(10)):
            if ligne.startswith("|"):
                cur.append(ligne)
            elif cur:
                yield cur
                cur = []
        if cur:
            yield cur

    for name, seg in (("enonces", seg_statements), ("preuves", seg_proofs)):
        found = [m.group(1) for m in
                   (mC.match(l) for l in seg.split(chr(10))) if m]
        if not found:
            faults.append("%s: NO requirement read - this extractor reads nothing any more" % name)
            continue
        nums = sorted(int(x[1:]) for x in found)
        for n in set(nums):
            if nums.count(n) > 1:
                faults.append("%s: C%d is written %d times" % (name, n, nums.count(n)))
        gaps = [n for n in range(1, max(nums) + 1) if n not in nums]
        if gaps:
            faults.append("%s: gap(s) in the sequence - %s"
                           % (name, ", ".join("C%d" % n for n in gaps[:6])))
        for bl in blocs(seg):
            if not any(mC.match(l) for l in bl):
                continue
            for ligne in bl:
                g = mG.match(ligne)
                if g and not mC.match(ligne):
                    faults.append("%s: line INSIDE the table that no pattern claims - %s"
                                   % (name, ligne.strip()[:60]))
    return faults


TRAIT_PATTERN = re.compile(r"pub trait [A-Za-z0-9_]+[^{]*\{(.*?)\n}", re.S)
MEMBER_PATTERN = re.compile(r"^ {4}(?:type|fn|const) ([a-zA-Z_][A-Za-z0-9_]*)", re.M)

# The PUBLIC FIELDS of a structure are public surface: a consumer reads them and writes them. The
# main pattern requires a keyword after `pub` — `struct`, `fn`, `trait`… — so it did not see them.
# Ten of them were named nowhere (A156).
# *The surface is not what carries a keyword: it is what one can reach.*
FIELD_PATTERN = re.compile(r"^\s*pub ([a-z_][a-z0-9_]*): ", re.M)

NEWLINE = chr(10)

STEP_START = chr(115) + chr(116) + chr(101) + chr(112) + chr(32) + chr(34)

WORDS = {
    "fourteen": 14, "fifteen": 15, "sixteen": 16, "seventeen": 17, "eighteen": 18,
    "nineteen": 19, "twenty": 20, "twenty-one": 21, "twenty one": 21,
    "twenty-two": 22, "twenty two": 22, "twenty-three": 23,
    "twenty-four": 24, "twenty-five": 25, "twenty-six": 26, "twenty-seven": 27, "twenty-eight": 28,
    "twenty-nine": 29, "thirty": 30, "thirty-one": 31, "thirty-two": 32, "thirty-three": 33, "thirty-four": 34,
    "thirty-five": 35, "thirty-six": 36, "thirty-seven": 37, "thirty-eight": 38, "thirty-nine": 39,
    # The word "nineteen" was missing here the day the chain reached nineteen steps: the guard
    # returned GUARD IN DEFAULT rather than passing, and that is the right answer.
    # *A finite vocabulary counting something that grows must grow with it* (A143).
}

# The same words, for smaller counts.
SMALL = {"four": 4, "five": 5, "six": 6, "seven": 7, "eight": 8, "nine": 9, "ten": 10}


def counts_written_and_measured():
    """The numbers written **beside what they count**, and what the measurement returns.

    A formula returned by a guardian, sharper than ours:

        A number written beside what it counts goes stale in silence, and correcting it only
        restarts the counter.

    We do not remove the number from the documents — a reader needs it. We adjoin the PROPERTY to
    it: the concordance, checked at every pass. *What distinguishes a figure from a measurement is
    that one can contradict it.*
    """
    written = {}
    for rel in ("spec/overview.md", "tools/GUARDS.md"):
        text = read_input(rel)
        for mot, n in WORDS.items():
            if re.search(r"BB%s stepsBB".replace("BB", chr(92) + "b") % mot, text, re.I):
                written.setdefault(rel, set()).add(n)
    chain = read_input("tools", "verify.sh")
    measured = len([x for x in chain.splitlines() if x.startswith(STEP_START)])
    return written, measured


def fingerprints_written_in_the_manuals():
    """A commit fingerprint WRITTEN in a LIVING manual.

    `spec/09-access.md` and the external consumer's manifest show the shape of a pinned lock. Both
    carried a REAL fingerprint, `08933e56`, which was already five commits stale the day it was
    reread (A146).

        A number one does not write cannot go stale.

    We therefore show the SHAPE, never the value. The register is not concerned: it is history, and
    a fingerprint there dates what it designates.
    """
    # ⛔ TWO DISTINCT OUTCOMES, AND THAT IS THE POINT.
    #
    # The first version returned the file's absence in the SAME list as the fingerprints found. With
    # the file removed, it printed:
    #
    #     [REFUSED] a commit fingerprint is WRITTEN in a manual:
    #       spec/09-access.md -> absent
    #
    # It turned red for the right reason UNDER THE WRONG NAME, and sent one looking for a fingerprint
    # that did not exist (A147).
    #
    #     A guard turning red for the right reason under the wrong name sends one looking in the
    #     wrong place, and what one finds there is never what it saw.
    absent = []
    faulty = []
    for rel in ("spec/09-access.md", "conformity/consumer/Cargo.toml"):
        path = os.path.join(ROOT, rel)
        if not os.path.exists(path):
            absent.append(rel)
            continue
        for n, ligne in enumerate(io.open(path, encoding="utf-8").read().splitlines(), 1):
            m = re.search(r"[?]branch=main#([0-9a-f]{7,})", ligne)
            if m:
                faulty.append((rel + ":" + str(n), m.group(1)))
    return absent, faulty


def access_expiry():
    """The read token's expiry, READ in the corpus and confronted with the calendar.

    `spec/09-access.md` carries an `expiration:` line in two forms only: a `YYYY-MM-DD` date, or the
    word `none` when no token exists yet.

    A dated fact one copies stops being a fact: it becomes a date (A137). This one is therefore
    MEASURED at every pass, never reread out of goodwill.

    Returns (state, days) where state is "none", "ok", "near" or "malformed".
    """
    p = os.path.join(ROOT, "spec", "09-access.md")
    if not os.path.exists(p):
        return "absent", None
    text = io.open(p, encoding="utf-8").read()
    m = re.search(r"^[*]{2}expiration: (.+?)[*]{2}$", text, re.M)
    if not m:
        return "malformed", None
    valeur = m.group(1).strip()
    if valeur == "none":
        return "none", None
    if not re.fullmatch(r"[0-9]{4}-[0-9]{2}-[0-9]{2}", valeur):
        return "malformed", valeur
    # ⛔ THE PATTERN DOES NOT PROVE A DATE EXISTS. `2026-02-30` and `2026-13-01` satisfy it, and
    #    `datetime.date` then raised an exception: the guard FELL, returning a stack trace where it
    #    had to say "that date does not exist" (A174).
    #
    #        A shape pattern says how a thing is written, never whether it exists.
    y, mo, d = (int(x) for x in valeur.split("-"))
    try:
        echeance = datetime.date(y, mo, d)
    except ValueError as pourquoi:
        return "impossible", "%s — %s" % (valeur, pourquoi)
    days = (echeance - datetime.date.today()).days
    # ⛔ A PAST DATE returned "near" with a NEGATIVE number of days: an EXPIRED token read as a token
    #    approaching. *A state that understates is more dangerous than a false one: it reassures in
    #    the direction one was already looking* (A174).
    if days < 0:
        return "expired", days
    return ("near" if days < 30 else "ok"), days


def register_not_published():
    """The register is absent, and `spec/README.md` SAYS so. Said, its absence is declared; not said, it is refused."""
    path = os.path.join(ROOT, "spec", "README.md")
    if os.path.exists(REGISTER) or not os.path.exists(path):
        return False
    with open(path, encoding="utf-8") as f:
        return "The register of decisions is not published." in f.read()


def arbitration_cross_references():
    """Does every `A<n>` cited in the living corpus designate an arbitration that exists?

    `05-conformity.md` now gathers the guards' doctrine by referring to eighteen arbitrations. Those
    references are WRITTEN, and nothing held them: an arbitration renumbered or removed would leave
    them pointing into the void, in silence (A155).

    ⚠ THE HEADING'S SHAPE COUNTS. An arbitration is written `### A<n> — title`. An account ABOUT an
    arbitration does not carry that dash — without which it counts as one of them, which happened: I
    announced 118 entries for two turns where there are 117.

        Two objects under a single shape are counted together.

    Returns (existing, broken) where broken is {file: {A<n>, ...}}.
    """
    if register_not_published():
        return {"declared absent"}, {}
    if not os.path.exists(REGISTER):
        raise InputGone("01-arbitration-register.md")
    with open(REGISTER, encoding="utf-8") as f:
        reg = f.read()

    # ⛔ THE REGISTER CARRIES TWO SHAPES, AND MY FIRST VERSION READ ONLY ONE.
    #
    # An arbitration is written either `### A<n> — title` (a heading), or `**A<n> — title**` (in
    # bold, inside a paragraph). The clause took only the first: it returned SEVENTEEN broken
    # references, clean and plausible, when the seventeen existed under the other shape (A155).
    #
    #     Checking in the wrong artefact returns a clean result (A119) — and proving one has read
    #     SOMETHING does not prove one has read EVERYTHING.
    #
    # ⛳ The non-vacuity safeguard (A154) did NOT suffice: the extractor found 117 arbitrations, so it
    #    was not blind — it was PARTIAL. It is the ADVERSARIAL WITNESSES that catch that fault (A85),
    #    one per shape.
    # ⛔ THE REGISTER CARRIES THREE SHAPES, AND I DISCOVERED ONE PER TURN.
    #
    #   `### A<n> — `  117 arbitrations
    #   `## A<n> — `     4
    #   `**A<n> — `     33
    #
    # My first version read only one: seventeen broken references, clean and plausible. The second
    # read two, with a WITNESS PER SHAPE — and it missed the third, because a witness proves one
    # reads THE SHAPES ONE THOUGHT OF (A155).
    #
    #     A witness per shape guards the known shapes; it does not guard against ignorance of a
    #     shape.
    #
    # ⛳ CONTIGUITY, on the other hand, DEPENDS ON NO SHAPE. The register numbers without a gap since
    #    A1: a gap means either an arbitration gone, or a shape this extractor does not read.
    #    Both call for a look, and neither follows from the other.
    #
    MOTIFS_ARBITRAGE = (
        r"^### (A" + chr(92) + "d+) — ",
        r"^## (A" + chr(92) + "d+) — ",
        r"^" + chr(92) + "*" + chr(92) + "*(A" + chr(92) + "d+) — ",
    )
    existing = set()
    for pattern in MOTIFS_ARBITRAGE:
        existing |= set(re.findall(pattern, reg, re.M))

    if not existing:
        print(chr(10) + "[GUARD IN DEFAULT] no arbitration read in the register: nothing is compared.")
        return None, None
    nums = sorted(int(a[1:]) for a in existing)
    gaps = [n for n in range(nums[0], nums[-1] + 1) if n not in set(nums)]
    if gaps:
        print(chr(10) + "[GUARD IN DEFAULT] the register numbering has holes: %s."
              % ", ".join("A%d" % n for n in gaps))
        print("  Either an arbitration is gone, or this extractor misses one of its shapes.")
        print("  Both call for a look, and neither follows from the other.")
        return None, None

    broken = {}
    files = sorted(glob.glob(os.path.join(ROOT, "spec", "*.md")))
    files.append(os.path.join(ROOT, "README.md"))
    files.append(os.path.join(ROOT, "tools", "GUARDS.md"))
    for f in files:
        rel = os.path.relpath(f, ROOT).replace(chr(92), "/")
        text = read_globbed(*rel.split("/"))
        for n in set(re.findall(r"" + chr(92) + "bA(" + chr(92) + "d{1,3})" + chr(92) + "b", text)):
            if "A" + n not in existing:
                broken.setdefault(rel, set()).add("A" + n)
    return existing, broken


def promises_of_the_three_cousins():
    """The three counts of `07-three-cousins.md`: rows, locks, hands.

    The document announces "of the twenty-one rows across the three tables, fifteen are held by the
    type and six by the consumer". Three numbers written beside what they count, in tables THAT CAN
    GROW — and guarded by nothing until now (A153).

    ⚠ A139 had MEASURED them right, and had not closed the door: *a right measurement reassures about
    the instant and does not guard the morrow.*

    Returns (written, measured) where each is (rows, locks, hands).
    """
    text = read_input("spec", "07-three-cousins.md")
    VERROU, MAIN = chr(0x1F512), chr(0x1F91D)

    lines = verrous = mains = 0
    # ⚠ The pattern is written in clear. My first version passed it through
    #   `.encode().decode("unicode_escape")`, which turned the accented heading into mojibake: the
    #   split returned ZERO and the clause accused the document (A153).
    #   *An instrument that finds nothing and an empty object return the same count.*
    #   ⛳ The heading moved to English in A184; it no longer carries an accent, and the clause is
    #   the better for it — but the lesson holds for whoever writes the next one.
    for part in text.split("### Where we part")[1:]:
        block = part.split(chr(10) + "## ")[0]
        corps = [x for x in block.split(chr(10)) if x.startswith("|") and "---" not in x][1:]
        lines += len(corps)
        verrous += sum(1 for x in corps if VERROU in x)
        mains += sum(1 for x in corps if MAIN in x)

    mots = dict(SMALL, eleven=11, twelve=12, thirteen=13, fourteen=14, fifteen=15, sixteen=16,
                **{"twenty-one": 21, "twenty": 20, "twenty-two": 22})
    def ecrit(pattern):
        m = re.search(pattern % "|".join(mots), text, re.I)
        return mots[m.group(1).lower()] if m else None

    return ((ecrit(r"of the (%s) rows across the three tables"),
             ecrit(r"(%s) are held by the" + chr(10) + r"type"),
             ecrit(r"[*]{2}(%s) by the consumer[*]{2}")),
            (lines, verrous, mains))


def counts_that_grow():
    """The written counts that describe an artefact CAPABLE OF GROWING.

    Three clauses already guarded the steps (A116), the families (A127) and the D obligations
    (A139). Two counts stayed outside, and both describe something that grows:

      - the ACTS of the demonstrator: adding an act turns nothing red;
      - the COMPILE REFUSALS, written out in words in FIVE files of the corpus.

    BEWARE the pattern: "refusal" on its own carries TWO counts in this corpus — the TEN programs
    that do not compile, and the FIVE refusal texts the bench's shape trial checks. The first version
    of this clause conflated them and returned a right refusal on a false reading. *Two counts under
    a single word make two truths* (A127, A141).

    We do not guard every number of the corpus here. *A guard one fills with ceremony stops being
    read*: the counts describing a fixed shape — the four fields of a projection, the three values of
    an authority — cannot drift without the type changing, and the type is already guarded. What
    enters here is what grows in silence (A141).
    """
    mots = dict(SMALL, eleven=11, twelve=12, thirteen=13, fourteen=14, fifteen=15, sixteen=16)

    demo = read_input("crates", "ad-hoc-ab-ante-mcp", "examples", "a-session.rs")
    acts = len(re.findall(r"^\s*act\(", demo, re.M))

    refusals = len(glob.glob(os.path.join(ROOT, "crates", "*", "tests", "refusals", "*.rs")))

    found = []
    for rel, pattern, measured, what in (
        ("spec/overview.md", r"BB(%s) actsBB", acts, "acts of the demonstrator"),
        ("spec/overview.md", r"BB(%s) compile refusalsBB", refusals, "compile refusals"),
        ("spec/05-conformity.md", r"BB(%s) programsBB", refusals, "compile refusals"),
        ("spec/08-conformity-bench.md", r"BB(%s) compile refusalsBB", refusals, "compile refusals"),
    ):
        text = read_input(rel)
        m = re.compile(pattern.replace("BB", chr(92) + "b") % "|".join(mots), re.I)
        seen = {mots[x.lower()] for x in m.findall(text)}
        if not seen:
            found.append((rel, what, None, measured))
        elif seen != {measured}:
            found.append((rel, what, sorted(seen), measured))
    return found, acts, refusals


def obligations_written_and_measured():
    """The same defect, a third time: the count of the consumer's `D` obligations.

    `07-three-cousins.md` announced THIRTEEN obligations when `05-conformity.md` carried FOURTEEN —
    D14 arrived, and the count written beside it did not follow (A139).

    It is the third instance of the same class after the steps (A116) and the families (A127).
    *Closing one case of a class and leaving the class open is moving the next turn* — and the next
    turn came twice.
    """
    five = read_input("spec", "05-conformity.md")
    measured = len(re.findall(r"^\| \*\*D\d+\*\*", five, re.M))

    written = {}
    for rel in ("spec/07-three-cousins.md",):
        text = read_input(rel)
        # ⛳ The vocabulary follows the count (A197): it stopped at sixteen, and the twenty-one D obligations of
        #    the HTTP binding went unread — *a guard whose words end before the count is a guard that falls silent*.
        for mot, n in {**SMALL, "thirteen": 13, **WORDS}.items():
            # ⛳ "twenty-four" holds "four" after a hyphen, where a word boundary falls (A212): a number word is
            #    read whole, never as the tail of a longer one.
            if re.search(r"(?<![\w-])%s\W{0,40}under the name" % mot, text, re.I | re.S):
                written.setdefault(rel, set()).add(n)
    return written, measured


def families_written_and_measured():
    """The same defect, one notch lower: the number of the bench's FAMILIES.

    The steps' concordance was guarded; the families' was not, and the corpus announced SIX families
    when the file carries SEVEN — `purge` was named nowhere, although the bench checks it (A127).
    *Closing one case of a class and leaving the class open is moving the next turn.*
    """

    path = os.path.join(ROOT, "conformity", "vectors.txt")
    lines = read_input("conformity", "vectors.txt").splitlines()
    families = set()
    for l in lines:
        if "=" not in l:
            continue
        cle = l.split("=", 1)[0]
        if "." in cle:
            families.add(cle.split(".", 1)[0])
    families.discard("input")   # the inputs are not an OUTPUT family
    measured = len(families)

    written = {}
    for rel in ("spec/overview.md", "spec/08-conformity-bench.md"):
        text = read_input(rel)
        for mot, n in SMALL.items():
            if re.search(r"BB%s familiesBB".replace("BB", chr(92) + "b").replace(
                    "families", "families") % mot, text, re.I):
                written.setdefault(rel, set()).add(n)
    return written, measured, sorted(families)


def readme_diagram():
    """The overview diagram names only what exists, and its calls are real (C75).

    Four questions from the owner found two faults in this drawing: an arrow towards `project` that
    did not exist in the code, and a crystallization taking an identifier where the code takes an
    entry. *Without a guard, a drawing drifts* (A178).

    What it reads: spec/overview.md's ```mermaid fence. What it sets aside: the node identifiers — the word
    before `[`, `([`, `{{`, and the words glued to an arrow — which are names of the drawing, not of
    the code; and the subgraph titles, which are prose. What it keeps, inside the labels:
      - a token `file.rs` is a refusal program: the path must exist;
      - a token `T::f(` is a call: `f` must be a function of the file declaring `T` (`pub fn`, or
        `fn` of a `pub trait`);
      - a token `.f(` on an ARROW is a call on the source's type: the first capitalised word of the
        source's label that is a declared type; without a readable type, the clause does not
        conclude — GUARD IN DEFAULT;
      - a token `T::x` without a parenthesis: `x` is declared in `T`'s file;
      - a token followed by `(`, a token carrying `_`, a capitalised ASCII token (initial capital,
        at least one lower case): a whole word of the `crates/*/src/*.rs` sources.
    Written limits: the all-capitals and the accented are prose; an UNLABELLED arrow is not proven;
    a lower-case field word without `_` ("gesture") is not read. The clause says how much it
    checked, and a drawing with no node, no arrow or no call is a defect of the guard, not a green
    (⑨).
    """

    text = read_input("spec", "overview.md")
    m = re.search(r"```mermaid" + chr(13) + "?" + chr(10) + "(.*?)" + chr(13) + "?" + chr(10) + "```", text, re.S)
    if not m:
        return None, "the overview ```mermaid fence is missing or mangled"
    lines = [l for l in m.group(1).split(chr(10)) if l.strip()]
    if not lines or not lines[0].strip().startswith("flowchart"):
        return None, "the ```mermaid fence does not start with flowchart"

    sources = {}
    for f in sorted(glob.glob(os.path.join(ROOT, "crates", "*", "src", "*.rs"))):
        rel = os.path.relpath(f, ROOT).replace(os.sep, "/")
        sources[rel] = read_globbed(*rel.split("/"))
    mots = set()
    declared = {}
    for rel, src in sources.items():
        mots.update(re.findall(r"[A-Za-z_][A-Za-z0-9_]*", src))
        for t in re.findall(r"^\s*pub (?:struct|enum|trait|type) ([A-Za-z_][A-Za-z0-9_]*)", src, re.M):
            declared.setdefault(t, rel)
    refusals = {os.path.basename(f) for f in glob.glob(os.path.join(ROOT, "crates", "*", "tests", "refusals", "*.rs"))}

    def functions_of(rel):
        src = sources[rel]
        names = set(re.findall(r"^\s*pub (?:const )?fn ([A-Za-z_][A-Za-z0-9_]*)", src, re.M))
        for block in re.findall(r"^pub trait [^{]*\{(.*?)^\}", src, re.S | re.M):
            names.update(re.findall(r"^\s*fn ([A-Za-z_][A-Za-z0-9_]*)", block, re.M))
        return names

    def members_of(rel):
        src = sources[rel]
        names = functions_of(rel)
        names.update(re.findall(r"^\s+([A-Z][A-Za-z0-9_]*)\s*[,({]", src, re.M))
        names.update(re.findall(r"^\s*pub const ([A-Za-z_][A-Za-z0-9_]*)", src, re.M))
        return names

    NOEUD = re.compile(r'([A-Za-z][A-Za-z0-9]*)\s*(?:\(\[|\[\(|\{\{|\[|\()"([^"]*)"(?:\]\)|\)\]|\}\}|\]|\))')
    FLECHE = re.compile(r"\s*(-->|==>|-\.->|-\.-)\s*")
    nodes, edges = {}, []
    for l in lines[1:]:
        t = l.strip()
        if t.startswith("subgraph") or t == "end":
            continue
        for mm in NOEUD.finditer(t):
            nodes[mm.group(1)] = mm.group(2)
        reduced = NOEUD.sub(lambda mm: mm.group(1), t)
        parts = FLECHE.split(reduced)
        for k in range(1, len(parts), 2):
            left = parts[k - 1].strip().split()[-1] if parts[k - 1].strip() else ""
            right = parts[k + 1].strip()
            label = ""
            ml = re.match(r'\|"([^"]*)"\|\s*(.*)$', right)
            if ml:
                label, right = ml.group(1), ml.group(2)
            target = right.split()[0] if right.split() else ""
            parts[k + 1] = target
            edges.append((left, label, target))

    def clean_label(lab):
        lab = re.sub(chr(10216) + "[^" + chr(10217) + "]*" + chr(10217), "", lab)
        return lab.replace("&amp;", " ").replace("<br>", " ")

    def type_of(nid):
        for w in re.findall(r"[A-Z][A-Za-z0-9]*", clean_label(nodes.get(nid, ""))):
            if re.search(r"[a-z]", w) and w in declared:
                return w
        return None

    JETON = re.compile(r"(\.)?([A-Za-z_][A-Za-z0-9_]*)((?:::[A-Za-z_][A-Za-z0-9_]*)+)?(\.rs)?\s*(\()?")
    faults, faults, checked = [], [], 0
    def check_label(lab, source):
        nonlocal checked
        for dot, head, path, rs, paren in JETON.findall(clean_label(lab)):
            if rs:
                checked += 1
                if head + ".rs" not in refusals:
                    faults.append("`%s.rs` is a refusal program under no crates/*/tests/refusals/" % head)
            elif path:
                checked += 1
                member = path.split("::")[-1]
                if head not in declared:
                    faults.append("`%s%s`: type `%s` is declared nowhere" % (head, path, head))
                elif paren and member not in functions_of(declared[head]):
                    faults.append("`%s%s(`: `%s` is not a function of `%s`, which declares `%s`"
                                  % (head, path, member, declared[head], head))
                elif not paren and member not in members_of(declared[head]):
                    faults.append("`%s%s`: `%s` is not a member of `%s`, which declares `%s`"
                                  % (head, path, member, declared[head], head))
            elif dot and paren and source is not None:
                checked += 1
                T = type_of(source)
                if T is None:
                    faults.append("the source `%s` of call `.%s(` has no readable type" % (source, head))
                elif head not in functions_of(declared[T]):
                    faults.append("`.%s(` on `%s`: `%s` is not a function of `%s`, which declares `%s`"
                                  % (head, source, head, declared[T], T))
            elif paren or "_" in head or (re.match(r"^[A-Z][A-Za-z0-9]*$", head) and re.search(r"[a-z]", head)):
                checked += 1
                if head not in mots:
                    faults.append("`%s` exists in no source" % head)

    for nid, lab in nodes.items():
        check_label(lab, None)
    for left, lab, target in edges:
        if lab:
            check_label(lab, left)
    if faults:
        return None, " ; ".join(faults)
    return (faults, len(nodes), len(edges), checked), None


def cited_trials_exist():
    """What the specification CITES as a proof must exist, and in the module named.

    ⛔ The surface guard read in **one** direction only: it required every public item to be NAMED by
    the corpus, never that what the corpus NAMES still exist. A whole requirement therefore survived
    the deletion of its subject for six days — C17 bounded `Agreement`, removed in A176, and its
    proof column cited `measure::tests::...`, in a module that no longer existed.

        A proof naming what does not exist proves nothing, and reads exactly like a proof.
        preuve.
    ⛳ The REGISTER is not read here, and it is the only exception: it records what was true the day
    it was written. *A dated fact one forces to stay true stops being a fact* (A137).
    """

    files = sorted(glob.glob(os.path.join(ROOT, "spec", "*.md")))
    files.append(os.path.join(ROOT, "README.md"))

    ou = {}
    for f in sorted(glob.glob(os.path.join(ROOT, "crates", "*", "src", "*.rs"))):
        rel = os.path.relpath(f, ROOT).replace(os.sep, "/")
        module = os.path.basename(f)[:-3]
        for name in re.findall(r"^\s*fn ([a-z0-9_]+)\(", read_globbed(*rel.split("/")), re.M):
            ou.setdefault(name, set()).add(module)

    cited, faults = 0, []
    for f in files:
        rel = os.path.relpath(f, ROOT).replace(os.sep, "/")
        for module, name in re.findall(r"([a-z_]+)::tests::([a-z0-9_]+)", read_globbed(*rel.split("/"))):
            cited += 1
            if name not in ou:
                faults.append("%s cites `%s::tests::%s`: that trial exists NOWHERE AT ALL"
                              % (rel, module, name))
            elif module not in ou[name]:
                faults.append("%s cites `%s::tests::%s`: it lives in %s"
                              % (rel, module, name, ", ".join(sorted(ou[name]))))
    return faults, cited


# ⛳ THE SECTIONS THAT DECLARE THEMSELVES SURFACE. Written here, and nowhere else.
#
# A prose table can name anything; these announce that they name WHAT THE CODE EXPOSES. It is that
# declaration that makes them readable backwards — and it alone.
DECLARED_SURFACE = (
    ("spec", "02-core.md", "## Trait members"),
    ("spec", "02-core.md", "## The rest of the public surface, named"),
    ("spec", "02-core.md", "## The callable surface, named"),
    ("spec", "02-core.md", "## The public fields"),
    ("spec", "03-mcp-binding.md", "## The binding's public surface, named"),
    ("spec", "03-mcp-binding.md", "## The binding's public fields"),
    ("spec", "05-conformity.md", "## The carried targets, and their surface"),
)


def surface_tables_name_what_exists():
    """What a SURFACE table names must exist in the code (C78, A185).

    ⛔ A182 closed the trial citations: every `module::tests::name` cited must exist. The same fault
    stayed wide open one notch away — the ITEM NAMES of the prose tables. Five stale entries in
    three days, all of that class:

        `agreement_degree` given as `ad-hoc-ab-ante-ffi`'s surface; `Agreement::MAXIMUM` and
        `Agreement::value` in the core's tables; a 0-4 bound "held by the type"; and a list of
        compile refusals naming `Agreement` and `Measure`.

    The five named things removed in A176, and NO guard could see them: those comparing the surfaces
    read the code's public items, never the literal strings of a table.

        A guard reading the code towards the prose lets the prose age in the other direction.

    ⛳ THREE restrictions, and each carries its reason:

    ① Only the sections DECLARED surface. A table announcing that it names what the code exposes is
       read backwards; a paragraph telling a story is not.

    ② Only the TABLE ROWS. *The table is the claim; the prose around it is the account.* That is
       what lets one write, under the table, that a name has been removed — without the guard taking
       the history for a claim.

    ③ The name must live in a line of CODE, comments excluded. A comment recording a removal
       necessarily carries the removed name: reading it would be enough to blind the guard exactly
       where it serves. *What proves a name exists is that one writes it for the machine, not that
       one speaks of it.*

    ⚠ What this clause does NOT prove: that the name be PUBLIC, nor that it be in the right place.
    It proves that it EXISTS. A name absent, on the other hand, is certain proof of the contrary.
    """
    output = subprocess.run(
        ["git", "ls-files", "--cached", "--others", "--exclude-standard", "crates/*/src/*.rs"],
        capture_output=True, text=True, cwd=ROOT).stdout.split()
    alive = set()
    for f in output:
        for ligne in read_globbed(*f.replace(chr(92), "/").split("/")).split(NEWLINE):
            nu = ligne.strip()
            if nu.startswith("//") or nu.startswith("*"):
                continue
            alive.update(re.findall(r"[A-Za-z_][A-Za-z0-9_]*", ligne))

    read, faults, headless = 0, [], []
    for parts in DECLARED_SURFACE:
        rel, head = "/".join(parts[:-1]), parts[-1]
        text = read_input(*parts[:-1])
        i = text.find(head)
        if i < 0:
            headless.append("%s :: %s" % (rel, head))
            continue
        j = text.find(NEWLINE + "## ", i + 1)
        block = text[i:j if j > 0 else len(text)]
        for ligne in block.split(NEWLINE):
            if not ligne.startswith("|"):
                continue
            for seg in re.findall(chr(96) + r"([^" + chr(96) + NEWLINE + r"]+)" + chr(96), ligne):
                # A crate name, a path, a file: that is not a Rust path.
                if "-" in seg or "/" in seg:
                    continue
                for part in re.split(r"[^A-Za-z0-9_]+", seg):
                    if not part or part[0].isdigit():
                        continue
                    read += 1
                    if part not in alive:
                        faults.append("%s :: %s names `%s` - the code carries it NOWHERE"
                                      % (rel, head[3:], part))
    return faults, read, headless, len(alive)


def try_witnesses(name, found, witnesses):
    missing = [t for t in witnesses if t not in found]
    if not missing:
        return True
    print("[GUARD IN DEFAULT] extractor `%s` does not find its witnesses: %s"
          % (name, ", ".join(missing)))
    print("  It does not read what it claims to read. A green from here would mean nothing.")
    return False


def main():
    # ⛳ Every vanished input is NAMED, never thrown at the reader as a trace.
    try:
        # ⛳ The preface: every declared input must exist, BEFORE any clause speaks.
        for parts in INPUTS:
            read_input(*parts)
        if register_not_published():
            print("register: declared not published - the numbers of its decisions are not compared")
        return measure()
    except InputGone as gone:
        print(chr(10) + "[GUARD IN DEFAULT] input `%s` is gone from the repository." % gone)
        print("  This guard can no longer compare what it claims to compare.")
        print("  It DOES NOT CRASH: it says so, because a stack trace sends people debugging")
        print("  the tool instead of looking for the file.")
        return 1


def measure():
    code, residue = code_surface()
    if residue:
        print(chr(10) + "[GUARD IN DEFAULT] `pub` lines that NO pattern claims:")
        for r in residue[:12]:
            print("  " + r)
        print("  This extractor does not know what it fails to read, and its count is worthless.")
        return 1
    spec = names_cited_by_the_specification()

    if not try_witnesses("code", code, CODE_WITNESSES) or not try_witnesses("spec", spec, SPEC_WITNESSES):
        print("\nsurface: IN DEFAULT - the guard does not compare what it announces")
        return 1

    refusals = refusal_programs()
    if not try_witnesses("refus", refusals, (REFUSAL_WITNESS,)):
        print("\nsurface: IN DEFAULT - the guard no longer finds the refusal programs")
        return 1
    orphans = sorted(r for r in refusals if r not in spec)
    if orphans:
        print("[REFUSED] %d refusal program(s) the corpus cites nowhere:" % len(orphans))
        for o in orphans:
            print("   ·", o)
        print("\nA compile refusal without its positive cannot tell the forbidden from the impossible.")
        print("Cite it, with the trial showing the legitimate path works.")
        return 1

    statements, proven, table_gaps = requirements_and_trials()
    if not try_witnesses("exigences", statements, ("C1", "C15")):
        print("\nsurface: IN DEFAULT - the guard no longer finds the requirements")
        return 1
    order = lambda x: int(x[1:])
    without_trial = sorted(statements - proven, key=order)
    without_requirement = sorted(proven - statements, key=order)
    if without_trial or without_requirement:
        if without_trial:
            print("[REFUSED] requirement(s) without a trial - a wish:", ", ".join(without_trial))
        if without_requirement:
            print("[REFUSED] trial(s) without a requirement - an answer to a question nobody")
            print("        asked:", ", ".join(without_requirement))
        print("\nBoth tables, of `05-conformity.md` and `tools/GUARDS.md`, must carry the same numbers.")
        return 1

    # ⛔ AFTER the pairing, and it is deliberate (A163). `C26`'s witness arm removes a requirement
    #    from ONE table only in order to try the pairing. Placed before, this clause saw the gap and
    #    refused first: the arm stayed green **while trying something other than what it
    #    announces**.
    #
    #        A new clause placed before an old arm does not break it: it takes its work, and the arm
    #        goes on returning green on a proof it no longer makes.
    if table_gaps:
        print(chr(10) + "[REFUSED] the requirement tables do not read fully:")
        for d in table_gaps[:8]:
            print("  " + d)
        return 1

    written, steps = counts_written_and_measured()
    if steps == 0:
        print("[GUARD IN DEFAULT] no step found in the chain: the count does not measure.")
        return 1
    if not written:
        print("[GUARD IN DEFAULT] no step count found in the corpus: nothing is compared.")
        return 1
    for rel, values in sorted(written.items()):
        if values != {steps}:
            print("[REFUSED] %s announces %s step(s); the chain counts %d."
                  % (rel, " et ".join(str(v) for v in sorted(values)), steps))
            print("A number written beside what it counts goes stale in silence.")
            return 1

    absent, faulty = fingerprints_written_in_the_manuals()
    if absent:
        print(chr(10) + "[GUARD IN DEFAULT] an access manual is gone: %s."
              % ", ".join(absent))
        print("  Nothing is compared, and nothing else would say so.")
        return 1
    if faulty:
        print(chr(10) + "[REFUSED] a commit fingerprint is WRITTEN in a manual:")
        for ou, what in faulty:
            print("  %s -> %s" % (ou, what))
        print("A manual shows the SHAPE, never the value: a written fingerprint goes stale\n      at the next commit, in silence.")
        return 1

    state, days = access_expiry()
    if state == "impossible":
        print(chr(10) + "[GUARD IN DEFAULT] the expiry in spec/09-access.md is a date THAT DOES NOT EXIST:")
        print("  " + str(days))
        print("  The shape is right and the date is wrong: the pattern proves only the shape.")
        return 1
    if state == "expired":
        print(chr(10) + "[REFUSED] the read token has been EXPIRED for %d day(s)." % abs(days))
        print("  This is not an expiry approaching: the three chains that use it are")
        print("  broken NOW. Renew it, and fix the date in spec/09-access.md.")
        return 1
    if state in ("absent", "malformed"):
        print(chr(10) + "[GUARD IN DEFAULT] the expiry in spec/09-access.md is %s."
              % ("not found" if state == "absent" else "malformed: " + repr(days)))
        print("  Two shapes only: a YYYY-MM-DD date, or the word `none`.")
        return 1
    if state == "near":
        print(chr(10) + "[REFUSED] the read token expires in %d day(s)." % days)
        print("  On that day, every chain that uses it breaks together.")
        print("  Renew it, and fix the date in spec/09-access.md.")
        return 1

    existing, broken = arbitration_cross_references()
    if existing is None:
        return 1
    # ⛔ The instrument proves it has read, before judging (A154).
    if not existing:
        print(chr(10) + "[GUARD IN DEFAULT] no arbitration found in the register.")
        print("  It is not the corpus pointing nowhere: it is this clause reading nothing.")
        return 1
    if broken:
        print(chr(10) + "[REFUSED] cross-references point at arbitrations that do not exist:")
        for rel, what in sorted(broken.items()):
            print("  %s -> %s" % (rel, ", ".join(sorted(what))))
        print("A cross-reference leading nowhere reads as a reference, never as an absence.")
        return 1

    written3, measured3 = promises_of_the_three_cousins()
    if None in written3:
        print(chr(10) + "[GUARD IN DEFAULT] the counts in spec/07 no longer read: %s." % (written3,))
        print("  The document changed shape, and this clause no longer compares anything.")
        return 1
    # ⛔ THE INSTRUMENT PROVES IT HAS READ BEFORE JUDGING.
    #
    # Without this clause, a split that finds nothing returns (0, 0, 0) and the comparison ACCUSES
    # THE DOCUMENT of a false count. It happened at this very clause's birth (A153), and the four
    # other comparisons in this file already carried the safeguard — this one did not (A154).
    #
    #     An instrument that finds nothing and an empty object return the same count, and it is the
    #     instrument that must prove the difference.
    if measured3 == (0, 0, 0):
        print(chr(10) + "[GUARD IN DEFAULT] the spec/07 split finds NO table at all.")
        print("  It is not the document with a wrong count: it is this clause reading nothing.")
        return 1
    if written3 != measured3:
        names = ("rows", "held by the type", "held by the consumer")
        print(chr(10) + "[REFUSED] spec/07-three-cousins.md announces counts that no longer match:")
        for name, e, m in zip(names, written3, measured3):
            if e != m:
                print("  %s: announces %d, measures %d" % (name, e, m))
        print("A number written beside what it counts goes stale in silence.")
        return 1

    gaps, acts, refusals_n = counts_that_grow()
    if acts == 0 or refusals_n == 0:
        print(chr(10) + "[GUARD IN DEFAULT] zero act or zero refusal measured: the count does not measure.")
        return 1
    for rel, what, seen, measured in gaps:
        if seen is None:
            print(chr(10) + "[GUARD IN DEFAULT] %s carries NO count of %s: nothing is compared."
                  % (rel, what))
        else:
            print(chr(10) + "[REFUSED] %s announces %s %s; the measure yields %d."
                  % (rel, " et ".join(str(v) for v in seen), what, measured))
            print("A number written beside what it counts goes stale in silence.")
        return 1

    obl_written, obl_measured = obligations_written_and_measured()
    if obl_measured == 0:
        print("\n[GUARD IN DEFAULT] no D obligation measured: the count does not measure.")
        return 1
    if not obl_written:
        print("\n[GUARD IN DEFAULT] no obligation count found in the corpus: nothing is compared.")
        return 1
    for rel, values in sorted(obl_written.items()):
        if values != {obl_measured}:
            print("\n[REFUSED] %s announces %s D obligation(s); `05-conformity.md` carries %d."
                  % (rel, " et ".join(str(v) for v in sorted(values)), obl_measured))
            print("A number written beside what it counts goes stale in silence.")
            return 1

    fam_written, fam_measured, fam_names = families_written_and_measured()
    if fam_measured == 0:
        print("\n[GUARD IN DEFAULT] no family in the vectors: the count does not measure.")
        return 1
    if not fam_written:
        print("\n[GUARD IN DEFAULT] no family count found in the corpus: nothing is compared.")
        return 1
    for rel, values in sorted(fam_written.items()):
        if values != {fam_measured}:
            print("\n[REFUSED] %s announces %s family(ies); the vectors carry %d: %s."
                  % (rel, " et ".join(str(v) for v in sorted(values)), fam_measured,
                     ", ".join(fam_names)))
            print("A number written beside what it counts goes stale in silence.")
            return 1

    missing = sorted(n for n in code if n not in spec)

    # ⛳ Before accusing the corpus, we check that it is not the split that is blind.
    blind = counter_reading(missing)
    if blind:
        print(chr(10) + "[GUARD IN DEFAULT] the specification names these items, and the split misses them:")
        for n in blind[:10]:
            print("  " + n)
        print("  It is not the corpus staying silent: it is this extractor missing the shape")
        print("  under which it names them.")
        return 1
    if missing:
        print("[REFUSED] %d public item(s) the specification names nowhere:"
              % len(missing))
        for m in missing:
            print("   ·", m)
        print("\nThe specification is authoritative; it cannot be authoritative over what it")
        print("does not name. Name them, or stop exposing them.")
        return 1

    # ⛔ AFTER the check for unnamed items, and it is deliberate (A163): an item planted by the
    #    witness arm is also an unplayed item, and placed before, this clause would take its work.
    #    son travail.
    never_played, how_many = items_never_played(code)
    if never_played is None or how_many == 0:
        print(chr(10) + "[GUARD IN DEFAULT] no trial file walked: this clause guards")
        print("  nothing, and its green would be that of an empty set.")
        return 1
    if never_played:
        print(chr(10) + "[REFUSED] %d public item(s) NO trial touches:" % len(never_played))
        for n in never_played[:12]:
            print("  " + n)
        print("  The specification NAMES them, and nothing PLAYS them. A port gets a sentence")
        print("  where it needs a gesture.")
        return 1

    # ⛳ AFTER the clauses that read the README as corpus (A163): the diagram is a drawing, and what
    #    one plants in it to try it must not be taken for a named item.
    diagram, fault = readme_diagram()
    if diagram is None:
        print(chr(10) + "[GUARD IN DEFAULT] diagram: %s." % fault)
        print("  The clause does not conclude on what it does not read.")
        return 1
    faults, n_nodes, n_edges, n_checked = diagram
    if n_nodes == 0 or n_edges == 0 or n_checked == 0:
        print(chr(10) + "[GUARD IN DEFAULT] diagram: zero node, zero arrow or zero name checked -")
        print("  its green would be that of an empty set.")
        return 1
    if faults:
        print(chr(10) + "[REFUSED] the overview diagram names %d thing(s) the code does not have:" % len(faults))
        for f in faults[:12]:
            print("  " + f)
        print("  Without a guard, a drawing drifts (A178). Fix the drawing, or the code.")
        return 1

    citations, how_many_cited = cited_trials_exist()
    if how_many_cited == 0:
        print(chr(10) + "[GUARD IN DEFAULT] no trial cited by the corpus: this clause guards")
        print("  nothing, and its green would be that of an empty set.")
        return 1
    if citations:
        print(chr(10) + "[REFUSED] %d proof(s) the corpus names that are not there:" % len(citations))
        for c in citations[:10]:
            print("  " + c)
        print("  A proof naming what does not exist proves nothing, and reads like a proof.")
        return 1

    # ⛳ AFTER the trial citations, and for the same reason as them: the guard read the code towards
    #    the prose, never the prose towards the code (A185).
    named, how_many_named, headless, alive = surface_tables_name_what_exists()
    if headless:
        print(NEWLINE + "[GUARD IN DEFAULT] a section DECLARED surface is gone, or renamed:")
        for h in headless:
            print("  " + h)
        print("  This clause reads sections by their heading. A heading it no longer finds is")
        print("  a table it no longer reads - and it would stay green over it.")
        return 1
    if how_many_named == 0 or alive == 0:
        print(NEWLINE + "[GUARD IN DEFAULT] surface tables: zero name read, or zero identifier")
        print("  alive in the sources - its green would be that of an empty set.")
        return 1
    if named:
        print(NEWLINE + "[REFUSED] %d name(s) a SURFACE table gives that the code does not have:"
              % len(named))
        for n in named[:12]:
            print("  " + n)
        print("  A table announcing it names what the code exposes is read in both directions.")
        print("  Fix the table, or stop removing what it names.")
        return 1

    print("surface: clean - %d public items, %d refusal programs, all named by the "
          "specification; %d requirements paired, %d steps, %d families and %d obligations, %d acts concordant; %d proofs cited, all present; %d surface-table names checked; diagram: %d names and calls checked; access: %s"
          % (len(code), len(refusals), len(statements), steps, fam_measured, obl_measured, acts, how_many_cited, how_many_named, n_checked,
             "no token declared" if state == "none" else "%d days" % days))
    return 0


if __name__ == "__main__":
    sys.exit(main())

