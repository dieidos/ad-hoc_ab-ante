//! **C1** — deterministic replay · **C2** — verifiable chain, and the undo that does not break it.
//!
//! These two trials hold together, and that is their whole point: a chain that detects removals and
//! an undo that removes would be contradictory. That is what the rereading found, and that is what
//! is checked here.

use ad_hoc_ab_ante_core::{
    verify_chain, Actor, Authority, Body, Cause, Entry, Journal, Provenance, Rank, Resolution,
    Seed, Space, WriteTicket,
};

fn ticket() -> WriteTicket {
    Authority::InProcess.ticket(&Resolution::fresh()).unwrap()
}

/// Sets up the same journal, twice, from the same gestures.
fn witness_journal() -> Journal<String> {
    let mut j = Journal::new(Space::parse("test.thing"));
    for (i, mot) in ["one", "two", "three"].iter().enumerate() {
        j.record(
            ticket(),
            Actor("moi".into()),
            None,
            Provenance::ByHand,
            Seed(1_000 + i as u64),
            (*mot).to_string(),
        );
    }
    j
}

#[test]
fn c1_same_seed_same_trajectory() {
    let a = witness_journal();
    let b = witness_journal();
    let ids_a: Vec<_> = a.entries().iter().map(|e| e.id.hex()).collect();
    let ids_b: Vec<_> = b.entries().iter().map(|e| e.id.hex()).collect();
    assert_eq!(
        ids_a, ids_b,
        "the trajectory depends only on the gestures and the seeds"
    );
}

#[test]
fn c1_a_different_seed_gives_a_different_trajectory() {
    let a = witness_journal();
    let mut b: Journal<String> = Journal::new(Space::parse("test.thing"));
    b.record(
        ticket(),
        Actor("moi".into()),
        None,
        Provenance::ByHand,
        Seed(9),
        "one".into(),
    );
    assert_ne!(a.entries()[0].id.hex(), b.entries()[0].id.hex());
}

#[test]
fn c2_an_intact_chain_is_accepted() {
    let j = witness_journal();
    verify_chain(&j.space().as_text(), j.entries()).expect("an intact chain must pass");
}

#[test]
fn c2_a_removal_is_detected() {
    let j = witness_journal();
    let mut truncated: Vec<Entry<String>> = j.entries().to_vec();
    truncated.remove(1); // we tear out the middle page
    let e = verify_chain(&j.space().as_text(), &truncated).unwrap_err();
    assert!(matches!(e.cause, Cause::BrokenChain { .. }), "{e}");
}

#[test]
fn c2_a_reordering_is_detected() {
    let j = witness_journal();
    let mut mixed: Vec<Entry<String>> = j.entries().to_vec();
    mixed.swap(0, 2);
    let e = verify_chain(&j.space().as_text(), &mixed).unwrap_err();
    assert!(matches!(e.cause, Cause::BrokenChain { .. }), "{e}");
}

#[test]
fn c2_an_alteration_is_detected() {
    let j = witness_journal();
    let mut doctored: Vec<Entry<String>> = j.entries().to_vec();
    doctored[1].body = Body::Said("changed on the sly".to_string());
    let e = verify_chain(&j.space().as_text(), &doctored).unwrap_err();
    assert!(matches!(e.cause, Cause::BrokenChain { .. }), "{e}");
}

#[test]
fn c2_an_undo_never_triggers_detection() {
    // The trial that holds both rules together: undoing adds, so the chain stays intact. If `undo`
    // removed, this test would fail — and that is exactly the contradiction the rereading had
    // found.
    let mut j = witness_journal();
    j.undo(ticket(), Actor("moi".into()), Seed(7)).unwrap();
    j.undo_one(ticket(), Actor("moi".into()), Seed(8), Rank(0))
        .unwrap();
    verify_chain(&j.space().as_text(), j.entries())
        .expect("an undo does not break the chain, it lengthens it");
    assert_eq!(
        j.entries().len(),
        5,
        "three contributions and two compensations"
    );
    assert!(j.is_compensated(Rank(0)));
    assert!(j.is_compensated(Rank(2)));
    assert!(!j.is_compensated(Rank(1)));
}

#[test]
fn c2_the_space_enters_the_digest() {
    // Two journals of different spaces, the same gestures: the digests differ. Without that, an
    // entry could be replayed in the wrong space with nobody seeing it.
    let a = witness_journal();
    let mut b: Journal<String> = Journal::new(Space::parse("other.thing"));
    b.record(
        ticket(),
        Actor("moi".into()),
        None,
        Provenance::ByHand,
        Seed(1000),
        "one".into(),
    );
    assert_ne!(a.entries()[0].id.hex(), b.entries()[0].id.hex());
}
