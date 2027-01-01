//! A place kept on a device, and the proof of whoever comes back (A225, spec/16).

mod common;

use std::collections::BTreeSet;

use ad_hoc_ab_ante_core::Timestamp;
use ad_hoc_ab_ante_zone::{
    connection_of, Agreement, Door, Hand, Heard, Kept, Return, Right, ToKeep, Zone, ZoneRefusal,
    BESIDE_MAX, KEPT_FOR, KEPT_SPEC, RETURN_MAX,
};
use common::{
    accept, admit, draw, exchange, hand, invitation, next, renew, terms, withdraw, PERIOD, T0,
};

const WRAP: [u8; 32] = [7; 32];

fn at(s: u64) -> Timestamp {
    Timestamp::from_raw(T0 + s)
}

struct Side {
    hand: Hand,
    zone: Zone,
    heard: Heard,
    exchange: [u8; 32],
}

/// Terms for a host and one guest.
fn pair_terms(period: u64) -> Agreement {
    let mut t = terms();
    t.renewal = period;
    t.ends.deadline = at(10 * KEPT_FOR);
    t.keeps.clear();
    t.host.successor = None;
    t.members.retain(|p| p.role == "guest" || p.role == "host");
    for p in &mut t.passes {
        p.to.retain(|r| r != "checker");
    }
    t
}

/// A host and its guest, each with its own view.
fn two(period: u64) -> (Side, Side) {
    met(&pair_terms(period))
}

fn met(t: &Agreement) -> (Side, Side) {
    let (mut h, mut g) = (hand(1), hand(2));
    let yes = accept(&mut h, t, "host", 11, 0);
    let guest = accept(&mut g, t, "guest", 12, 0);
    let seat = admit(&mut h, t, &guest, 0);
    let side = |hand: Hand, exchange| {
        let mut zone = Zone::new(t.clone(), hand.public()).unwrap();
        for s in [&yes, &guest, &seat] {
            zone.receive(s.clone(), at(0)).unwrap();
        }
        Side {
            hand,
            zone,
            heard: Heard::default(),
            exchange: [exchange; 32],
        }
    };
    (side(h, 11), side(g, 12))
}

fn keep(side: &Side, count: u64, beside: &str, s: u64) -> Result<String, ZoneRefusal> {
    let kept = ToKeep {
        hand: &side.hand,
        exchange_secret: &side.exchange,
        zone: &side.zone,
        heard: &side.heard,
        entered: at(0),
        count,
        beside,
    };
    Kept::sealed(kept, WRAP, [count as u8; 24], at(s))
}

fn open(text: &str, seen: u64, s: u64) -> Result<Kept, ZoneRefusal> {
    Kept::opened(text, WRAP, seen, at(s))
}

#[test]
fn the_place_goes_on_where_it_stopped() {
    let (mut host, mut guest) = two(PERIOD);
    let t = guest.zone.in_force().unwrap().clone();
    let other = guest.hand.public();
    let first = renew(&mut host.hand, &t, &Right::of_role(&t, "host"), 5);
    let wire = host
        .zone
        .seal_to(
            &host.hand,
            &other,
            &first.to_wire(),
            None,
            at(50),
            draw(3),
            at(5),
        )
        .unwrap();
    guest.heard.first(&wire, at(6)).unwrap();
    // Signed, stored, and cut before it left: the signed text itself is there after the reload.
    let mine = renew(&mut guest.hand, &t, &Right::of_role(&t, "guest"), 6);
    guest.zone.receive(mine.clone(), at(6)).unwrap();
    let text = keep(&guest, 1, &mine.to_wire(), 6).unwrap();
    assert!(text.starts_with(&format!(r#"{{"spec":"{KEPT_SPEC}""#)));
    assert!(!text.contains(&"02".repeat(32)), "no key in the clear");

    let mut back = open(&text, 1, 7).unwrap();
    assert_eq!((back.count, back.entered), (1, at(0)));
    assert_eq!(back.beside, mine.to_wire());
    assert!(!format!("{back:?}").contains("0, 0"));
    // Sending the same bytes again is not a second text.
    assert!(host.zone.receive(mine.clone(), at(7)).unwrap());
    assert!(!host.zone.receive(mine, at(7)).unwrap());
    // The next number follows, and the double is still a double.
    let more = renew(&mut back.hand, &t, &Right::of_role(&t, "guest"), 8);
    assert!(host.zone.receive(more, at(8)).unwrap());
    assert_eq!(back.heard.first(&wire, at(8)), Err(ZoneRefusal::Double));
    let from = host.hand.public();
    let read = back
        .zone
        .open_from(&back.hand, &back.exchange_secret, &from, &wire, at(8));
    assert_eq!(read, Ok(first.to_wire()));
}

#[test]
fn what_was_changed_does_not_open() {
    let (_, guest) = two(PERIOD);
    let text = keep(&guest, 3, "", 1).unwrap();
    assert!(open(&text, 3, 1).is_ok());
    let refused = Some(ZoneRefusal::Refused);
    let other = Kept::opened(&text, [8; 32], 0, at(1)).err();
    assert_eq!(other, refused, "another device");
    let until = T0 + PERIOD;
    for (from, to) in [
        ("a1".repeat(16), "a2".repeat(16)),
        (
            format!(r#""until":{until}"#),
            format!(r#""until":{}"#, until + 1),
        ),
        (r#""count":3"#.into(), r#""count":4"#.into()),
        (r#""nonce":"03"#.into(), r#""nonce":"04"#.into()),
    ] {
        assert!(text.contains(&from), "{from}");
        assert_eq!(
            open(&text.replacen(&from, &to, 1), 0, 1).err(),
            refused,
            "{from}"
        );
    }
    let older = Some(ZoneRefusal::Malformed("count"));
    assert_eq!(
        open(&text, 4, 1).err(),
        older,
        "older than the last one seen"
    );
    assert!(open(&text[..text.len() - 4], 0, 1).is_err());
}

#[test]
fn a_place_is_kept_for_a_time_and_no_longer() {
    // One's own right ends first.
    let (_, guest) = two(PERIOD);
    let text = keep(&guest, 1, "", 1).unwrap();
    assert!(open(&text, 0, PERIOD - 1).is_ok());
    let lapsed = Some(ZoneRefusal::Lapsed("sender"));
    assert_eq!(open(&text, 0, PERIOD).err(), lapsed);
    assert_eq!(keep(&guest, 2, "", PERIOD).err(), lapsed);
    // Then the day, counted from the yes: storing late moves nothing.
    let (_, guest) = two(5 * KEPT_FOR);
    let late = keep(&guest, 9, "", KEPT_FOR - 1).unwrap();
    assert!(open(&late, 0, KEPT_FOR - 1).is_ok());
    assert_eq!(open(&late, 0, KEPT_FOR).err(), lapsed);
    assert_eq!(keep(&guest, 10, "", KEPT_FOR).err(), lapsed);
}

const HOST: Option<ZoneRefusal> = Some(ZoneRefusal::NotAllowed("host"));

#[test]
fn a_host_of_two_is_kept_once_its_door_is_closed() {
    let (mut host, mut guest) = two(PERIOD);
    let t = host.zone.in_force().unwrap().clone();
    let own = host.hand.public();
    let text = keep(&host, 1, "guest", 1).unwrap();
    let sent = renew(&mut guest.hand, &t, &Right::of_role(&t, "guest"), 2);
    let wire = guest
        .zone
        .seal_to(
            &guest.hand,
            &own,
            &sent.to_wire(),
            None,
            at(50),
            draw(4),
            at(2),
        )
        .unwrap();
    let mut back = open(&text, 1, 3).unwrap();
    let key = guest.hand.public();
    let read = back
        .zone
        .open_from(&back.hand, &back.exchange_secret, &key, &wire, at(3));
    assert_eq!(read, Ok(sent.to_wire()));
    let mine = renew(&mut back.hand, &t, &Right::of_role(&t, "host"), 3);
    assert!(guest.zone.receive(mine, at(3)).unwrap());
    // Kept again: the day is still counted from the opening of the door.
    host.hand = back.hand;
    assert_eq!(back.entered, at(0));
    let (host, _) = two(5 * KEPT_FOR);
    let late = keep(&host, 2, "", KEPT_FOR - 1).unwrap();
    let lapsed = Some(ZoneRefusal::Lapsed("sender"));
    assert_eq!(open(&late, 0, KEPT_FOR).err(), lapsed);
}

#[test]
fn a_hand_taken_again_opens_no_door() {
    let (t, mut h) = (terms(), hand(1));
    let invited = invitation();
    let yes = accept(&mut h, &t, "host", 11, 0);
    let opened = BTreeSet::from([invited.fingerprint()]);
    let again = Door::open(invited, &opened, [11; 32], yes).err();
    assert_eq!(again, Some(ZoneRefusal::Spent));
}

#[test]
fn a_host_that_still_has_a_door_to_keep_is_refused() {
    // The guest left, or lapsed: a place is free.
    let (mut host, mut guest) = two(PERIOD);
    let t = host.zone.in_force().unwrap().clone();
    let kept = keep(&host, 1, "", 1).unwrap();
    let renewed = renew(&mut host.hand, &t, &Right::of_role(&t, "host"), 50);
    host.zone.receive(renewed, at(50)).unwrap();
    assert_eq!(keep(&host, 2, "", PERIOD + 1).err(), HOST);
    host.zone
        .receive(withdraw(&mut guest.hand, &t, &[], 2), at(51))
        .unwrap();
    assert!(keep(&host, 2, "", 51).is_err());
    // What was kept before does not know it: the same store, read again, still opens. Its owner reads the relay first.
    assert!(open(&kept, 0, 51).is_ok());

    // More than two places, in the first terms or in those in force.
    let mut wide = pair_terms(PERIOD);
    wide.members[0].places = 2;
    let (host, guest) = met(&wide);
    assert!(keep(&guest, 1, "", 1).is_ok(), "its guests still are");
    assert_eq!(keep(&host, 1, "", 1).err(), HOST);
    let (mut host, mut guest) = two(PERIOD);
    let mut more = t.clone();
    (more.revision, more.follows) = (2, t.fingerprint().ok());
    more.members[0].places = 2;
    host.zone.learn(more.clone()).unwrap();
    let one = next(&mut host.hand, &host.zone, &more, "host", 11, 2).unwrap();
    host.zone.receive(one, at(2)).unwrap();
    guest.zone.learn(more.clone()).unwrap();
    let two = next(&mut guest.hand, &guest.zone, &more, "guest", 12, 2).unwrap();
    host.zone.receive(two, at(2)).unwrap();
    assert_eq!(host.zone.in_force().unwrap().revision, 2);
    assert_eq!(keep(&host, 1, "", 3).err(), HOST);
}

#[test]
fn a_place_left_is_not_kept() {
    let (_, mut guest) = two(PERIOD);
    assert_eq!(
        keep(&guest, 0, "", 1).err(),
        Some(ZoneRefusal::Malformed("count"))
    );
    let long = "x".repeat(BESIDE_MAX + 1);
    assert_eq!(
        keep(&guest, 1, &long, 1).err(),
        Some(ZoneRefusal::Malformed("beside"))
    );
    let t = guest.zone.in_force().unwrap().clone();
    let gone = withdraw(&mut guest.hand, &t, &[], 2);
    guest.zone.receive(gone, at(2)).unwrap();
    assert!(keep(&guest, 1, "", 2).is_err());
}

#[test]
fn an_agreement_cited_proves_nothing_about_who_cites_it() {
    let mut old = terms();
    let cite = |old: &Agreement, by: u8| {
        let mut new = terms();
        new.zone = [0xb2; 16];
        new.host.key = hand(by).public();
        new.host.exchange = exchange(by + 100);
        new.cites = old.fingerprint().ok();
        new
    };
    assert!(!old.is_cited_by(&cite(&old, 3)), "it did not allow it");
    old.again = true;
    let (friend, stranger) = (cite(&old, 3), cite(&old, 9));
    assert!(old.is_cited_by(&friend));
    // Whoever saw the old text can cite it: the answer is the same, and so means no more.
    assert!(old.is_cited_by(&stranger));
    // Not the same zone, nor the same keys, nor another text.
    for change in [
        (|a, old| a.zone = old.zone) as fn(&mut Agreement, &Agreement),
        |a, old| a.host.key = old.host.key,
        |a, old| a.host.exchange = old.host.exchange,
        |a, _| a.cites = Some([0xcd; 32]),
        |a, _| a.cites = None,
    ] {
        let mut wrong = friend.clone();
        change(&mut wrong, &old);
        assert!(!old.is_cited_by(&wrong));
    }
    // Allowing it later is wider, and shown.
    let (first, mut wider) = (terms(), terms());
    (wider.revision, wider.follows) = (2, first.fingerprint().ok());
    wider.again = true;
    assert_eq!(wider.widens(&first), ["again"]);
}

fn asked(challenge: u8, connection: u8, s: u64) -> Return {
    Return {
        challenge: [challenge; 32],
        until: at(s + RETURN_MAX),
        connection: [connection; 32],
    }
}

#[test]
fn coming_back_is_proven_on_one_connection() {
    let (mut host, mut guest) = two(4 * RETURN_MAX);
    let refused = Err(ZoneRefusal::Refused);
    let ask = asked(9, 5, 1);
    let answer = guest.hand.come_back(&guest.zone, &ask, at(2)).unwrap();
    let key = guest.hand.public();
    assert_eq!(host.zone.came_back(&answer, &ask, at(3)), Ok(key));
    // Replayed for another question, relayed to another connection, or too late.
    assert_eq!(
        host.zone.came_back(&answer, &asked(10, 5, 1), at(3)),
        refused
    );
    assert_eq!(
        host.zone.came_back(&answer, &asked(9, 6, 1), at(3)),
        refused
    );
    assert_eq!(
        host.zone.came_back(&answer, &ask, at(1 + RETURN_MAX)),
        refused
    );
    // A question that lives too long is neither answered nor accepted.
    let long = Return {
        until: at(RETURN_MAX + 3),
        ..ask.clone()
    };
    assert!(guest.hand.come_back(&guest.zone, &long, at(2)).is_err());
    // Another writing, another signature, another key.
    assert_eq!(
        host.zone.came_back(&answer.replace(':', ": "), &ask, at(3)),
        refused
    );
    let end = answer.rfind(r#"":""#).unwrap();
    let mut wrong = answer.clone();
    let digit = if &answer[end + 3..end + 4] == "0" {
        "1"
    } else {
        "0"
    };
    wrong.replace_range(end + 3..end + 4, digit);
    assert_eq!(host.zone.came_back(&wrong, &ask, at(3)), refused);
    // The guest is nobody's host, and the host does not come back to itself.
    assert_eq!(guest.zone.came_back(&answer, &ask, at(3)), refused);
    let own = host.hand.come_back(&host.zone, &ask, at(2)).unwrap();
    assert_eq!(host.zone.came_back(&own, &ask, at(3)), refused);
    // After it left, its key proves nothing any more.
    let t = host.zone.in_force().unwrap().clone();
    let gone = withdraw(&mut guest.hand, &t, &[], 4);
    host.zone.receive(gone, at(4)).unwrap();
    assert_eq!(host.zone.came_back(&answer, &ask, at(5)), refused);
}

#[test]
fn a_connection_is_named_by_its_ticket() {
    let (one, two) = ("t".repeat(22), format!("{}u", "t".repeat(21)));
    assert_eq!(connection_of(&one), connection_of(&one));
    assert_ne!(connection_of(&one), connection_of(&two));
    let long = "t".repeat(513);
    for wrong in ["", &one[1..], &long, "a ticket with spaces in it, long"] {
        let refused = Err(ZoneRefusal::Malformed("ticket"));
        assert_eq!(connection_of(wrong), refused, "{wrong}");
    }
}

#[test]
fn a_copy_put_back_stops_its_key() {
    let (mut host, mut guest) = two(PERIOD);
    let t = guest.zone.in_force().unwrap().clone();
    let text = keep(&guest, 1, "", 1).unwrap();
    let sent = renew(&mut guest.hand, &t, &Right::of_role(&t, "guest"), 2);
    host.zone.receive(sent, at(2)).unwrap();
    // The whole store came back as it was: nothing on the device sees it, and the next signature does.
    let mut old = open(&text, 0, 3).unwrap();
    let again = renew(&mut old.hand, &t, &Right::of_role(&t, "guest"), 3);
    assert_eq!(host.zone.receive(again, at(3)), Err(ZoneRefusal::TwoTexts));
    let ask = asked(1, 1, 3);
    let answer = old.hand.come_back(&old.zone, &ask, at(3)).unwrap();
    assert_eq!(
        host.zone.came_back(&answer, &ask, at(3)),
        Err(ZoneRefusal::Refused)
    );
}
