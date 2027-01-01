//! Reading a rule status **without writing the case where nobody emits**.
//!
//! `RuleReading` is **not** `#[non_exhaustive]`, and it is the only place in the crate where the
//! absence of that marker is the guarantee: a `match` that forgets `NoEmitter` **does not compile**,
//! instead of falling back into a `_ =>` that would snap to the nearest status.
//!
//! *A way out left open for the future is a way out left open right now.*

use ad_hoc_ab_ante_mcp::{RuleReading, RuleStatus};

fn afficher(lecture: RuleReading) -> &'static str {
    match lecture {
        RuleReading::Emitted(RuleStatus::Reinforced) => "renforcée",
        RuleReading::Emitted(RuleStatus::Pending) => "en attente",
        RuleReading::Emitted(RuleStatus::Pruned) => "élaguée",
    }
}

fn main() {
    let _ = afficher(RuleReading::NoEmitter);
}
