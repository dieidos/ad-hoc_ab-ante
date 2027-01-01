#!/bin/sh
# The verification chain, locally.
#
# It runs HERE, and that is all one knows of it.
#
# ⚠️ This header long claimed that it also ran "in the guardian's chain". That was NEVER checked: it
#    was a claim about somebody else's machine, written from this one. The security guardian OFFERED
#    to measure these guards — offering to break them is not running this chain, and the two do not
#    prove the same thing.
#
#    *Two chains one says are identical and never compares return the same green and do not prove
#    the same thing.*
#
# **No public continuous integration is added before the repository is opened**: a public CI
# publishes its logs, and they cite paths, test names and sometimes values.
#
# Usage: sh tools/verify.sh

set -u
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root" || exit 2
failed=0
skipped=0
steps=0

# ⛳ The tree's state AT THE START. A step further down requires it to be the same after the trials.
#    *A verification that modifies what it verifies no longer verifies anything* (A167).
tree_at_start=$(git status --porcelain 2>/dev/null)

# ⛳ FUNCTIONAL PROBES, not presence ones (A172).
#
# ⛔ `command -v python` returns TRUE without python under Windows: a Microsoft Store shortcut
#    occupies the name, satisfies the guard, and exits with 49 on every invocation. The guarded
#    steps therefore did not skip — they fell, returning "Python was not found; run without
#    arguments to install from the Microsoft Store".
#
#        A presence probe answers "does this name exist"; only a functional probe answers "does it
#        work". A name occupied by something else satisfies the first.
python_works() { python -c '' >/dev/null 2>&1; }
wasm_pack_works() { wasm-pack --version >/dev/null 2>&1; }
# The HTTP binding's TypeScript port runs as written (`--experimental-strip-types`): Node 22.6 or later.
node_strips_types() { node --experimental-strip-types --no-warnings -e '' >/dev/null 2>&1; }
skipped_names=''

step() {
  printf '\n── %s\n' "$1"
  current="$1"
  steps=$((steps + 1))
}

# ⛔ **A STEP'S LOG, AND WHY IT EXISTS** (A150)
#
# Measured: with `golden-case.txt` removed, the chain returned two bare `FAILED` and NOTHING else.
# Everything went to `/dev/null`, so no step could say what it had seen — one had to relaunch the
# command by hand to find out.
#
#     Falling and refusing return the same exit code, and only the second says what to do (A148).
#
# ⛳ Every step therefore writes to a log, and `verdict` prints its END when it turns red. Nothing is
# printed when it passes: *a tool that speaks at every gesture stops being read*.
log=$(mktemp 2>/dev/null || mktemp -t abverif)

verdict() {
  if [ "$1" -eq 0 ]; then
    printf '   ok\n'
  else
    printf '   FAILED\n'
    # ⚠ The last lines only: a whole trace drowns what it explains.
    if [ -s "$log" ]; then
      sed -e 's/^/      /' "$log" | tail -6
    fi
    failed=1
  fi
  : > "$log"
}

# 🔑 **A skipped step does not return a green step's word.**
#
# Two steps depend on a tool that may be missing. Their absence is not a fault — but if the final
# summary says "clean" in both cases, then *a step that tried nothing and a step that tried
# everything return the same silence*. It is the fault this repository has pursued since A68; it was
# here, in the chain that pursues the others.
# ⚠️ In continuous integration, a skipped step IS NOT tolerable: the runner is fresh, and a tool
#    missing there will be missing for everybody. `VERIFY_STRICT=1` therefore makes skips FATAL.
#    *What one tolerates on a known machine, one does not tolerate on a fresh one.*
skip() {
  if [ "${VERIFY_STRICT:-0}" = "1" ]; then
    printf '   FAILED (strict mode) - %s\n' "$1"
    failed=1
    return
  fi
  printf '   SKIPPED - %s\n' "$1"
  skipped=$((skipped + 1))
  skipped_names="${skipped_names}
     · ${current} — $1"
}

step "Repository forbidden list (A30, A31)"
sh tools/check-forbidden.sh >"$log" 2>&1
verdict $?

step "Void probe - do the guards cry when their input is removed?"
# ⛳ Fifth guard, and the first to arrive WITH its arm: the class closure required it before it was
#    written (A114, A133).
sh tools/check-void.sh >"$log" 2>&1
code=$?
# 📌 Code 3: the guard refused to conclude for want of a tool (A172). It is neither green nor red.
if [ "$code" -eq 3 ]; then
  skip "python missing - void probe not measured"
else
  verdict $code
fi

step "Guard names - what they would say if they had to speak"
# ⛔ A guard is played, in normal running, only on its SILENT path. A wrong name in its alarm branch
#    — `BS` written instead of `chr(92)`, a template leak — compiles, passes every green run, and
#    bursts only on the first run where it had something to say.
#    *Its faults live exactly where nobody looks.* (A157)
# ⛔ This step was the ONLY one of the three in python with no guard: I added it in A157 without
#    following the other two's convention. *A convention one does not see in the file one is
#    modifying does not apply of itself* (A172).
if python_works; then
  python tools/check-names.py >"$log" 2>&1
  verdict $?
else
  skip "python missing"
fi

step "Tree - only the folders that were decided, and each says what it is for (A228)"
if python_works; then
  python tools/check-tree.py >"$log" 2>&1
  verdict $?
else
  skip "python missing"
fi

step "Witness arms of the guards - do they bite, and do they release?"
sh tools/check-guards.sh >"$log" 2>&1
code=$?
# 📌 Code 3: the guard refused to conclude for want of a tool (A172). It is neither green nor red.
if [ "$code" -eq 3 ]; then
  skip "python missing - witness arms not measured"
else
  verdict $code
fi

step "Native trials - core, binding, and the session played"
# ⚠️ `--all-targets` COMPILES the examples; it does not run them. An example that compiles and
#    panics at run time breaks in silence, and it is the first place a reader opens.
#    *An example one never launches is documentation one does not reread.*
# ⛔ **`cargo test` returns GREEN on zero trials.** Every trial in the repository could disappear
#    without a line turning red — *an empty set satisfies every universal claim*, the fifth bite of
#    the same class (A133).
#
# 📌 It is a FLOOR, not an equality: an equality would turn red at every trial added, and get
#    corrected without being read. A floor never comes down. *A scope cut to fit what already passes
#    is an exemption; a ratchet that does not come down is not one.*
# ⛔ THIS FLOOR HAS COME DOWN twice (A176: 143→140; A177: 140→129) then RISEN (A178, A179: four locks
#    made true, each with its trials). A ratchet never comes down without saying why; here it said so
#    both times. The reason is in the register, not in this number.
TRIALS_FLOOR=250
# ⚠ `2>&1`, and not `2>/dev/null`: the captured output serves TO COUNT the trials, but it is also
#   what `verdict` will print if the step turns red. Set aside, the step returned a mute FAILED
#   where cargo was naming the missing file (A150).
output=$(cargo test --workspace 2>&1)
code=$?
printf '%s
' "$output" > "$log"
counted=$(printf '%s\n' "$output" \
           | sed -n 's/^test result: ok\. \([0-9][0-9]*\) passed.*/\1/p' \
           | awk '{s+=$1} END {print s+0}')
if [ "$code" -eq 0 ] && [ "$counted" -lt "$TRIALS_FLOOR" ]; then
  printf '   %s trials counted, floor %s - trials have disappeared\n' "$counted" "$TRIALS_FLOOR"
  code=1
fi
[ "$code" -eq 0 ] && cargo run --quiet -p ad-hoc-ab-ante-mcp --example a-session >"$log" 2>&1 &&
  cargo run --quiet -p ad-hoc-ab-ante-link --example link >"$log" 2>&1
verdict $?

step "HTTP participant - the option client, and http without it"
# ⛔ `cargo test --workspace` leaves out what is behind an option that is off: these trials would vanish in a green. They have their own floor.
#    And without the option, `http` draws nothing: that is why it compiles for a browser.
CLIENT_FLOOR=34
client_output=$(cargo test -p ad-hoc-ab-ante-http --features client --locked 2>&1)
code=$?
printf '%s\n' "$client_output" > "$log"
counted_client=$(printf '%s\n' "$client_output" | sed -n 's/^test result: ok[.] \([0-9][0-9]*\) passed.*/\1/p' | awk '{s+=$1} END {print s+0}')
if [ "$code" -eq 0 ] && [ "$counted_client" -lt "$CLIENT_FLOOR" ]; then
  printf '   %s trials with the option, floor %s - trials have disappeared\n' "$counted_client" "$CLIENT_FLOOR"
  code=1
fi
for crate in http abi wasm link ffi zone; do
  tree=$(cargo tree -p "ad-hoc-ab-ante-$crate" --edges normal,features --prefix none --locked --target all 2>&1) || code=1
  if printf '%s\n' "$tree" | grep -q 'ad-hoc-ab-ante-http feature "client"'; then
    printf '   %s turns the option on\n' "$crate"; code=1
  fi
  if [ "$crate" = http ] && printf '%s\n' "$tree" | grep -q '^getrandom '; then
    printf '   http draws random bytes without its option\n'; code=1
  fi
done
verdict $code

step "Compile refusals - the guarantees proven by failing"
# **Ten** programs: six in the core, **four** in the binding — and this comment said SEVEN while the
# folder carried eight, just as the binding harness's header said TWO for three (A130). The count now
# lives in `EXPECTED`, confronted with the folder; this is prose, and prose does not guard itself. A
# guarantee announced and not held is worse than no guarantee — and a compile trial added without
# being called here does not exist.
cargo test -p ad-hoc-ab-ante-core --test compile_refusals --quiet >"$log" 2>&1   && cargo test -p ad-hoc-ab-ante-mcp  --test compile_refusals --quiet >"$log" 2>&1
verdict $?

step "Minimum Rust - does each crate hold its own, all flags?"
#
# ⚠️ `rust-version` is a PROMISE MADE TO THE CONSUMER, and `space.rs` gives up a standard-library
#    method to hold it. It was checked nowhere.
#
#    *A minimum version one never compiles is a number, not a guarantee.*
#
# 🔴 The first measurement CONTRADICTED it: two crates out of four did not hold the workshop's 1.75,
#    through their dependencies and not through their code. Each crate therefore declares its own,
#    the workshop declares none, and there is NO FALLBACK: a manifest without a floor turns red.
#
#    *A fallback that guesses a promise manufactures it.*
#
# 📌 `--locked` and `--all-features`, both indispensable:
#      · without the lock, cargo resolves afresh and the promise is measured against a moving graph;
#      · without all the flags, it is true only for whoever enables nothing.
missing=''
for crate in crates/*/; do
  name=$(basename "$crate")
  v=$(grep -m1 '^rust-version[[:space:]]*=' "$crate/Cargo.toml" 2>/dev/null | tr -dc '0-9.')
  if [ -z "$v" ]; then
    printf '   FAILED - %s declares no floor, and nothing guesses one\n' "$name"
    failed=1
  elif rustup toolchain list 2>/dev/null | grep -q "^$v"; then
    # ⚠ cargo's output goes to the log, and its end is printed: the message named the CRATE and the
    #   version, never WHAT DOES NOT COMPILE. *Naming the object without naming the fault leaves one
    #   searching the whole object* (A151).
    if ! cargo "+$v" check -p "$name" --locked --all-features --quiet >"$log" 2>&1; then
      printf '   FAILED - %s does not build on %s, which it promises\n' "$name" "$v"
      [ -s "$log" ] && sed -e 's/^/      /' "$log" | tail -5
      : > "$log"
      failed=1
    fi
  else
    # ⛔ THIS LINE READ `$nom`, A NAME THE A180 RENAME LEFT BEHIND. Under `set -u` it aborts the
    #    whole chain — and it lives on the branch taken only when a toolchain is MISSING, that is to
    #    say never on this machine. *A guard's faults live where nobody looks* (A157), and
    #    `check-names.py` guards Python, not shell (A186).
    missing="$missing $name($v)"
  fi
done
if [ -n "$missing" ]; then
  skip "toolchains missing for:$missing"
elif [ "$failed" -eq 0 ]; then
  verdict 0
fi

step "CI contract - does it still hold what it promises?"
# ⚠️ `.github/workflows/verify.yml` was read by NO guard, and it carries promises whose disappearance
#    would be silent: strict mode, the single trigger, and the absence of a copied floor. And since
#    the CI runs only on request (A106), a weakened file would wait for the next manual launch to be
#    seen.
#
#    *What runs only on request must be guarded by something other than its own pass.*
sh tools/check-ci-contract.sh >"$log" 2>&1
verdict $?


step "Repository cleanliness - nothing hidden by a LOCAL exclusion"
#
# ⚠️ `.git/info/exclude` is not versioned. What it hides is invisible HERE and visible everywhere
#    else — so a `git add -A` on another clone stages what this machine believed excluded.
#
#    *A local exclusion is not a repository exclusion: it protects the machine that has it, and
#    nobody else.*
#
# We therefore ask git WHO ignores each ignored path. Any answer pointing at `.git/info/exclude` is a
# borrowed cleanliness.
borrowings=$(git ls-files --others --ignored --exclude-standard --directory 2>/dev/null \
  | while read -r path; do
      source=$(git check-ignore -v "$path" 2>/dev/null | head -1 | cut -d: -f1)
      case "$source" in
        *info/exclude) printf '     - %s - hidden by %s\n' "$path" "$source" ;;
      esac
    done)
if [ -z "$borrowings" ]; then
  verdict 0
else
  printf '   FAILED - the cleanliness of this repository is borrowed from a file that is not part of it:\n'
  printf '%s\n' "$borrowings"
  failed=1
fi

step "Surface - does the specification name everything the code exposes?"
# The specification is authoritative; it cannot be authoritative over what it does not name.
if python_works; then
  python tools/check-spec-surface.py >"$log" 2>&1
  verdict $?
else
  skip "python missing"
fi

step "Formatting - is the tree as rustfmt would write it?"
#
# ⚠️ This step was missing for thirty-eight commits. The convention held **by habit** — and it gave
#    way at the first commit where the gesture was skipped, in the very file one had just shown.
#
#    Worse: the CI installed `rustfmt` and never called it.
#    *A tool one installs and does not call is an intention one takes for a guard.*
#
# ⛔ `--check`, NEVER `cargo fmt` alone: *a verification chain that modifies the tree no longer
#    checks, it repairs — and a green obtained by repairing says nothing about what was pushed.*
#
# 📌 Its own step, not merged into clippy's: two checks under a single name return a single verdict,
#    and one no longer knows which one bit.
cargo fmt --all --check >"$log" 2>&1
verdict $?

step "Clippy - all targets, ALL FLAGS, no warning tolerated"
# ⚠️ `--all-features` is no luxury: a flag one never compiles is a flag that breaks at the consumer
# who enables it. And this step was missing — clippy ran by hand, so it did not run.
cargo clippy --workspace --all-targets --all-features --quiet -- -D warnings >"$log" 2>&1
verdict $?

step "Advisories - is any fault known in what the crates depend on?"
# ⚠️ It asks a public list that changes: this step may turn red while nothing changed here, and that is what it is for.
#    What is let through is named in `tools/advisories.toml`, one by one, with its reason.
if cargo deny --version >/dev/null 2>&1; then
  cargo deny --config tools/advisories.toml --locked --all-features check advisories >"$log" 2>&1
  verdict $?
else
  skip "cargo-deny is missing"
fi

step "Documentation - no broken link, every public item documented"
cargo doc --workspace --no-deps --features ad-hoc-ab-ante-http/client --quiet >"$log" 2>&1
verdict $?

step "Inert core - no clock, no network, no executor"
# The most direct proof: the core compiles to a target where the language's monotonic clock does not
# exist.
cargo build -p ad-hoc-ab-ante-core --target wasm32-unknown-unknown --quiet >"$log" 2>&1
verdict $?

step "Acyclicity - the core depends on nothing but its chain"
# --edges normal: development dependencies do not count, they never cross to a consumer.
deps=$(cargo tree -p ad-hoc-ab-ante-core --depth 1 --prefix none --edges normal 2>/dev/null \
       | sed '1d' | awk '{print $1}' | grep -v '^$' | sort -u)
expected="sha2"
if [ "$deps" = "$expected" ]; then verdict 0; else
  printf '   unexpected dependencies: %s\n' "$deps"; verdict 1
fi

step "EXTERNAL consumer - is the crate usable from outside?"
# ⛳ Owner's decision of 2026-09-01: *"let her use the crate for real, no fake, all local for the
#    moment, but prepare what comes next in Prod"*.
#
# ⚠️ The sixteen other steps run INSIDE the workspace, where everything is within reach. None showed
#    that a third party could even **compile** against this crate. 154 public items guarded, and
#    nothing proved they **suffice** (A125).
#
# `conformity/consumer` has its own `[workspace]` table: it is detached, it sees only the public
# surface, and it replays the bench from outside with a store that really writes to disk.
# ⛔ THIS BENCH IS OUTSIDE `--workspace`'s COUNT — it has its own `[workspace]` table, which is the
#    whole point of the step. Its ten trials were therefore counted NOWHERE, and `cargo test` returns
#    green on zero trials: emptied, this bench left the step green, and the only proof that the crate
#    is usable FROM OUTSIDE rested on nothing (A170).
#
#        The workspace's floor does not cover what is detached from the workspace — and what one
#        detaches is precisely what proves the most.
BENCH_FLOOR=12
bench_output=$(cargo test --manifest-path conformity/consumer/Cargo.toml --locked 2>&1)
code=$?
printf '%s\n' "$bench_output" > "$log"
counted_bench=$(printf '%s\n' "$bench_output" | sed -n 's/^test result: ok[.] \([0-9][0-9]*\) passed.*/\1/p' | awk '{s+=$1} END {print s+0}')
if [ "$code" -eq 0 ] && [ "$counted_bench" -lt "$BENCH_FLOOR" ]; then
  printf '   %s trials on the external bench, floor %s - the bench has shrunk\n' "$counted_bench" "$BENCH_FLOOR"
  code=1
fi
verdict $code

step "Golden case - browser target"
if wasm_pack_works && python_works; then
  # Then two pages meet over the relay of `examples/two-devices`: the module as a browser loads it.
  # Then four participants, each in its process: `examples/four-participants`.
  # Then a place kept across a reload: `examples/keep-a-place`.
  # Then two desks, each triggering what the other prepared: `examples/open-functions`.
  {
    wasm-pack test --node crates/ad-hoc-ab-ante-wasm &&
      python packages/build.py --browser &&
      node --test --test-timeout=300000 examples/two-devices/meet.test.mjs examples/two-devices/place.test.mjs \
        examples/two-devices/memory.test.mjs &&
      node --experimental-strip-types --no-warnings --test --test-timeout=300000 examples/four-participants/four.test.mjs &&
      node --test --test-timeout=300000 examples/keep-a-place/keep.test.mjs &&
      node --experimental-strip-types --no-warnings --test --test-timeout=300000 examples/open-functions/open.test.mjs
  } >"$log" 2>&1
  code=$?
  grep ' bytes, sha256 ' "$log" # which module was tried
  verdict $code
else
  skip "wasm-pack or python missing"
fi

step "Twelve words - one WebAssembly file for Node and Python, and Rust"
# The file is built here, then each package runs it. Then the twelve words between two processes, for each pair of the three languages.
rust_examples="${CARGO_TARGET_DIR:-$PWD/target}/debug/examples"
if python_works && command -v node >/dev/null 2>&1 && rustup target list --installed 2>/dev/null | grep -q '^wasm32-unknown-unknown$'; then
  if python -c 'import wasmtime' >/dev/null 2>&1; then
    {
      python packages/build.py &&
        node --expose-gc --test --test-timeout=300000 packages/link/node/test/steps.test.mjs packages/link/node/test/link.test.mjs \
          packages/link/node/test/opening.test.mjs packages/link/node/test/memory.test.mjs \
          packages/link/node/test/long.test.mjs packages/link/node/test/cut.test.mjs packages/link/node/test/options.test.mjs packages/link/node/test/used.test.mjs &&
        node quickstart/link.mjs &&
        python packages/link/python/tests/test_steps.py &&
        python packages/link/python/tests/test_link.py &&
        python packages/link/python/tests/test_options.py &&
        python packages/link/python/tests/test_cut.py &&
        python packages/link/python/tests/test_nothing_kept.py &&
        cargo build --quiet -p ad-hoc-ab-ante-link --example peer &&
        AB_ANTE_RUST_PEER="$rust_examples/peer" python packages/link/python/tests/test_three_languages.py &&
        if python -c 'import playwright' 2>/dev/null; then python packages/link/node/test/browser.py; fi
    } >"$log" 2>&1
    verdict $?
    python -c 'import playwright' 2>/dev/null || skip "playwright missing: the twelve words were not tried in a browser"
  else
    skip "wasmtime missing for Python: neither package was tried"
  fi
else
  skip "python, node or the wasm32 target missing"
fi

step "Golden case - UniFFI target"
#
# ⚠️ This step EXPECTED the bindings to be there already. On this machine it passed — because they
#    had been generated by hand one day. On a cold clone it returned SKIPPED.
#
#    *A step that passes here and skips elsewhere passes for a reason that is not the code.*
#
#    It therefore generates them itself. Green everywhere, or red everywhere — never one then the
#    other.
if python_works; then
  if [ ! -f target/bindings/ad_hoc_ab_ante_ffi.py ]; then
    cargo build -p ad-hoc-ab-ante-ffi --quiet >"$log" 2>&1 || true
    # ⚠️ The library's name depends on the system: `.dll`, `.so`, `.dylib`. The chain NAMED it
    #    hard-coded, in this machine's fashion — it would have found nothing elsewhere.
    #    *A path written in one machine's fashion is a dependency on that machine.*
    lib=$(ls target/debug/ad_hoc_ab_ante_ffi.dll target/debug/libad_hoc_ab_ante_ffi.so \
             target/debug/libad_hoc_ab_ante_ffi.dylib 2>/dev/null | head -1)
    if [ -n "$lib" ]; then
      cargo run --quiet --bin uniffi-bindgen --features tool -- generate \
        --library "$lib" --language python --out-dir target/bindings >>"$log" 2>&1 \
        && cp "$lib" target/bindings/ 2>/dev/null
    fi
  fi
  if [ -f target/bindings/ad_hoc_ab_ante_ffi.py ]; then
    python crates/ad-hoc-ab-ante-ffi/tests/golden_case.py >"$log" 2>&1
    verdict $?
  else
    # ⛔ THIS BRANCH WAS BROKEN, AND ONLY ON THE PATH NOBODY TAKES. A single quote opened on the
    #    `printf` swallowed the two comment lines AND the two statements that follow: the branch
    #    printed a blob and never showed the log. *A guard's faults live in what it would say*
    #    (A157) — here, in what the CHAIN would say.
    #
    # ⚠ It named the OBJECT — the bindings — never THE FAULT: the build or the generation.
    #   *Naming the object without naming the fault leaves one searching the whole object* (A151).
    printf '   FAILED - the UniFFI bindings could not be generated\n'
    [ -s "$log" ] && sed -e 's/^/      /' "$log" | tail -5
    : > "$log"
    failed=1
  fi
else
  skip "python missing"
fi

step "Golden case - TypeScript bindings, AND their agreement with the source"
# The README documents this target; a documented target the chain does not try is a target that
# breaks in silence. It covers ONLY the outgoing payload, and that is deliberate (see `Outgoing`).
#
# ⚠️ **And the binding is GENERATED, then VERSIONED.** Regenerating proves nothing: one must check
#    that what is versioned still matches its source. Without that, a stale file lets itself be
#    committed, the chain overwrites it locally without a word, and the TypeScript consumer imports a
#    type the crate no longer has.
#
#    *A generated and versioned artefact without proof of agreement is two truths under a single
#    name.*
if cargo test -p ad-hoc-ab-ante-mcp --features ts --quiet >"$log" 2>&1; then
  if git diff --quiet -- packages/types/ 2>/dev/null; then
    verdict 0
  else
    printf '   FAILED - the versioned binding no longer matches its source:\n'
    git --no-pager diff --stat -- packages/types/ | sed 's/^/     /'
    failed=1
  fi
else
  verdict 1
fi

# Absolute: the trials run from their own folder.
rust_host="$rust_examples/serve_host"
step "HTTP binding - do the TypeScript and Python ports give the crate's bytes?"
#
# ⛳ The vector `conformity/http-vectors.txt` is played by the crate (with the native trials above), and HERE by
#    the two ports of `packages/http/` (A197, A198), then the hosts of `packages/host/`. *Three implementations that each pass their own tests prove three
#    things; three implementations replaying one file prove one.*
#
# ⛳ The hosts of the three languages answer one participant, then take over from one another on one file; then each answers the Rust one.
#
# ⚠️ Both ports are required: a missing interpreter is a SKIP that names itself, never a silent green.
if node_strips_types && python_works; then
  {
    (cd packages/http/node && node --experimental-strip-types --no-warnings --test --test-timeout=300000 test/vectors.test.ts test/client.test.ts test/held.test.ts test/one-text.test.ts test/link.test.ts test/receipt.test.ts test/zone.test.ts) &&
      (cd packages/host/node && node --experimental-strip-types --no-warnings --test --test-timeout=300000 test/host.test.ts) &&
      cargo build --quiet -p ad-hoc-ab-ante-host-sqlite --example serve_host -p ad-hoc-ab-ante-http --features ad-hoc-ab-ante-http/client --example participant &&
      (cd packages/host/node && AB_ANTE_RUST_HOST="$rust_host" AB_ANTE_RUST_PARTICIPANT="$rust_examples/participant" node --experimental-strip-types --no-warnings --test --test-timeout=300000 test/two-languages.test.ts) &&
      (cd packages/http/python && python -m unittest discover -s tests -q) &&
      (cd packages/host/python && python -m unittest discover -s tests -q) &&
      python quickstart/run.py test &&
      python examples/shared-blackboard/mesh.py &&
      python examples/shared-blackboard/lifecycle.py &&
      (cd integrations/n8n && node --experimental-strip-types --no-warnings --test --test-timeout=300000 test/abante.test.ts) &&
      (cd integrations/zapier && node --test --test-timeout=300000 test/binding.test.js) &&
      (cd integrations/make && node --test --test-timeout=300000 protocolBody.test.mjs) &&
      (cd examples/browser-demo && node --test --test-timeout=300000 csp.test.js)
  } >"$log" 2>&1
  verdict $?
else
  skip "node 22.6+ or python missing"
fi

printf '\n'
step "npm packages - built, installed in an empty folder, and tried there"
# Node reads no `.ts` in `node_modules`: what npm would carry is JavaScript, built here. The trials of `http` and `host` run on it.
if node_strips_types && [ -d packages/npm/node_modules/typescript ]; then
  { node packages/npm/build.mjs && node --test --test-timeout=300000 packages/npm/test/installed.test.mjs; } >"$log" 2>&1
  verdict $?
else
  skip "node 22.6+ or the compiler missing: npm ci --ignore-scripts, in packages/npm"
fi

step "Git route - is the crate really fetched through the repository?"
# ⛔ **Nothing exercised the route `spec/09-access.md` documents.** The external consumer imports by
#    path; the access manual was therefore **a claim no trial could contradict** (A142).
#
# 🔑 This step fetches the crate **through the remote repository** and compiles it, in a temporary
#    folder. It therefore measures the exact line a consumer will write.
#
# 📌 On a runner, the identity is Actions's **ambient** token, which reads its own repository: no
#    secret to deposit. Without a readable identity, the step is **skipped and named** — never green
#    by default. *A step that tried nothing and a step that tried everything do not yield the same
#    word.*
repo="https://github.com/dieidos/ad-hoc_ab-ante"
route=$(mktemp -d 2>/dev/null || mktemp -d -t abroute)
mkdir -p "$route/src"
# ⛔ **THE PROBE MEASURES WHERE THE FETCH HAPPENS, AND NOT ELSEWHERE.**
#
# First version: `git ls-remote` launched from THE REPOSITORY, and `cargo` from a temporary folder.
# On a runner, `actions/checkout` leaves an identity in the repository's `.git/config` — so the probe
# SUCCEEDED there, and the fetch FAILED here. The step ran instead of skipping, then it fell (A145).
#
# *Checking in the wrong artefact returns a clean result* — here it returned a FALSE result, and in
# the costliest direction: it made one believe there was an identity.
if ! ( cd "$route" && GIT_TERMINAL_PROMPT=0 git ls-remote "$repo" HEAD >/dev/null 2>&1 ); then
  rm -rf "$route"
  skip "no read access to the remote repository - see spec/09-access.md"
else
  # ⚠️ The manifest is written HERE, by `branch`: this step tries the latest commit, when a consumer
  #    pins a `rev` (`spec/09`). The lock does the pinning. Copying it elsewhere would make a second place to keep.
  {
    printf '[workspace]\n[package]\nname = "git-route"\nversion = "0.0.0"\n'
    printf 'edition = "2021"\npublish = false\n\n[dependencies]\n'
    printf 'ad-hoc-ab-ante-core = { git = "%s", branch = "main" }\n' "$repo"
    printf 'ad-hoc-ab-ante-mcp  = { git = "%s", branch = "main" }\n' "$repo"
  } > "$route/Cargo.toml"
  printf 'pub fn f() { let _ = ad_hoc_ab_ante_core::Space::parse("test.thing"); }\n' > "$route/src/lib.rs"
  ( cd "$route" && CARGO_NET_GIT_FETCH_WITH_CLI=true cargo check --quiet ) >"$log" 2>&1
  route_code=$?
  # ⛳ And the lock must carry the fingerprint: it is IT that pins, not the branch.
  if [ "$route_code" -eq 0 ] && ! grep -q 'source = "git+.*ad-hoc[-_]ab-ante?branch=main#' "$route/Cargo.lock"; then
    printf '   the lock does not carry the commit fingerprint\n'
    route_code=1
  fi
  rm -rf "$route"
  verdict "$route_code"
fi



# ⛔ LAST, and it is the fix of a fault of mine: placed just after the native trials, this step
#    guarded only the BEGINNING of the chain — the fifteen following ones wrote outside its gaze.
#    *A guard placed in the middle of a suite guards only what precedes it, and it looks as though it
#    guards the suite* (A168).
step "Tree intact - did the chain leave the repository as it found it?"
# ⛔ `regenerate` WRITES `conformity/vectors.txt`, the file the ports conform to. It is harmless only
#    through its `#[ignore]`, and NOTHING guarded that attribute. Removed, the suite would rewrite the
#    reference: the confrontation would stay green at the following turn, because `include_str!`
#    would recompile the REPAIRED file (A167).
#
#        A standard the trial rewrites no longer measures the trial: it copies it.
#
# ⛳ The clause does NOT watch the attribute — it watches the property the attribute protects, and
#    therefore catches any future write, whatever its shape. ⚠️ It compares two STATES, never against
#    emptiness: one must be able to launch the chain on an already dirty tree.
#
# ⚠️ WHAT IT CANNOT TELL APART: "the chain modified the tree" from "somebody modified the tree while
#    it was running". Both return the same difference. It turned red on my own edits made in parallel
#    — correctly, and without being able to say so (A172).
#    *A guard comparing two instants knows nothing of what happened between them.*
tree_after=$(git status --porcelain 2>/dev/null)
if [ "$tree_after" = "$tree_at_start" ]; then
  verdict 0
else
  printf '   FAILED - the chain MODIFIED the repository:\n'
  printf %s"\n" "$tree_after" | grep -vxF "$tree_at_start" | sed -e "s/^/     · /" | head -8
  printf '   A verification that changes what it verifies no longer verifies anything.\n'
  failed=1
fi

if [ "$failed" -ne 0 ]; then
  printf 'verification chain: at least one step in default\n'
  exit 1
fi
if [ "$skipped" -ne 0 ]; then
  printf 'verification chain: %s step(s) SKIPPED - nothing red, but nothing proven either:%s\n' \
    "$skipped" "$skipped_names"
  printf '\nA step that tried nothing and a step that tried everything do not yield the same word.\n'
  exit 0
fi
#
# ⛔ **The numbers on this line are COUNTED, never written** (A131) — and clause ⑩ of
#    `check-guards.sh`, which carries the whole motive, refuses any number written in a success line.
printf 'verification chain: clean - %s steps, none skipped
' "$steps"
exit 0
