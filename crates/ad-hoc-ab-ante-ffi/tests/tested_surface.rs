//! The native façade's surface that nothing tried (A166).
//!
//! ⛔ `GOLDEN_CASE_AUTHOR` crossed the UniFFI frontier **without any trial playing it**. The golden
//! case tried `trajectory` alone.

use ad_hoc_ab_ante_ffi::{trajectory, GOLDEN_CASE_AUTHOR};

#[test]
fn the_golden_case_author_is_the_one_the_facade_announces() {
    // ⛳ A port replaying the golden case must be able to NAME the same author. The constant is
    //    exported for that; without a trial, nothing said it is worth what the case uses.
    assert_eq!(GOLDEN_CASE_AUTHOR, "golden");
    assert!(!GOLDEN_CASE_AUTHOR.is_empty());
}

#[test]
fn the_trajectory_yields_as_many_digests_as_words_given() {
    let ids = trajectory(
        "test.facade".into(),
        vec!["one".into(), "two".into(), "three".into()],
        7,
    );
    assert_eq!(ids.len(), 3);
    // ⛔ Three DISTINCT digests: three identical entries would make the chain useless.
    assert_ne!(ids[0], ids[1]);
    assert_ne!(ids[1], ids[2]);
}
