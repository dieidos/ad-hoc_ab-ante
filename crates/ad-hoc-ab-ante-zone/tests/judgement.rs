//! A222 — what every member judges alone (chapters 15 and 16), tried by the events that go wrong.

mod common;

use ad_hoc_ab_ante_core::Timestamp;
use ad_hoc_ab_ante_http::{Link, Mention, Message, StatementMsg, Thread};
use ad_hoc_ab_ante_zone::{
    Act, Closed, ClosedBy, Hand, Nature, Right, SignedGesture, Zone, ZoneRefusal,
};
use common::{accept, admit, exchange, hand, next, renew, terms, withdraw, PERIOD, T0};

fn at(s: u64) -> Timestamp {
    Timestamp::from_raw(T0 + s)
}

/// Three members — host `h`, guest `g`, checker `c` — and the zone each of them would compute.
struct Trio {
    h: Hand,
    g: Hand,
    c: Hand,
    said: Vec<SignedGesture>,
}

fn trio() -> (Trio, Zone) {
    let t = terms();
    let (mut h, mut g, mut c) = (hand(1), hand(2), hand(3));
    let ah = accept(&mut h, &t, "host", 11, 0);
    let ag = accept(&mut g, &t, "guest", 12, 0);
    let ac = accept(&mut c, &t, "checker", 13, 0);
    let ig = admit(&mut h, &t, &ag, 0);
    let ic = admit(&mut h, &t, &ac, 0);
    let said = vec![ah, ag, ac, ig, ic];
    let mut zone = Zone::new(t, hand(1).public()).unwrap();
    for s in &said {
        assert_eq!(zone.receive(s.clone(), at(0)), Ok(true));
    }
    assert!(zone.in_force().is_some());
    (Trio { h, g, c, said }, zone)
}

fn statement(space: &str) -> Message {
    Message::Statement(StatementMsg {
        receipt: None,
        id: "m-1".into(),
        session_id: "s".into(),
        author: "g".into(),
        content: "one".into(),
        space: space.into(),
        thread: Thread::default(),
    })
}

fn may(zone: &Zone, from: &Hand, to: &[&Hand], when: u64) -> Result<(), ZoneRefusal> {
    let to: Vec<[u8; 32]> = to.iter().map(|h| h.public()).collect();
    zone.allowed(&from.public(), &statement("board"), None, &to, at(when))
}

#[test]
fn a222_it_stands_only_when_every_needed_role_accepted_and_was_admitted() {
    let t = terms();
    let (mut h, mut g) = (hand(1), hand(2));
    let mut zone = Zone::new(t.clone(), hand(1).public()).unwrap();
    let ag = accept(&mut g, &t, "guest", 12, 0);
    zone.receive(accept(&mut h, &t, "host", 11, 0), at(0))
        .unwrap();
    zone.receive(ag.clone(), at(0)).unwrap();
    // The host announces nobody: its own yes is missing, and the acceptance alone gives no seat.
    assert!(zone.in_force().is_none());
    assert_eq!(may(&zone, &g, &[&h], 1), Err(ZoneRefusal::NotStanding));
    zone.receive(admit(&mut h, &t, &ag, 0), at(0)).unwrap();
    assert!(zone.in_force().is_some());
    assert_eq!(may(&zone, &g, &[&h], 1), Ok(()));
}

#[test]
fn a222_nobody_is_a_member_by_the_host_s_word_alone() {
    let (trio, mut zone) = trio();
    let mut h = trio.h;
    let mut stranger = hand(9);
    let t = terms();
    // Admitted, but nothing it signed ever came.
    let never_sent = accept(&mut stranger, &t, "guest", 19, 0);
    zone.receive(admit(&mut h, &t, &never_sent, 0), at(1))
        .unwrap();
    assert!(zone.members().iter().all(|s| s.key != stranger.public()));
    // Its acceptance comes: the single place of its role is taken, and the first admitted keeps it.
    zone.receive(never_sent, at(1)).unwrap();
    let guests: Vec<_> = zone
        .members()
        .into_iter()
        .filter(|s| s.role == "guest")
        .collect();
    assert_eq!(guests.len(), 1);
    assert_eq!(guests[0].key, trio.g.public());
    // It leaves: the place is free, and the second one admitted has it.
    let mut g = trio.g;
    zone.receive(withdraw(&mut g, &t, &[], 2), at(2)).unwrap();
    assert!(zone.members().iter().any(|s| s.key == stranger.public()));
}

#[test]
fn a222_silence_stops_the_sending_after_one_period() {
    let (mut trio, mut zone) = trio();
    let t = terms();
    assert_eq!(may(&zone, &trio.g, &[&trio.h], PERIOD - 1), Ok(()));
    assert_eq!(
        may(&zone, &trio.g, &[&trio.h], PERIOD),
        Err(ZoneRefusal::Lapsed("sender"))
    );
    let all = Right::of_role(&t, "guest");
    zone.receive(renew(&mut trio.g, &t, &all, 50), at(50))
        .unwrap();
    assert_eq!(
        may(&zone, &trio.g, &[&trio.h], PERIOD + 1),
        Err(ZoneRefusal::Lapsed("recipient"))
    );
    let all = Right::of_role(&t, "host");
    zone.receive(renew(&mut trio.h, &t, &all, 50), at(50))
        .unwrap();
    assert_eq!(may(&zone, &trio.g, &[&trio.h], PERIOD + 49), Ok(()));
}

#[test]
fn a222_renewals_kept_back_give_nothing_beyond_what_was_signed() {
    let (mut trio, mut zone) = trio();
    let t = terms();
    let all = Right::of_role(&t, "guest");
    let kept: Vec<_> = (1..6)
        .map(|n| renew(&mut trio.g, &t, &all, n * 10))
        .collect();
    let gone = withdraw(&mut trio.g, &t, &[], 55);
    // The host hands them over one by one, much later: each was signed for one period, no more.
    for (n, r) in kept.into_iter().enumerate() {
        zone.receive(r, at(200 + n as u64)).unwrap();
        assert_eq!(
            may(&zone, &trio.g, &[&trio.h], 200 + n as u64),
            Err(ZoneRefusal::Lapsed("sender"))
        );
    }
    zone.receive(gone, at(300)).unwrap();
    assert!(zone
        .members()
        .iter()
        .any(|s| s.key == trio.g.public() && s.left));
}

#[test]
fn a222_a_hidden_partial_withdrawal_is_applied_by_the_next_renewal() {
    let (mut trio, mut zone) = trio();
    let t = terms();
    let all = Right::of_role(&t, "guest");
    let send: Vec<Right> = all
        .iter()
        .copied()
        .filter(|r| matches!(r, Right::Send(_)))
        .collect();
    assert_eq!(may(&zone, &trio.h, &[&trio.g], 1), Ok(()));
    let hidden = withdraw(&mut trio.g, &t, &send, 5);
    zone.receive(renew(&mut trio.g, &t, &send, 6), at(6))
        .unwrap();
    assert_eq!(
        may(&zone, &trio.h, &[&trio.g], 7),
        Err(ZoneRefusal::NotAllowed("recipient"))
    );
    assert_eq!(may(&zone, &trio.g, &[&trio.h], 7), Ok(()));
    // A renewal that names everything again gives nothing back, whatever comes first.
    zone.receive(renew(&mut trio.g, &t, &all, 8), at(8))
        .unwrap();
    zone.receive(hidden, at(9)).unwrap();
    assert_eq!(
        may(&zone, &trio.h, &[&trio.g], 10),
        Err(ZoneRefusal::NotAllowed("recipient"))
    );
}

#[test]
fn a222_what_is_not_listed_does_not_pass() {
    let (trio, zone) = trio();
    let g = trio.g.public();
    let h = [trio.h.public()];
    assert_eq!(
        zone.allowed(&g, &statement("elsewhere"), None, &h, at(1)),
        Err(ZoneRefusal::NotAllowed("passes"))
    );
    let mut linked = statement("board");
    if let Message::Statement(m) = &mut linked {
        m.thread.builds_on = vec![Mention {
            unchecked: None,
            id: "m-0".into(),
            fingerprint: [7; 32],
            link: Link::Contests,
        }];
    }
    // The agreement lets a statement contest, not support.
    assert_eq!(zone.allowed(&g, &linked, None, &h, at(1)), Ok(()));
    if let Message::Statement(m) = &mut linked {
        m.thread.builds_on[0].link = Link::Supports;
    }
    assert_eq!(
        zone.allowed(&g, &linked, None, &h, at(1)),
        Err(ZoneRefusal::NotAllowed("passes"))
    );
    assert_eq!(
        zone.allowed(&g, &statement("board"), None, &[], at(1)),
        Err(ZoneRefusal::NotAllowed("recipient"))
    );
    assert_eq!(
        zone.allowed(&[9; 32], &statement("board"), None, &h, at(1)),
        Err(ZoneRefusal::Lapsed("sender"))
    );
}

#[test]
fn a222_a_right_given_up_does_not_come_back_with_a_revision_that_does_not_stand() {
    let (mut trio, mut zone) = trio();
    let t = terms();
    let all = Right::of_role(&t, "guest");
    let send: Vec<Right> = all
        .iter()
        .copied()
        .filter(|r| matches!(r, Right::Send(_)))
        .collect();
    zone.receive(withdraw(&mut trio.g, &t, &send, 1), at(1))
        .unwrap();
    let mut two = t.clone();
    two.revision = 2;
    two.follows = Some(t.fingerprint().unwrap());
    two.renewal = PERIOD / 2;
    assert!(two.widens(&t).is_empty());
    zone.learn(two.clone()).unwrap();
    zone.receive(
        next(&mut trio.g, &zone, &two, "guest", 12, 2).unwrap(),
        at(2),
    )
    .unwrap();
    // The two others did not accept: the first revision is in force, and what was given up in it stays so.
    assert_eq!(zone.in_force().map(|a| a.revision), Some(1));
    assert_eq!(
        may(&zone, &trio.h, &[&trio.g], 3),
        Err(ZoneRefusal::NotAllowed("recipient"))
    );
    // They do: the new terms stand, seats are carried without a new admission, and the rights are the new ones.
    zone.receive(
        next(&mut trio.h, &zone, &two, "host", 11, 4).unwrap(),
        at(4),
    )
    .unwrap();
    zone.receive(
        next(&mut trio.c, &zone, &two, "checker", 13, 4).unwrap(),
        at(4),
    )
    .unwrap();
    assert_eq!(zone.in_force().map(|a| a.revision), Some(2));
    assert_eq!(may(&zone, &trio.h, &[&trio.g], 5), Ok(()));
}

#[test]
fn a222_a_departure_holds_for_every_revision_and_coming_back_takes_a_new_yes() {
    let (mut trio, mut zone) = trio();
    let t = terms();
    let hidden = withdraw(&mut trio.g, &t, &[], 1);
    let again = accept(&mut trio.g, &t, "guest", 12, 2);
    // The departure was hidden, the return comes first: without a new admission it gives nothing.
    zone.receive(again.clone(), at(2)).unwrap();
    zone.receive(hidden, at(3)).unwrap();
    assert_eq!(
        may(&zone, &trio.h, &[&trio.g], 4),
        Err(ZoneRefusal::Lapsed("recipient"))
    );
    zone.receive(admit(&mut trio.h, &t, &again, 5), at(5))
        .unwrap();
    assert_eq!(may(&zone, &trio.h, &[&trio.g], 6), Ok(()));
}

#[test]
fn a222_two_revisions_cross_and_a_third_settles_them() {
    let (mut trio, mut zone) = trio();
    let t = terms();
    let revised = |revision: u64, purpose: &str| {
        let mut n = t.clone();
        n.revision = revision;
        n.follows = Some(t.fingerprint().unwrap());
        n.purpose = purpose.into();
        n
    };
    let (a, b, three) = (revised(2, "One."), revised(2, "Two."), revised(3, "Three."));
    for n in [&a, &b, &three] {
        zone.learn(n.clone()).unwrap();
    }
    zone.receive(next(&mut trio.h, &zone, &a, "host", 11, 1).unwrap(), at(1))
        .unwrap();
    zone.receive(next(&mut trio.g, &zone, &b, "guest", 12, 1).unwrap(), at(1))
        .unwrap();
    // One hand accepts one text for one number.
    let try_b = Act::Accept {
        exchange: exchange(11),
        role: "host".into(),
        nature: Nature::Person,
        acts_for: None,
        until: at(1),
    };
    assert_eq!(
        trio.h.accept_next(&zone, &b, try_b.clone(), at(1)),
        Err(ZoneRefusal::AlreadyAccepted)
    );
    zone.receive(
        next(&mut trio.c, &zone, &a, "checker", 13, 1).unwrap(),
        at(1),
    )
    .unwrap();
    assert_eq!(zone.in_force().map(|x| x.revision), Some(1));
    for (hand, role, x) in [
        (&mut trio.h, "host", 11),
        (&mut trio.g, "guest", 12),
        (&mut trio.c, "checker", 13),
    ] {
        zone.receive(next(hand, &zone, &three, role, x, 2).unwrap(), at(2))
            .unwrap();
    }
    assert_eq!(
        zone.in_force().map(|x| x.purpose.clone()),
        Some("Three.".into())
    );
    // Nobody goes back to an older revision, and none stands on terms nobody here knows.
    assert_eq!(
        trio.g.accept_next(&zone, &a, try_b, at(3)),
        Err(ZoneRefusal::UnknownTerms)
    );
    let mut orphan = revised(9, "Nine.");
    orphan.follows = Some([5; 32]);
    assert_eq!(zone.learn(orphan), Err(ZoneRefusal::UnknownTerms));
}

#[test]
fn a222_a_revision_that_stood_stays_and_says_who_was_left_out() {
    let (mut trio, mut zone) = trio();
    let t = terms();
    let mut two = t.clone();
    two.revision = 2;
    two.follows = Some(t.fingerprint().unwrap());
    zone.learn(two.clone()).unwrap();
    let late = renew(&mut trio.c, &t, &Right::of_role(&t, "checker"), 90);
    for (hand, role) in [(&mut trio.h, "host"), (&mut trio.g, "guest")] {
        zone.receive(renew(hand, &t, &Right::of_role(&t, role), 90), at(90))
            .unwrap();
    }
    zone.receive(
        next(&mut trio.h, &zone, &two, "host", 11, 101).unwrap(),
        at(101),
    )
    .unwrap();
    zone.receive(
        next(&mut trio.g, &zone, &two, "guest", 12, 101).unwrap(),
        at(101),
    )
    .unwrap();
    // The checker's right had lapsed here: the two others go on without it.
    assert_eq!(zone.in_force().map(|x| x.revision), Some(2));
    assert_eq!(zone.left_out(), vec![trio.c.public()]);
    // Its renewal comes late: it does not undo what stood.
    zone.receive(late, at(102)).unwrap();
    assert_eq!(zone.in_force().map(|x| x.revision), Some(2));
}

#[test]
fn a222_the_successor_hosts_once_the_host_is_gone_and_for_good() {
    let (mut trio, mut zone) = trio();
    let t = terms();
    let take = |c: &mut Hand, s: u64| {
        let address = "https://two.example/door".to_string();
        c.sign(&t, Act::TakeOver { address }, at(s)).unwrap()
    };
    let checker = Right::of_role(&t, "checker");
    zone.receive(renew(&mut trio.c, &t, &checker, 90), at(90))
        .unwrap();
    let early = take(&mut trio.c, 91);
    assert_eq!(
        zone.receive(early.clone(), at(91)),
        Err(ZoneRefusal::NotYet)
    );
    // The host renews nothing any more. The same gesture, brought again, holds.
    assert_eq!(zone.receive(early, at(PERIOD + 1)), Ok(true));
    assert_eq!(
        zone.host(),
        (trio.c.public(), Some("https://two.example/door"))
    );
    // Back, the first host admits nobody; the successor does.
    let mut late = hand(8);
    let al = accept(&mut late, &t, "reader", 18, PERIOD + 2);
    zone.receive(al.clone(), at(PERIOD + 2)).unwrap();
    zone.receive(admit(&mut trio.h, &t, &al, PERIOD + 3), at(PERIOD + 3))
        .unwrap();
    assert!(zone.members().iter().all(|s| s.key != late.public()));
    zone.receive(admit(&mut trio.c, &t, &al, PERIOD + 4), at(PERIOD + 4))
        .unwrap();
    assert!(zone.members().iter().any(|s| s.key == late.public()));
}

#[test]
fn a222_a_host_without_a_right_is_still_there() {
    let (mut trio, mut zone) = trio();
    let t = terms();
    zone.receive(renew(&mut trio.h, &t, &[], 50), at(50))
        .unwrap();
    zone.receive(renew(&mut trio.c, &t, &[], 50), at(50))
        .unwrap();
    let address = "https://two.example/door".to_string();
    let take = trio
        .c
        .sign(&t, Act::TakeOver { address }, at(PERIOD))
        .unwrap();
    assert_eq!(zone.receive(take, at(PERIOD)), Err(ZoneRefusal::NotYet));
    assert!(zone
        .members()
        .iter()
        .any(|s| s.role == "host" && s.present(at(PERIOD))));
}

#[test]
fn a222_two_texts_under_one_number_stop_the_key() {
    let (trio, mut zone) = trio();
    let t = terms();
    // A device restored from a backup: the same key, and numbers it does not know it used.
    let mut backup = Hand::restored(common::key(2), &trio.g.state()).unwrap();
    let mut g = trio.g;
    zone.receive(renew(&mut g, &t, &[], 1), at(1)).unwrap();
    let twin = renew(&mut backup, &t, &Right::of_role(&t, "guest"), 2);
    assert_eq!(
        zone.receive(twin.clone(), at(2)),
        Err(ZoneRefusal::TwoTexts)
    );
    assert_eq!(
        may(&zone, &g, &[&trio.h], 3),
        Err(ZoneRefusal::Lapsed("sender"))
    );
    // For good, and across a restart.
    let mut again = Zone::restored(&zone.state().unwrap()).unwrap();
    again
        .receive(renew(&mut g, &t, &Right::of_role(&t, "guest"), 3), at(3))
        .unwrap();
    assert_eq!(
        may(&again, &g, &[&trio.h], 4),
        Err(ZoneRefusal::Lapsed("sender"))
    );
}

#[test]
fn a222_it_closes_as_the_agreement_says() {
    for (by, needed) in [
        (ClosedBy::Any, 1),
        (ClosedBy::Majority, 2),
        (ClosedBy::Host, 3),
    ] {
        let mut t = terms();
        t.ends.closed_by = by;
        let (mut h, mut g, mut c) = (hand(1), hand(2), hand(3));
        let mut zone = Zone::new(t.clone(), hand(1).public()).unwrap();
        let ag = accept(&mut g, &t, "guest", 12, 0);
        let ac = accept(&mut c, &t, "checker", 13, 0);
        for s in [
            accept(&mut h, &t, "host", 11, 0),
            admit(&mut h, &t, &ag, 0),
            admit(&mut h, &t, &ac, 0),
            ag,
            ac,
        ] {
            zone.receive(s, at(0)).unwrap();
        }
        for (n, hand) in [&mut g, &mut c, &mut h].into_iter().enumerate() {
            assert_eq!(zone.closed(at(1)), None, "{by:?}");
            zone.receive(hand.sign(&t, Act::Close, at(1)).unwrap(), at(1))
                .unwrap();
            if n + 1 == needed {
                break;
            }
        }
        assert_eq!(zone.closed(at(1)), Some(Closed::Members), "{by:?}");
        assert_eq!(may(&zone, &g, &[&h], 1), Err(ZoneRefusal::Closed));
    }
    let (mut trio, mut zone) = trio();
    assert_eq!(zone.closed(terms().ends.deadline), Some(Closed::Deadline));
    zone.receive(withdraw(&mut trio.h, &terms(), &[], 1), at(1))
        .unwrap();
    assert_eq!(zone.closed(at(1)), Some(Closed::Role));
}

/// The same gestures, first received at the same instants, in every order: one judgement.
#[test]
fn a222_the_order_of_arrival_changes_nothing() {
    let (mut trio, _) = trio();
    let t = terms();
    let all = Right::of_role(&t, "guest");
    let send: Vec<Right> = all
        .iter()
        .copied()
        .filter(|r| matches!(r, Right::Send(_)))
        .collect();
    let mut said = trio.said.clone();
    said.push(renew(&mut trio.g, &t, &all, 10));
    said.push(withdraw(&mut trio.g, &t, &send, 11));
    said.push(renew(&mut trio.g, &t, &all, 12));
    let mut judged = std::collections::BTreeSet::new();
    let mut order: Vec<usize> = (0..said.len()).collect();
    let mut tried = 0u32;
    permute(&mut order, 0, &mut |order| {
        tried += 1;
        // One order out of seven: 5,760 of 40,320, and each place meets each gesture.
        if tried % 7 != 0 {
            return;
        }
        let mut zone = Zone::new(t.clone(), hand(1).public()).unwrap();
        for n in order {
            zone.receive(said[*n].clone(), at(12)).unwrap();
        }
        let seats: Vec<_> = zone
            .members()
            .into_iter()
            .map(|s| (s.role, s.key, s.until, s.rights, s.left))
            .collect();
        judged.insert(format!(
            "{seats:?} {:?}",
            zone.in_force().map(|a| a.revision)
        ));
    });
    assert_eq!(judged.len(), 1);
}

fn permute(order: &mut Vec<usize>, from: usize, each: &mut impl FnMut(&[usize])) {
    if from == order.len() {
        return each(order);
    }
    for n in from..order.len() {
        order.swap(from, n);
        permute(order, from + 1, each);
        order.swap(from, n);
    }
}

#[test]
fn a222_a_zone_is_stored_and_comes_back_the_same() {
    let (mut trio, mut zone) = trio();
    let t = terms();
    for s in 1..40 {
        let rights = Right::of_role(&t, "guest");
        zone.receive(renew(&mut trio.g, &t, &rights, s), at(s))
            .unwrap();
    }
    // Renewals do not pile up: the last one is enough.
    assert_eq!(zone.gestures().count(), 6);
    let state = zone.state().unwrap();
    let back = Zone::restored(&state).unwrap();
    assert_eq!(back.state().unwrap(), state);
    assert_eq!(back.members(), zone.members());
    let first = trio.said[0].clone();
    assert_eq!(zone.receive(first, at(99)), Ok(false));
}

#[test]
fn a222_a_revision_is_told_narrower_or_wider_by_whoever_reads_it() {
    let t = terms();
    let with = |change: &dyn Fn(&mut ad_hoc_ab_ante_zone::Agreement)| {
        let mut n = t.clone();
        n.revision = 2;
        n.follows = Some(t.fingerprint().unwrap());
        change(&mut n);
        n.widens(&t)
    };
    assert!(with(&|_| {}).is_empty());
    assert!(with(&|n| n.keeps.clear()).is_empty());
    assert!(with(&|n| n.renewal -= 1).is_empty());
    assert!(with(&|n| {
        n.passes.pop();
    })
    .is_empty());
    assert_eq!(with(&|n| n.keeps[0].until = None), ["keeps"]);
    assert_eq!(with(&|n| n.renewal += 1), ["renewal"]);
    assert_eq!(with(&|n| n.onward.push("anybody".into())), ["onward"]);
    assert_eq!(with(&|n| n.ends.closed_by = ClosedBy::Host), ["ends"]);
    assert_eq!(with(&|n| n.members[1].needed = false), ["members"]);
    assert_eq!(with(&|n| n.follows = Some([0; 32])), ["follows"]);
    assert_eq!(with(&|n| n.host.successor = None), ["host"]);
}

#[test]
fn a222_one_hand_signs_only_what_does_not_harm_it() {
    let t = terms();
    let mut g = hand(2);
    let rights = Right::of_role(&t, "guest");
    let far = Act::Renew {
        until: at(PERIOD + 1),
        rights,
    };
    assert_eq!(g.sign(&t, far, at(0)), Err(ZoneRefusal::Malformed("until")));
    let mut other = t.clone();
    other.zone = [9; 16];
    assert_eq!(
        g.sign(&other, Act::Decline, at(0)),
        Err(ZoneRefusal::OtherZone)
    );
    // What was refused used no number.
    assert_eq!(g.sign(&t, Act::Propose, at(0)).unwrap().gesture().number, 1);
    assert!(!format!("{g:?}").contains("key"));
}

/// A second revision let somebody in; a third one, written from the first, forgets them.
#[test]
fn a222_a_revision_cannot_quietly_leave_a_newcomer_out() {
    let (mut trio, mut zone) = trio();
    let t = terms();
    let revised = |revision: u64| {
        let mut n = t.clone();
        n.revision = revision;
        n.follows = Some(t.fingerprint().unwrap());
        n
    };
    let (mut two, three) = (revised(2), revised(3));
    two.renewal = PERIOD / 2;
    zone.learn(two.clone()).unwrap();
    zone.learn(three.clone()).unwrap();
    for (hand, role, x) in [
        (&mut trio.h, "host", 11),
        (&mut trio.g, "guest", 12),
        (&mut trio.c, "checker", 13),
    ] {
        zone.receive(next(hand, &zone, &two, role, x, 1).unwrap(), at(1))
            .unwrap();
    }
    let mut d = hand(4);
    let ad = next(&mut d, &zone, &two, "reader", 14, 2).unwrap();
    zone.receive(ad.clone(), at(2)).unwrap();
    zone.receive(admit(&mut trio.h, &two, &ad, 2), at(2))
        .unwrap();
    // The third one repeats the first, and yet it widens what is in force here.
    assert!(three.widens(&t).is_empty());
    assert_eq!(zone.widens(&three), ["renewal"]);
    assert_eq!(
        next(&mut trio.g, &zone, &three, "guest", 12, 3),
        Err(ZoneRefusal::LeavesOut)
    );
    // Once the newcomer said yes to it, nobody is left out.
    zone.receive(next(&mut d, &zone, &three, "reader", 14, 4).unwrap(), at(4))
        .unwrap();
    assert!(next(&mut trio.g, &zone, &three, "guest", 12, 5).is_ok());
}

/// W1: before anything stands, one member alone writes terms of its own.
#[test]
fn a222_nobody_takes_a_zone_before_it_stands() {
    let t = terms();
    let (mut h, mut m, mut m2) = (hand(1), hand(66), hand(67));
    let mut zone = Zone::new(t.clone(), h.public()).unwrap();
    zone.receive(accept(&mut h, &t, "host", 11, 0), at(0))
        .unwrap();
    let mut rival = t.clone();
    rival.revision = 2;
    rival.follows = Some(t.fingerprint().unwrap());
    rival.host.key = m.public();
    rival.host.exchange = exchange(66);
    zone.learn(rival.clone()).unwrap();
    let a = next(&mut m, &zone, &rival, "host", 66, 1).unwrap();
    let b = next(&mut m2, &zone, &rival, "guest", 68, 1).unwrap();
    let i = admit(&mut m, &rival, &b, 1);
    for s in [a, b, i] {
        zone.receive(s, at(1)).unwrap();
    }
    assert!(zone.in_force().is_none());
    // Not even once this device's own right has lapsed.
    zone.settle(at(PERIOD));
    assert!(zone.in_force().is_none());
    let mut g = hand(2);
    let ag = accept(&mut g, &t, "guest", 12, 2);
    zone.receive(ag.clone(), at(2)).unwrap();
    zone.receive(admit(&mut h, &t, &ag, 2), at(2)).unwrap();
    assert_eq!(zone.in_force().map(|a| a.revision), Some(1));
}

/// W2: neither a stranger, nor many, nor one member fills the room of the others.
#[test]
fn a222_nobody_fills_the_room_of_somebody_else() {
    let (mut trio, mut zone) = trio();
    let t = terms();
    let mut taken = 0;
    for seed in 100..120 {
        let mut s = hand(seed);
        for _ in 0..20 {
            let act = if seed % 2 == 0 {
                Act::Propose
            } else {
                Act::Withdraw { rights: vec![] }
            };
            taken += u32::from(zone.receive(s.sign(&t, act, at(1)).unwrap(), at(1)).is_ok());
        }
    }
    assert_eq!(taken, 256);
    // A newcomer the host admitted first still comes in; one it did not is told.
    let mut late = hand(8);
    let al = accept(&mut late, &t, "reader", 18, 2);
    assert_eq!(zone.receive(al.clone(), at(2)), Err(ZoneRefusal::Full));
    zone.receive(admit(&mut trio.h, &t, &al, 2), at(2)).unwrap();
    assert_eq!(zone.receive(al, at(2)), Ok(true));
    // One member says too much: it may still leave, and the others still renew.
    let said = (0..300)
        .map(|_| trio.c.sign(&t, Act::Propose, at(3)).unwrap())
        .map(|s| zone.receive(s, at(3)))
        .filter(|r| r.is_ok())
        .count();
    assert_eq!(said, 247);
    let rights = Right::of_role(&t, "guest");
    zone.receive(renew(&mut trio.g, &t, &rights, 4), at(4))
        .unwrap();
    zone.receive(withdraw(&mut trio.c, &t, &[], 4), at(4))
        .unwrap();
    // Revisions nobody here speaks for are few; a member's own is always heard.
    let mut n = t.clone();
    n.follows = Some(t.fingerprint().unwrap());
    let learned = (2..40)
        .filter(|r| {
            n.revision = *r;
            zone.learn(n.clone()).is_ok()
        })
        .count();
    assert_eq!(learned, 16);
    n.revision = 50;
    let says = trio.g.sign(&n, Act::Propose, at(5)).unwrap();
    zone.receive(says, at(5)).unwrap();
    assert_eq!(zone.learn(n), Ok(()));
    let state = zone.state().unwrap();
    assert_eq!(Zone::restored(&state).unwrap().state().unwrap(), state);
}

#[test]
fn a222_a_long_life_is_stored_in_little() {
    let (mut trio, mut zone) = trio();
    let t = terms();
    let rights = Right::of_role(&t, "guest");
    let mut size = 0;
    for s in 1..300 {
        zone.receive(renew(&mut trio.g, &t, &rights, s), at(s))
            .unwrap();
        if s == 100 {
            size = zone.state().unwrap().len();
        }
    }
    assert!(zone.state().unwrap().len() <= size + 64);
}

/// W5: a right belongs to one revision, and a yes to the next one takes it again: it is said.
#[test]
fn a222_a_yes_that_gives_back_what_was_given_up_says_so() {
    let (mut trio, _) = trio();
    let t = terms();
    let mut zone = Zone::new(t.clone(), trio.g.public()).unwrap();
    for s in &trio.said {
        zone.receive(s.clone(), at(0)).unwrap();
    }
    let mut two = t.clone();
    two.revision = 2;
    two.follows = Some(t.fingerprint().unwrap());
    let all = Right::of_role(&t, "guest");
    assert!(zone.regained(&two, "guest").is_empty());
    let (kept, given): (Vec<Right>, Vec<Right>) = all
        .into_iter()
        .partition(|r| matches!(r, Right::Receive(_)));
    zone.receive(withdraw(&mut trio.g, &t, &kept, 1), at(1))
        .unwrap();
    zone.learn(two.clone()).unwrap();
    assert!(zone.widens(&two).is_empty());
    assert_eq!(zone.regained(&two, "guest"), given);
}

/// V2: a second revision let somebody in; a device that never heard of them moves to a third. A fourth joins them again
/// when it follows what both know, and the newcomer says yes to it first.
#[test]
fn a222_two_devices_may_part_and_a_fourth_revision_joins_them() {
    let (mut trio, mut knows) = trio();
    let t = terms();
    let revised = |revision: u64| {
        let mut n = t.clone();
        n.revision = revision;
        n.follows = Some(t.fingerprint().unwrap());
        n
    };
    let (two, three, four) = (revised(2), revised(3), revised(4));
    let mut ignores = knows.clone();
    knows.learn(two.clone()).unwrap();
    knows.learn(three.clone()).unwrap();
    ignores.learn(three.clone()).unwrap();
    let mut d = hand(4);
    let hands = |trio: &mut Trio, zone: &Zone, n, s| {
        [
            next(&mut trio.h, zone, n, "host", 11, s).unwrap(),
            next(&mut trio.g, zone, n, "guest", 12, s).unwrap(),
            next(&mut trio.c, zone, n, "checker", 13, s).unwrap(),
        ]
    };
    for s in hands(&mut trio, &knows, &two, 1) {
        knows.receive(s, at(1)).unwrap();
    }
    let ad = next(&mut d, &knows, &two, "reader", 14, 2).unwrap();
    let id = admit(&mut trio.h, &two, &ad, 2);
    // Signed where the newcomer is not known.
    let third = hands(&mut trio, &ignores, &three, 2);
    for s in [ad, id].into_iter().chain(third.clone()) {
        knows.receive(s, at(2)).unwrap();
    }
    for s in third {
        ignores.receive(s, at(2)).unwrap();
    }
    let revision = |z: &Zone| z.in_force().map(|a| a.revision);
    assert_eq!((revision(&knows), revision(&ignores)), (Some(2), Some(3)));

    for z in [&mut knows, &mut ignores] {
        z.learn(four.clone()).unwrap();
    }
    let first = next(&mut d, &knows, &four, "reader", 14, 3).unwrap();
    knows.receive(first.clone(), at(3)).unwrap();
    let mut said = vec![admit(&mut trio.h, &four, &first, 3), first];
    said.extend(hands(&mut trio, &knows, &four, 3));
    for z in [&mut knows, &mut ignores] {
        for s in &said {
            z.receive(s.clone(), at(3)).unwrap();
        }
        assert_eq!(revision(z), Some(4));
        assert!(z.members().iter().any(|s| s.key == d.public()));
    }
}

/// W6: whoever comes after a takeover cannot judge it: when the host was last heard is on no signature. A revision that
/// names the successor as the host settles it for everybody, a newcomer included.
#[test]
fn a222_after_a_takeover_a_revision_names_the_new_host() {
    let (mut trio, mut zone) = trio();
    let t = terms();
    let late = PERIOD + 1;
    for (hand, role) in [(&mut trio.c, "checker"), (&mut trio.g, "guest")] {
        zone.receive(renew(hand, &t, &Right::of_role(&t, role), 90), at(90))
            .unwrap();
    }
    let address = "https://two.example/door".to_string();
    let take = trio
        .c
        .sign(&t, Act::TakeOver { address }, at(late))
        .unwrap();
    zone.receive(take, at(late)).unwrap();

    // The successor hosts, in its own role; nobody needs the former one any more.
    let mut two = t.clone();
    two.revision = 2;
    two.follows = Some(t.fingerprint().unwrap());
    two.host.key = trio.c.public();
    two.host.exchange = exchange(13);
    two.host.role = "checker".into();
    two.host.successor = None;
    for p in &mut two.members {
        p.needed = p.role == "checker" || p.role == "guest";
    }
    two.ends_without = vec!["checker".into()];
    zone.learn(two.clone()).unwrap();
    for (hand, role, x) in [(&mut trio.c, "checker", 13), (&mut trio.g, "guest", 12)] {
        let s = next(hand, &zone, &two, role, x, late).unwrap();
        zone.receive(s, at(late)).unwrap();
    }
    assert_eq!(zone.in_force().map(|a| a.revision), Some(2));
    assert_eq!(zone.left_out(), [trio.h.public()]);

    let mut n = hand(4);
    let mut newcomer = Zone::new(t.clone(), n.public()).unwrap();
    newcomer.learn(two.clone()).unwrap();
    let mut refused = 0;
    for s in zone.gestures() {
        refused += u32::from(newcomer.receive(s.clone(), at(late + 1)).is_err());
    }
    assert_eq!(refused, 1, "the takeover alone");
    let yes = next(&mut n, &newcomer, &two, "reader", 14, late + 1).unwrap();
    let let_in = admit(&mut trio.c, &two, &yes, late + 1);
    for z in [&mut newcomer, &mut zone] {
        for s in [&yes, &let_in] {
            z.receive(s.clone(), at(late + 1)).unwrap();
        }
        assert_eq!(z.in_force().map(|a| a.revision), Some(2));
        assert_eq!(z.host(), (trio.c.public(), None));
        assert_eq!(may(z, &trio.g, &[&trio.c], late + 2), Ok(()));
    }
}

#[test]
fn a222_a_member_does_not_take_back_its_seat_with_another_agreement() {
    let (t, mut other) = (terms(), terms());
    other.purpose = "Another.".into();
    // The number is free, and lower than the one that counted: nothing tells it apart but the revision it names.
    let early = accept(&mut hand(2), &other, "guest", 12, 0);
    let (mut h, mut g) = (hand(1), hand(2));
    g.sign(&t, Act::Decline, at(0)).unwrap();
    let yes = accept(&mut g, &t, "guest", 12, 0);
    let events = [
        admit(&mut h, &t, &yes, 0),
        accept(&mut h, &t, "host", 11, 0),
        yes.clone(),
    ];
    let mut zone = Zone::new(t.clone(), h.public()).unwrap();
    for e in events.clone() {
        zone.receive(e, at(0)).unwrap();
    }
    assert_eq!(
        zone.receive(early.clone(), at(1)),
        Err(ZoneRefusal::TwoTexts)
    );
    let seat = |z: &Zone| z.members().into_iter().find(|s| s.key == g.public());
    assert!(seat(&zone).is_some_and(|s| s.stopped && !s.left));
    // The other one first: the key is stopped all the same, and nothing stands with it.
    let mut zone = Zone::new(t, h.public()).unwrap();
    zone.receive(early, at(0)).unwrap();
    for e in events {
        let known = e != yes;
        assert_eq!(zone.receive(e, at(0)).is_ok(), known);
    }
    assert!(zone.in_force().is_none());
}
