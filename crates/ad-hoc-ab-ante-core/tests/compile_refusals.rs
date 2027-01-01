//! The guarantees that prove themselves by **not compiling**.
//!
//! A guarantee announced and not held is worse than no guarantee. These six programs must fail to
//! compile — and the day one of them passes, a guarantee has fallen.

/// What this harness promises, as a number — and not in its prose alone.
const EXPECTED: usize = 6;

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
