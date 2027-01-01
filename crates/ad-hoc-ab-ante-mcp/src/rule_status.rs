//! Rule status — **the only route to the protocol's spaces**.
//!
//! ## Why a type, and not an instruction
//!
//! `spec/04-spaces.md` asked that the matter establishing a status must not cross. Written in
//! prose, that stays a **writing discipline**: one gets around it by writing alongside. Written
//! here, it becomes a **route**: the payload is built by [`StatusEmission::new`], and that function
//! **has no parameter in which to lodge a reading**.
//!
//! > A guarantee held by the absence of a field is not circumvented by distraction.
//!
//! ⚠️ **And here is where it stops, unsoftened.** [`Outgoing`] carries public fields: a consumer can
//! assemble by hand a payload aimed at `ab-ante.rule:*`. The crate does not own the transport and
//! cannot prevent it. What it does hold:
//!
//! - 🔒 the route offered has **no place** for what established the status;
//! - 🔒 [`crate::project`] **refuses** to project an ordinary entry towards a protocol space;
//! - 🤝 that no other payload aims at these spaces remains a **consumer promise** (D13).
//!
//! *What the type holds and what the consumer promises are not said with the same word.*

use ad_hoc_ab_ante_core::{Space, Statement};

use crate::projection::Outgoing;

/// A rule's status — **three values, and the protocol knows no other**.
///
/// This is not the living degree an ordinary read returns: *these are two objects under a single
/// word* (A8). A consumer deprived of the emission says so on screen, never substitutes for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RuleStatus {
    /// The rule held, and its status became reinforced.
    Reinforced,
    /// The status is pending: nothing is established, and that is said.
    Pending,
    /// The rule did not hold, and its status became pruned.
    Pruned,
}

impl RuleStatus {
    /// The protocol space that carries this status.
    ///
    /// **The status crosses only there**: a qualifier chosen among three, and nothing that lets one
    /// guess what established it.
    pub const fn space(self) -> &'static str {
        match self {
            RuleStatus::Reinforced => "ab-ante.rule:reinforced",
            RuleStatus::Pending => "ab-ante.rule:pending",
            RuleStatus::Pruned => "ab-ante.rule:pruned",
        }
    }

    /// Recognises a status within a protocol space.
    ///
    /// Yields `None` for everything else — including a protocol space whose qualifier is unknown.
    /// *An unknown space is filed, not rejected*: a qualifier one does not know is not a status,
    /// and above all must not be snapped to the nearest one.
    pub fn from_space(space: &Space) -> Option<RuleStatus> {
        match space {
            Space::Known {
                product,
                genre,
                qualifier: Some(q),
            } if product == "ab-ante" && genre == "rule" => match q.as_str() {
                "reinforced" => Some(RuleStatus::Reinforced),
                "pending" => Some(RuleStatus::Pending),
                "pruned" => Some(RuleStatus::Pruned),
                _ => None,
            },
            _ => None,
        }
    }
}

/// What a read of the protocol's spaces can yield.
///
/// # Why a type rather than an `Option`
///
/// `Option<RuleStatus>` would have allowed `.unwrap_or(RuleStatus::Pending)` — and *"pending"* means
/// **something measured and did not conclude**, not **nobody measures**. The two look alike on
/// screen and differ in everything: the first calls for patience, the second for demanding an
/// emitter.
///
/// > A state saying "I do not know" and a state saying "nobody will know" do not file under the
/// > same word.
///
/// # ⛔ This enum is NOT `#[non_exhaustive]`, and that is deliberate
///
/// Almost everything in this crate is — so as to grow without breaking. Here the opposite is more
/// precious: **a consumer that does not write the [`RuleReading::NoEmitter`] case does not
/// compile.** With `#[non_exhaustive]`, it would have written `_ =>` and fallen back into the very
/// snapping we want to forbid.
///
/// That is the accepted price of the guarantee: *an escape hatch left open for the future is an
/// escape hatch left open right now.* There are, besides, only two things a read can be, and that
/// is not a limitation of today.
///
/// ⟹ This moves obligation **D9** from 🤝 to 🔒 for the half that can be: one can no longer *forget*
/// the case. What is displayed remains the consumer's business.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleReading {
    /// A status was emitted, and here it is.
    Emitted(RuleStatus),
    /// **Nobody emits into these spaces.**
    ///
    /// This is neither an error, nor a wait, nor missing data: it is the normal state of a space
    /// **reserved and not emitted into**. It is said, it is not substituted for.
    NoEmitter,
}

impl RuleReading {
    /// The sentence to put on screen when nobody emits.
    ///
    /// Delivered by the crate because phrasing it is precisely what a hurried consumer botches:
    /// *showing nothing says nothing.*
    pub const NO_EMITTER_NOTICE: &'static str =
        "Rule status: no emitter. These spaces are reserved by the protocol and nobody writes \
         into them — this is not a wait, and no other measure replaces it.";
}

impl core::fmt::Display for RuleReading {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            RuleReading::Emitted(s) => write!(f, "{}", s.space()),
            RuleReading::NoEmitter => f.write_str(Self::NO_EMITTER_NOTICE),
        }
    }
}

/// A rule-status emission, ready to cross.
///
/// **No other constructor**: see [`StatusEmission::new`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusEmission(Outgoing);

impl StatusEmission {
    /// Builds the emission — **the only route**.
    ///
    /// `rule` is the rule's statement, in clear: it crosses, and that is intended — *a rule nobody
    /// can read serves nobody*. What established it — readings, counts, cases — has **no parameter**
    /// here, and that is the guarantee.
    ///
    /// The space is **not a parameter** either: it follows from the status. Nothing alongside can
    /// therefore be aimed at through this route.
    pub fn new(session_id: &str, author: &str, rule: &str, status: RuleStatus) -> Self {
        Self(Outgoing {
            session_id: session_id.to_string(),
            author: author.to_string(),
            content: rule.to_string(),
            space: status.space().to_string(),
        })
    }

    /// The payload, exactly as it will cross.
    pub const fn outgoing(&self) -> &Outgoing {
        &self.0
    }
}

/// Two statuses emitted for the same rule, which are not arbitrated.
///
/// **There is no method to resolve it**, and no ordering on this type. It is the same discipline as
/// `SideBySide` in the core, at the one place in the binding where a silent convergence would be
/// possible.
///
/// ⛔ *"The most recent wins"* would require a clock this crate does not have; *"the server's order
/// wins"* would be an **automatic resolution**. The protocol shows the disagreement; it does not
/// arbitrate it — and a rule status is precisely what one would most want to arbitrate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusDisagreement {
    /// One of the two emissions.
    pub one: Statement,
    /// The other, in a different status space.
    pub other: Statement,
}

impl core::fmt::Display for StatusDisagreement {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "two statuses emitted for the same rule, in `{}` and `{}`. The protocol does not \
             arbitrate them: it has neither a clock nor the right to decide. Show both.",
            self.one.space.as_text(),
            self.other.space.as_text(),
        )
    }
}

impl std::error::Error for StatusDisagreement {}

/// Reads a rule's status in what the collective returned — **the only reading route**.
///
/// The rule is recognised by its **statement**, exactly as it crossed: that is the `content`, and it
/// is in clear. The status comes from the **space's qualifier**.
///
/// # What this function exists to prevent
///
/// ⚠️ Without it, [`RuleReading`] would be a type **nobody constructs** — and its guarantee would be
/// vacuously satisfied: one cannot forget a case of a type one never obtains.
///
/// > A frontier that carries nothing satisfies every constraint on what it carries.
///
/// # The three outcomes, which are not conflated
///
/// - `Ok(RuleReading::Emitted(_))` — one status, and only one, was emitted;
/// - `Ok(RuleReading::NoEmitter)` — **nobody emits**. That is today's state;
/// - `Err(StatusDisagreement)` — two statuses contradict each other, and **the protocol does not
///   decide**.
///
/// 📌 The disagreement travels **boxed**. It carries two whole statements — that is intended, *show
/// both* — and lodging them in the `Result` would make the **normal path** pay their size, the path
/// where there is no disagreement. *What is rare is paid for when it happens, not all the
/// temps.*
///
/// Several emissions of the **same** status are not a disagreement: it is a repetition, and it
/// reads as one single proof.
pub fn read_rule_status(
    rule: &str,
    returned: &[Statement],
) -> Result<RuleReading, Box<StatusDisagreement>> {
    let mut vu: Option<(RuleStatus, &Statement)> = None;
    for statement in returned {
        if statement.said != rule {
            continue;
        }
        let Some(statut) = RuleStatus::from_space(&statement.space) else {
            continue;
        };
        match vu {
            None => vu = Some((statut, statement)),
            Some((deja, premier)) if deja != statut => {
                return Err(Box::new(StatusDisagreement {
                    one: premier.clone(),
                    other: statement.clone(),
                }))
            }
            Some(_) => {}
        }
    }
    Ok(match vu {
        Some((statut, _)) => RuleReading::Emitted(statut),
        None => RuleReading::NoEmitter,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projection::{is_reserved, ProjectionRefusal};
    use ad_hoc_ab_ante_core::Actor;

    #[test]
    fn the_three_statuses_target_the_three_reserved_spaces() {
        for s in [
            RuleStatus::Reinforced,
            RuleStatus::Pending,
            RuleStatus::Pruned,
        ] {
            assert!(is_reserved(s.space()), "{s:?} vise {}", s.space());
        }
    }

    #[test]
    fn the_rule_crosses_in_clear_and_the_status_is_a_qualifier() {
        let e = StatusEmission::new(
            "s-1",
            "le-systeme",
            "une vanne se relève à deux",
            RuleStatus::Reinforced,
        );
        let o = e.outgoing();
        assert_eq!(o.content, "une vanne se relève à deux");
        assert_eq!(o.space, "ab-ante.rule:reinforced");
    }

    #[test]
    fn the_payload_stays_at_four_fields() {
        // No new key: the emission borrows the contract, it does not extend it.
        assert_eq!(Outgoing::FIELDS.len(), 4);
        let e = StatusEmission::new("s", "a", "r", RuleStatus::Pending);
        let whole = format!("{:?}", e.outgoing());
        for field in Outgoing::FIELDS {
            assert!(whole.contains(field), "{field} manque");
        }
    }

    #[test]
    fn the_refusal_names_the_space_and_the_route_that_remains() {
        let r = ProjectionRefusal::ReservedSpace {
            space: "ab-ante.rule:pruned".into(),
        };
        let said = r.to_string();
        assert!(said.contains("ab-ante.rule:pruned"), "{said}");
        assert!(said.contains("StatusEmission"), "{said}");
    }

    #[test]
    fn a_reading_without_emitter_carries_its_own_sentence() {
        let said = RuleReading::NoEmitter.to_string();
        assert!(said.contains("no emitter"), "{said}");
        assert!(
            said.contains("this is not a wait"),
            "the sentence must rule out snapping to `pending`: {said}"
        );
        assert!(
            said.contains("no other measure replaces it"),
            "and rule out snapping to the nearest measure (A8): {said}"
        );
    }

    #[test]
    fn no_emitter_is_confused_with_no_status() {
        // The snapping an Option<RuleStatus> would have made writable in one character.
        for s in [
            RuleStatus::Reinforced,
            RuleStatus::Pending,
            RuleStatus::Pruned,
        ] {
            assert_ne!(RuleReading::NoEmitter, RuleReading::Emitted(s));
            assert_ne!(RuleReading::NoEmitter.to_string(), s.space().to_string());
        }
    }

    fn utter(regle: &str, space: &str) -> Statement {
        Statement {
            author: Actor("le-systeme".into()),
            said: regle.into(),
            space: Space::parse(space),
        }
    }

    #[test]
    fn nothing_in_the_reserved_spaces_reads_as_no_emitter() {
        // Today's state, and it must be REACHABLE: that is what makes C21 non-vacuous.
        let noise = vec![
            utter("une vanne se relève à deux", "lms.tient:barrage"),
            utter("autre chose", "bpm.vision"),
        ];
        assert_eq!(
            read_rule_status("une vanne se relève à deux", &noise).unwrap(),
            RuleReading::NoEmitter
        );
        assert_eq!(read_rule_status("x", &[]).unwrap(), RuleReading::NoEmitter);
    }

    #[test]
    fn an_emitted_status_is_read() {
        let received = vec![utter("R", "ab-ante.rule:pruned")];
        assert_eq!(
            read_rule_status("R", &received).unwrap(),
            RuleReading::Emitted(RuleStatus::Pruned)
        );
    }

    #[test]
    fn another_rule_does_not_give_its_status() {
        let received = vec![utter("ANOTHER", "ab-ante.rule:reinforced")];
        assert_eq!(
            read_rule_status("R", &received).unwrap(),
            RuleReading::NoEmitter,
            "a neighbouring rule's status must not become its own"
        );
    }

    #[test]
    fn repeating_the_same_status_is_not_a_disagreement() {
        let received = vec![
            utter("R", "ab-ante.rule:reinforced"),
            utter("R", "ab-ante.rule:reinforced"),
        ];
        assert_eq!(
            read_rule_status("R", &received).unwrap(),
            RuleReading::Emitted(RuleStatus::Reinforced)
        );
    }

    #[test]
    fn two_opposing_statuses_are_not_arbitrated() {
        // The one place in the binding where a silent convergence would be possible.
        // "The most recent" would need a clock; "the server's order" would be an arbitration.
        let received = vec![
            utter("R", "ab-ante.rule:reinforced"),
            utter("R", "ab-ante.rule:pruned"),
        ];
        let d = read_rule_status("R", &received).unwrap_err();
        let said = d.to_string();
        assert!(
            said.contains("reinforced") && said.contains("pruned"),
            "{said}"
        );
        assert!(said.contains("does not arbitrate them"), "{said}");
        assert!(said.contains("Show both"), "{said}");
    }

    #[test]
    fn an_unknown_qualifier_is_not_snapped_to_the_nearest() {
        // An unknown space is filed, not rejected — and above all it is not guessed.
        let received = vec![utter("R", "ab-ante.rule:reinforced-bis")];
        assert_eq!(
            read_rule_status("R", &received).unwrap(),
            RuleReading::NoEmitter
        );
        assert!(RuleStatus::from_space(&Space::parse("ab-ante.rule:reinforced-bis")).is_none());
    }

    #[test]
    fn a_product_space_is_not_reserved() {
        assert!(!is_reserved("lms.tient:barrage"));
        assert!(!is_reserved("bpm.vision"));
        assert!(!is_reserved("public"));
    }
}
