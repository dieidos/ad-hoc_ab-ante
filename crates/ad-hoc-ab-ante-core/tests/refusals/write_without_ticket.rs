//! One does not write without having asked the authority.
use ad_hoc_ab_ante_core::{Actor, Journal, Provenance, Seed, Space};

fn main() {
    let mut j: Journal<String> = Journal::new(Space::parse("test.thing"));
    j.record(Actor("moi".into()), None, Provenance::ByHand, Seed(1), "a".into());
}
