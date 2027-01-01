//! The binding's surface that nothing tried (A166).
//!
//! ⛔ `StatusDisagreement`, its two sides, `into_outgoing` and the accelerator were **named by the
//! specification and played by nobody**.
//!
//!     An item named but never played gives the consumer a sentence where it needs a gesture.
//!     geste.

use ad_hoc_ab_ante_core::{Actor, Space, Statement};
use ad_hoc_ab_ante_mcp::StatusDisagreement;

fn statement_of(space: &str) -> Statement {
    Statement {
        author: Actor("who".into()),
        said: "the same rule, stated alike".into(),
        space: Space::parse(space),
    }
}

// ── The status disagreement: shown, never arbitrated ──────────────────────────

#[test]
fn a_disagreement_keeps_both_sides_without_choosing_one() {
    let d = StatusDisagreement {
        one: statement_of("regle.reinforced"),
        other: statement_of("regle.pruned"),
    };

    // ⛳ Both sides stay READABLE and DISTINCT. The protocol has neither a clock nor the right to
    //    arbitrate: if it kept only one, it would have settled without saying so.
    assert_ne!(d.one.space, d.other.space);
    assert_eq!(d.one.said, d.other.said);
}

#[test]
fn a_disagreement_message_names_both_spaces() {
    let d = StatusDisagreement {
        one: statement_of("regle.reinforced"),
        other: statement_of("regle.pruned"),
    };
    let said = d.to_string();

    // ⛔ A message naming only one side would suggest an arbitration.
    assert!(
        said.contains("regle.reinforced"),
        "the first side is missing: {said}"
    );
    assert!(
        said.contains("regle.pruned"),
        "the second side is missing: {said}"
    );
}
