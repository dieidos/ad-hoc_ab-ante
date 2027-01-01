//! A222 — two devices that never met (chapter 14), and what somebody between them, or beside them, can do.

mod common;

use std::collections::BTreeSet;

use ad_hoc_ab_ante_core::Timestamp;
use ad_hoc_ab_ante_envelope::Envelope;
use ad_hoc_ab_ante_zone::{
    open_matter, seal_matter, Agreement, Door, Guest, GuestNext, Hand, HostNext, Invitation, Offer,
    Seated, Side, Yes, Zone, ZoneRefusal, HANDED_MAX, MATTER,
};
use common::{accept, draw, exchange, hand, invitation, key, terms, yes, PERIOD, T0};

fn at(s: u64) -> Timestamp {
    Timestamp::from_raw(T0 + s)
}

fn door(invitation: &Invitation) -> (Hand, Door) {
    let mut h = hand(1);
    let own = accept(&mut h, invitation.terms().unwrap(), "host", 11, 0);
    let door = Door::open(invitation.clone(), &BTreeSet::new(), [11; 32], own).unwrap();
    (h, door)
}

fn guest(invitation: &Invitation, seed: u8) -> (Guest, String) {
    let none = BTreeSet::new();
    Guest::arrive(
        invitation,
        &none,
        hand(seed),
        [seed + 10; 32],
        [seed + 20; 32],
        yes(),
        at(1),
        draw(seed + 30),
    )
    .unwrap()
}

fn envelope(next: HostNext) -> String {
    match next {
        HostNext::Answer { envelope, .. } | HostNext::Compare { envelope, .. } => envelope,
        HostNext::Confirmed { .. } => panic!("no envelope"),
    }
}

fn spend(next: GuestNext) -> String {
    match next {
        GuestNext::Spend { envelope, .. } => envelope,
        other => panic!("{other:?}"),
    }
}

/// Up to the digits: what each screen shows.
fn compared(h: &Hand, door: &mut Door, g: &mut Guest, first: &str) -> (String, String) {
    let welcome = envelope(door.arrive(h, first, [77; 32], at(2), draw(41)).unwrap());
    let reveal = spend(
        g.receive(&welcome, &BTreeSet::new(), at(3), draw(42))
            .unwrap(),
    );
    let HostNext::Compare {
        envelope, digits, ..
    } = door.receive(h, &reveal, at(4), draw(43)).unwrap()
    else {
        panic!("the digits")
    };
    let GuestNext::Compare(shown) = g
        .receive(&envelope, &BTreeSet::new(), at(5), draw(44))
        .unwrap()
    else {
        panic!("the digits")
    };
    (digits, shown)
}

fn seated() -> (Guest, Seated, Seated) {
    let invitation = invitation();
    let (mut h, mut d) = door(&invitation);
    let (mut g, first) = guest(&invitation, 2);
    let (here, there) = compared(&h, &mut d, &mut g, &first);
    assert_eq!(here, there);
    assert_eq!(here.len(), 6);
    let me = hand(2).public();
    let fifth = g.confirm(true, draw(45)).unwrap();
    d.receive(&h, &fifth, at(6), draw(46)).unwrap();
    // The guest's yes is not the host's.
    let early = d.seat(&mut h, &me, None, None, at(6), draw(47));
    assert_eq!(early.unwrap_err(), ZoneRefusal::NotConfirmed);
    d.confirm(&me, true).unwrap();
    let ticket = Some("t-1".to_string());
    let (sixth, ours) = d
        .seat(&mut h, &me, ticket.clone(), None, at(7), draw(47))
        .unwrap();
    // Asked again: the same bytes, and no second yes.
    assert_eq!(
        d.seat(&mut h, &me, ticket, None, at(8), draw(99))
            .unwrap()
            .0,
        sixth
    );
    let GuestNext::Seated(theirs) = g
        .receive(&sixth, &BTreeSet::new(), at(8), draw(48))
        .unwrap()
    else {
        panic!("a seat")
    };
    (g, ours, *theirs)
}

#[test]
fn a222_two_devices_that_never_met_end_with_the_same_zone() {
    let (g, ours, theirs) = seated();
    assert!(ours == theirs);
    assert_eq!(ours.seed, theirs.seed);
    let mut zone = Zone::new(terms(), hand(2).public()).unwrap();
    for s in [theirs.host, theirs.guest, theirs.admit] {
        zone.receive(s, at(8)).unwrap();
    }
    assert!(zone.in_force().is_some());
    // What follows takes the same road, in the same size.
    let (g, secret) = g.into_parts().unwrap();
    let text = r#"{"it":"was — said"}"#;
    let wire = seal_matter(text, Side::Host, &exchange(11), &g, at(900), draw(50)).unwrap();
    let read = open_matter(&wire, Side::Host, &[11; 32], &g.public(), at(9));
    assert_eq!(read.as_deref(), Ok(text));
    assert_eq!(**secret, [12; 32]);
}

#[test]
fn a222_every_envelope_of_a_meeting_has_one_size_and_fits_the_relay() {
    let invitation = invitation();
    let (h, mut d) = door(&invitation);
    let (mut g, first) = guest(&invitation, 2);
    let welcome = envelope(d.arrive(&h, &first, [77; 32], at(2), draw(41)).unwrap());
    let reveal = spend(
        g.receive(&welcome, &BTreeSet::new(), at(3), draw(42))
            .unwrap(),
    );
    for wire in [&first, &welcome, &reveal] {
        assert_eq!(Envelope::from_wire(wire).unwrap().sealed.len(), MATTER + 16);
        assert!(wire.len() <= 4_096, "{}", wire.len());
    }
}

/// The longest texts everywhere: the sixth step still fits.
#[test]
fn a222_the_longest_seat_fits_the_matter() {
    let long = "r".repeat(64);
    let mut t = terms();
    t.members.iter_mut().for_each(|p| {
        if p.role == "guest" {
            p.role = long.clone();
        }
        p.role = if p.role == "host" {
            "h".repeat(64)
        } else {
            p.role.clone()
        };
    });
    t.members.sort_by(|a, b| a.role.cmp(&b.role));
    t.host.role = "h".repeat(64);
    t.passes.clear();
    t.ends_without.clear();
    t.keeps.clear();
    let mut i = invitation();
    i.offer = Offer::Whole(Box::new(t.clone()));
    let mut h = hand(1);
    let quoted = "\"".repeat(128);
    let own = h
        .sign(
            &t,
            ad_hoc_ab_ante_zone::Act::Accept {
                exchange: exchange(11),
                role: t.host.role.clone(),
                nature: ad_hoc_ab_ante_zone::Nature::Person,
                acts_for: Some(quoted.clone()),
                until: at(PERIOD),
            },
            at(0),
        )
        .unwrap();
    let mut d = Door::open(i.clone(), &BTreeSet::new(), [11; 32], own).unwrap();
    let yes = Yes {
        role: long,
        acts_for: Some(quoted),
        ..yes()
    };
    let none = BTreeSet::new();
    let (mut g, first) =
        Guest::arrive(&i, &none, hand(2), [12; 32], [22; 32], yes, at(1), draw(32)).unwrap();
    let _ = compared(&h, &mut d, &mut g, &first);
    let fifth = g.confirm(true, draw(45)).unwrap();
    d.receive(&h, &fifth, at(6), draw(46)).unwrap();
    let me = hand(2).public();
    d.confirm(&me, true).unwrap();
    let most = Some("x".repeat(HANDED_MAX));
    let (sixth, _) = d
        .seat(&mut h, &me, most.clone(), most, at(7), draw(47))
        .unwrap();
    assert!(matches!(
        g.receive(&sixth, &BTreeSet::new(), at(8), draw(48)),
        Ok(GuestNext::Seated(_))
    ));
}

/// Somebody forwarded the invitation with their own keys in it, and sits between the two.
#[test]
fn a222_a_relay_that_swaps_the_host_s_key_shows_other_digits() {
    let genuine = invitation();
    let mut false_terms: Agreement = terms();
    false_terms.host.key = key(6).verifying_key().to_bytes();
    false_terms.host.exchange = exchange(16);
    let mut forged = genuine.clone();
    forged.offer = Offer::Whole(Box::new(false_terms.clone()));

    // Towards the invited person, the relay plays the host.
    let mut m = hand(6);
    let own = accept(&mut m, &false_terms, "host", 16, 0);
    let mut false_door = Door::open(forged.clone(), &BTreeSet::new(), [16; 32], own).unwrap();
    let (mut victim, first) = guest(&forged, 2);
    let (_, seen_by_guest) = compared(&m, &mut false_door, &mut victim, &first);

    // Towards the host, it plays the guest, with the genuine key.
    let (h, mut d) = door(&genuine);
    let (mut relay, first) = guest(&genuine, 7);
    let (seen_by_host, _) = compared(&h, &mut d, &mut relay, &first);

    assert_ne!(seen_by_guest, seen_by_host);
    assert_eq!(
        victim.confirm(false, draw(60)),
        Err(ZoneRefusal::NotRecognised)
    );
    assert_eq!(
        d.confirm(&hand(7).public(), false),
        Err(ZoneRefusal::NotRecognised)
    );
    // It is over for both: nothing more is sent, nor read.
    assert_eq!(
        victim.confirm(true, draw(60)),
        Err(ZoneRefusal::NotRecognised)
    );
    assert_eq!(
        relay
            .confirm(true, draw(61))
            .map(|fifth| { d.receive(&h, &fifth, at(6), draw(62)) }),
        Ok(Err(ZoneRefusal::NotRecognised))
    );
}

#[test]
fn a222_whoever_shows_no_genuine_key_learns_nothing() {
    let genuine = invitation();
    let (h, mut d) = door(&genuine);
    let mut wrong = genuine.clone();
    wrong.key = [1; 32];
    let (_, first) = guest(&wrong, 2);
    for when in [at(2), at(5_000)] {
        assert_eq!(
            d.arrive(&h, &first, [77; 32], when, draw(41)),
            Err(ZoneRefusal::Refused)
        );
    }
    // The genuine envelope, signed again by somebody else in their own name.
    let (_, first) = guest(&genuine, 2);
    let mut stolen = Envelope::from_wire(&first).unwrap();
    stolen.sender = hand(9).public();
    let resigned = {
        use ed25519_dalek::Signer as _;
        let bytes = [
            stolen.header(),
            stolen.nonce.to_vec(),
            stolen.sealed.clone(),
        ]
        .concat();
        stolen.signature = key(9).sign(&bytes).to_bytes();
        stolen.to_wire()
    };
    assert_eq!(Envelope::from_wire(&resigned).unwrap().verify(), Ok(()));
    assert_eq!(
        d.arrive(&h, &resigned, [77; 32], at(2), draw(41)),
        Err(ZoneRefusal::Refused)
    );
    // With the genuine key, one is told why it no longer opens.
    assert_eq!(
        d.arrive(&h, &first, [77; 32], at(300), draw(41)),
        Err(ZoneRefusal::InvitationEnded)
    );
}

#[test]
fn a222_the_first_envelope_sent_again_takes_no_second_place() {
    let invitation = invitation();
    let (h, mut d) = door(&invitation);
    let (_, first) = guest(&invitation, 2);
    let one = d.arrive(&h, &first, [77; 32], at(2), draw(41)).unwrap();
    let two = d.arrive(&h, &first, [78; 32], at(3), draw(99)).unwrap();
    assert_eq!(one, two);
    // The same keys with other bytes: no second value is ever committed to them.
    let none = BTreeSet::new();
    let (_, other) = Guest::arrive(
        &invitation,
        &none,
        hand(2),
        [12; 32],
        [23; 32],
        yes(),
        at(1),
        draw(33),
    )
    .unwrap();
    assert_eq!(
        d.arrive(&h, &other, [79; 32], at(4), draw(43)),
        Err(ZoneRefusal::Refused)
    );
}

#[test]
fn a222_a_host_that_waits_for_better_digits_gets_no_second_try() {
    let invitation = invitation();
    let (h, mut d) = door(&invitation);
    let (mut g, first) = guest(&invitation, 2);
    let welcome = envelope(d.arrive(&h, &first, [77; 32], at(2), draw(41)).unwrap());
    let Ok(GuestNext::Spend { spent, envelope }) =
        g.receive(&welcome, &BTreeSet::new(), at(3), draw(42))
    else {
        panic!("the third step")
    };
    assert_eq!(spent, invitation.fingerprint());
    // Asked again, the same bytes go. Another welcome is out of turn.
    let Ok(GuestNext::Spend {
        envelope: again, ..
    }) = g.receive(&welcome, &BTreeSet::new(), at(4), draw(99))
    else {
        panic!("the third step")
    };
    assert_eq!(envelope, again);
    // After a restart, the invitation is in the list, and nothing new is drawn for it.
    let refused = Guest::arrive(
        &invitation,
        &BTreeSet::from([spent]),
        hand(3),
        [13; 32],
        [24; 32],
        yes(),
        at(5),
        draw(35),
    );
    assert_eq!(refused.unwrap_err(), ZoneRefusal::Spent);
}

#[test]
fn a222_a_commitment_sent_back_or_broken_ends_the_meeting() {
    let invitation = invitation();
    let (h, mut d) = door(&invitation);
    let (mut g, first) = guest(&invitation, 2);
    let _ = d.arrive(&h, &first, [77; 32], at(2), draw(41)).unwrap();
    // The guest's own commitment comes back as the host's.
    let text = open_matter(&first, Side::Host, &[11; 32], &hand(2).public(), at(2)).unwrap();
    let theirs = text.split(r#""commitment":""#).nth(1).unwrap()[..64].to_string();
    let echo = format!(
        r#"{{"spec":"ad-hoc-ab-ante-meeting/1","step":"welcome","commitment":"{theirs}"}}"#
    );
    let wire = seal_matter(&echo, Side::Guest, &exchange(12), &h, at(300), draw(51)).unwrap();
    assert_eq!(
        g.receive(&wire, &BTreeSet::new(), at(3), draw(52)),
        Err(ZoneRefusal::NotRecognised)
    );

    // A value that is not the one committed to: the host counts a failure, and the third ends the invitation.
    for seed in [3, 4, 5] {
        let (_, first) = guest(&invitation, seed);
        d.arrive(&h, &first, [77; 32], at(2), draw(41)).unwrap();
        let lie = format!(
            r#"{{"spec":"ad-hoc-ab-ante-meeting/1","step":"reveal","value":"{}"}}"#,
            "00".repeat(32)
        );
        let me = hand(seed);
        let wire = seal_matter(&lie, Side::Host, &exchange(11), &me, at(300), draw(53)).unwrap();
        assert_eq!(
            d.receive(&h, &wire, at(3), draw(54)),
            Err(ZoneRefusal::NotRecognised)
        );
    }
    let (_, first) = guest(&invitation, 8);
    assert_eq!(
        d.arrive(&h, &first, [77; 32], at(2), draw(41)),
        Err(ZoneRefusal::InvitationEnded)
    );
}

#[test]
fn a222_a_full_door_says_so_to_whoever_holds_the_key() {
    let invitation = invitation();
    let (h, mut d) = door(&invitation);
    for seed in 20..28 {
        let (_, first) = guest(&invitation, seed);
        d.arrive(&h, &first, [77; 32], at(2), draw(41)).unwrap();
    }
    let (_, first) = guest(&invitation, 2);
    assert_eq!(
        d.arrive(&h, &first, [77; 32], at(2), draw(41)),
        Err(ZoneRefusal::SessionFull)
    );
}

#[test]
fn a222_an_invitation_is_read_without_contacting_anybody() {
    let whole = invitation();
    let text = whole.to_wire().unwrap();
    assert!(Invitation::from_wire(&text).unwrap() == whole);
    assert!(!format!("{whole:?}").contains("5e"));
    // An unknown version is told before anything else.
    let later = text.replacen("ad-hoc-ab-ante-meeting/1", "ad-hoc-ab-ante-meeting/2", 1);
    assert_eq!(
        Invitation::from_wire(&later).unwrap_err(),
        ZoneRefusal::Malformed("spec")
    );
    assert_eq!(
        whole.common(&["another/1"]),
        Err(ZoneRefusal::NoCommonBinding)
    );
    assert_eq!(whole.common(&["ad-hoc-ab-ante-http/1"]).unwrap().len(), 1);

    // For a code on a screen: the terms are read elsewhere, and must be the ones announced.
    let mut short = whole.clone();
    short.offer = Offer::Printed {
        fingerprint: terms().fingerprint().unwrap(),
        at: "https://door.example/terms".into(),
    };
    let short = Invitation::from_wire(&short.to_wire().unwrap()).unwrap();
    assert_eq!(short.terms().unwrap_err(), ZoneRefusal::UnknownTerms);
    let mut others = terms();
    others.renewal += 1;
    assert!(short
        .clone()
        .with_offer(&others.to_wire().unwrap())
        .is_err());
    assert!(short.with_offer(&terms().to_wire().unwrap()).unwrap() == whole);

    for address in [
        "http://door.example/x",
        "https://",
        "https://a@b/",
        "ftp://a/",
        "https://a b/",
    ] {
        let mut bad = whole.clone();
        bad.host = address.into();
        assert_eq!(
            bad.to_wire(),
            Err(ZoneRefusal::Malformed("host")),
            "{address}"
        );
    }
}

/// W3: two meetings begun on one invitation. Only one may reveal its value.
#[test]
fn a222_two_meetings_on_one_invitation_reveal_once() {
    let invitation = invitation();
    let (h, mut d) = door(&invitation);
    let mut spent = BTreeSet::new();
    let mut begun: Vec<Guest> = Vec::new();
    let mut welcomes = Vec::new();
    for seed in [2, 3] {
        let (g, first) = guest(&invitation, seed);
        begun.push(g);
        welcomes.push(envelope(
            d.arrive(&h, &first, [seed; 32], at(2), draw(41)).unwrap(),
        ));
    }
    let Ok(GuestNext::Spend { spent: name, .. }) =
        begun[0].receive(&welcomes[0], &spent, at(3), draw(42))
    else {
        panic!("the third step")
    };
    spent.insert(name);
    assert_eq!(
        begun[1].receive(&welcomes[1], &spent, at(3), draw(43)),
        Err(ZoneRefusal::Spent)
    );
    // The first one goes on, its own invitation in the list.
    assert!(begun[0]
        .receive(&welcomes[0], &spent, at(4), draw(44))
        .is_ok());
}

/// W4: a door opened again would forget its failures and its places.
#[test]
fn a222_an_invitation_opens_one_door() {
    let i = invitation();
    let own = accept(&mut hand(1), i.terms().unwrap(), "host", 11, 0);
    let opened = BTreeSet::from([i.fingerprint()]);
    assert_eq!(
        Door::open(i, &opened, [11; 32], own).unwrap_err(),
        ZoneRefusal::Spent
    );
}
