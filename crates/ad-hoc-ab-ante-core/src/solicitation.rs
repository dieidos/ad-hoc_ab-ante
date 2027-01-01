//! The prepared solicitation — *ab ante*.
//!
//! Whom one addresses, why, by when, and **what to do if nobody answers**. Nothing here carries
//! content: a solicitation is a **form of address**, and the matter accompanying it is described in
//! [`crate::contribution`].
//!
//! **What is mandatory is mandatory by the type**: addressing someone requires an observation
//! token, an expiry, a reason and an expected reply — omitting them does not compile.
//!
//! > *An unbounded human wait is a leak; a request without a reason is an order.*

use crate::contribution::Expected;
use crate::entry::Actor;
use crate::observation::Noticed;
use crate::time::Timestamp;

/// A role's name.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RoleName(pub String);

/// Whom a solicitation addresses.
///
/// A role rather than a person allows soliciting **whoever knows how** without naming **who** — and
/// that is the central mechanism of at least one consumer, which solicits publicly without
/// the identity appearing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Recipient {
    /// A designated person.
    Person(Actor),
    /// Whoever holds this role.
    Role(RoleName),
}

/// Why you, and why now — the sentence the recipient will read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reason(pub String);

/// What happens at the expiry. **The crate does not do it**: it names what the consumer will do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Lapse {
    /// Ask again.
    Remind,
    /// Carry it higher.
    Escalate,
    /// Go on without the answer — « passer outre » (A191): the solicitation lapses, and the one who asked proceeds
    /// as if no answer had come. A suite is an instruction, never a sequence: « remind, then escalate » is a NEW
    /// solicitation the consumer emits at the reminder.
    Proceed,
}

/// An expiry, and what it triggers at the consumer's end.
///
/// *An unbounded human wait is a leak.*
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Expiry {
    /// When — in the time the consumer supplies.
    pub deadline: Timestamp,
    /// What it will do then.
    pub lapse: Lapse,
}

impl Expiry {
    /// True if the expiry has passed, **at the instant it is given**.
    ///
    /// The core never reads the clock: `now` comes from the caller.
    pub const fn lapsed(&self, now: Timestamp) -> bool {
        now.raw() >= self.deadline.raw()
    }

    /// What there is to do **at this instant**: nothing while the expiry holds, the instruction as
    /// soon as it has fallen.
    ///
    /// ⛔ `lapse` was carried and **nobody read it**: `lapsed` said WHETHER it had fallen, nothing
    /// ever yielded WHAT to do. The instruction is now a **computed answer**, like the handling —
    /// the crate does not execute it, it returns it (A178).
    pub const fn on_lapse(&self, now: Timestamp) -> Option<Lapse> {
        if self.lapsed(now) {
            Some(self.lapse)
        } else {
            None
        }
    }
}

/// Whom the contribution addresses.
///
/// ⚠️ Not to be confused with the space: the space says **where it is filed**, the audience says
/// **whom
/// it is addressed**.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Audience<E: Expected> {
    /// Broadcast, with no recipient.
    Broadcast,
    /// Addressed — and **unbuildable outside this crate**.
    ///
    /// The only route is [`Audience::addressed`], which requires an observation token. A decision
    /// has **no path** to a recipient: it is not forbidden, it is inexpressible.
    #[non_exhaustive]
    Addressed {
        /// Who — a person, or whoever holds a role.
        recipient: Recipient,
        /// When the waiting stops, and what happens then.
        expiry: Expiry,
        /// Why it is you, why now.
        reason: Reason,
        /// What is expected, within a finite list.
        expected: E,
    },
}

impl<E: Expected> Audience<E> {
    /// Addresses a solicitation — **the only route**.
    ///
    /// Requires a [`Noticed`], which only an observant produces. The other four fields are **inline,
    /// without `Option`**: a solicitation without expiry, reason or expected reply does not
    /// does not build.
    pub fn addressed(
        _notice: Noticed,
        recipient: Recipient,
        expiry: Expiry,
        reason: Reason,
        expected: E,
    ) -> Self {
        Audience::Addressed {
            recipient,
            expiry,
            reason,
            expected,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authority::Authority;
    use crate::contribution::Enumerable;
    use crate::observation::{Observant, ObservationLevel};

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Awaited {
        Validation,
        Opinion,
    }
    impl Enumerable for Awaited {
        fn all() -> &'static [Self] {
            &[Awaited::Validation, Awaited::Opinion]
        }
    }
    impl Expected for Awaited {}

    fn expiry() -> Expiry {
        Expiry {
            deadline: Timestamp::from_raw(100),
            lapse: Lapse::Remind,
        }
    }

    #[test]
    fn a_solicitation_requires_a_notice() {
        let o = Observant::ephemeral(Authority::InProcess.observe(ObservationLevel::Preparation));
        let a = Audience::addressed(
            o.notice(),
            Recipient::Person(Actor("benoit".into())),
            expiry(),
            Reason("tu t'y connais en toits".into()),
            Awaited::Opinion,
        );
        assert!(matches!(a, Audience::Addressed { .. }));
    }

    #[test]
    fn a_role_can_be_recipient_without_naming_anyone() {
        let o = Observant::ephemeral(Authority::InProcess.observe(ObservationLevel::Preparation));
        let a: Audience<Awaited> = Audience::addressed(
            o.notice(),
            Recipient::Role(RoleName("qui-sait-les-toits".into())),
            expiry(),
            Reason("le groupe est coincé".into()),
            Awaited::Validation,
        );
        match a {
            Audience::Addressed {
                recipient: Recipient::Role(r),
                ..
            } => {
                assert_eq!(r.0, "qui-sait-les-toits");
            }
            _ => panic!("a role must stay a recipient"),
        }
    }

    #[test]
    fn the_expiry_yields_its_lapse_only_once_fallen() {
        for lapse in [Lapse::Remind, Lapse::Escalate, Lapse::Proceed] {
            let e = Expiry {
                deadline: Timestamp::from_raw(100),
                lapse,
            };
            assert_eq!(e.on_lapse(Timestamp::from_raw(99)), None);
            assert_eq!(e.on_lapse(Timestamp::from_raw(100)), Some(lapse));
        }
    }

    #[test]
    fn the_expiry_is_tested_at_the_instant_given() {
        let e = expiry();
        assert!(!e.lapsed(Timestamp::from_raw(99)));
        assert!(e.lapsed(Timestamp::from_raw(100)));
    }
}
