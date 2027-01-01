//! **C1 — the golden case, and the value it shares with the other targets.**
//!
//! ⟹ A single file, `golden-case.txt`, carries the expected value, and **the three targets compare
//! themselves against it**: a drift on any of them turns the repository red. Each used to compare
//! two runs of ITSELF — *three independent claims do not make one shared claim*, and they could not
//! even agree. The account is in A87 and in `spec/05-conformity.md`, C1; it is not recopied.
//!
//! This one runs **natively**, inside `cargo test --workspace`: the golden case's third target is
//! the host itself, and it was pinned nowhere.

const GOLDEN_CASE: &str = include_str!("../../../conformity/golden-case.txt");

/// ⛳ **The inputs come from the file, they are no longer copied here** (A140): a port that reads
/// only `golden-case.txt` must be able to reproduce it. *A canonical input that is canonical only
/// for whoever has the generator in front of them is not a canonical input* (A123).
fn field(key: &str) -> &'static str {
    GOLDEN_CASE
        .lines()
        .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
        .unwrap_or_else(|| panic!("`{key}` is missing from golden-case.txt"))
        .trim_end()
}

fn space() -> &'static str {
    field("input.space")
}

fn words() -> Vec<String> {
    field("input.words")
        .split(',')
        .map(str::to_string)
        .collect()
}

fn seed() -> u64 {
    field("input.seed").parse().expect("the seed is an integer")
}

fn expected() -> Vec<String> {
    field("trajectory.ids")
        .split(',')
        .map(str::to_string)
        .collect()
}

#[test]
fn the_native_trajectory_is_the_shared_golden_case_one() {
    assert_eq!(
        ad_hoc_ab_ante_ffi::trajectory(space().into(), words(), seed()),
        expected(),
        "the native target has drifted from the shared golden case"
    );
}

#[test]
fn the_golden_case_carries_three_sixteen_byte_ids() {
    // Without that, an emptied file would turn the trial above green against an empty expectation.
    // *An expectation one does not check is an expectation one can erase without breaking anything.*
    let a = expected();
    assert_eq!(a.len(), 3, "the golden case must carry three entries");
    assert!(
        a.iter()
            .all(|x| x.len() == 32 && x.chars().all(|c| c.is_ascii_hexdigit())),
        "each identifier is sixteen bytes, in hexadecimal"
    );
}
