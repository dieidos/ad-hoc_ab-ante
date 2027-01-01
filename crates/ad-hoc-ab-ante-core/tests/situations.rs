//! The situations the protocol must hold, end to end.
//!
//! ⚠️ **Every scenario is named by the SITUATION, never by the consumer that meets it.** A public
//! repository containing a directory named after a client **names that client**. These four
//! situations are protocol facts; that one product or another meets them is no business of this
//! repository.

use ad_hoc_ab_ante_core::{
    control_arm_trial, reconcile, Actor, Audience, Authority, Contribution, Entry, Enumerable,
    Evidence, Expected, Expiry, Handling, Journal, Lapse, Observant, ObservationLevel, Provenance,
    PurgeKey, PurgeSubject, Reason, Recipient, Reducer, Resolution, RoleName, Seed, Space,
    Statement, Timestamp, WriteTicket,
};

// ─────────────────────────────────────────────────────────────────────────────
// Common tooling
// ─────────────────────────────────────────────────────────────────────────────

struct ByFirstWord;

impl Reducer<String> for ByFirstWord {
    type State = Vec<String>;
    type Key = String;
    fn initial(&self) -> Vec<String> {
        Vec::new()
    }
    fn fold(&self, s: &mut Vec<String>, _e: &Entry<String>, p: &String) {
        s.push(p.clone());
    }
    fn key(&self, p: &String) -> String {
        p.split_whitespace().next().unwrap_or("").to_string()
    }
    fn key_said(&self, said: &str) -> Option<String> {
        said.split_whitespace().next().map(str::to_string)
    }
}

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

fn ticket(a: Authority, r: Resolution) -> Result<WriteTicket, ad_hoc_ab_ante_core::Refusal> {
    a.ticket(&r)
}

// ─────────────────────────────────────────────────────────────────────────────

/// **Situation: the authority is local, and the network does not exist.**
///
/// Writing must pass — not by a derogation to the freeze, but because the authority is **attached**,
/// it is simply local. And under a stale remote authority, the same write must be refused, naming
/// the failure.
#[test]
fn situation_local_authority_without_network() {
    let mut j: Journal<String> = Journal::new(Space::parse("test.trace"));

    // No server: the authority is in the process.
    let t = ticket(Authority::InProcess, Resolution::stale()).expect("en processus, jointe");
    j.record(
        t,
        Actor("one-person".into()),
        None,
        Provenance::ByHand,
        Seed(1),
        "a gesture".into(),
    );

    // A sequencer on the local network, with no outgoing call.
    let t = ticket(Authority::LocalHost, Resolution::stale()).expect("local host, attached");
    j.record(
        t,
        Actor("another".into()),
        None,
        Provenance::ByHand,
        Seed(2),
        "un autre".into(),
    );

    assert_eq!(j.standing(&ByFirstWord).len(), 2);

    // And the freeze holds, where it must hold.
    let refusal = ticket(Authority::RemoteCore, Resolution::stale()).unwrap_err();
    assert!(refusal.to_string().contains("stale"), "{refusal}");
}

/// **Situation: I come back after an absence, and somebody spoke meanwhile.**
///
/// The disagreement must come out entire, and nothing must settle it.
#[test]
fn situation_return_after_absence() {
    let mut j: Journal<String> = Journal::new(Space::parse("test.trace"));
    let t = ticket(Authority::InProcess, Resolution::fresh()).unwrap();
    j.record(
        t,
        Actor("moi".into()),
        None,
        Provenance::ByHand,
        Seed(1),
        "vanne ouverte".into(),
    );

    let returned = [Statement {
        author: Actor("quelqu-un-d-autre".into()),
        said: "vanne fermée".into(),
        space: Space::parse("test.trace"),
    }];

    let disagreements = reconcile(&j, &returned, &ByFirstWord);
    assert_eq!(disagreements.len(), 1, "one disagreement, entire");

    let d = &disagreements[0];
    assert_eq!(d.mine.author, Actor("moi".into()));
    assert_eq!(d.theirs.said, "vanne fermée");
    // Both versions are readable. That is all one can do with them:
    // there exists no method to resolve it.
}

/// **Situation: soliciting whoever knows how, without naming whom.**
///
/// The solicitation must keep its reason, its expected reply and its expiry — and it must not be
/// able to be born of anything other than a look.
#[test]
fn situation_solicitation_by_role() {
    let observant =
        Observant::ephemeral(Authority::InProcess.observe(ObservationLevel::Preparation));

    let audience: Audience<Awaited> = Audience::addressed(
        observant.notice(),
        Recipient::Role(RoleName("qui-tient-les-vannes".into())),
        Expiry {
            deadline: Timestamp::from_raw(500),
            lapse: Lapse::Escalate,
        },
        Reason("le groupe ne sait pas trancher, et tu tiens les vannes".into()),
        Awaited::Opinion,
    );

    let c = Contribution::new(
        audience,
        Evidence::none(),
        Handling {
            side_by_side: true,
            ..Default::default()
        },
    );

    match &c.audience {
        Audience::Addressed {
            recipient,
            expiry,
            reason,
            expected,
            ..
        } => {
            assert!(matches!(recipient, Recipient::Role(_)), "nobody is named");
            assert!(!reason.0.is_empty(), "a solicitation always says why");
            assert_eq!(*expected, Awaited::Opinion);
            assert!(!expiry.lapsed(Timestamp::from_raw(499)));
            assert!(expiry.lapsed(Timestamp::from_raw(500)));
        }
        Audience::Broadcast => panic!("it had to be addressed"),
    }
    assert!(
        c.evidence.is_empty(),
        "no evidence supplied - but the place exists"
    );
}

/// **Situation: purging a participant spread across several filings.**
///
/// The mesh is not the space: it is a key the consumer declares. And the purge must be tried with
/// its control arm, or erasing everything and erasing the right thing return the same silence.
#[test]
fn situation_purge_across_several_stores() {
    use std::collections::BTreeMap;

    /// Three distinct filings, like a foundation holding several stores.
    #[derive(Default)]
    struct ThreeStores {
        a: BTreeMap<PurgeKey, usize>,
        b: BTreeMap<PurgeKey, usize>,
        c: BTreeMap<PurgeKey, usize>,
    }

    impl PurgeSubject for ThreeStores {
        type Error = ();
        fn write_under(&mut self, k: &PurgeKey) -> Result<(), ()> {
            for m in [&mut self.a, &mut self.b, &mut self.c] {
                *m.entry(k.clone()).or_insert(0) += 1;
            }
            Ok(())
        }
        fn count_under(&self, k: &PurgeKey) -> Result<usize, ()> {
            Ok([&self.a, &self.b, &self.c]
                .iter()
                .map(|m| m.get(k).copied().unwrap_or(0))
                .sum())
        }
        fn purge(&mut self, k: &PurgeKey) -> Result<(), ()> {
            for m in [&mut self.a, &mut self.b, &mut self.c] {
                m.remove(k);
            }
            Ok(())
        }
    }

    let mut store = ThreeStores::default();
    control_arm_trial(
        &mut store,
        &PurgeKey("the-one-that-goes".into()),
        &PurgeKey("the-one-that-stays".into()),
        4,
    )
    .expect("a purge covering its three filings passes, witness intact");

    /// The same foundation, but forgetting one filing — the commonest defect.
    #[derive(Default)]
    struct ForgetsOneStore {
        a: BTreeMap<PurgeKey, usize>,
        oublie: BTreeMap<PurgeKey, usize>,
    }

    impl PurgeSubject for ForgetsOneStore {
        type Error = ();
        fn write_under(&mut self, k: &PurgeKey) -> Result<(), ()> {
            *self.a.entry(k.clone()).or_insert(0) += 1;
            *self.oublie.entry(k.clone()).or_insert(0) += 1;
            Ok(())
        }
        fn count_under(&self, k: &PurgeKey) -> Result<usize, ()> {
            Ok(self.a.get(k).copied().unwrap_or(0) + self.oublie.get(k).copied().unwrap_or(0))
        }
        fn purge(&mut self, k: &PurgeKey) -> Result<(), ()> {
            self.a.remove(k); // et l'autre rest
            Ok(())
        }
    }

    let mut distracted = ForgetsOneStore::default();
    let e = control_arm_trial(
        &mut distracted,
        &PurgeKey("the-one-that-goes".into()),
        &PurgeKey("the-one-that-stays".into()),
        4,
    )
    .unwrap_err();
    assert!(e.to_string().contains("did not empty its target"), "{e}");
}
