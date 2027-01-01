//! What the consumer fills in — and the purge, which must be **tried**.
//!
//! The core knows no store. These traits say what it expects of the consumer's own, and nothing
//! more. None requires `Send + Sync`: the core is inert and synchronous, it has no reason to impose
//! auto-traits on substrates that do not want them.
//!
//! **And for anyone looking here for the protocol's purge: there is none.** It defines the verb,
//! delivers the trial, and executes nothing beyond its frontier. *One can only oblige and check.*

use crate::entry::Entry;
use crate::space::Space;

/// The mesh of a purge — **opaque, declared by the consumer**.
///
/// A space, a client, a participant: the protocol presumes nothing about a mesh it cannot know.
/// Purging space by space would force a multi-space consumer to enumerate them all, and nothing
/// would guarantee it had them all.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PurgeKey(pub String);

/// Where the bytes land.
///
/// The journal **yields** the entry to persist; this trait is what receives it. The error is the
/// consumer's own, not a [`crate::Refusal`]: *write errors must not be mixed with refusals of
/// protocole.*
///
/// **No multi-entry atomicity is required.** Writing happens entry by entry; a partial write is a
/// nameable state, and the chain makes it detectable on replay.
/// ⚠️ **A store is PER SPACE, and nothing in this trait says so — hence it is written here.**
///
/// `append` receives **no space**; `entries` takes one; and [`Entry`] carries none — its fields are
/// `id`, `rank`, `prev_digest`, `author`, `confirmed_by`, `provenance`, `seed`, `body`. The space
/// belongs to the [`Journal`](crate::Journal), not to what it yields.
///
/// ⟹ A store wishing to file **by** space has **no way of knowing which**: the key comes from the
/// consumer, who knows under which space it writes. This is an **obligation**, not a defect —
/// nothing yields a wrong answer — but it was **unwritten** (A134, D14).
///
/// > A trait that requires on one side what it does not supply on the other leaves the consumer to
/// > invent the missing half.
///
pub trait Store<P> {
    /// The substrate's error.
    type Error;

    /// Persists an entry.
    fn append(&mut self, entry: &Entry<P>) -> Result<(), Self::Error>;

    /// Rereads a space's entries, in order.
    fn entries(&self, space: &Space) -> Result<Vec<Entry<P>>, Self::Error>;
}

/// What knows how to erase itself.
///
/// The protocol **obliges and checks**; beyond its frontier, it does not execute. It must be said
/// that way: a reader believing the purge global would be misled by our silence.
pub trait Purgeable {
    /// The foundation's own error.
    type Error;

    /// Erases everything belonging to this key.
    fn purge(&mut self, key: &PurgeKey) -> Result<(), Self::Error>;
}

/// What a store must be able to do for its purge to be **triable**.
///
/// The crate cannot guess how a substrate files its things. So it asks for three gestures, and
/// tries the purge with them — see [`control_arm_trial`].
pub trait PurgeSubject {
    /// The foundation's own error.
    type Error;

    /// Writes a mark under this key.
    fn write_under(&mut self, key: &PurgeKey) -> Result<(), Self::Error>;

    /// How many things remain under this key.
    fn count_under(&self, key: &PurgeKey) -> Result<usize, Self::Error>;

    /// Erases everything belonging to this key.
    fn purge(&mut self, key: &PurgeKey) -> Result<(), Self::Error>;
}

/// What a purge failed to do.
///
/// **`#[non_exhaustive]`**: a trial discovering a new way to fail must be able to name it without
/// breaking what enumerates it. *A list of faults one can no longer extend freezes the last
/// ignorance one had on the day it was written.*
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PurgeFailure {
    /// The target was not emptied.
    TargetNotEmptied {
        /// What remains although everything was to go.
        remaining: usize,
    },
    /// 🔴 The control was swept away with the target.
    ControlArmSwept {
        /// What remained before the purge.
        before: usize,
        /// What remains after.
        after: usize,
    },
    /// 🔴 The purge swept a key **neighbouring** the target — the one that has it as a prefix.
    ///
    /// This is the fault two well-separated keys **never** reveal, and it is the commonest in real
    /// life: a purge written as *"everything starting with the key"* passes the ordinary control
    /// arm and erases the client whose identifier extends the target's.
    NeighbourSwept {
        /// The neighbouring key, swept away.
        neighbour: PurgeKey,
        /// What remained before the purge.
        before: usize,
        /// What remains after.
        after: usize,
    },
    /// 🔴 The trial was asked for **without material**: nothing to write, hence nothing to purge.
    ///
    /// An empty set satisfies **every** universal claim. With zero writes, the target is empty
    /// before the purge, the controls are intact because they do not exist, and **any store
    /// passes** — including the one that erases everything.
    ///
    /// > "None" and "all" are indistinguishable on an empty set, and it is the more reassuring of
    /// > the two that wins.
    TrialWithoutMaterial,
    /// The substrate returned an error.
    BackendError(String),
}

impl core::fmt::Display for PurgeFailure {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            PurgeFailure::TargetNotEmptied { remaining } => write!(
                f,
                "the purge did not empty its target: {remaining} thing(s) remain.",
            ),
            PurgeFailure::ControlArmSwept { before, after } => write!(
                f,
                "the purge swept the control: {before} before, {after} after. \
                 It erases more than it was asked to.",
            ),
            PurgeFailure::NeighbourSwept {
                neighbour,
                before,
                after,
            } => write!(
                f,
                "the purge swept `{}`, which is not the target but starts with it: \
                 {before} before, {after} after. It erases by key prefix, and two well-separated \
                 keys would never have shown it.",
                neighbour.0,
            ),
            PurgeFailure::TrialWithoutMaterial => f.write_str(
                "trial refused: zero writes asked for. Without material the target is empty \
                 before the purge and the controls are intact because they do not exist — any \
                 store would pass, including the one that erases everything. An empty set \
                 satisfies every universal claim.",
            ),
            PurgeFailure::BackendError(e) => write!(f, "the store returned an error: {e}"),
        }
    }
}

/// **Conformity case C14** — one purge, and **two** control arms.
///
/// Sets up the target and two controls, purges one, and checks **all three**:
///
/// 1. the target is **empty**;
/// 2. the control **chosen by the consumer** is intact;
/// 3. a **neighbouring** control, whose key *starts with the target's*, is intact too.
///
/// > Without the first arm, a purge that erases everything and a purge that erases the right thing
/// > return the same silence.
///
/// ⚠️ **And without the second, the control survives for a reason nobody measures.** The consumer
/// naturally picks two well-separated keys; a purge written as *"everything starting with the key"*
/// then passes without flinching, and sweeps away in production the client whose identifier extends
/// the target's.
///
/// > **A control differing from the target by more than one thing does not say which one saved
/// > it.**
///
/// The neighbour is **derived from the target**, not asked for: the protocol cannot count on a
/// consumer to pick, against itself, the example that would show it at fault.
pub fn control_arm_trial<S>(
    subject: &mut S,
    target: &PurgeKey,
    control: &PurgeKey,
    how_many: usize,
) -> Result<(), PurgeFailure>
where
    S: PurgeSubject,
    S::Error: core::fmt::Debug,
{
    // ⛔ Refused BEFORE everything else: a trial without material proves nothing, and returns
    // green. *An empty set satisfies every universal claim* — and it is always the more reassuring
    // of the two readings that wins.
    if how_many == 0 {
        return Err(PurgeFailure::TrialWithoutMaterial);
    }

    let boom = |e: S::Error| PurgeFailure::BackendError(format!("{e:?}"));

    // The adversarial neighbour: the target's key, extended. It is never equal to the target, so
    // an exact purge cannot touch it — and a prefix purge cannot miss it.
    //
    // ⛳ The `-neighbour` suffix is written into `conformity/vectors.txt`, which three ports
    //    read: it is a CONTRACT value, not prose.
    //
    // ⛔ It was `-voisin`, and this note said it was kept for that very reason. The owner
    //    settled otherwise in A188: the ports re-copy at their next pin, and the contract
    //    speaks one language. *An arbitration is corrected by writing, never by erasing* (A183).
    let neighbour = PurgeKey(format!("{}-neighbour", target.0));

    for _ in 0..how_many {
        subject.write_under(target).map_err(boom)?;
        subject.write_under(control).map_err(boom)?;
        subject.write_under(&neighbour).map_err(boom)?;
    }
    let witness_before = subject.count_under(control).map_err(boom)?;
    let neighbour_before = subject.count_under(&neighbour).map_err(boom)?;

    subject.purge(target).map_err(boom)?;

    let rest = subject.count_under(target).map_err(boom)?;
    if rest != 0 {
        return Err(PurgeFailure::TargetNotEmptied { remaining: rest });
    }
    let witness_after = subject.count_under(control).map_err(boom)?;
    if witness_after != witness_before {
        return Err(PurgeFailure::ControlArmSwept {
            before: witness_before,
            after: witness_after,
        });
    }
    let neighbour_after = subject.count_under(&neighbour).map_err(boom)?;
    if neighbour_after != neighbour_before {
        return Err(PurgeFailure::NeighbourSwept {
            neighbour,
            before: neighbour_before,
            after: neighbour_after,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// A trial store, correct.
    #[derive(Default)]
    struct HonestStore(BTreeMap<PurgeKey, usize>);

    impl PurgeSubject for HonestStore {
        type Error = ();
        fn write_under(&mut self, k: &PurgeKey) -> Result<(), ()> {
            *self.0.entry(k.clone()).or_insert(0) += 1;
            Ok(())
        }
        fn count_under(&self, k: &PurgeKey) -> Result<usize, ()> {
            Ok(self.0.get(k).copied().unwrap_or(0))
        }
        fn purge(&mut self, k: &PurgeKey) -> Result<(), ()> {
            self.0.remove(k);
            Ok(())
        }
    }

    /// The one that erases everything — and would return the same silence without a control arm.
    #[derive(Default)]
    struct StoreErasingEverything(BTreeMap<PurgeKey, usize>);

    impl PurgeSubject for StoreErasingEverything {
        type Error = ();
        fn write_under(&mut self, k: &PurgeKey) -> Result<(), ()> {
            *self.0.entry(k.clone()).or_insert(0) += 1;
            Ok(())
        }
        fn count_under(&self, k: &PurgeKey) -> Result<usize, ()> {
            Ok(self.0.get(k).copied().unwrap_or(0))
        }
        fn purge(&mut self, _k: &PurgeKey) -> Result<(), ()> {
            self.0.clear();
            Ok(())
        }
    }

    /// 🔴 The one that erases **by key prefix** — and used to pass the ordinary control arm.
    ///
    /// It is the commonest form in real life: a `LIKE 'key%'`, a folder path, a prefix sweep. With
    /// two well-separated keys, it is **indistinguishable** from a correct purge
    /// correcte.
    #[derive(Default)]
    struct StoreErasingByKeyPrefix(BTreeMap<PurgeKey, usize>);

    impl PurgeSubject for StoreErasingByKeyPrefix {
        type Error = ();
        fn write_under(&mut self, k: &PurgeKey) -> Result<(), ()> {
            *self.0.entry(k.clone()).or_insert(0) += 1;
            Ok(())
        }
        fn count_under(&self, k: &PurgeKey) -> Result<usize, ()> {
            Ok(self.0.get(k).copied().unwrap_or(0))
        }
        fn purge(&mut self, k: &PurgeKey) -> Result<(), ()> {
            self.0.retain(|autre, _| !autre.0.starts_with(&k.0));
            Ok(())
        }
    }

    /// The one that erases nothing.
    #[derive(Default)]
    struct StoreErasingNothing(BTreeMap<PurgeKey, usize>);

    impl PurgeSubject for StoreErasingNothing {
        type Error = ();
        fn write_under(&mut self, k: &PurgeKey) -> Result<(), ()> {
            *self.0.entry(k.clone()).or_insert(0) += 1;
            Ok(())
        }
        fn count_under(&self, k: &PurgeKey) -> Result<usize, ()> {
            Ok(self.0.get(k).copied().unwrap_or(0))
        }
        fn purge(&mut self, _k: &PurgeKey) -> Result<(), ()> {
            Ok(())
        }
    }

    fn keys() -> (PurgeKey, PurgeKey) {
        (
            PurgeKey("the-one-that-goes".into()),
            PurgeKey("the-one-that-stays".into()),
        )
    }

    #[test]
    fn a_correct_purge_passes() {
        let (c, t) = keys();
        let mut m = HonestStore::default();
        control_arm_trial(&mut m, &c, &t, 3).unwrap();
    }

    #[test]
    fn a_purge_that_erases_nothing_is_caught() {
        let (c, t) = keys();
        let mut m = StoreErasingNothing::default();
        let e = control_arm_trial(&mut m, &c, &t, 3).unwrap_err();
        assert!(
            matches!(e, PurgeFailure::TargetNotEmptied { remaining: 3 }),
            "{e}"
        );
    }

    #[test]
    fn a_purge_that_erases_everything_is_caught_by_the_control_arm() {
        // Without the second arm, this store would pass: its target is indeed empty.
        // That is exactly the silence the control arm tells apart.
        let (c, t) = keys();
        let mut m = StoreErasingEverything::default();
        let e = control_arm_trial(&mut m, &c, &t, 3).unwrap_err();
        assert!(
            matches!(
                e,
                PurgeFailure::ControlArmSwept {
                    before: 3,
                    after: 0
                }
            ),
            "le témoin doit être vu emporté : {e}"
        );
    }

    #[test]
    fn a_purge_by_key_prefix_is_caught_by_the_second_arm() {
        // With two well-separated keys, this store is INDISTINGUISHABLE from a correct purge:
        // its target is empty, and `the-one-that-stays` does not start with `the-one-that-goes`.
        // Only the derived neighbour unmasks it.
        let (c, t) = keys();
        let mut m = StoreErasingByKeyPrefix::default();
        let e = control_arm_trial(&mut m, &c, &t, 3).unwrap_err();
        assert!(
            matches!(
                e,
                PurgeFailure::NeighbourSwept {
                    before: 3,
                    after: 0,
                    ..
                }
            ),
            "the neighbour must be seen swept away: {e}"
        );
    }

    #[test]
    fn the_plain_control_arm_would_not_have_seen_it() {
        // The proof that the second arm is not decorative: on this store, the target is empty AND
        // the consumer's control is intact. The first two checks pass.
        let (c, t) = keys();
        let mut m = StoreErasingByKeyPrefix::default();
        for _ in 0..3 {
            m.write_under(&c).unwrap();
            m.write_under(&t).unwrap();
        }
        let witness_before = m.count_under(&t).unwrap();
        m.purge(&c).unwrap();
        assert_eq!(m.count_under(&c).unwrap(), 0, "the target is indeed empty");
        assert_eq!(
            m.count_under(&t).unwrap(),
            witness_before,
            "and the consumer's control is intact - the silence is the same"
        );
    }

    #[test]
    fn the_derived_neighbour_is_never_the_target() {
        // An EXACT purge cannot touch it: that is what makes the second arm legitimate.
        let (c, t) = keys();
        let mut m = HonestStore::default();
        control_arm_trial(&mut m, &c, &t, 2).expect("an exact purge leaves the neighbour");
    }

    #[test]
    fn a_trial_without_matter_is_refused() {
        // Without this refusal, the store that erases EVERYTHING passes: target empty before the
        // purge, controls intact because non-existent. The worst store and the best return the same
        // green.
        let (c, t) = keys();
        for r in [
            control_arm_trial(&mut StoreErasingEverything::default(), &c, &t, 0),
            control_arm_trial(&mut StoreErasingNothing::default(), &c, &t, 0),
            control_arm_trial(&mut HonestStore::default(), &c, &t, 0),
        ] {
            assert_eq!(
                r.unwrap_err(),
                PurgeFailure::TrialWithoutMaterial,
                "no store must be able to pass without material"
            );
        }
    }

    #[test]
    fn a_single_write_is_enough_to_make_it_bite() {
        // The bound is at zero, no higher: minimal material must still be a trial.
        let (c, t) = keys();
        control_arm_trial(&mut HonestStore::default(), &c, &t, 1)
            .expect("an honest store passes with a single write");
        assert!(matches!(
            control_arm_trial(&mut StoreErasingEverything::default(), &c, &t, 1),
            Err(PurgeFailure::ControlArmSwept { .. })
        ));
    }

    #[test]
    fn the_message_says_what_was_missing() {
        let e = PurgeFailure::ControlArmSwept {
            before: 5,
            after: 0,
        };
        let said = e.to_string();
        assert!(said.contains("control"), "{said}");
        assert!(said.contains("more than it was asked to"), "{said}");

        let e = PurgeFailure::NeighbourSwept {
            neighbour: PurgeKey("client-4-neighbour".into()),
            before: 3,
            after: 0,
        };
        let said = e.to_string();
        assert!(said.contains("client-4-neighbour"), "{said}");
        assert!(said.contains("starts with it"), "{said}");
        assert!(
            said.contains("two well-separated keys would never have shown it"),
            "the message must say WHY it went unseen: {said}"
        );

        let said = PurgeFailure::TrialWithoutMaterial.to_string();
        assert!(said.contains("zero writes"), "{said}");
        assert!(
            said.contains("including the one that erases everything"),
            "the message must name what would pass: {said}"
        );
    }
}
