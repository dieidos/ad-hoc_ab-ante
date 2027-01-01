//! The public surface that nothing tried.
//!
//! ⛔ **Twenty-six public items out of a hundred and seventy-five were touched by no trial**
//! (A166). They were *named* by the specification — the surface guard required it — and *never
//! played*.
//!
//!     An item named but never played gives the consumer a sentence where it needs a gesture. The
//!     specification says what it should do; only a trial says what it does.
//!
//! ⛳ These trials do not look for edge cases: they **exercise the ordinary gesture** of each item,
//! so that a port has an executable example of every one.

use ad_hoc_ab_ante_core::{
    Actor, AsChainBytes, Authority, BoundedDuration, Consent, ConsentKind, Criterion, Digest,
    EntryId, Enumerable, Journal, Observant, ObservationLevel, ObserveTicket, PurgeKey, Purgeable,
    Rank, Resolution, Retention, Seed, Space, Timestamp, Waypoint,
};

// ── The journal lays down waypoints, and knows how to come back to one ────────

#[test]
fn a_waypoint_keeps_its_name_and_its_rank() {
    let mut j: Journal<String> = Journal::new(Space::parse("test.waypoints"));
    let start = j.waypoint("depart");

    // ⛳ The TYPE is named here on purpose: it is what a port must declare, and the only way a
    //    trial has of saying that it exists.
    let start: Waypoint = start;
    assert_eq!(start.name, "depart");
    assert_eq!(start.at, Rank(0));
    assert_eq!(j.waypoints().len(), 1);
    assert_eq!(j.waypoints()[0].name, "depart");
}

#[test]
fn waypoints_accumulate_in_the_order_they_are_set() {
    let mut j: Journal<String> = Journal::new(Space::parse("test.waypoints"));
    j.waypoint("one");
    j.waypoint("two");

    let names: Vec<&str> = j.waypoints().iter().map(|w| w.name.as_str()).collect();
    assert_eq!(names, vec!["one", "two"]);
}

// ── What enters the chain ─────────────────────────────────────────────────────

#[test]
fn a_text_gives_the_chain_the_bytes_of_its_content() {
    // ⛳ The two supplied implementations — `String` and `&str` — must return THE SAME thing, or a
    //    port choosing one would get a digest different from the other's.
    let owns = String::from("the same content");
    let borrowed: &str = "the same content";

    assert_eq!(owns.chain_bytes().as_ref(), borrowed.chain_bytes().as_ref());
    assert_eq!(owns.chain_bytes().as_ref(), "the same content".as_bytes());
}

// ── The measure: its maximum, its parts, and what it refuses ──────────────────

// ── The authority: fresh or stale ─────────────────────────────────────────────

#[test]
fn a_resolution_says_whether_it_is_fresh() {
    assert!(Resolution::fresh().is_fresh());
    assert!(!Resolution::stale().is_fresh());
}

// ── The observant: what it looks at, and the only route to a recipient ────────

#[test]
fn an_observant_says_its_level_and_delivers_a_notice() {
    let o = Observant::ephemeral(Authority::InProcess.observe(ObservationLevel::Shadow));
    assert_eq!(o.level(), ObservationLevel::Shadow);

    // ⛳ `notice()` is the ONLY source of a `Noticed`: one cannot make one otherwise.
    let _constat = o.notice();
}

// ── The consent: given, or not ────────────────────────────────────────────────

#[test]
fn a_consent_says_whether_it_is_granted() {
    let never = Consent::never_asked(ConsentKind::Observation);
    assert!(!never.is_granted_at(Timestamp::from_raw(0)));

    let given = Consent::granted(ConsentKind::Observation, Some(3));
    assert!(given.is_granted_at(Timestamp::from_raw(0)));
}

// ── What a foundation must know how to do ─────────────────────────────────────

#[derive(Default)]
struct TrialSubstrate {
    range: Vec<String>,
}

impl Purgeable for TrialSubstrate {
    type Error = String;

    fn purge(&mut self, key: &PurgeKey) -> Result<(), String> {
        self.range.retain(|x| x != &key.0);
        Ok(())
    }
}

#[test]
fn a_store_erases_what_belongs_to_a_key_and_leaves_the_rest() {
    let mut store = TrialSubstrate {
        range: vec!["a".into(), "b".into()],
    };
    store.purge(&PurgeKey("a".into())).unwrap();
    assert_eq!(store.range, vec!["b".to_string()]);
}

// ── A criterion is enumerable, and that is all the protocol requires of it ────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TrialCriterion {
    Accuracy,
    Deadline,
}

impl Enumerable for TrialCriterion {
    fn all() -> &'static [Self] {
        &[TrialCriterion::Accuracy, TrialCriterion::Deadline]
    }
}

impl Criterion for TrialCriterion {}

#[test]
fn a_criterion_enumerates_its_values() {
    // ⛳ `Criterion` adds NOTHING to `Enumerable`: it is a marker of intent. The trial says so, or
    //    a port would believe it must implement a method that does not exist.
    assert_eq!(<TrialCriterion as Enumerable>::all().len(), 2);
    let _: &dyn Fn() = &|| {};
    fn exige_un_critere<C: Criterion>() -> usize {
        C::all().len()
    }
    assert_eq!(exige_un_critere::<TrialCriterion>(), 2);
}

#[test]
fn a_seed_carries_the_number_it_is_given() {
    assert_eq!(Seed(7).0, 7);
    assert_eq!(Actor("who".into()).0, "who");
}

// ── The digest lends its bytes without copying them ───────────────────────────

#[test]
fn the_root_digest_lends_thirty_two_bytes_all_zero() {
    let bytes: &[u8; 32] = Digest::ROOT.bytes();

    // ⛔ The root is the ONLY digest a port can make without hashing anything: it is the starting
    //    point of every chain verification.
    assert_eq!(bytes.len(), 32);
    assert!(bytes.iter().all(|o| *o == 0));
    assert_eq!(Digest::ROOT.hex().len(), 64);
}

// ── A retained duration, checked against the consent's bound ──────────────────

#[test]
fn a_bounded_duration_yields_the_value_the_consent_admits() {
    // ⛳ The consent carries the bound; the duration confronts it and exists only if it passes.
    let consent = Consent::granted(ConsentKind::Observation, Some(30));
    let retained = Retention::bounded(&consent, 10, Timestamp::from_raw(0))
        .expect("10 holds under a bound of 30");
    let d: BoundedDuration = match retained {
        Retention::For(d) => d,
        // ⛳ `bounded` never returns `None`: it is `Retention::None` that says "we keep nothing",
        //    and one does not obtain it by asking to keep.
        Retention::None => panic!("an admitted duration must give a retention carrying it"),
    };
    assert_eq!(d.value(), 10);
}

#[test]
fn a_refusal_names_the_attempted_gesture_not_only_the_object() {
    // ⛔ It is the requirement this whole repository applies to its guards, and the crate applies
    //    it to itself: `gesture` carries the gesture, not the thing. *Naming the object without
    //    naming the fault leaves one searching the whole object.*
    let never = Consent::never_asked(ConsentKind::Publish);
    let mut j: Journal<String> = Journal::new(Space::parse("test.refusals"));
    let ticket = ad_hoc_ab_ante_core::Authority::InProcess
        .ticket(&Resolution::fresh())
        .expect("in process, the authority is at hand");
    let e = j.record(
        ticket,
        Actor("who".into()),
        None,
        ad_hoc_ab_ante_core::Provenance::ByHand,
        Seed(1),
        "a sentence".to_string(),
    );

    let refusal = ad_hoc_ab_ante_core::Crystallization::from(
        &never,
        &e,
        "",
        Space::parse("test.refusals"),
        Timestamp::from_raw(0),
    )
    .expect_err("without a consent to publish, the crystallization refuses");
    assert_eq!(refusal.gesture, "Crystallization::from");
}

// ── The look ticket, seen from outside ────────────────────────────────────────

#[test]
fn an_observe_ticket_carries_its_level_and_who_minted_it() {
    // ⛳ Played on BOTH levels and the THREE authorities (A164): a ticket always returning the same
    //    thing would pass a single combination.
    for a in [
        Authority::RemoteCore,
        Authority::LocalHost,
        Authority::InProcess,
    ] {
        for level in [ObservationLevel::Preparation, ObservationLevel::Shadow] {
            let ticket: ObserveTicket = a.observe(level);
            assert_eq!(ticket.level(), level);
            assert_eq!(ticket.granted_by(), a);
            // and it is ALWAYS issued — even remote: looking is a read (A178)
            let o = Observant::ephemeral(ticket);
            assert_eq!(o.level(), level);
            assert_eq!(o.granted_by(), a);
        }
    }
}

// ── An entry's identifier: what a port keeps to designate it ──────────────────

#[test]
fn two_entries_have_two_ids_and_the_hexadecimal_digest_says_so() {
    let mut j: Journal<String> = Journal::new(Space::parse("test.identifiers"));
    let ticket = || Authority::InProcess.ticket(&Resolution::fresh()).unwrap();
    let a = j.record(
        ticket(),
        Actor("who".into()),
        None,
        ad_hoc_ab_ante_core::Provenance::ByHand,
        Seed(1),
        "a".into(),
    );
    let b = j.record(
        ticket(),
        Actor("who".into()),
        None,
        ad_hoc_ab_ante_core::Provenance::ByHand,
        Seed(2),
        "b".into(),
    );
    let ia: EntryId = a.id;
    let ib: EntryId = b.id;
    assert_ne!(ia, ib);
    // ⛳ `hex()` is what a port writes in its own surveys: 32 characters, never the bytes.
    assert_eq!(ia.hex().len(), 32);
    assert_ne!(ia.hex(), ib.hex());
}
