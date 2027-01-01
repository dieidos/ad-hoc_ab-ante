//! A222 — every limit the specification announces is the one applied: held at its value, refused one step beyond.

mod common;

use std::collections::BTreeSet;

use ad_hoc_ab_ante_core::Timestamp;
use ad_hoc_ab_ante_zone::{
    Act, Agreement, Closed, Door, Gesture, Guest, Hand, Reads, Seat, SignedGesture, Zone,
    ZoneRefusal, ACTS_FOR_MAX, ADDRESS_MAX, AGREEMENT_MAX, FAILURES_MAX, GESTURES_MAX,
    GESTURES_OF_KEY_MAX, GESTURE_MAX, MEETING_SPEC, PLACES_MAX, RENEWAL_MAX, REVISIONS_MAX,
    WAITING_MAX, ZONE_SPEC,
};
use common::{accept, admit, draw, exchange, hand, invitation, terms, yes, T0};

fn at(s: u64) -> Timestamp {
    Timestamp::from_raw(T0 + s)
}

fn written(change: impl Fn(&mut Agreement)) -> Result<String, ZoneRefusal> {
    let mut t = terms();
    change(&mut t);
    t.to_wire()
}

#[test]
fn a222_the_limits_of_an_agreement() {
    let renewal = |n| move |t: &mut Agreement| t.renewal = n;
    assert!(written(renewal(RENEWAL_MAX)).is_ok());
    assert_eq!(
        written(renewal(RENEWAL_MAX + 1)),
        Err(ZoneRefusal::Malformed("renewal"))
    );
    let places = |n| move |t: &mut Agreement| t.members[3].places = n;
    assert!(written(places(PLACES_MAX)).is_ok());
    assert_eq!(
        written(places(PLACES_MAX + 1)),
        Err(ZoneRefusal::Malformed("places"))
    );
    // The size is looked at before anything is read.
    let long = |n: usize| Agreement::from_wire(&" ".repeat(n));
    assert_eq!(long(AGREEMENT_MAX), Err(ZoneRefusal::Malformed("wire")));
    assert_eq!(long(AGREEMENT_MAX + 1), Err(ZoneRefusal::Malformed("size")));
    assert!(terms()
        .to_wire()
        .unwrap()
        .starts_with(&format!(r#"{{"spec":"{ZONE_SPEC}""#)));
    // A later arrival that sees from an instant sees more when the instant is earlier.
    let mut since = terms();
    since.reads = Reads::Since(at(5));
    let mut earlier = since.clone();
    earlier.reads = Reads::Since(at(4));
    assert!(earlier.widens(&since).contains(&"reads"));
    assert!(!since.widens(&earlier).contains(&"reads"));
}

#[test]
fn a222_the_limits_of_a_gesture() {
    let t = terms();
    let says = |n: usize| {
        let act = Act::Accept {
            exchange: exchange(12),
            role: "guest".into(),
            nature: ad_hoc_ab_ante_zone::Nature::Person,
            acts_for: Some("a".repeat(n)),
            until: at(1),
        };
        hand(2).sign(&t, act, at(0)).map(|_| ())
    };
    assert_eq!(says(ACTS_FOR_MAX), Ok(()));
    assert_eq!(says(ACTS_FOR_MAX + 1), Err(ZoneRefusal::Malformed("for")));
    let goes = |n: usize| {
        let address = format!("{:a<n$}", "https://two.example/");
        hand(3)
            .sign(&t, Act::TakeOver { address }, at(0))
            .map(|_| ())
    };
    assert_eq!(goes(ADDRESS_MAX), Ok(()));
    assert_eq!(
        goes(ADDRESS_MAX + 1),
        Err(ZoneRefusal::Malformed("address"))
    );
    let long = |n: usize| SignedGesture::from_wire(&" ".repeat(n));
    assert_eq!(long(GESTURE_MAX), Err(ZoneRefusal::Malformed("wire")));
    assert_eq!(long(GESTURE_MAX + 1), Err(ZoneRefusal::Malformed("size")));
    // What a gesture says is read, and what names it changes with any of it.
    let signed = hand(2).sign(&t, Act::Decline, at(0)).unwrap();
    let mut other: Gesture = signed.gesture().clone();
    assert_eq!(other.fingerprint(), signed.gesture().fingerprint());
    other.number += 1;
    assert_ne!(other.fingerprint(), signed.gesture().fingerprint());
}

#[test]
fn a222_the_limits_of_a_door() {
    let i = invitation();
    let text = i.to_wire().unwrap();
    assert!(text.starts_with(&format!(r#"{{"spec":"{MEETING_SPEC}""#)));
    let none = BTreeSet::new();
    let own = accept(&mut hand(1), i.terms().unwrap(), "host", 11, 0);
    let open = || Door::open(i.clone(), &none, [11; 32], own.clone()).unwrap();
    let mut n = 20;
    let mut come = |d: &mut Door| -> (Hand, Guest, Result<_, ZoneRefusal>) {
        n += 1;
        let (g, first) =
            Guest::arrive(&i, &none, hand(n), [n; 32], [n; 32], yes(), at(1), draw(n)).unwrap();
        let answer = d.arrive(&hand(1), &first, [n; 32], at(2), draw(n));
        (hand(n), g, answer)
    };
    let mut d = open();
    for _ in 0..WAITING_MAX {
        assert!(come(&mut d).2.is_ok());
    }
    assert_eq!(come(&mut d).2.unwrap_err(), ZoneRefusal::SessionFull);

    let mut d = open();
    for _ in 0..FAILURES_MAX {
        let (who, mut g, answer) = come(&mut d);
        let ad_hoc_ab_ante_zone::HostNext::Answer { envelope, .. } = answer.unwrap() else {
            panic!("the second step")
        };
        let next = g.receive(&envelope, &none, at(3), draw(1)).unwrap();
        let ad_hoc_ab_ante_zone::GuestNext::Spend { envelope, .. } = next else {
            panic!("the third step")
        };
        d.receive(&hand(1), &envelope, at(3), draw(2)).unwrap();
        assert!(d.confirm(&who.public(), false).is_err());
    }
    assert_eq!(come(&mut d).2.unwrap_err(), ZoneRefusal::InvitationEnded);
}

#[test]
fn a222_the_limits_of_what_a_device_holds() {
    let t = terms();
    let (mut h, mut g) = (hand(1), hand(2));
    let mut zone = Zone::new(t.clone(), h.public()).unwrap();
    let ag = accept(&mut g, &t, "guest", 12, 0);
    for s in [
        accept(&mut h, &t, "host", 11, 0),
        admit(&mut h, &t, &ag, 0),
        ag,
    ] {
        zone.receive(s, at(0)).unwrap();
    }
    // One key, up to its room: the last places are for leaving and closing.
    let mut taken = 2;
    while zone
        .receive(h.sign(&t, Act::Propose, at(1)).unwrap(), at(1))
        .is_ok()
    {
        taken += 1;
    }
    for _ in 0..20 {
        let less = Act::Withdraw { rights: vec![] };
        taken += usize::from(
            zone.receive(h.sign(&t, less, at(1)).unwrap(), at(1))
                .is_ok(),
        );
    }
    assert_eq!(taken, GESTURES_OF_KEY_MAX);
    assert!(zone.gestures().count() < GESTURES_MAX);
    let gone: Vec<Seat> = zone.members().into_iter().filter(|s| s.left).collect();
    assert_eq!(gone.len(), 1);
    assert_eq!(zone.closed(at(1)), Some(Closed::Role));

    // Revisions a member speaks for, up to the most a device holds.
    let mut zone = Zone::new(t.clone(), g.public()).unwrap();
    let mut n = t.clone();
    n.follows = Some(t.fingerprint().unwrap());
    let mut held = 1;
    for revision in 2..=(REVISIONS_MAX as u64 + 1) {
        n.revision = revision;
        // Two members share the proposals: one alone has not the room.
        let hand = if revision % 2 == 0 { &mut g } else { &mut h };
        let says = hand.sign(&n, Act::Propose, at(1)).unwrap();
        zone.receive(says, at(1)).unwrap();
        held += usize::from(zone.learn(n.clone()).is_ok());
    }
    assert_eq!(held, REVISIONS_MAX);
    assert_eq!(zone.revisions().count(), REVISIONS_MAX);
}
