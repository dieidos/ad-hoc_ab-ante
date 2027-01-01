//! The third proof of chapter 11, **in one process and with scripted roles**: Alice and David compare two evaluations,
//! C computes, B checks. Four devices hold their own keys and judge alone; nothing here plays the network.

mod common;

use std::collections::BTreeSet;

use ad_hoc_ab_ante_core::Timestamp;
use ad_hoc_ab_ante_http::{Link, Mention, Message, StatementMsg, Thread};
use ad_hoc_ab_ante_zone::{
    seal_matter, Act, Agreement, Clear, ClosedBy, Door, Ends, Guest, GuestNext, Hand, Heard, Host,
    HostNext, Invitation, Keep, Kind, Nature, Offer, Pass, Place, Reads, Right, Side,
    SignedGesture, Yes, Zone, ZoneRefusal, HEARD_MAX,
};
use common::{accept, draw, exchange, key, withdraw, T0};

const END: u64 = 1_000;

fn at(s: u64) -> Timestamp {
    Timestamp::from_raw(T0 + s)
}

/// One member's device in one zone.
struct Device {
    hand: Hand,
    exchange: u8,
    view: Zone,
}

impl Device {
    fn key(&self) -> [u8; 32] {
        self.hand.public()
    }

    fn seal(&mut self, to: [u8; 32], text: &str, s: u64) -> Result<String, ZoneRefusal> {
        let draw = draw(s as u8 + 1);
        self.view
            .seal_to(&self.hand, &to, text, None, at(END), draw, at(s))
    }

    fn note(&mut self, to: [u8; 32], content: &str, s: u64) -> Result<String, ZoneRefusal> {
        let text = say("n-1", "board", content, &[]).to_wire().unwrap();
        self.seal(to, &text, s)
    }

    /// The content of a statement.
    fn hear(&self, from: [u8; 32], wire: &str, s: u64) -> Result<String, ZoneRefusal> {
        match Message::from_wire(&self.open(from, wire, s)?).unwrap() {
            Message::Statement(m) => Ok(m.content),
            other => panic!("{other:?}"),
        }
    }

    fn open(&self, from: [u8; 32], wire: &str, s: u64) -> Result<String, ZoneRefusal> {
        let secret = [self.exchange; 32];
        self.view.open_from(&self.hand, &secret, &from, wire, at(s))
    }

    /// Judged and sealed for each recipient, then opened and judged again by each.
    fn tell(&mut self, to: &[&Device], m: &Message, s: u64) -> Result<Vec<Message>, ZoneRefusal> {
        let me = self.key();
        let text = m.to_wire().unwrap();
        to.iter()
            .map(|d| {
                let wire = self.seal(d.key(), &text, s)?;
                let read = Message::from_wire(&d.open(me, &wire, s)?).unwrap();
                d.view.allowed(&me, &read, None, &[d.key()], at(s))?;
                Ok(read)
            })
            .collect()
    }
}

fn agreement(
    zone: u8,
    host: (u8, &str),
    others: &[(&str, Nature)],
    passes: Vec<Pass>,
) -> Agreement {
    let place = |role: &str, nature| Place {
        role: role.into(),
        places: 1,
        nature,
        needed: role == host.1,
    };
    let mut members: Vec<_> = others.iter().map(|(r, n)| place(r, *n)).collect();
    members.push(place(host.1, Nature::Any));
    members.sort_by(|a, b| a.role.cmp(&b.role));
    let mut spaces: Vec<_> = passes.iter().flat_map(|p| p.spaces.clone()).collect();
    spaces.sort();
    spaces.dedup();
    Agreement {
        zone: [zone; 16],
        revision: 1,
        follows: None,
        purpose: "Compare two evaluations.".into(),
        host: Host {
            key: key(host.0).verifying_key().to_bytes(),
            exchange: exchange(host.0 + 100),
            role: host.1.into(),
            successor: None,
        },
        members,
        spaces,
        passes,
        onward: vec![],
        reads: Reads::After,
        renewal: END,
        ends: Ends {
            deadline: at(END),
            event: None,
            closed_by: ClosedBy::Host,
        },
        ends_without: vec![host.1.into()],
        keeps: vec![Keep {
            what: "the scores and the reserves".into(),
            by: host.1.into(),
            purpose: "to compare next month".into(),
            until: None,
        }],
        clear: Clear::Nothing,
        again: false,
        cites: None,
    }
}

fn pass(from: &str, to: &[&str], space: &str, mentions: &[Link]) -> Pass {
    Pass {
        from: from.into(),
        to: to.iter().map(|r| r.to_string()).collect(),
        kind: Kind::Statement,
        spaces: vec![space.into()],
        codes: vec![],
        mentions: mentions.to_vec(),
    }
}

/// Everybody meets the host through one invitation, compares their digits with it, and hears of the others from it.
fn meet(terms: &Agreement, host: u8, guests: &[(u8, &str, Nature)]) -> (Invitation, Vec<Device>) {
    let invitation = Invitation {
        host: "https://door.example/zone".into(),
        offer: Offer::Whole(Box::new(terms.clone())),
        bindings: vec!["ad-hoc-ab-ante-http/1".into()],
        deadline: at(300),
        key: [0x5e; 32],
    };
    let none = BTreeSet::new();
    let mut h = Hand::new(key(host), terms.zone);
    let own = accept(&mut h, terms, &terms.host.role, host + 100, 0);
    let mut gestures: Vec<SignedGesture> = vec![own.clone()];
    let mut door = Door::open(invitation.clone(), &none, [host + 100; 32], own).unwrap();
    let mut hands = vec![(h, host + 100)];
    for (seed, role, nature) in guests {
        let yes = Yes {
            role: role.to_string(),
            nature: *nature,
            acts_for: None,
            until: at(END),
        };
        let own = Hand::new(key(*seed), terms.zone);
        let (x, value) = ([*seed + 100; 32], [*seed + 50; 32]);
        let (mut g, first) =
            Guest::arrive(&invitation, &none, own, x, value, yes, at(1), draw(*seed)).unwrap();
        let h = &mut hands[0].0;
        let HostNext::Answer { guest, envelope } = door
            .arrive(h, &first, [*seed + 60; 32], at(1), draw(*seed))
            .unwrap()
        else {
            panic!("an answer")
        };
        let GuestNext::Spend { envelope, .. } =
            g.receive(&envelope, &none, at(1), draw(1)).unwrap()
        else {
            panic!("a reveal")
        };
        let HostNext::Compare {
            envelope, digits, ..
        } = door.receive(h, &envelope, at(1), draw(2)).unwrap()
        else {
            panic!("the digits")
        };
        let shown = g.receive(&envelope, &none, at(1), draw(3)).unwrap();
        assert_eq!(shown, GuestNext::Compare(digits));
        let yes = g.confirm(true, draw(4)).unwrap();
        door.receive(h, &yes, at(1), draw(5)).unwrap();
        door.confirm(&guest, true).unwrap();
        let (sixth, seated) = door.seat(h, &guest, None, None, at(2), draw(6)).unwrap();
        g.receive(&sixth, &none, at(2), draw(7)).unwrap();
        gestures.extend([seated.guest, seated.admit]);
        hands.push((g.into_parts().unwrap().0, *seed + 100));
    }
    let devices = hands
        .into_iter()
        .map(|(hand, exchange)| {
            let mut view = Zone::new(terms.clone(), hand.public()).unwrap();
            for g in &gestures {
                view.receive(g.clone(), at(2)).unwrap();
            }
            Device {
                hand,
                exchange,
                view,
            }
        })
        .collect();
    (invitation, devices)
}

fn say(id: &str, space: &str, content: &str, on: &[(&Message, Link)]) -> Message {
    let mention = |(m, link): &(&Message, Link)| Mention {
        id: m.id().into(),
        fingerprint: m.fingerprint().unwrap(),
        link: *link,
        unchecked: (*link == Link::Verifies).then(|| "The files.".into()),
    };
    Message::Statement(StatementMsg {
        receipt: None,
        id: id.into(),
        session_id: "comparison".into(),
        author: "as written".into(),
        content: content.into(),
        space: space.into(),
        thread: Thread {
            salt: Some([id.len() as u8; 32]),
            builds_on: on.iter().map(mention).collect(),
        },
    })
}

#[test]
fn four_participants_two_zones_and_one_link_cut() {
    use Link::{Contests, Verifies};
    // The board of the four: Alice hosts. The link of the two agents: C hosts, and Alice is not in it.
    let everybody = ["alice", "calculator", "checker", "david"];
    let to = |me: &str| -> Vec<&str> { everybody.into_iter().filter(|r| *r != me).collect() };
    let passes = everybody
        .iter()
        .map(|r| pass(r, &to(r), "board", &[Contests, Verifies]))
        .collect();
    let guests = [
        ("calculator", Nature::Program),
        ("checker", Nature::Program),
        ("david", Nature::Person),
    ];
    let board = agreement(1, (1, "alice"), &guests, passes);
    let seats = [
        (2, "calculator", Nature::Program),
        (3, "checker", Nature::Program),
        (4, "david", Nature::Person),
    ];
    let (_, four) = meet(&board, 1, &seats);
    let [mut alice, mut c, mut b, mut david]: [Device; 4] = four.try_into().ok().unwrap();
    let passes = vec![
        pass("calculator", &["checker"], "score", &[]),
        pass("checker", &["calculator"], "score", &[Verifies]),
    ];
    // Other keys: the two zones cannot recognise them.
    let link = agreement(
        2,
        (12, "calculator"),
        &[("checker", Nature::Program)],
        passes,
    );
    let (invitation, two) = meet(&link, 12, &[(13, "checker", Nature::Program)]);
    let [mut c2, mut b2]: [Device; 2] = two.try_into().ok().unwrap();
    assert_ne!(c.key(), c2.key());

    // Scope: B receives the score and its receipt from C, and no file has a way out.
    let score = say("s-1", "score", "0.82 - receipt 9f3a", &[]);
    assert_eq!(c2.tell(&[&b2], &score, 3).unwrap()[0], score);
    let files = say("f-1", "files", "the source examples", &[]);
    let refused = Err(ZoneRefusal::NotAllowed("passes"));
    assert_eq!(c2.tell(&[&b2], &files, 3), refused);
    assert_eq!(c.tell(&[&b], &files, 3), refused);

    // The recipient changed: a stranger to the zone, be it a member of the other one.
    let stranger = Err(ZoneRefusal::Lapsed("recipient"));
    assert_eq!(c2.tell(&[&david], &score, 3), stranger);
    assert_eq!(c2.tell(&[&b2, &alice], &score, 3), stranger);

    // Disagreement: the common contribution, its check and its contest reach the others, each tied to what it names.
    let common = say("c-1", "board", "0.82 - receipt 9f3a", &[]);
    c.tell(&[&alice, &b, &david], &common, 4).unwrap();
    let check = say(
        "c-02",
        "board",
        "Sum redone. Files not seen.",
        &[(&common, Verifies)],
    );
    b.tell(&[&alice, &c, &david], &check, 5).unwrap();
    let contest = say(
        "c-003",
        "board",
        "The sample is too small.",
        &[(&common, Contests)],
    );
    let read = david.tell(&[&alice, &b, &c], &contest, 6).unwrap();
    assert!(read[0].thread().unwrap().builds_on[0].holds(&common));
    // One private line added to it is another message: the mention, like a yes given to its fingerprint, no longer holds.
    let longer = say("c-1", "board", "0.82 - receipt 9f3a. Client: Durand", &[]);
    assert!(!read[0].thread().unwrap().builds_on[0].holds(&longer));

    // In the middle of the work, B gives up sending: rank 2 of the passes is its own. It still reads.
    let read_only: Vec<Right> = [0, 1, 3].map(Right::Receive).to_vec();
    let less = withdraw(&mut b.hand, &board, &read_only, 6);
    for d in [&mut alice, &mut b, &mut c, &mut david] {
        d.view.receive(less.clone(), at(6)).unwrap();
    }
    assert_eq!(b.tell(&[&alice], &check, 6), refused);
    let more = say("c-00005", "board", "A second sample is coming.", &[]);
    c.tell(&[&b], &more, 6).unwrap();

    // C's link to B is withdrawn. What waited stays, on both sides; the board goes on.
    let gone = withdraw(&mut c2.hand, &link, &[], 7);
    c2.view.receive(gone.clone(), at(7)).unwrap();
    assert_eq!(c2.tell(&[&b2], &score, 7), Err(ZoneRefusal::Closed));
    // B has not heard of it yet, and learns it before the late message.
    b2.view.receive(gone, at(8)).unwrap();
    let late = b2.view.allowed(&c2.key(), &score, None, &[b2.key()], at(8));
    assert_eq!(late, Err(ZoneRefusal::Closed));
    let on = say("c-0004", "board", "Shall we take 0.82 with a reserve?", &[]);
    alice.tell(&[&b, &c, &david], &on, 9).unwrap();

    // Closing: Alice leaves, the board ends for everybody, and an invitation of the link opens nothing any more.
    let end = withdraw(&mut alice.hand, &board, &[], 10);
    for d in [&mut alice, &mut b, &mut c, &mut david] {
        d.view.receive(end.clone(), at(10)).unwrap();
        assert!(d.view.closed(at(10)).is_some());
    }
    assert_eq!(david.tell(&[&b], &on, 11), Err(ZoneRefusal::Closed));
    let spent = BTreeSet::from([invitation.fingerprint()]);
    let own = accept(&mut c2.hand, &link, "calculator", 112, 11);
    let again = Door::open(invitation, &spent, [112; 32], own);
    assert_eq!(again.unwrap_err(), ZoneRefusal::Spent);
}

fn three() -> (Agreement, [Device; 3]) {
    let seats = [(2, "beth", Nature::Person), (3, "carl", Nature::Person)];
    let guests = [("beth", Nature::Person), ("carl", Nature::Person)];
    let passes = vec![
        pass("alice", &["beth", "carl"], "board", &[]),
        pass("beth", &["alice"], "board", &[]),
        pass("carl", &["alice", "beth"], "board", &[]),
    ];
    let terms = agreement(3, (1, "alice"), &guests, passes);
    let (_, devices) = meet(&terms, 1, &seats);
    (terms, devices.try_into().ok().unwrap())
}

#[test]
fn what_is_sealed_for_one_member_opens_for_that_one_only() {
    let (terms, [mut a, mut b, mut c]) = three();
    let (ka, kb, kc) = (a.key(), b.key(), c.key());
    let wire = a.note(kb, "for b", 3).unwrap();
    assert_eq!(b.hear(ka, &wire, 3).as_deref(), Ok("for b"));
    assert_eq!(c.open(ka, &wire, 3), Err(ZoneRefusal::Refused));
    // C cannot pass it off as its own, nor be taken for the host.
    assert_eq!(b.open(kc, &wire, 3), Err(ZoneRefusal::Refused));
    let from_c = c.note(kb, "from c", 3).unwrap();
    assert_eq!(b.hear(kc, &from_c, 3).as_deref(), Ok("from c"));
    assert_eq!(b.open(ka, &from_c, 3), Err(ZoneRefusal::Refused));
    // The same envelope opens again: `Heard` tells it, by sender, until its deadline, whatever the clock then says.
    assert_eq!(b.hear(kc, &from_c, 4).as_deref(), Ok("from c"));
    let mut heard = Heard::default();
    assert_eq!(heard.first(&from_c, at(4)), Ok(()));
    assert_eq!(heard.first(&from_c, at(5)), Err(ZoneRefusal::Double));
    assert_eq!(heard.first(&wire, at(5)), Ok(()));
    // One sender fills its own room, never another's, and the room comes back with the deadlines.
    let nonce = |n: usize| format!(r#""nonce":"{n:048x}""#);
    let i = from_c.find(r#""nonce""#).unwrap();
    let nth = |n: usize| {
        format!(
            "{}{}{}",
            &from_c[..i],
            nonce(n),
            &from_c[i + nonce(n).len()..]
        )
    };
    for n in 1..HEARD_MAX {
        heard.first(&nth(n), at(5)).unwrap();
    }
    assert_eq!(heard.first(&nth(HEARD_MAX), at(5)), Err(ZoneRefusal::Full));
    let from_b = b.note(ka, "from b", 5).unwrap();
    assert_eq!(heard.first(&from_b, at(5)), Ok(()));
    let ended = Err(ZoneRefusal::InvitationEnded);
    assert_eq!(heard.first(&from_c, at(END)), ended);
    assert_eq!(heard.first(&from_c, at(5)), ended);

    // Where a number says what came before, nothing is listed: the hour alone, and a clock set back gives nothing more.
    let mut heard = Heard::default();
    for n in 0..=HEARD_MAX {
        assert_eq!(heard.in_time(&nth(n), at(5)), Ok(()));
    }
    assert_eq!(heard.in_time(&from_c, at(END - 1)), Ok(()));
    for hour in [END, 5] {
        assert_eq!(heard.in_time(&from_c, at(hour)), Err(ZoneRefusal::TooOld));
    }
    // A message is judged for this very recipient: Beth may write to Alice, not to Carl.
    let m = say("m-1", "board", "hello", &[]).to_wire().unwrap();
    b.seal(ka, &m, 3).unwrap();
    let no = Err(ZoneRefusal::NotAllowed("recipient"));
    assert_eq!(b.seal(kc, &m, 3), no);
    // A fault of writing does not go round the agreement, whoever the recipient is: what is not read is not sent.
    let unread = Err(ZoneRefusal::Malformed("text"));
    for bad in [
        m.replacen(':', ": ", 1),
        m.replacen('{', r#"{"more":1,"#, 1),
        "free".into(),
    ] {
        assert_eq!(b.seal(kc, &bad, 3), unread);
        assert_eq!(b.seal(ka, &bad, 3), unread);
        // Sealed by other means, it is not given to the application either.
        let x = exchange(a.exchange);
        let wire = seal_matter(&bad, Side::Host, &x, &b.hand, at(END), draw(70)).unwrap();
        assert_eq!(a.open(kb, &wire, 3), unread);
    }
    // Terms of this zone travel, those of another do not.
    let mut next = terms.clone();
    (next.revision, next.follows) = (2, Some(terms.fingerprint().unwrap()));
    let wire = b.seal(ka, &next.to_wire().unwrap(), 3).unwrap();
    assert_eq!(a.open(kb, &wire, 3), next.to_wire());
    next.zone = [9; 16];
    let other = b.seal(ka, &next.to_wire().unwrap(), 3);
    assert_eq!(other, Err(ZoneRefusal::OtherZone));
    // Oneself, and a view that is not this hand's: another zone, another key, terms it never accepted.
    assert_eq!(a.note(ka, "me", 3), Err(ZoneRefusal::Lapsed("recipient")));
    let mut other = terms.clone();
    other.purpose = "Something else.".into();
    let mut elsewhere = terms.clone();
    elsewhere.zone = [9; 16];
    for view in [
        Zone::new(other, ka).unwrap(),
        Zone::new(elsewhere, ka).unwrap(),
        b.view.clone(),
    ] {
        let kept = std::mem::replace(&mut a.view, view);
        assert_eq!(a.note(kb, "x", 3), Err(ZoneRefusal::OtherZone));
        assert_eq!(a.open(kb, &wire, 3), Err(ZoneRefusal::OtherZone));
        a.view = kept;
    }
}

#[test]
fn a_member_gone_lapsed_or_stopped_receives_no_content_and_a_renewal_still_travels() {
    let (terms, [mut a, mut b, mut c]) = three();
    let (ka, kb, kc) = (a.key(), b.key(), c.key());
    // Beth renews for a short time, then all three fall silent past it.
    let renew = |d: &mut Device, until: u64, s: u64| {
        let act = Act::Renew {
            until: at(until),
            rights: Right::of_role(&terms, if d.key() == kb { "beth" } else { "alice" }),
        };
        d.hand.sign(&terms, act, at(s)).unwrap()
    };
    let (rb, ra) = (renew(&mut b, 20, 10), renew(&mut a, 20, 10));
    for d in [&mut a, &mut b, &mut c] {
        d.view.receive(rb.clone(), at(10)).unwrap();
        d.view.receive(ra.clone(), at(10)).unwrap();
    }
    let lapsed = Err(ZoneRefusal::Lapsed("recipient"));
    assert_eq!(c.note(kb, "late", 25), lapsed);
    assert_eq!(a.note(kc, "late", 25), Err(ZoneRefusal::Lapsed("sender")));
    // Both lapsed: each renewal still reaches the other, and they talk again.
    let (rb, ra) = (renew(&mut b, 900, 26), renew(&mut a, 900, 26));
    let (wb, wa) = (
        b.seal(ka, &rb.to_wire(), 26).unwrap(),
        a.seal(kb, &ra.to_wire(), 26).unwrap(),
    );
    let read = |t: String| SignedGesture::from_wire(&t).unwrap();
    let got = read(a.open(kb, &wb, 27).unwrap());
    a.view.receive(got, at(27)).unwrap();
    let got = read(b.open(ka, &wa, 27).unwrap());
    b.view.receive(got, at(27)).unwrap();
    a.view.receive(ra.clone(), at(27)).unwrap();
    b.view.receive(rb, at(27)).unwrap();
    a.note(kb, "again", 28).unwrap();

    // Carl has not heard of it yet: he keeps his words until he does.
    assert_eq!(c.note(ka, "early", 28), lapsed);
    c.view.receive(ra, at(28)).unwrap();

    // Carl leaves: his last gesture is told, then nothing passes either way.
    let before = c.note(ka, "sealed before", 28).unwrap();
    let gone = withdraw(&mut c.hand, &terms, &[], 29);
    c.view.receive(gone.clone(), at(29)).unwrap();
    let told = c.seal(ka, &gone.to_wire(), 29).unwrap();
    let got = read(a.open(kc, &told, 29).unwrap());
    a.view.receive(got, at(29)).unwrap();
    assert_eq!(a.note(kc, "x", 30), lapsed);
    assert_eq!(a.open(kc, &before, 30), Err(ZoneRefusal::Lapsed("sender")));

    // A key that signed two texts under one number is stopped, in both directions.
    let mut twin = Hand::new(key(2), terms.zone);
    accept(&mut twin, &terms, "beth", 102, 0);
    let second = withdraw(&mut twin, &terms, &[], 31);
    assert_eq!(a.view.receive(second, at(31)), Err(ZoneRefusal::TwoTexts));
    assert_eq!(a.note(kb, "x", 31), lapsed);
    assert_eq!(a.open(kb, &wb, 31), Err(ZoneRefusal::Lapsed("sender")));
}

#[test]
fn whoever_takes_over_keeps_its_side_and_the_members_still_read_it() {
    let (mut terms, _) = three();
    terms.host.successor = Some("beth".into());
    terms.passes[1].to = vec!["alice".into(), "carl".into()];
    let seats = [(2, "beth", Nature::Person), (3, "carl", Nature::Person)];
    let (_, devices) = meet(&terms, 1, &seats);
    let [mut a, mut b, mut c]: [Device; 3] = devices.try_into().ok().unwrap();
    let (kb, kc) = (b.key(), c.key());
    let gone = Act::Renew {
        until: at(20),
        rights: Right::of_role(&terms, "alice"),
    };
    let gone = a.hand.sign(&terms, gone, at(10)).unwrap();
    let address = "https://door.example/next".to_string();
    let over = b
        .hand
        .sign(&terms, Act::TakeOver { address }, at(30))
        .unwrap();
    for d in [&mut b, &mut c] {
        d.view.receive(gone.clone(), at(10)).unwrap();
        d.view.receive(over.clone(), at(30)).unwrap();
        assert_eq!(d.view.host().0, kb);
    }
    let wire = b.note(kc, "I host now", 31).unwrap();
    assert_eq!(c.hear(kb, &wire, 31).as_deref(), Ok("I host now"));
    let wire = c.note(kb, "seen", 31).unwrap();
    assert_eq!(b.hear(kc, &wire, 31).as_deref(), Ok("seen"));
}
