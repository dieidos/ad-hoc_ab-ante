//! The ordered journal.
//!
//! **One journal per space.** The rank is trivially monotonic there, purging by space is
//! immediate, and reconciliation compares only comparable things.
//!
//! **The journal is pure and in memory.** [`Journal::record`] *yields* the entry to persist;
//! [`Journal::restore`] receives what the consumer reread. The core never calls anything.
//!
//! What the journal *contains* — [`Entry`], its identifier, its rank, its provenance — is described
//! in [`crate::entry`]: the form on one side, the mechanism on the other.

use std::collections::BTreeSet;

use crate::authority::WriteTicket;
use crate::chain::{digest_of, AsChainBytes, Digest};
use crate::entry::{Actor, Body, Entry, EntryId, Provenance, Rank, Seed};
use crate::error::{Cause, Refusal};
use crate::space::Space;

/// A named point on the trajectory, and the rank one returns to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Waypoint {
    /// The name the consumer gave.
    pub name: String,
    /// The rank reached when it was set.
    pub at: Rank,
}

/// The journal of **one** space.
#[derive(Debug, Clone)]
pub struct Journal<P> {
    space: Space,
    entries: Vec<Entry<P>>,
    waypoints: Vec<Waypoint>,
    compensated: BTreeSet<u64>,
}

impl<P: AsChainBytes + Clone> Journal<P> {
    /// Opens an empty journal for a space.
    pub fn new(space: Space) -> Self {
        Self {
            space,
            entries: Vec::new(),
            waypoints: Vec::new(),
            compensated: BTreeSet::new(),
        }
    }

    /// This journal's space.
    pub fn space(&self) -> &Space {
        &self.space
    }

    /// The ordered sequence of entries.
    pub fn entries(&self) -> &[Entry<P>] {
        &self.entries
    }

    /// The digest of the last entry — the one the next will carry.
    pub fn head(&self) -> Digest {
        self.entries.last().map_or(Digest::ROOT, |e| {
            digest_of(
                &self.space.as_text(),
                e.rank.0,
                &e.prev_digest,
                &e.author.0,
                e.confirmed_by.as_ref().map(|a| a.0.as_str()),
                e.provenance as u8,
                e.seed.0,
                &e.body,
            )
        })
    }

    /// True if the entry at this rank has been compensated.
    pub fn is_compensated(&self, r: Rank) -> bool {
        self.compensated.contains(&r.0)
    }

    /// Writes a contribution, and **returns the entry to persist**.
    ///
    /// The ticket is **consumed**: one ticket, one entry. The journal writes nowhere — the consumer
    /// decides where the bytes land.
    pub fn record(
        &mut self,
        _ticket: WriteTicket,
        author: Actor,
        confirmed_by: Option<Actor>,
        provenance: Provenance,
        seed: Seed,
        payload: P,
    ) -> Entry<P> {
        self.push(author, confirmed_by, provenance, seed, Body::Said(payload))
    }

    /// Undoes the last uncompensated entry, **by adding a compensation**.
    pub fn undo(
        &mut self,
        ticket: WriteTicket,
        author: Actor,
        seed: Seed,
    ) -> Result<Entry<P>, Refusal> {
        let target = self
            .entries
            .iter()
            .rev()
            .find(|e| matches!(e.body, Body::Said(_)) && !self.compensated.contains(&e.rank.0))
            .map(|e| e.rank);
        match target {
            Some(r) => self.undo_one(ticket, author, seed, r),
            None => Err(Refusal::new("undo", Cause::UnknownRank(0))),
        }
    }

    /// Undoes **one** named entry, by adding a compensation.
    ///
    /// Without this gesture, correcting an old entry would require undoing everything after it —
    /// and
    /// one gives up correcting.
    pub fn undo_one(
        &mut self,
        _ticket: WriteTicket,
        author: Actor,
        seed: Seed,
        rank: Rank,
    ) -> Result<Entry<P>, Refusal> {
        let exists = self
            .entries
            .iter()
            .any(|e| e.rank == rank && matches!(e.body, Body::Said(_)));
        if !exists {
            return Err(Refusal::new("undo_one", Cause::UnknownRank(rank.0)));
        }
        if self.compensated.contains(&rank.0) {
            return Err(Refusal::new("undo_one", Cause::AlreadyCompensated(rank.0)));
        }
        let e = self.push(author, None, Provenance::ByHand, seed, Body::Undone(rank));
        self.compensated.insert(rank.0);
        Ok(e)
    }

    /// Sets a named point at the current position.
    pub fn waypoint(&mut self, name: impl Into<String>) -> Waypoint {
        let w = Waypoint {
            name: name.into(),
            at: Rank(self.entries.len() as u64),
        };
        self.waypoints.push(w.clone());
        w
    }

    /// The named points laid down so far.
    pub fn waypoints(&self) -> &[Waypoint] {
        &self.waypoints
    }

    /// The entries up to a named point — **a read, never a truncation**.
    ///
    /// Returning to a point removes nothing: the history stays whole, and it is the read that
    /// stops earlier.
    pub fn rewind_to(&self, w: &Waypoint) -> &[Entry<P>] {
        let n = (w.at.0 as usize).min(self.entries.len());
        &self.entries[..n]
    }

    /// The entries laid down as hypotheses and not yet confirmed.
    pub fn pending(&self) -> Vec<&Entry<P>> {
        self.entries
            .iter()
            .filter(|e| {
                e.provenance == Provenance::Hypothesis && !self.compensated.contains(&e.rank.0)
            })
            .collect()
    }

    /// Receives entries reread by the consumer.
    ///
    /// The journal rereads nothing itself: it knows no store.
    pub fn restore(space: Space, entries: Vec<Entry<P>>) -> Self {
        let compensated = entries
            .iter()
            .filter_map(|e| match &e.body {
                Body::Undone(r) => Some(r.0),
                Body::Said(_) => None,
            })
            .collect();
        Self {
            space,
            entries,
            waypoints: Vec::new(),
            compensated,
        }
    }

    fn push(
        &mut self,
        author: Actor,
        confirmed_by: Option<Actor>,
        provenance: Provenance,
        seed: Seed,
        body: Body<P>,
    ) -> Entry<P> {
        let rank = Rank(self.entries.len() as u64);
        let prev = self.head();
        let d = digest_of(
            &self.space.as_text(),
            rank.0,
            &prev,
            &author.0,
            confirmed_by.as_ref().map(|a| a.0.as_str()),
            provenance as u8,
            seed.0,
            &body,
        );
        let mut id = [0u8; 16];
        id.copy_from_slice(&d.bytes()[..16]);
        let e = Entry {
            id: EntryId(id),
            rank,
            prev_digest: prev,
            author,
            confirmed_by,
            provenance,
            seed,
            body,
        };
        self.entries.push(e.clone());
        e
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authority::{Authority, Resolution};

    fn ticket() -> WriteTicket {
        Authority::InProcess.ticket(&Resolution::fresh()).unwrap()
    }

    fn journal() -> Journal<String> {
        Journal::new(Space::parse("test.thing"))
    }

    #[test]
    fn rank_starts_at_zero_and_advances_by_one() {
        let mut j = journal();
        let a = j.record(
            ticket(),
            Actor("moi".into()),
            None,
            Provenance::ByHand,
            Seed(1),
            "a".into(),
        );
        let b = j.record(
            ticket(),
            Actor("moi".into()),
            None,
            Provenance::ByHand,
            Seed(1),
            "b".into(),
        );
        assert_eq!(a.rank, Rank(0));
        assert_eq!(b.rank, Rank(1));
    }

    #[test]
    fn every_entry_carries_the_predecessor_digest() {
        let mut j = journal();
        let a = j.record(
            ticket(),
            Actor("moi".into()),
            None,
            Provenance::ByHand,
            Seed(1),
            "a".into(),
        );
        assert_eq!(a.prev_digest, Digest::ROOT);
        let b = j.record(
            ticket(),
            Actor("moi".into()),
            None,
            Provenance::ByHand,
            Seed(1),
            "b".into(),
        );
        assert_ne!(b.prev_digest, Digest::ROOT);
    }

    #[test]
    fn undoing_adds_an_entry_and_removes_nothing() {
        let mut j = journal();
        j.record(
            ticket(),
            Actor("moi".into()),
            None,
            Provenance::ByHand,
            Seed(1),
            "a".into(),
        );
        assert_eq!(j.entries().len(), 1);
        j.undo(ticket(), Actor("moi".into()), Seed(2)).unwrap();
        assert_eq!(j.entries().len(), 2, "one entry more, not one entry less");
        assert!(j.is_compensated(Rank(0)));
    }

    #[test]
    fn the_same_entry_is_not_undone_twice() {
        let mut j = journal();
        j.record(
            ticket(),
            Actor("moi".into()),
            None,
            Provenance::ByHand,
            Seed(1),
            "a".into(),
        );
        j.undo_one(ticket(), Actor("moi".into()), Seed(2), Rank(0))
            .unwrap();
        let e = j
            .undo_one(ticket(), Actor("moi".into()), Seed(3), Rank(0))
            .unwrap_err();
        assert!(matches!(e.cause, Cause::AlreadyCompensated(0)), "{e}");
    }

    #[test]
    fn undoing_an_older_entry_does_not_undo_the_later_ones() {
        let mut j = journal();
        j.record(
            ticket(),
            Actor("moi".into()),
            None,
            Provenance::ByHand,
            Seed(1),
            "a".into(),
        );
        j.record(
            ticket(),
            Actor("moi".into()),
            None,
            Provenance::ByHand,
            Seed(1),
            "b".into(),
        );
        j.record(
            ticket(),
            Actor("moi".into()),
            None,
            Provenance::ByHand,
            Seed(1),
            "c".into(),
        );
        j.undo_one(ticket(), Actor("moi".into()), Seed(9), Rank(1))
            .unwrap();
        assert!(j.is_compensated(Rank(1)));
        assert!(!j.is_compensated(Rank(0)));
        assert!(!j.is_compensated(Rank(2)));
    }

    #[test]
    fn an_unknown_rank_is_refused_by_naming_it() {
        let mut j = journal();
        let e = j
            .undo_one(ticket(), Actor("moi".into()), Seed(1), Rank(7))
            .unwrap_err();
        assert!(e.to_string().contains('7'), "{e}");
    }

    #[test]
    fn a_named_waypoint_replays_without_removing_anything() {
        let mut j = journal();
        j.record(
            ticket(),
            Actor("moi".into()),
            None,
            Provenance::ByHand,
            Seed(1),
            "a".into(),
        );
        let w = j.waypoint("avant-b");
        j.record(
            ticket(),
            Actor("moi".into()),
            None,
            Provenance::ByHand,
            Seed(1),
            "b".into(),
        );
        assert_eq!(j.rewind_to(&w).len(), 1);
        assert_eq!(j.entries().len(), 2, "revenir ne retire rien");
    }

    #[test]
    fn hypotheses_await_their_confirmation() {
        let mut j = journal();
        j.record(
            ticket(),
            Actor("moi".into()),
            None,
            Provenance::Hypothesis,
            Seed(1),
            "peut-être".into(),
        );
        j.record(
            ticket(),
            Actor("moi".into()),
            None,
            Provenance::ByHand,
            Seed(1),
            "sûr".into(),
        );
        assert_eq!(j.pending().len(), 1);
    }

    #[test]
    fn the_confirmer_is_distinct_from_the_author() {
        let mut j = journal();
        let e = j.record(
            ticket(),
            Actor("who-produces".into()),
            Some(Actor("who-settles".into())),
            Provenance::ByHand,
            Seed(1),
            "x".into(),
        );
        assert_ne!(Some(&e.author), e.confirmed_by.as_ref());
    }

    #[test]
    fn restoring_recovers_the_compensations() {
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
        let reread = Journal::restore(j.space().clone(), j.entries().to_vec());
        assert!(
            reread.is_compensated(Rank(0)),
            "a compensation reread stays a compensation"
        );
    }
}
