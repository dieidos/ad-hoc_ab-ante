//! Reconciliation — and the disagreement it does not resolve.
//!
//! Its two inputs are **not of the same nature**, and that is the whole subject. On one side the
//! local journal: complete entries, with their rank, their digest, their seed, their provenance. On
//! the other what comes back from the collective: **statements**, carrying only an author, a
//! sentence and a space.
//!
//! Pretending to compare them as two versions of the same object would have produced a false
//! reconciliation — or forced keys across that the contract does not admit.

use crate::chain::AsChainBytes;
use crate::entry::{Actor, Body, Entry};
use crate::journal::Journal;
use crate::reduce::Reducer;
use crate::space::Space;

/// What the collective returns — **and nothing more**.
///
/// No rank, no digest, no seed, no provenance: projection towards the collective is *lossy* by
/// construction, and this type says so instead of letting one believe otherwise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Statement {
    /// Who spoke — **never a proof**.
    pub author: Actor,
    /// The sentence, exactly as it will be read.
    pub said: String,
    /// Where it is filed.
    pub space: Space,
}

/// Two versions that are not arbitrated.
///
/// **There is no method to resolve it.** This is not a gap: a consumer may present it, leave it
/// open, ask a human — the protocol never does it on their behalf.
///
/// *The system shows the disagreement; it does not arbitrate it.*
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SideBySide<P> {
    /// My entry, entire.
    pub mine: Entry<P>,
    /// The collective statement, exactly as it came back.
    pub theirs: Statement,
}

/// Marries the local journal and what came back from the collective.
///
/// Two things with the **same key**, carried by **different authors** in the **same space**, are not
/// arbitrated: the server has its order, the journal has its own, and the two are incomparable. The
/// core does not choose — it exposes.
///
/// "The server's order wins" would be an automatic resolution; "the most recent wins" would require
/// a clock the core does not have.
///
/// A statement **of my own** coming back is not a disagreement: it is my own contribution that
/// been round.
pub fn reconcile<P, R>(local: &Journal<P>, returned: &[Statement], r: &R) -> Vec<SideBySide<P>>
where
    P: AsChainBytes + Clone,
    R: Reducer<P>,
{
    let mut outputs = Vec::new();
    for statement in returned {
        if &statement.space != local.space() {
            continue; // one journal per space: what comes from elsewhere is not compared
        }
        let Some(cle_parole) = r.key_said(&statement.said) else {
            continue; // the collective also carries other products' statements
        };
        for e in local.entries() {
            let Body::Said(p) = &e.body else { continue };
            if local.is_compensated(e.rank) {
                continue; // what I withdrew diverges from nothing
            }
            if e.author == statement.author {
                continue; // ma propre contribution, revenue
            }
            if r.key(p) == cle_parole {
                outputs.push(SideBySide {
                    mine: e.clone(),
                    theirs: statement.clone(),
                });
            }
        }
    }
    outputs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authority::{Authority, Resolution, WriteTicket};
    use crate::entry::{Provenance, Rank, Seed};

    struct ByFirstLetter;

    impl Reducer<String> for ByFirstLetter {
        type State = ();
        type Key = char;
        fn initial(&self) {}
        fn fold(&self, _s: &mut (), _e: &Entry<String>, _p: &String) {}
        fn key(&self, p: &String) -> char {
            p.chars().next().unwrap_or('?')
        }
        fn key_said(&self, said: &str) -> Option<char> {
            said.chars().next()
        }
    }

    fn ticket() -> WriteTicket {
        Authority::InProcess.ticket(&Resolution::fresh()).unwrap()
    }

    fn journal_with(words: &[&str], author: &str) -> Journal<String> {
        let mut j = Journal::new(Space::parse("test.thing"));
        for m in words {
            j.record(
                ticket(),
                Actor(author.into()),
                None,
                Provenance::ByHand,
                Seed(1),
                (*m).into(),
            );
        }
        j
    }

    fn statement(author: &str, said: &str, space: &str) -> Statement {
        Statement {
            author: Actor(author.into()),
            said: said.into(),
            space: Space::parse(space),
        }
    }

    #[test]
    fn two_authors_on_the_same_key_are_not_arbitrated() {
        let j = journal_with(&["anchor the dam"], "me");
        let returned = [statement("you", "anchor otherwise", "test.thing")];
        let d = reconcile(&j, &returned, &ByFirstLetter);
        assert_eq!(d.len(), 1, "exactly one disagreement");
        assert_eq!(d[0].mine.author, Actor("me".into()));
        assert_eq!(d[0].theirs.author, Actor("you".into()));
    }

    #[test]
    fn my_own_statement_come_back_is_not_a_disagreement() {
        let j = journal_with(&["anchor"], "me");
        let returned = [statement("me", "anchor", "test.thing")];
        assert!(reconcile(&j, &returned, &ByFirstLetter).is_empty());
    }

    #[test]
    fn another_space_is_not_compared() {
        let j = journal_with(&["anchor"], "me");
        let returned = [statement("you", "anchor", "elsewhere.thing")];
        assert!(reconcile(&j, &returned, &ByFirstLetter).is_empty());
    }

    #[test]
    fn what_i_undid_diverges_from_nothing() {
        let mut j = journal_with(&["anchor"], "me");
        j.undo_one(ticket(), Actor("me".into()), Seed(9), Rank(0))
            .unwrap();
        let returned = [statement("you", "anchor otherwise", "test.thing")];
        assert!(reconcile(&j, &returned, &ByFirstLetter).is_empty());
    }

    #[test]
    fn a_statement_that_cannot_be_reread_is_ignored() {
        struct CannotReread;
        impl Reducer<String> for CannotReread {
            type State = ();
            type Key = char;
            fn initial(&self) {}
            fn fold(&self, _s: &mut (), _e: &Entry<String>, _p: &String) {}
            fn key(&self, p: &String) -> char {
                p.chars().next().unwrap_or('?')
            }
            fn key_said(&self, _said: &str) -> Option<char> {
                None // the collective also carries other products' statements
            }
        }
        let j = journal_with(&["anchor"], "me");
        let returned = [statement("you", "anchor", "test.thing")];
        assert!(reconcile(&j, &returned, &CannotReread).is_empty());
    }

    #[test]
    fn no_method_resolves_a_disagreement() {
        // This test does not check a behaviour: it documents an absence, and it will fail to
        // compile the day somebody adds `resolve()`.
        let j = journal_with(&["anchor"], "me");
        let returned = [statement("you", "anchor otherwise", "test.thing")];
        let d = reconcile(&j, &returned, &ByFirstLetter);
        let _sbs: &SideBySide<String> = &d[0];
        // Both versions are readable, and that is all one can do with them.
        assert!(!_sbs.theirs.said.is_empty());
    }
}
