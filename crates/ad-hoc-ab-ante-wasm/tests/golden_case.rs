//! **C1 — the golden case, and the value it shares with the other targets.**
//!
//! ⟹ A single file, `golden-case.txt`, carries the expected value, and **the three targets compare
//! themselves against it**: a drift on any of them turns the repository red. Each used to compare
//! two runs of ITSELF — *three independent claims do not make one shared claim*, and they could not
//! even agree. The account is in A87 and in `spec/05-conformity.md`, C1; it is not recopied.
//!
//! Run with: `wasm-pack test --node crates/ad-hoc-ab-ante-wasm`

use ad_hoc_ab_ante_wasm::trajectory;
use wasm_bindgen_test::*;

/// The expected value **and its inputs**, shared with the two other targets.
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

fn expected() -> String {
    field("trajectory.ids").to_string()
}

#[wasm_bindgen_test]
fn same_seed_same_trajectory_in_the_browser() {
    let a = trajectory(space(), words(), seed());
    let b = trajectory(space(), words(), seed());
    assert_eq!(a, b);
    assert_eq!(a.split(',').count(), 3);
}

#[wasm_bindgen_test]
fn the_trajectory_is_the_one_of_the_other_targets() {
    // ⛔ The only trial that can fail if a target drifts. The others compare only this target with
    //    itself.
    assert_eq!(
        trajectory(space(), words(), seed()),
        expected(),
        "the browser target has drifted from the shared golden case"
    );
}

#[wasm_bindgen_test]
fn a_different_seed_gives_a_different_trajectory() {
    assert_ne!(
        trajectory(space(), words(), seed()),
        trajectory(space(), words(), seed() + 1_000)
    );
}

#[wasm_bindgen_test]
fn the_space_changes_the_trajectory() {
    assert_ne!(
        trajectory(space(), words(), seed()),
        trajectory("other.thing", words(), seed())
    );
}
