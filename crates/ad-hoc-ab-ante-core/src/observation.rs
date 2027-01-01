//! Observation, consent, and the token that holds the central invariant.
//!
//! **A decision never reaches anyone directly.** That is what sets this protocol apart from a
//! subscription, and it is the rule that stayed entrusted to prose the longest while lesser rules
//! were held by the type. It is no longer.

use crate::authority::{Authority, ObserveTicket};
use crate::error::{Cause, Refusal};
use crate::time::Timestamp;

/// What an observation looks at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ObservationLevel {
    /// Observing in order to **prepare** addressed matter.
    Preparation,
    /// Perceiving, deliberating, soliciting, attributing, tracing — **without materialising**.
    Shadow,
}

/// What is kept from an observation.
///
/// `For` has a private field: it **cannot be written by hand**, it is built by
/// [`Retention::bounded`], which refuses without a standing consent or beyond its bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Retention {
    /// Nothing is kept beyond the moment.
    ///
    /// **Requires no consent** — an observant that keeps nothing can recompose nothing.
    /// *It is keeping, not looking, that creates the object of the consent.*
    None,
    /// Kept for a duration **bounded by the consent**.
    For(BoundedDuration),
}

/// A duration that has been checked against a consent's bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct BoundedDuration(u64);

impl BoundedDuration {
    /// The duration retained, in the consumer's own unit.
    pub const fn value(self) -> u64 {
        self.0
    }
}

impl Retention {
    /// Builds a lasting retention, or refuses.
    ///
    /// Refuses if the observation consent is not granted, or if the duration exceeds the bound it
    /// carries. **An unlimited lasting retention is inexpressible.**
    ///
    /// *An observation is bounded by node, by consent and by time: two observations of the same
    /// node, under the same consent, six months apart, recompose into a profile as surely as two
    /// nodes do.*
    pub fn bounded(c: &Consent, duration: u64, now: Timestamp) -> Result<Self, Refusal> {
        if c.kind != ConsentKind::Observation || !c.is_granted_at(now) {
            return Err(Refusal::new("Retention::bounded", Cause::ConsentMissing));
        }
        match c.bound {
            Some(b) if duration <= b => Ok(Retention::For(BoundedDuration(duration))),
            Some(_) => Err(Refusal::new("Retention::bounded", Cause::BoundExceeded)),
            None => Err(Refusal::new("Retention::bounded", Cause::ConsentMissing)),
        }
    }
}

/// What a consent is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConsentKind {
    /// Turning a situated contribution into a collective one.
    Publish,
    /// Accepting to be solicited.
    BeSolicited,
    /// Accepting to be observed **lastingly**.
    Observation,
}

/// Where a consent stands.
///
/// Four states, not a boolean: *one does not ask again the same way of someone who said no and of
/// someone who was never asked.*
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConsentState {
    /// Granted.
    Granted,
    /// Explicitly declined.
    Declined,
    /// Granted, then come to term.
    Expired,
    /// Never asked.
    NeverAsked,
}

/// A consent, and a single object for all four kinds.
///
/// *A consent one cannot enumerate in a single gesture cannot be withdrawn in a single gesture —
/// and the right of withdrawal is what makes the consent real.*
///
/// **Duration is not the protocol's business**: `bound` is supplied by the consumer. A public
/// crate encodes nobody's policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Consent {
    /// What it is about.
    pub kind: ConsentKind,
    /// Where it stands.
    pub state: ConsentState,
    /// The duration bound the consent admits, if the consumer sets one.
    pub bound: Option<u64>,
    /// The expiry of the consent itself, in the consumer's own time.
    pub until: Option<Timestamp>,
}

impl Consent {
    /// A consent never asked — the starting point of everything.
    pub const fn never_asked(kind: ConsentKind) -> Self {
        Self {
            kind,
            state: ConsentState::NeverAsked,
            bound: None,
            until: None,
        }
    }

    /// A granted consent, with the duration bound the consumer admits.
    pub const fn granted(kind: ConsentKind, bound: Option<u64>) -> Self {
        Self {
            kind,
            state: ConsentState::Granted,
            bound,
            until: None,
        }
    }

    /// Granted, **with a date** beyond which it no longer holds.
    ///
    /// ⛔ `until` existed and **nobody read it**; `Expired` existed and **nobody set it**. The
    /// consent announced an expiry it did not apply — the fault of `Agreement`, on a consent
    /// (A179). It is now **computed**, never written.
    ///
    /// ⛔ A doc line for `is_granted()` — removed in A179 — stayed stuck above this one and
    /// described a method that no longer exists. *A doc that survives its subject is read as its
    /// subject.*
    pub const fn granted_until(kind: ConsentKind, bound: Option<u64>, until: Timestamp) -> Self {
        Self {
            kind,
            state: ConsentState::Granted,
            bound,
            until: Some(until),
        }
    }

    /// The state **at an instant**: `Expired` once the date has passed — never written, always
    /// deduced.
    pub const fn state_at(&self, now: Timestamp) -> ConsentState {
        match (self.state, self.until) {
            (ConsentState::Granted, Some(until)) if now.raw() >= until.raw() => {
                ConsentState::Expired
            }
            (state, _) => state,
        }
    }

    /// True if the consent is granted **at this instant**. There is no form without an instant:
    /// *an expiry one writes without ever reading is a promise made in time's name* (A179). No
    /// clock in this crate: `now` always comes from the consumer.
    pub const fn is_granted_at(&self, now: Timestamp) -> bool {
        matches!(self.state_at(now), ConsentState::Granted)
    }
}

/// A look took place.
///
/// **This token has no public constructor.** The only way to obtain one is [`Observant::notice`] —
/// and a decision is not an observant.
///
/// It attests **that a look took place**, not that it was kept: an observant at
/// [`Retention::None`] produces one, and so does an in-process observant. *A guard forbidding more
/// than its motive requires ends up lifted wholesale, motive included.*
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Noticed {
    _prive: (),
}

/// The one who looks, without taking part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Observant {
    level: ObservationLevel,
    retention: Retention,
    granted_by: Authority,
}

impl Observant {
    /// An observant that keeps nothing. Requires no consent — but a **ticket**, consumed here,
    /// saying how far it looks and who allowed it (A178).
    ///
    /// *The ticket says how far one looks; the consent says what one keeps.* Two guards, two
    /// motives, two places — and the corollary of A57 holds: looking without keeping asks nobody's
    /// permission.
    pub const fn ephemeral(ticket: ObserveTicket) -> Self {
        Self {
            level: ticket.level(),
            retention: Retention::None,
            granted_by: ticket.granted_by(),
        }
    }

    /// An observant that keeps, under a bounded consent.
    pub fn retaining(
        ticket: ObserveTicket,
        consent: &Consent,
        duration: u64,
        now: Timestamp,
    ) -> Result<Self, Refusal> {
        Ok(Self {
            level: ticket.level(),
            retention: Retention::bounded(consent, duration, now)?,
            granted_by: ticket.granted_by(),
        })
    }

    /// What it looks at.
    pub const fn level(&self) -> ObservationLevel {
        self.level
    }

    /// What it keeps.
    pub const fn retention(&self) -> Retention {
        self.retention
    }

    /// Who granted it this look.
    pub const fn granted_by(&self) -> Authority {
        self.granted_by
    }

    /// Attests that a look took place.
    ///
    /// This is the **only** source of a [`Noticed`], and therefore the only route to a
    /// recipient.
    pub const fn notice(&self) -> Noticed {
        Noticed { _prive: () }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lasting_retention_requires_granted_consent() {
        let never = Consent::never_asked(ConsentKind::Observation);
        assert!(Retention::bounded(&never, 10, Timestamp::from_raw(0)).is_err());

        let refused = Consent {
            kind: ConsentKind::Observation,
            state: ConsentState::Declined,
            bound: Some(100),
            until: None,
        };
        assert!(Retention::bounded(&refused, 10, Timestamp::from_raw(0)).is_err());
    }

    #[test]
    fn lasting_retention_does_not_exceed_the_consent_bound() {
        let c = Consent::granted(ConsentKind::Observation, Some(30));
        assert!(Retention::bounded(&c, 30, Timestamp::from_raw(0)).is_ok());
        let e = Retention::bounded(&c, 31, Timestamp::from_raw(0)).unwrap_err();
        assert!(matches!(e.cause, Cause::BoundExceeded), "{e}");
    }

    #[test]
    fn consent_without_a_bound_allows_no_lasting_retention() {
        // An unlimited lasting retention is inexpressible: without a bound, no duration.
        let c = Consent::granted(ConsentKind::Observation, None);
        assert!(Retention::bounded(&c, 1, Timestamp::from_raw(0)).is_err());
    }

    #[test]
    fn another_consent_is_not_the_one_to_observe() {
        let c = Consent::granted(ConsentKind::Publish, Some(100));
        assert!(Retention::bounded(&c, 10, Timestamp::from_raw(0)).is_err());
    }

    #[test]
    fn an_observant_without_retention_requires_nothing() {
        let o = Observant::ephemeral(Authority::InProcess.observe(ObservationLevel::Preparation));
        assert_eq!(o.retention(), Retention::None);
        let _ = o.notice(); // and it does produce a token
    }

    #[test]
    fn the_notice_attests_the_look_not_its_keeping() {
        // Both regimes produce one: the one that keeps and the one that keeps nothing.
        let ephemeral =
            Observant::ephemeral(Authority::InProcess.observe(ObservationLevel::Shadow));
        let c = Consent::granted(ConsentKind::Observation, Some(50));
        let lasting = Observant::retaining(
            Authority::InProcess.observe(ObservationLevel::Preparation),
            &c,
            10,
            Timestamp::from_raw(0),
        )
        .unwrap();
        let _a = ephemeral.notice();
        let _b = lasting.notice();
    }

    #[test]
    fn the_observant_level_is_the_ticket_level() {
        // ⛳ Played on BOTH levels: an observant always yielding the same one would pass otherwise.
        for level in [ObservationLevel::Preparation, ObservationLevel::Shadow] {
            let o = Observant::ephemeral(Authority::LocalHost.observe(level));
            assert_eq!(o.level(), level);
        }
    }

    #[test]
    fn the_observant_keeps_who_allowed_it() {
        // ⛳ ALL THREE authorities, the remote one included: the look is always issued, and the
        //    ticket says where it comes from.
        for a in [
            Authority::RemoteCore,
            Authority::LocalHost,
            Authority::InProcess,
        ] {
            let o = Observant::ephemeral(a.observe(ObservationLevel::Preparation));
            assert_eq!(o.granted_by(), a);
        }
    }

    #[test]
    fn a_dated_consent_holds_before_and_not_after() {
        // ⛳ BOTH sides of the date (A164): a consent always true or always false would pass only
        //    one of them.
        let c = Consent::granted_until(ConsentKind::Publish, None, Timestamp::from_raw(100));
        assert!(c.is_granted_at(Timestamp::from_raw(99)));
        assert!(!c.is_granted_at(Timestamp::from_raw(100)));
        assert_eq!(c.state_at(Timestamp::from_raw(100)), ConsentState::Expired);
        assert_eq!(c.state_at(Timestamp::from_raw(99)), ConsentState::Granted);
        // and without a date, it never expires on its own
        let undated = Consent::granted(ConsentKind::Publish, None);
        assert!(undated.is_granted_at(Timestamp::from_raw(u64::MAX)));
    }

    #[test]
    fn the_four_states_are_distinct() {
        assert_ne!(ConsentState::Declined, ConsentState::NeverAsked);
        assert_ne!(ConsentState::Expired, ConsentState::Declined);
    }
}
