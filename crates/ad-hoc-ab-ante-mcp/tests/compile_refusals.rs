//! The binding's guarantees that prove themselves by **not compiling**.
//!
//! `StatusEmission` promises two things prose could not hold: that there exists **no other route**
//! to the protocol's spaces, and that there is **no place** to lodge what established a status.
//! ➕ **a third**: that a status read **does not compile** if it forgets the case where nobody
//! emits. These **four** programs must fail — the day one passes, a guarantee has fallen.
//!
//! ⚠️ This header said **two** while the folder carried **three**: the third arrived, and the
//! sentence did not follow. *A count written in prose beside what it counts goes stale in silence*
//! — it is now held by `EXPECTED`, which the guard below confronts with the folder (A130).

/// What this harness promises, as a number — and not in its prose alone.
const EXPECTED: usize = 4;

/// ⛔ **The glob counts what it finds; it compares it with nothing** — it passes on zero files as
/// well as on eight. The expectation is therefore written **here**, and confronted with the folder.
/// The account is in A130 and in `tools/GUARDS.md`, C37; it is not recopied.
#[test]
fn the_refusal_count_is_the_one_announced() {
    let found: Vec<String> = std::fs::read_dir("tests/refusals")
        .expect("tests/refusals")
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".rs"))
        .collect();
    assert_eq!(
        found.len(),
        EXPECTED,
        "this harness announces {EXPECTED} refusals; the folder carries {}: {found:?}",
        found.len()
    );
}

#[test]
fn what_must_not_compile() {
    let t = trybuild::TestCases::new();
    t.compile_fail("tests/refusals/*.rs");
}
