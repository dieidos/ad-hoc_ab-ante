"""C1 on the UniFFI target — the golden case, replayed across the frontier.

Run with:
    cargo build -p ad-hoc-ab-ante-ffi
    cargo run --bin uniffi-bindgen --features tool -- generate --library target/debug/<the library>         --language python --out-dir target/bindings
    cp target/debug/ad_hoc_ab_ante_ffi.dll target/bindings/
    python crates/ad-hoc-ab-ante-ffi/tests/golden_case.py

Swift and Kotlin come out of the SAME generator: what this trial proves of the FFI
surface holds for them. What it does not prove is their build chain — absent from
this machine.
"""

import sys, pathlib

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[3] / "target" / "bindings"))
import ad_hoc_ab_ante_ffi as ffi

failures = []

# The expected value AND ITS INPUTS, shared with the two other targets. Each target used to compare
# two runs of itself: three proofs of internal coherence, read as one single proof.
#
# The inputs come from the file, they are no longer copied here (A140). golden-case.txt carried three
# digests and NO input: nothing there said which space, which words or which seed had produced them,
# and they lived in four copies, one per target. A port could not reproduce the golden case at all.
# That is what A123 fixed for conformity/vectors.txt, and the remedy had not been carried to the file
# it generalises.
_golden = pathlib.Path(__file__).resolve().parents[3] / "conformity" / "golden-case.txt"
_fields = dict(
    l.split("=", 1) for l in _golden.read_text(encoding="utf-8").splitlines() if "=" in l
)
SPACE = _fields["input.space"]
WORDS = _fields["input.words"].split(",")
SEED = int(_fields["input.seed"])
EXPECTED = _fields["trajectory.ids"].split(",")


done = []


def check(name, condition):
    print(("  ok   " if condition else "  FAIL ") + "  " + name)
    done.append(name)
    if not condition:
        failures.append(name)


print("golden case, UniFFI target:")

a = ffi.trajectory(SPACE, WORDS, SEED)
b = ffi.trajectory(SPACE, WORDS, SEED)
check("same seed, same trajectory", a == b)
check("the trajectory is THE ONE of the other targets", a == EXPECTED)
check("the golden case carries three identifiers", len(EXPECTED) == 3)
check("three entries", len(a) == 3)
check("identifiers of 32 signs (16 bytes)", all(len(x) == 32 for x in a))

c = ffi.trajectory(SPACE, WORDS, SEED + 1000)
check("another seed changes the trajectory", a != c)

d = ffi.trajectory("other.thing", WORDS, SEED)
check("the space changes the trajectory", a != d)


# A217 — the native app's Signer, across the frontier, held by the binding's own vectors.
_http = dict(
    l.split("=", 1)
    for l in (pathlib.Path(__file__).resolve().parents[3] / "conformity" / "http-vectors.txt")
    .read_text(encoding="utf-8")
    .splitlines()
    if "=" in l and not l.startswith("#")
)
TS = int(_http["sig.timestamp"])
signer = ffi.Signer(_http["sig.secret"])
signature = signer.sign(_http["sig.id"], TS, _http["sig.body"])
check("the Signer signs sig.* byte for byte", signature == _http["sig.signature"])
signer.verify(_http["sig.id"], _http["sig.timestamp"], signature, _http["sig.body"], TS)
check("the Signer verifies its own signature", True)
try:
    signer.verify(_http["sig.id"], _http["sig.timestamp"], signature, "{}", TS)
    check("another body is refused as Unsigned", False)
except ffi.SignerError.Unsigned:
    check("another body is refused as Unsigned", True)
check("the Signer shows nothing of its secret", _http["sig.secret"][6:] not in repr(signer))
signer.close()
signer.close()
try:
    signer.sign(_http["sig.id"], TS, _http["sig.body"])
    check("closed, sign is refused as Closed", False)
except ffi.SignerError.Closed:
    check("closed, sign is refused as Closed", True)
for key in ("refuse.secret_short", "refuse.secret_long"):
    try:
        ffi.Signer(_http[key])
        check(key + " is refused", False)
    except ffi.SignerError.Malformed as e:
        check(key + " is refused, without a byte of it", _http[key][6:] not in repr(e) + str(e))


print()
if failures:
    print("FAILED:", ", ".join(failures))
    sys.exit(1)
# The count is COUNTED. It announced "7 trials" while running nine: a figure written by hand
# stops being true at the first addition, and nobody rereads it.
print("UniFFI target: %d trials, all passed" % len(done))
