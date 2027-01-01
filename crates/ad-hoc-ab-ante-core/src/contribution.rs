//! The reference exchange object — **never the journal's type**.
//!
//! One consumer moves bus orders, another anticipations, a third canvas nodes. `Contribution` is
//! supplied as a **reference implementation**; a journal typed on it would not be a common
//! protocol, it would be that one consumer's protocol under another name.

use crate::handling::Handling;
use crate::solicitation::Audience;
use crate::space::Space;

/// A **finite and enumerable** list, declared by the consumer.
///
/// A bare trait would prove nothing: any type would implement it, a free string included. It is
/// `all()` that proves the list closed, and that makes the prohibition **checkable by the
/// conformity** instead of promised by prose.
pub trait Enumerable: Copy + Eq + 'static {
    /// All the values, without exception.
    fn all() -> &'static [Self]
    where
        Self: Sized;
}

/// What a solicitation expects in reply — a closed list, declared by the consumer.
///
/// A validation, an opinion, a choice among options, a document to supply. In free text, one would
/// reopen through the window what the protocol closes at the door — and an unbounded expected reply
/// turns the solicitation into an endless chore, which the expiry alone does not prevent.
pub trait Expected: Enumerable {}

/// A targeting criterion — a closed list, declared by the consumer.
///
/// **Chosen, never written.** No expression editor, anywhere.
pub trait Criterion: Enumerable {}

/// A reference — **never the document itself**.
///
/// The crate stores nothing, and carries nothing either.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proof {
    /// Where the item is to be found.
    pub space: Space,
    /// What names it over there.
    pub reference: String,
}

/// The place for evidence — **mandatory, even empty**.
///
/// A proposal without evidence is **information**, not a void: it reads "no evidence
/// supplied". An optional field would have left absence indistinct from oversight.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Evidence(pub Vec<Proof>);

impl Evidence {
    /// An empty place — one that exists, and says so.
    pub const fn none() -> Self {
        Self(Vec::new())
    }

    /// True when nothing was supplied.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// The payload's reference implementation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contribution<E: Expected> {
    /// Whom it addresses.
    pub audience: Audience<E>,
    /// Its evidence — the place always exists.
    pub evidence: Evidence,
    /// What there is to do with it. ⛔ This field carried a `Measure`, which held a numeric degree
    /// of agreement the crate did not compute. It now carries only the handling (A176).
    pub handling: Handling,
}

impl<E: Expected> Contribution<E> {
    /// Composes a contribution. The place for evidence is **required**, even when empty.
    pub fn new(audience: Audience<E>, evidence: Evidence, handling: Handling) -> Self {
        Self {
            audience,
            evidence,
            handling,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solicitation::Audience;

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

    fn handling() -> Handling {
        Handling::default()
    }

    #[test]
    fn the_expected_is_enumerable() {
        assert_eq!(Awaited::all().len(), 2);
    }

    #[test]
    fn the_place_for_evidence_exists_even_when_empty() {
        let c: Contribution<Awaited> =
            Contribution::new(Audience::Broadcast, Evidence::none(), handling());
        assert!(
            c.evidence.is_empty(),
            "empty, but present: `no evidence supplied`"
        );
    }

    #[test]
    fn a_proof_is_a_reference_never_an_attachment() {
        let p = Proof {
            space: Space::parse("lms.tient:barrage"),
            reference: "entree-7".into(),
        };
        let c: Contribution<Awaited> =
            Contribution::new(Audience::Broadcast, Evidence(vec![p]), handling());
        assert_eq!(c.evidence.0.len(), 1);
    }
}
