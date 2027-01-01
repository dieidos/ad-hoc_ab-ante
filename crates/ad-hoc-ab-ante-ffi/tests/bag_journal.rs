//! **The bag journal, held by the same files as every other target.**
//!
//! The widened surface (`BagJournal`, the consent, the envelope on the wire) is not checked against
//! itself: `conformity/vectors.txt` names the trajectory, the compensation, the refusals;
//! `conformity/envelope-vectors.txt` names the wire bytes. A drift on this target turns them red as
//! on any other — *three independent claims do not make one shared claim* (A87).

use ad_hoc_ab_ante_ffi::*;

const VECTORS: &str = include_str!("../../../conformity/vectors.txt");
const ENVELOPE_VECTORS: &str = include_str!("../../../conformity/envelope-vectors.txt");

fn field<'a>(file: &'a str, key: &str) -> &'a str {
    file.lines()
        .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
        .unwrap_or_else(|| panic!("`{key}` is missing from the conformity file"))
        .trim_end()
}

fn journal(authority: AuthorityKind, fresh: bool) -> BagJournal {
    BagJournal::new(field(VECTORS, "input.space").to_string(), authority, fresh)
        .expect("an ordinary space opens")
}

/// The same three words as every target — `input.seeds` carries one seed per word.
fn record_golden(j: &BagJournal) -> Vec<BagEntry> {
    field(VECTORS, "input.seeds")
        .split(',')
        .zip(field(VECTORS, "input.words").split(','))
        .map(|(s, w)| {
            j.record(
                field(VECTORS, "input.author").to_string(),
                None,
                ProvenanceKind::ByHand,
                s.parse().unwrap(),
                w.to_string(),
            )
            .expect("in process, a write is at hand")
        })
        .collect()
}

#[test]
fn the_bag_journal_replays_the_shared_trajectory() {
    let j = journal(AuthorityKind::InProcess, true);
    let entries = record_golden(&j);
    let ids: Vec<String> = entries.iter().map(|e| e.id.clone()).collect();
    assert_eq!(
        ids,
        field(VECTORS, "trajectory.ids")
            .split(',')
            .collect::<Vec<_>>()
    );
    assert_eq!(j.head(), field(VECTORS, "trajectory.head"));
    assert_eq!(j.verify(), None, "chain.intact=yes");
}

#[test]
fn the_compensation_matches_the_vector() {
    let j = journal(AuthorityKind::InProcess, true);
    record_golden(&j);
    // `undo` compensates the last entry; the compensation itself lands at `compensation.rank`.
    let comp = j
        .undo(field(VECTORS, "input.author").to_string(), 2000)
        .expect("the last entry undoes");
    assert_eq!(comp.rank.to_string(), field(VECTORS, "compensation.rank"));
    assert!(comp.said.is_none() && comp.undone.is_some());
    assert!(j.is_compensated(comp.undone.unwrap()));
    assert_eq!(
        j.entries().len().to_string(),
        field(VECTORS, "compensation.entries_after"),
        "a compensation is one entry more, never one less"
    );
    // The witness arm: the entry NEIGHBOURING the compensation still says its word
    // (`compensation.neighbour_crosses=one`) — a port that recorded nothing would hold `crosses=no`
    // and this arm would prove nothing.
    assert_eq!(
        j.entries()[0].said.as_deref(),
        Some(field(VECTORS, "compensation.neighbour_crosses"))
    );
}

#[test]
fn a_stale_resolution_refuses_with_the_canonical_sentence() {
    let j = journal(AuthorityKind::RemoteCore, false);
    let err = j
        .record(
            "witness".into(),
            None,
            ProvenanceKind::ByHand,
            1,
            "one".into(),
        )
        .expect_err("a stale read under a remote authority refuses to write");
    assert_eq!(
        err.to_string(),
        field(VECTORS, "refusal.remote_stale_authority"),
        "the refusal crosses word for word — the vector holds it"
    );
}

#[test]
fn the_protocol_space_is_refused_at_open() {
    match BagJournal::new(
        "ab-ante.rule:pending".into(),
        AuthorityKind::InProcess,
        true,
    ) {
        Err(BagError::ReservedSpace { space }) => assert_eq!(space, "ab-ante.rule:pending"),
        _ => panic!("a protocol space does not open an ordinary journal"),
    }
}

#[test]
fn the_journal_restores_and_verifies_from_what_was_read_back() {
    let j = journal(AuthorityKind::InProcess, true);
    let entries = record_golden(&j);
    let reread = BagJournal::restore(
        field(VECTORS, "input.space").to_string(),
        entries,
        AuthorityKind::InProcess,
        true,
    )
    .expect("what was written rereads");
    assert_eq!(reread.head(), j.head());
    assert_eq!(reread.verify(), None);
    // A dropped entry breaks the chain where the vector says it must — rank 1 onward.
    let mut cut = reread.entries();
    cut.remove(0);
    let broken = BagJournal::restore(
        field(VECTORS, "input.space").to_string(),
        cut,
        AuthorityKind::InProcess,
        true,
    )
    .expect("restore does not audit; verify does");
    assert_eq!(
        broken.verify(),
        Some(1),
        "removal is observed at the first rank whose predecessor is gone"
    );
}

#[test]
fn the_consent_states_match_the_core_at_an_instant() {
    let never = consent_never_asked(ConsentAbout::Publish);
    assert_eq!(consent_state_at(never, 0), ConsentStanding::NeverAsked);
    assert!(!consent_is_granted_at(never, 0));
    let until: BagConsent = consent_granted(ConsentAbout::Observation, Some(30), Some(100));
    assert!(consent_is_granted_at(until, 99));
    assert_eq!(consent_state_at(until, 100), ConsentStanding::Expired);
    let unbounded = consent_granted(ConsentAbout::BeSolicited, None, None);
    assert!(consent_is_granted_at(unbounded, u64::MAX));
}

#[test]
fn the_envelope_roundtrips_through_the_shared_vector() {
    let wire = field(ENVELOPE_VECTORS, "envelope.wire");
    let e: WireEnvelope = envelope_from_wire(wire.to_string()).expect("the vector's wire reads");
    assert_eq!(e.person.as_deref(), Some("p-1"));
    assert_eq!(e.role, None);
    assert_eq!(
        e.deadline.to_string(),
        field(ENVELOPE_VECTORS, "envelope.deadline")
    );
    assert_eq!(e.lapse, field(ENVELOPE_VECTORS, "envelope.lapse"));
    assert_eq!(e.sender, field(ENVELOPE_VECTORS, "envelope.sender"));
    assert_eq!(e.ephemeral, field(ENVELOPE_VECTORS, "envelope.ephemeral"));
    assert_eq!(e.nonce, field(ENVELOPE_VECTORS, "envelope.nonce"));
    assert_eq!(e.signature, field(ENVELOPE_VECTORS, "envelope.signature"));
    // And the same bytes go back — `envelope.wire` is what every implementation must yield.
    assert_eq!(
        envelope_to_wire(e).expect("a read envelope writes back"),
        wire,
        "the wire is the vector's, byte for byte"
    );
}

#[test]
fn an_envelope_missing_a_field_is_refused() {
    let wire = field(ENVELOPE_VECTORS, "envelope.wire");
    let without = wire.replacen(
        &format!(
            "\"nonce\":\"{}\",",
            field(ENVELOPE_VECTORS, "envelope.nonce")
        ),
        "",
        1,
    );
    assert!(
        envelope_from_wire(without).is_err(),
        "a field less is refused"
    );
}

#[test]
fn a_solicitation_reads_or_is_not_one() {
    let matter = r#"{"id":"sol-1","recipient":{"person":"p-1"},"reason":"tu t'y connais","expiry":{"deadline":100,"lapse":"proceed"},"expected":["oui","non"]}"#;
    let s: BagSolicitation = solicitation_of(matter.to_string()).expect("a complete matter reads");
    assert_eq!(s.id, "sol-1");
    assert_eq!(
        s.recipient,
        BagRecipient::Person {
            actor: "p-1".into()
        }
    );
    assert_eq!(s.expected, vec!["oui".to_string(), "non".to_string()]);
    assert_eq!(s.lapse, BagLapse::Proceed);
    // Without the expected replies, it is not a solicitation — the TS port holds the same door.
    let without_expected = matter.replace(r#","expected":["oui","non"]"#, "");
    assert!(solicitation_of(without_expected).is_none());
    // At the deadline, the named lapse — not before.
    assert_eq!(expiry_on_lapse(100, BagLapse::Proceed, 99), None);
    assert_eq!(
        expiry_on_lapse(100, BagLapse::Proceed, 100),
        Some(BagLapse::Proceed)
    );
}

/// What a reducer folds over leaves out what was undone — the `Said` line AND its compensation,
/// as `lib/baggage.ts` does on the phone (`compensated.has(rank)`).
#[test]
fn an_undone_line_is_not_uncompensated() {
    let j = journal(AuthorityKind::InProcess, true);
    let written = record_golden(&j);
    let undone = j
        .undo_one("p".into(), 99, written[0].rank)
        .expect("the first line undoes");
    let left: Vec<u64> = j.uncompensated().iter().map(|e| e.rank).collect();
    assert!(
        !left.contains(&written[0].rank),
        "the undone line folds away"
    );
    assert!(
        !left.contains(&undone.rank),
        "a compensation is not a contribution"
    );
    assert_eq!(left.len(), written.len() - 1);
}

#[test]
fn refreshing_a_resolution_restores_writes_and_preserves_the_observer() {
    let j = journal(AuthorityKind::RemoteCore, false);
    j.set_resolution(true);
    record_golden(&j);
    let ticket: LookTicket = j.observe(ObservationKind::Shadow);
    assert_eq!(ticket.level, ObservationKind::Shadow);
    assert_eq!(ticket.granted_by, AuthorityKind::RemoteCore);
    let mark: BagWaypoint = j.waypoint("review".into());
    assert_eq!(j.waypoints(), vec![mark]);
}

#[test]
fn handling_preserves_each_instruction_across_the_boundary() {
    let carried = BagHandling {
        side_by_side: true,
        fold: false,
        rejoin: true,
    };
    let core = ad_hoc_ab_ante_core::Handling::from(carried);
    assert!(core.side_by_side && !core.fold && core.rejoin);
}
