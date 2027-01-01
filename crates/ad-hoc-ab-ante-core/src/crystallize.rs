//! The crystallization.
//!
//! The **only** place where something passes from the situated regime to the prepared one — where a
//! contribution just brought in becomes what prepares the next.
//!
//! *A two-column protocol without a named crystallization lets one build a collaboration tool, but
//! not this one.* It is the sleight of hand of the original sketch: **your piece of the drawing
//! becomes the "already there" of the next friend.**

use sha2::{Digest as _, Sha256};

use crate::entry::{Entry, EntryId, Rank};
use crate::error::{Cause, Refusal};
use crate::observation::{Consent, ConsentKind};
use crate::space::Space;
use crate::time::Timestamp;

/// The passage from situated to prepared.
///
/// It is built only through [`Crystallization::from`], which requires consent to **publish**. The
/// contribution becomes collective: that is exactly the object of this consent, and its default is
/// NO.
///
/// It carries **no content** — it is a fact, not a copy. The content stayed where it was written.
#[derive(Clone, PartialEq, Eq)]
pub struct Crystallization {
    entry: EntryId,
    rank: Rank,
    /// What the person was shown, as a fingerprint. Private, absent from every trace, never written nor sent (A221).
    shown: [u8; 32],
    space: Space,
}

/// The fingerprint stays out of every trace: a short sentence can be found again from it by trying.
impl core::fmt::Debug for Crystallization {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Crystallization")
            .field("entry", &self.entry)
            .field("rank", &self.rank)
            .field("space", &self.space)
            .finish_non_exhaustive()
    }
}

/// What a yes covers: who speaks, where it goes, and the sentence — each prefixed by its length.
fn fingerprint(author: &str, space: &str, sentence: &str) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(b"ab-ante/shown/1\n");
    for part in [author, space, sentence] {
        h.update((part.len() as u64).to_be_bytes());
        h.update(part.as_bytes());
    }
    h.finalize().into()
}

impl Crystallization {
    /// Moves a consented contribution from the situated regime to the prepared one.
    ///
    /// Refuses if the consent is not about publishing, or is not granted.
    ///
    /// ⛳ It takes **the entry**, not merely its identifier: it keeps its rank, and that is what lets
    /// it **cover the compensation** of that entry — undoing is not a publication, it is the
    /// withdrawal of the same one (A178). And it takes **the instant**: a consent may carry a date,
    /// and one never asks whether it is granted without saying when (A179).
    ///
    /// ⚠️ `shown` is **the sentence the person had under their eyes** when they said yes, byte for byte (A221). The
    /// type holds that nothing else crosses; it cannot prove that a screen really showed it: that is the consumer's
    /// promise. Nor does it hold the session: if the screen named one, the consumer checks that itself.
    pub fn from<P>(
        consent: &Consent,
        entry: &Entry<P>,
        shown: &str,
        space: Space,
        now: Timestamp,
    ) -> Result<Self, Refusal> {
        if consent.kind != ConsentKind::Publish || !consent.is_granted_at(now) {
            return Err(Refusal::new(
                "Crystallization::from",
                Cause::PublishNotConsented,
            ));
        }
        Ok(Self {
            entry: entry.id,
            rank: entry.rank,
            shown: fingerprint(&entry.author.0, &space.as_text(), shown),
            space,
        })
    }

    /// True when what is about to cross is what the person was shown: this author, towards this crystallization's
    /// space, this sentence — byte for byte (A221).
    pub fn covers(&self, author: &str, sentence: &str) -> bool {
        self.shown == fingerprint(author, &self.space.as_text(), sentence)
    }

    /// What crystallized.
    pub const fn entry(&self) -> &EntryId {
        &self.entry
    }

    /// The rank of what crystallized — the one its compensation aims at.
    pub const fn rank(&self) -> Rank {
        self.rank
    }

    /// Where.
    pub const fn space(&self) -> &Space {
        &self.space
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authority::{Authority, Resolution};
    use crate::entry::{Actor, Provenance, Seed};
    use crate::journal::Journal;
    use crate::observation::ConsentState;

    fn an_entry() -> Entry<String> {
        let mut j: Journal<String> = Journal::new(Space::parse("test.thing"));
        j.record(
            Authority::InProcess.ticket(&Resolution::fresh()).unwrap(),
            Actor("moi".into()),
            None,
            Provenance::ByHand,
            Seed(1),
            "an idea".into(),
        )
    }

    #[test]
    fn crystallizing_requires_consent_to_publish() {
        let c = Consent::granted(ConsentKind::Publish, None);
        assert!(Crystallization::from(
            &c,
            &an_entry(),
            "an idea",
            Space::parse("test.thing"),
            Timestamp::from_raw(0)
        )
        .is_ok());
    }

    #[test]
    fn without_consent_nothing_crystallizes() {
        let never = Consent::never_asked(ConsentKind::Publish);
        let e = Crystallization::from(
            &never,
            &an_entry(),
            "an idea",
            Space::parse("test.thing"),
            Timestamp::from_raw(0),
        )
        .unwrap_err();
        assert!(e.to_string().contains("Crystallization::from"), "{e}");

        let refused = Consent {
            kind: ConsentKind::Publish,
            state: ConsentState::Declined,
            bound: None,
            until: None,
        };
        assert!(Crystallization::from(
            &refused,
            &an_entry(),
            "an idea",
            Space::parse("s.x"),
            Timestamp::from_raw(0)
        )
        .is_err());
    }

    #[test]
    fn another_consent_is_not_the_one_to_publish() {
        // Consenting to be observed is not consenting to become collective.
        let c = Consent::granted(ConsentKind::Observation, Some(10));
        assert!(Crystallization::from(
            &c,
            &an_entry(),
            "an idea",
            Space::parse("s.x"),
            Timestamp::from_raw(0)
        )
        .is_err());
    }

    #[test]
    fn it_carries_no_content() {
        let c = Consent::granted(ConsentKind::Publish, None);
        let e = an_entry();
        let k = Crystallization::from(
            &c,
            &e,
            "an idea",
            Space::parse("test.thing"),
            Timestamp::from_raw(0),
        )
        .unwrap();
        // It names, it does not copy: the content stayed where it was written.
        assert_eq!(k.entry(), &e.id);
        assert_eq!(k.rank(), e.rank);
        assert_eq!(k.space(), &Space::parse("test.thing"));
    }

    #[test]
    fn it_covers_what_was_shown_and_nothing_else() {
        let c = Consent::granted(ConsentKind::Publish, None);
        let e = an_entry();
        let k = Crystallization::from(
            &c,
            &e,
            "an idea",
            Space::parse("test.thing"),
            Timestamp::from_raw(0),
        )
        .unwrap();
        assert!(k.covers("moi", "an idea"));
        assert!(!k.covers("moi", "another idea"));
        assert!(!k.covers("toi", "an idea"));
        // Lengths are absorbed: a boundary moved between two fields is another content.
        assert!(!k.covers("moia", "n idea"));
        // A trace says that something is held, never the fingerprint.
        assert!(format!("{k:?}").ends_with(".. }"), "{k:?}");
    }
}
