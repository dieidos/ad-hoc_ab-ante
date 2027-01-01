//! The fold, and the key.
//!
//! The journal knows nothing of `P`. **Whoever knows how to fold knows how to name**: the same trait
//! carries the fold and the key, because it is the one carrying the payload's semantics.
//!
//! Without the fold, derived state was an uncheckable promise. Without the key, concurrency was
//! undetectable — and disagreement, which is the heart of this protocol, could never have
//! occurred.

use crate::chain::AsChainBytes;
use crate::entry::{Body, Entry};
use crate::journal::Journal;

/// What the consumer supplies so the journal can fold and name.
pub trait Reducer<P> {
    /// The state derived by replay.
    type State;
    /// What names the object a payload aims at.
    type Key: Eq + Clone;

    /// The state before any entry.
    fn initial(&self) -> Self::State;

    /// Folds a contribution into the state.
    ///
    /// Called only on **uncompensated** contributions: replay skips what was undone, without the
    /// consumer having to deal with it.
    fn fold(&self, state: &mut Self::State, entry: &Entry<P>, payload: &P);

    /// What this payload names.
    fn key(&self, payload: &P) -> Self::Key;

    /// What a **sentence returned from the collective** names, if the consumer can reread it.
    ///
    /// Yields `None` when the sentence attaches to nothing known — which is a normal case, not an
    /// error: the collective also carries other products' statements.
    ///
    /// *The core does not know how to put a payload into words, so it does not know how to reread
    /// them either. What it cannot know, it asks for.*
    fn key_said(&self, said: &str) -> Option<Self::Key>;
}

impl<P: AsChainBytes + Clone> Journal<P> {
    /// The state derived by replay.
    ///
    /// Replay **skips compensated entries** and ignores the compensations themselves: they say
    /// what no longer is, not what is.
    pub fn standing<R: Reducer<P>>(&self, r: &R) -> R::State {
        let mut state = r.initial();
        for e in self.entries() {
            if let Body::Said(p) = &e.body {
                if !self.is_compensated(e.rank) {
                    r.fold(&mut state, e, p);
                }
            }
        }
        state
    }
}

/// The sentence that will cross towards the collective.
///
/// The core invents **no phrasing**: it will be read aloud, and it must respect the consumer's
/// screen laws. Serialising the payload would have broken the frontier test — a client ignorant of
/// the convention must still read sentences, not a structure.
///
/// *What the core cannot know, it asks for.*
pub trait Utterance<P> {
    /// Says this payload, in one sentence.
    fn say(&self, payload: &P) -> String;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authority::{Authority, Resolution};
    use crate::entry::{Actor, Provenance, Rank, Seed};
    use crate::space::Space;

    /// A trial fold: it concatenates the words, and names by the first character.
    struct Concatenated;

    impl Reducer<String> for Concatenated {
        type State = String;
        type Key = char;
        fn initial(&self) -> String {
            String::new()
        }
        fn fold(&self, state: &mut String, _e: &Entry<String>, p: &String) {
            state.push_str(p);
        }
        fn key(&self, p: &String) -> char {
            p.chars().next().unwrap_or('?')
        }
        fn key_said(&self, said: &str) -> Option<char> {
            said.chars().next()
        }
    }

    fn ticket() -> crate::authority::WriteTicket {
        Authority::InProcess.ticket(&Resolution::fresh()).unwrap()
    }

    fn journal() -> Journal<String> {
        Journal::new(Space::parse("test.thing"))
    }

    #[test]
    fn state_is_derived_by_replay() {
        let mut j = journal();
        for m in ["a", "b", "c"] {
            j.record(
                ticket(),
                Actor("moi".into()),
                None,
                Provenance::ByHand,
                Seed(1),
                m.into(),
            );
        }
        assert_eq!(j.standing(&Concatenated), "abc");
    }

    #[test]
    fn replay_skips_what_was_undone() {
        let mut j = journal();
        for m in ["a", "b", "c"] {
            j.record(
                ticket(),
                Actor("moi".into()),
                None,
                Provenance::ByHand,
                Seed(1),
                m.into(),
            );
        }
        j.undo_one(ticket(), Actor("moi".into()), Seed(9), Rank(1))
            .unwrap();
        assert_eq!(
            j.standing(&Concatenated),
            "ac",
            "the undone entry no longer counts"
        );
        assert_eq!(j.entries().len(), 4, "but it is still there");
    }

    #[test]
    fn a_compensation_does_not_fold_itself() {
        let mut j = journal();
        j.record(
            ticket(),
            Actor("moi".into()),
            None,
            Provenance::ByHand,
            Seed(1),
            "a".into(),
        );
        j.undo(ticket(), Actor("moi".into()), Seed(2)).unwrap();
        assert_eq!(
            j.standing(&Concatenated),
            "",
            "a compensation says what no longer is"
        );
    }

    #[test]
    fn replay_is_a_pure_function_of_the_journal() {
        let mut j = journal();
        for m in ["x", "y"] {
            j.record(
                ticket(),
                Actor("moi".into()),
                None,
                Provenance::ByHand,
                Seed(1),
                m.into(),
            );
        }
        assert_eq!(j.standing(&Concatenated), j.standing(&Concatenated));
    }
}
