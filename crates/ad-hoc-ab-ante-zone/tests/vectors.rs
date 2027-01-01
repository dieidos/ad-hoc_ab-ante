//! `conformity/zone-vectors.txt` (A222): the bytes of an agreement, of its gestures and of a meeting, and what must be
//! judged from them. This crate writes the file; `packages/http/node/src/zone.ts`, written apart, reads the same lines.
//!
//! `cargo test -p ad-hoc-ab-ante-zone --test vectors -- --ignored` writes it again.

mod common;

use std::collections::BTreeSet;
use std::fmt::Write as _;

use ad_hoc_ab_ante_core::Timestamp;
use ad_hoc_ab_ante_envelope::{exchange_key_holds, signing_key_holds};
use ad_hoc_ab_ante_http::{Message, SolicitationMsg};
use ad_hoc_ab_ante_zone::{
    connection_of, open_matter, Act, Agreement, ClosedBy, Door, Guest, GuestNext, Hand, HostNext,
    Invitation, Nature, Return, Right, Side, SignedGesture, Zone, ZoneRefusal,
};
use common::{
    accept, admit, draw, exchange, hand, invitation, next, renew, terms, withdraw, yes, PERIOD, T0,
};
use serde_json::{json, Value};

const PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../conformity/zone-vectors.txt"
);

fn at(s: u64) -> Timestamp {
    Timestamp::from_raw(T0 + s)
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

fn word<T>(r: Result<T, ZoneRefusal>) -> String {
    match r {
        Ok(_) => "ok".into(),
        Err(e) => format!("{e:?}"),
    }
}

/// One story: what is learned and received, and what one device must conclude.
struct Story {
    own: [u8; 32],
    first: Agreement,
    zone: Zone,
    events: Vec<String>,
}

impl Story {
    fn new(first: &Agreement, own: [u8; 32]) -> Story {
        Story {
            own,
            first: first.clone(),
            zone: Zone::new(first.clone(), own).unwrap(),
            events: Vec::new(),
        }
    }

    fn learn(&mut self, a: &Agreement) {
        self.zone.learn(a.clone()).unwrap();
        self.events
            .push(format!(r#"{{"learn":{}}}"#, a.to_wire().unwrap()));
    }

    fn receive(&mut self, s: SignedGesture, when: u64) {
        let gives = match self.zone.receive(s.clone(), at(when)) {
            Ok(new) => if new { "new" } else { "known" }.to_string(),
            Err(e) => format!("{e:?}"),
        };
        self.events.push(format!(
            r#"{{"at":{},"receive":{},"gives":{}}}"#,
            T0 + when,
            s.to_wire(),
            json!(gives)
        ));
    }

    /// The line: the terms, the events, then what holds at `when`, and what each may send.
    fn tell(&self, when: u64) -> String {
        let now = at(when);
        let z = &self.zone;
        let members: Vec<Value> = z
            .members()
            .iter()
            .map(|s| {
                let rights: Vec<String> = s.rights.iter().map(|r| r.word()).collect();
                json!([
                    hex(&s.key),
                    s.role,
                    s.until.raw(),
                    rights,
                    s.left,
                    s.stopped,
                    s.present(now)
                ])
            })
            .collect();
        let keys: Vec<[u8; 32]> = z.members().iter().map(|s| s.key).collect();
        let mut allowed = Vec::new();
        let statement = Message::from_wire(STATEMENT).unwrap();
        let question = Message::from_wire(QUESTION).unwrap();
        let reply = Message::from_wire(REPLY).unwrap();
        let Message::Solicitation(asked) = &question else {
            panic!("a question")
        };
        for from in &keys {
            for to in &keys {
                let mut say = |m: &Message, text: &str, a: Option<&SolicitationMsg>| {
                    let gives = word(z.allowed(from, m, a, &[*to], now));
                    allowed.push(json!([hex(from), hex(to), text, gives]));
                };
                say(&statement, "statement", None);
                say(&question, "question", None);
                say(&reply, "reply", Some(asked));
            }
        }
        let (host, address) = z.host();
        let out: Vec<String> = z.left_out().iter().map(|k| hex(k)).collect();
        let expect = json!({
            "in_force": z.in_force().map(|a| a.revision),
            "members": members,
            "left_out": out,
            "host": hex(&host),
            "address": address,
            "closed": z.closed(now).map(|c| format!("{c:?}")),
            "allowed": allowed,
        });
        format!(
            r#"{{"own":"{}","first":{},"events":[{}],"now":{},"expect":{expect}}}"#,
            hex(&self.own),
            self.first.to_wire().unwrap(),
            self.events.join(","),
            now.raw()
        )
    }
}

/// Every spelling of a key that proves nothing, computed from the curves: each point of small order, its encodings
/// beyond the prime, and both values of the last bit.
const WEAK_SIGNING: [&str; 14] = [
    "0000000000000000000000000000000000000000000000000000000000000000",
    "0000000000000000000000000000000000000000000000000000000000000080",
    "0100000000000000000000000000000000000000000000000000000000000000",
    "0100000000000000000000000000000000000000000000000000000000000080",
    "ecffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
    "ecffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
    "edffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
    "edffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
    "eeffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
    "eeffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
    "26e8958fc2b227b045c3f489f2ef98f0d5dfac05d3c63339b13802886d53fc05",
    "26e8958fc2b227b045c3f489f2ef98f0d5dfac05d3c63339b13802886d53fc85",
    "c7176a703d4dd84fba3c0b760d10670f2a2053fa2c39ccc64ec7fd7792ac037a",
    "c7176a703d4dd84fba3c0b760d10670f2a2053fa2c39ccc64ec7fd7792ac03fa",
];
const WEAK_EXCHANGE: [&str; 14] = [
    "0000000000000000000000000000000000000000000000000000000000000000",
    "0000000000000000000000000000000000000000000000000000000000000080",
    "0100000000000000000000000000000000000000000000000000000000000000",
    "0100000000000000000000000000000000000000000000000000000000000080",
    "ecffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
    "ecffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
    "edffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
    "edffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
    "eeffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
    "eeffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
    "e0eb7a7c3b41b8ae1656e3faf19fc46ada098deb9c32b1fd866205165f49b800",
    "e0eb7a7c3b41b8ae1656e3faf19fc46ada098deb9c32b1fd866205165f49b880",
    "5f9c95bca3508c24b1d0b1559c83ef5b04445cc4581c8e86d8224eddd09f1157",
    "5f9c95bca3508c24b1d0b1559c83ef5b04445cc4581c8e86d8224eddd09f11d7",
];

const STATEMENT: &str = r#"{"spec":"ad-hoc-ab-ante-http/1","kind":"statement","id":"m-1","session_id":"s","author":"g","content":"one","space":"board"}"#;
const QUESTION: &str = r#"{"spec":"ad-hoc-ab-ante-http/1","kind":"solicitation","id":"q-1","space":"board","recipient":{"person":"g"},"reason":"check","expected":["yes"],"codes":{"score":8},"expiry":{"deadline":1700000500,"lapse":"remind"},"sentence":null,"answer":"t","follows":null}"#;
const REPLY: &str = r#"{"spec":"ad-hoc-ab-ante-http/1","kind":"reply","id":"r-1","solicitation":"q-1","answer":"t","outcome":"accept","expected":"yes","codes":{"score":"12"},"sentence":null,"provenance":"dictated"}"#;

fn trio(t: &Agreement) -> (Story, Hand, Hand, Hand) {
    let (mut h, mut g, mut c) = (hand(1), hand(2), hand(3));
    let mut story = Story::new(t, h.public());
    let ag = accept(&mut g, t, "guest", 12, 0);
    let ac = accept(&mut c, t, "checker", 13, 0);
    // The admissions come before what they admit.
    story.receive(admit(&mut h, t, &ag, 0), 0);
    story.receive(admit(&mut h, t, &ac, 0), 0);
    story.receive(ac, 0);
    story.receive(ag, 0);
    story.receive(accept(&mut h, t, "host", 11, 0), 0);
    (story, h, g, c)
}

fn stories() -> Vec<(&'static str, String)> {
    let t = terms();
    let of = |role: &str| Right::of_role(&t, role);
    let send: Vec<Right> = of("guest")
        .into_iter()
        .filter(|r| matches!(r, Right::Send(_)))
        .collect();
    let revised = |revision: u64| {
        let mut n = t.clone();
        n.revision = revision;
        n.follows = Some(t.fingerprint().unwrap());
        n
    };
    let mut out = Vec::new();

    let (s, ..) = trio(&t);
    out.push(("three", s.tell(1)));
    out.push(("lapsed", s.tell(PERIOD)));

    let (mut s, _, mut g, _) = trio(&t);
    let hidden = withdraw(&mut g, &t, &send, 5);
    s.receive(renew(&mut g, &t, &send, 6), 6);
    out.push(("hidden_withdrawal", s.tell(7)));
    s.receive(renew(&mut g, &t, &of("guest"), 8), 8);
    s.receive(hidden, 9);
    out.push(("nothing_comes_back", s.tell(10)));

    let (mut s, _, mut g, _) = trio(&t);
    let kept: Vec<_> = (1..5)
        .map(|n| renew(&mut g, &t, &of("guest"), n * 10))
        .collect();
    for (r, n) in kept.into_iter().zip(300..) {
        s.receive(r, n);
    }
    out.push(("kept_back", s.tell(310)));

    let (mut s, mut h, mut g, _) = trio(&t);
    let gone = withdraw(&mut g, &t, &[], 1);
    let again = accept(&mut g, &t, "guest", 12, 2);
    s.receive(again.clone(), 2);
    s.receive(gone, 3);
    out.push(("back_without_a_yes", s.tell(4)));
    s.receive(admit(&mut h, &t, &again, 5), 5);
    out.push(("back_with_a_yes", s.tell(6)));

    let (mut s, mut h, mut g, mut c) = trio(&t);
    s.receive(withdraw(&mut g, &t, &send, 1), 1);
    let mut two = revised(2);
    two.passes.swap(0, 1);
    s.learn(&two);
    let yes_g = next(&mut g, &s.zone, &two, "guest", 12, 2).unwrap();
    s.receive(yes_g, 2);
    out.push(("second_revision_waits", s.tell(3)));
    let yes_h = next(&mut h, &s.zone, &two, "host", 11, 4).unwrap();
    s.receive(yes_h, 4);
    let yes_c = next(&mut c, &s.zone, &two, "checker", 13, 4).unwrap();
    s.receive(yes_c, 4);
    out.push(("second_revision_stands", s.tell(5)));

    let (mut s, mut h, mut g, mut c) = trio(&t);
    let (mut a, mut b, three) = (revised(2), revised(2), revised(3));
    a.purpose = "One.".into();
    b.purpose = "Two.".into();
    for n in [&a, &b, &three] {
        s.learn(n);
    }
    let one = next(&mut h, &s.zone, &a, "host", 11, 1).unwrap();
    s.receive(one, 1);
    let other = next(&mut g, &s.zone, &b, "guest", 12, 1).unwrap();
    s.receive(other, 1);
    out.push(("crossed", s.tell(2)));
    for (hand, role, x) in [
        (&mut c, "checker", 13),
        (&mut g, "guest", 12),
        (&mut h, "host", 11),
    ] {
        let y = next(hand, &s.zone, &three, role, x, 3).unwrap();
        s.receive(y, 3);
    }
    out.push(("crossed_then_settled", s.tell(4)));

    let (mut s, mut h, mut g, mut c) = trio(&t);
    let two = revised(2);
    s.learn(&two);
    let late = renew(&mut c, &t, &of("checker"), 90);
    s.receive(renew(&mut h, &t, &of("host"), 90), 90);
    s.receive(renew(&mut g, &t, &of("guest"), 90), 90);
    for (hand, role, x) in [(&mut h, "host", 11), (&mut g, "guest", 12)] {
        let y = next(hand, &s.zone, &two, role, x, 101).unwrap();
        s.receive(y, 101);
    }
    s.receive(late, 102);
    out.push(("left_out", s.tell(103)));

    let (mut s, mut h, _, mut c) = trio(&t);
    s.receive(renew(&mut c, &t, &of("checker"), 90), 90);
    let address = "https://two.example/door".to_string();
    let take = c.sign(&t, Act::TakeOver { address }, at(91)).unwrap();
    s.receive(take.clone(), 91);
    s.receive(take, PERIOD + 1);
    let mut late = hand(8);
    let al = accept(&mut late, &t, "reader", 18, PERIOD + 2);
    s.receive(admit(&mut h, &t, &al, PERIOD + 3), PERIOD + 3);
    s.receive(al.clone(), PERIOD + 3);
    out.push(("taken_over", s.tell(PERIOD + 4)));
    s.receive(admit(&mut c, &t, &al, PERIOD + 5), PERIOD + 5);
    out.push(("taken_over_and_admits", s.tell(PERIOD + 6)));

    let (mut s, _, mut g, _) = trio(&t);
    let mut backup = Hand::restored(common::key(2), &g.state()).unwrap();
    s.receive(renew(&mut g, &t, &of("guest"), 1), 1);
    s.receive(renew(&mut backup, &t, &[], 2), 2);
    out.push(("two_texts", s.tell(3)));

    let mut m = terms();
    m.ends.closed_by = ClosedBy::Majority;
    let (mut s, mut h, mut g, _) = trio(&m);
    s.receive(g.sign(&m, Act::Close, at(1)).unwrap(), 1);
    out.push(("one_would_close", s.tell(2)));
    s.receive(h.sign(&m, Act::Close, at(3)).unwrap(), 3);
    out.push(("majority_closed", s.tell(4)));

    let (mut s, mut h, ..) = trio(&t);
    s.receive(withdraw(&mut h, &t, &[], 1), 1);
    out.push(("host_left", s.tell(2)));

    // Before anything stands, one member writes terms of its own and fills every role: the host's device never
    // agreed. Then the genuine guest comes.
    let (mut h, mut m, mut m2) = (hand(1), hand(66), hand(67));
    let mut s = Story::new(&t, h.public());
    s.receive(accept(&mut h, &t, "host", 11, 0), 0);
    let mut rival = revised(2);
    rival.host.key = m.public();
    rival.host.exchange = exchange(66);
    s.learn(&rival);
    let one = next(&mut m, &s.zone, &rival, "host", 66, 1).unwrap();
    let two = next(&mut m2, &s.zone, &rival, "guest", 68, 1).unwrap();
    s.receive(one, 1);
    s.receive(admit(&mut m, &rival, &two, 1), 1);
    s.receive(two, 1);
    out.push(("rival_before_anything_stands", s.tell(1)));
    let mut g = hand(2);
    let ag = accept(&mut g, &t, "guest", 12, 2);
    s.receive(admit(&mut h, &t, &ag, 2), 2);
    s.receive(ag, 2);
    out.push(("rival_then_the_guest", s.tell(3)));

    // A stranger has a small room, and fills nobody else's.
    let (mut s, _, mut g, _) = trio(&t);
    let mut stranger = hand(9);
    for _ in 0..17 {
        s.receive(stranger.sign(&t, Act::Propose, at(1)).unwrap(), 1);
    }
    s.receive(renew(&mut g, &t, &of("guest"), 2), 2);
    out.push(("a_stranger_fills_its_room", s.tell(3)));

    seats(&t, &revised(2), &mut out);
    revisions(&t, &revised, &mut out);
    endings(&t, &mut out);
    out
}

type Told = Vec<(&'static str, String)>;

/// The same yes, from a device that knows nothing but these terms.
fn alone(hand: &mut Hand, line: &[&Agreement], role: &str, x: u8, s: u64) -> SignedGesture {
    let mut zone = Zone::new(line[0].clone(), hand.public()).unwrap();
    for a in &line[1..] {
        zone.learn((*a).clone()).unwrap();
    }
    next(hand, &zone, line[line.len() - 1], role, x, s).unwrap()
}

/// A host and a guest, and nobody else.
fn duo(t: &Agreement) -> (Story, Hand, Hand) {
    let (mut h, mut g) = (hand(1), hand(2));
    let mut s = Story::new(t, h.public());
    let ag = accept(&mut g, t, "guest", 12, 0);
    s.receive(admit(&mut h, t, &ag, 0), 0);
    s.receive(ag, 0);
    s.receive(accept(&mut h, t, "host", 11, 0), 0);
    (s, h, g)
}

/// Who has a seat, and until when.
fn seats(t: &Agreement, two: &Agreement, out: &mut Told) {
    let of = |role: &str| Right::of_role(t, role);
    let (mut s, _, mut g, _) = trio(t);
    s.receive(renew(&mut g, t, &of("guest"), 50), 10);
    out.push(("a_clock_ahead", s.tell(120)));

    let (mut s, _, mut g, _) = trio(t);
    let receives: Vec<Right> = of("guest")
        .into_iter()
        .filter(|r| matches!(r, Right::Receive(_)))
        .collect();
    s.receive(renew(&mut g, t, &receives, 1), 1);
    out.push(("gave_up_sending", s.tell(2)));

    let mut mute = t.clone();
    mute.passes[2].codes = vec![];
    out.push(("codes_that_do_not_pass", trio(&mute).0.tell(1)));

    // One place, two keys: the host's numbers decide, and not what arrives first.
    let (mut s, mut h, mut g) = duo(t);
    let (mut c, mut d) = (hand(3), hand(4));
    let ac = accept(&mut c, t, "checker", 13, 1);
    let ad = accept(&mut d, t, "checker", 14, 1);
    let first = admit(&mut h, t, &ad, 1);
    s.receive(admit(&mut h, t, &ac, 1), 1);
    s.receive(ac, 1);
    out.push(("a_place_for_one", s.tell(2)));
    s.receive(first, 2);
    s.receive(ad, 2);
    out.push(("the_hosts_numbers_decide", s.tell(3)));
    s.receive(renew(&mut h, t, &of("host"), 90), 90);
    s.receive(renew(&mut g, t, &of("guest"), 90), 90);
    s.receive(renew(&mut c, t, &of("checker"), 90), 90);
    out.push(("a_lapse_frees_nothing", s.tell(120)));
    s.receive(withdraw(&mut d, t, &[], 121), 121);
    out.push(("a_departure_frees_the_place", s.tell(122)));

    let (mut h, mut p) = (hand(1), hand(2));
    let mut s = Story::new(t, h.public());
    s.receive(accept(&mut h, t, "host", 11, 0), 0);
    let act = Act::Accept {
        exchange: exchange(12),
        role: "guest".into(),
        nature: Nature::Program,
        acts_for: Some("somebody".into()),
        until: at(PERIOD),
    };
    let program = p.sign(t, act, at(0)).unwrap();
    s.receive(admit(&mut h, t, &program, 0), 0);
    s.receive(program, 0);
    out.push(("a_program_in_a_persons_place", s.tell(1)));

    // A second text under one revision number takes nothing back: it stops its key.
    let mut other = t.clone();
    other.purpose = "Another.".into();
    let early = accept(&mut hand(3), &other, "checker", 13, 0);
    let (mut s, mut h, _) = duo(t);
    let mut c = hand(3);
    c.sign(t, Act::Decline, at(0)).unwrap();
    let ac = accept(&mut c, t, "checker", 13, 0);
    s.receive(admit(&mut h, t, &ac, 1), 1);
    s.receive(ac, 1);
    s.receive(early, 2);
    out.push(("two_agreements_under_one_number", s.tell(3)));

    // What the second revision carries over, and what it does not.
    for (name, role, x) in [
        ("carried_with_another_key", "checker", 23),
        ("carried_into_another_role", "reader", 13),
    ] {
        let (mut s, mut h, mut g, mut c) = trio(t);
        s.learn(two);
        for (hand, role, x) in [
            (&mut c, role, x),
            (&mut h, "host", 11),
            (&mut g, "guest", 12),
        ] {
            let y = next(hand, &s.zone, two, role, x, 1).unwrap();
            s.receive(y, 1);
        }
        out.push((name, s.tell(2)));
    }
    let (mut s, mut h, mut g, mut c) = trio(t);
    s.learn(two);
    s.receive(withdraw(&mut c, t, &[], 1), 1);
    for (hand, role, x) in [(&mut h, "host", 11), (&mut g, "guest", 12)] {
        let y = next(hand, &s.zone, two, role, x, 2).unwrap();
        s.receive(y, 2);
    }
    out.push(("who_left_is_not_left_out", s.tell(3)));
    let back = next(&mut c, &s.zone, two, "checker", 13, 4).unwrap();
    s.receive(back, 4);
    out.push(("who_left_is_not_carried", s.tell(5)));

    let (mut s, mut h, mut g, mut c) = trio(t);
    s.learn(two);
    let mut d = hand(4);
    let ad = alone(&mut d, &[t, two], "checker", 14, 1);
    s.receive(admit(&mut h, two, &ad, 1), 1);
    s.receive(ad, 1);
    for (hand, role, x) in [
        (&mut c, "checker", 13),
        (&mut h, "host", 11),
        (&mut g, "guest", 12),
    ] {
        let y = next(hand, &s.zone, two, role, x, 1).unwrap();
        s.receive(y, 1);
    }
    out.push(("carried_before_admitted", s.tell(2)));
    s.receive(withdraw(&mut c, two, &[], 3), 3);
    out.push(("carried_then_left", s.tell(4)));
}

/// Which revision stands.
fn revisions(t: &Agreement, revised: &impl Fn(u64) -> Agreement, out: &mut Told) {
    let (mut a, mut b) = (revised(2), revised(2));
    a.purpose = "One.".into();
    b.purpose = "Two.".into();
    let mut three = revised(3);
    for (name, follows) in [("another_line", &b), ("from_a_common_ancestor", t)] {
        three.follows = Some(follows.fingerprint().unwrap());
        let (mut s, h, g, c) = trio(t);
        for n in [&a, &b, &three] {
            s.learn(n);
        }
        let mut hands = [(h, "host", 11), (g, "guest", 12), (c, "checker", 13)];
        for (hand, role, x) in &mut hands {
            let y = next(hand, &s.zone, &a, role, *x, 1).unwrap();
            s.receive(y, 1);
        }
        let mut yes = Vec::new();
        for (hand, role, x) in &mut hands {
            let y = alone(hand, &[t, &b, &three], role, *x, 2);
            yes.push(y.gesture().fingerprint());
            s.receive(y, 2);
        }
        // Everybody has a seat there, and only the line decides.
        for accept in yes.drain(1..) {
            let admit = hands[0].0.sign(&three, Act::Admit { accept }, at(2));
            s.receive(admit.unwrap(), 2);
        }
        out.push((name, s.tell(3)));
    }

    // Before anything stands: this device's own yes, and everybody present under the revision followed.
    let two = revised(2);
    let (mut h, mut g, mut m) = (hand(1), hand(2), hand(66));
    let mut s = Story::new(t, g.public());
    s.learn(&two);
    s.receive(accept(&mut h, t, "host", 11, 0), 0);
    s.receive(alone(&mut h, &[t, &two], "host", 11, 1), 1);
    let am = alone(&mut m, &[t, &two], "guest", 66, 1);
    s.receive(admit(&mut h, &two, &am, 1), 1);
    s.receive(am, 1);
    out.push(("without_this_device", s.tell(2)));

    let mut rival = revised(2);
    rival.host.key = m.public();
    rival.host.exchange = exchange(66);
    let (mut h, mut m) = (hand(1), hand(66));
    let mut s = Story::new(t, g.public());
    s.learn(&rival);
    s.receive(accept(&mut h, t, "host", 11, 0), 0);
    s.receive(alone(&mut m, &[t, &rival], "host", 66, 1), 1);
    let ag = alone(&mut g, &[t, &rival], "guest", 12, 1);
    s.receive(admit(&mut m, &rival, &ag, 1), 1);
    s.receive(ag, 1);
    out.push(("over_somebody_present", s.tell(2)));

    let (mut h, mut g) = (hand(1), hand(2));
    let mut s = Story::new(t, hand(9).public());
    let ag = accept(&mut g, t, "guest", 12, 0);
    s.receive(admit(&mut h, t, &ag, 0), 0);
    s.receive(ag, 0);
    s.receive(accept(&mut h, t, "host", 11, 0), 0);
    out.push(("seen_by_a_newcomer", s.tell(1)));

    let (mut s, mut h, mut g, _) = trio(t);
    s.learn(&two);
    for (hand, role, x) in [(&mut h, "host", 11), (&mut g, "guest", 12)] {
        let rights = Right::of_role(t, role);
        s.receive(renew(hand, t, &rights, 90), 90);
        let y = next(hand, &s.zone, &two, role, x, 101).unwrap();
        s.receive(y, 101);
    }
    out.push(("who_lapsed_is_left_out", s.tell(102)));

    let (mut s, _, mut g, _) = trio(t);
    s.receive(renew(&mut g, t, &Right::of_role(t, "guest"), 90), 90);
    let address = "https://two.example/door".to_string();
    let take = g
        .sign(t, Act::TakeOver { address }, at(PERIOD + 1))
        .unwrap();
    s.receive(take, PERIOD + 1);
    out.push(("only_the_successor_takes_over", s.tell(PERIOD + 2)));
}

/// How a zone ends.
fn endings(t: &Agreement, out: &mut Told) {
    let mut short = t.clone();
    short.ends.deadline = at(50);
    let (s, ..) = trio(&short);
    out.push(("the_last_second", s.tell(49)));
    out.push(("the_deadline", s.tell(50)));
    let mut h = hand(1);
    let mut s = Story::new(&short, h.public());
    s.receive(accept(&mut h, &short, "host", 11, 0), 0);
    out.push(("over_before_it_stood", s.tell(50)));

    let mut m = t.clone();
    m.ends.closed_by = ClosedBy::Host;
    let (mut s, mut h, mut g, _) = trio(&m);
    s.receive(g.sign(&m, Act::Close, at(1)).unwrap(), 1);
    out.push(("a_guest_would_close", s.tell(2)));
    s.receive(h.sign(&m, Act::Close, at(3)).unwrap(), 3);
    out.push(("the_host_closed", s.tell(4)));

    m.ends.closed_by = ClosedBy::Majority;
    let (mut s, _, mut g) = duo(&m);
    s.receive(g.sign(&m, Act::Close, at(1)).unwrap(), 1);
    out.push(("half_is_no_majority", s.tell(2)));
    let (mut s, mut h, ..) = trio(&m);
    s.receive(renew(&mut h, &m, &Right::of_role(&m, "host"), 90), 90);
    s.receive(h.sign(&m, Act::Close, at(105)).unwrap(), 105);
    out.push(("lapsed_members_are_counted", s.tell(106)));
    let (mut s, mut h, mut g, _) = trio(&m);
    let mut backup = Hand::restored(common::key(2), &g.state()).unwrap();
    s.receive(g.sign(&m, Act::Propose, at(1)).unwrap(), 1);
    s.receive(backup.sign(&m, Act::Decline, at(1)).unwrap(), 1);
    s.receive(g.sign(&m, Act::Close, at(2)).unwrap(), 2);
    s.receive(h.sign(&m, Act::Close, at(2)).unwrap(), 2);
    out.push(("a_stopped_key_does_not_vote", s.tell(3)));

    // Closing, then leaving: the departure arrives first.
    let (mut s, _, mut g, _) = trio(t);
    let close = g.sign(t, Act::Close, at(1)).unwrap();
    s.receive(withdraw(&mut g, t, &[], 1), 1);
    s.receive(close, 2);
    out.push(("closed_then_left", s.tell(3)));
    let (mut s, _, mut g, _) = trio(t);
    s.receive(withdraw(&mut g, t, &[], 1), 1);
    s.receive(g.sign(t, Act::Close, at(2)).unwrap(), 2);
    out.push(("left_then_closed", s.tell(3)));
}

/// An agreement with one field changed, and the name of the refusal.
fn refused_agreements() -> Vec<(&'static str, String)> {
    let text = terms().to_wire().unwrap();
    let swap = |a: &str, b: &str| {
        assert_eq!(text.matches(a).count(), 1, "{a}");
        text.replace(a, b)
    };
    let weak = format!("01{}", "00".repeat(31));
    let host = hex(&terms().host.key);
    let exchanged = hex(&terms().host.exchange);
    vec![
        ("spec", swap("zone/1", "zone/2")),
        ("no_field", swap(r#","onward":[]"#, "")),
        (
            "more",
            swap(r#","onward":[]"#, r#","onward":[],"etc":true"#),
        ),
        ("revision", swap(r#""revision":1"#, r#""revision":2"#)),
        ("revision_zero", swap(r#""revision":1"#, r#""revision":0"#)),
        ("weak_key", swap(&host, &weak)),
        ("weak_exchange", swap(&exchanged, &weak)),
        (
            "role_unknown",
            swap(
                r#""role":"host","successor""#,
                r#""role":"nobody","successor""#,
            ),
        ),
        (
            "host_twice",
            swap(r#""role":"host","places":1"#, r#""role":"host","places":2"#),
        ),
        (
            "successor_is_host",
            swap(r#""successor":"checker""#, r#""successor":"host""#),
        ),
        (
            "members_order",
            swap(r#""role":"checker","places""#, r#""role":"zz","places""#),
        ),
        (
            "space_unknown",
            swap(r#""spaces":["board","été 🌿"]"#, r#""spaces":["été 🌿"]"#),
        ),
        (
            "spaces_order",
            swap(r#"["board","été 🌿"]"#, r#"["été 🌿","board"]"#),
        ),
        ("control", swap("Check one", r"Check\none")),
        ("turned_around", swap("Check one", "Check\u{202e}one")),
        ("invisible", swap("Check one", "Check\u{200b}one")),
        ("renewal_zero", swap(r#""renewal":100"#, r#""renewal":0"#)),
        (
            "renewal_long",
            swap(r#""renewal":100"#, r#""renewal":2678401"#),
        ),
        (
            "closed_by",
            swap(r#""closed_by":"any""#, r#""closed_by":null"#),
        ),
        ("reads", swap(r#""reads":"after""#, r#""reads":"all""#)),
        (
            "needed",
            swap(
                r#""role":"host","places":1,"nature":"person","needed":true"#,
                r#""role":"host","places":1,"nature":"person","needed":1"#,
            ),
        ),
        ("space_in_the_text", swap(r#","clear""#, r#", "clear""#)),
        (
            "again_false",
            swap(
                r#""clear":"everything""#,
                r#""clear":"everything","again":false"#,
            ),
        ),
        (
            "cites_null",
            swap(
                r#""clear":"everything""#,
                r#""clear":"everything","cites":null"#,
            ),
        ),
        (
            "cites_first",
            swap(
                r#""clear":"everything""#,
                &format!(
                    r#""clear":"everything","cites":"{}","again":true"#,
                    "cd".repeat(32)
                ),
            ),
        ),
        (
            "cites_later",
            swap(
                r#""revision":1,"follows":null"#,
                &format!(r#""revision":2,"follows":"{}""#, "ab".repeat(32)),
            )
            .replace(
                r#""clear":"everything""#,
                &format!(r#""clear":"everything","cites":"{}""#, "cd".repeat(32)),
            ),
        ),
        (
            "twice",
            swap(r#","clear""#, r#","clear":"nothing","clear""#),
        ),
    ]
}

fn step(next: HostNext) -> String {
    match next {
        HostNext::Answer { envelope, .. } | HostNext::Compare { envelope, .. } => envelope,
        HostNext::Confirmed { .. } => String::new(),
    }
}

fn file() -> String {
    let mut f = String::from(
        "# ad hoc & ab ante - the vectors of the zone (A222): agreement, gestures, meeting, judgement.\n\
         # Written by `cargo test -p ad-hoc-ab-ante-zone --test vectors -- --ignored`, read by every implementation.\n\
         # Every key here comes from a repeated byte: it protects nothing.\n",
    );
    let mut line = |k: &str, v: &str| writeln!(f, "{k}={v}").unwrap();
    let t = terms();
    line("agreement.wire", &t.to_wire().unwrap());
    line("agreement.fingerprint", &hex(&t.fingerprint().unwrap()));
    let mut since = t.clone();
    since.revision = 7;
    since.follows = Some([0xcd; 32]);
    since.reads = ad_hoc_ab_ante_zone::Reads::Since(at(5));
    since.keeps[0].until = None;
    since.spaces = vec!["board".into(), "\u{ff5e}".into(), "\u{1f33f}".into()];
    line("agreement.other.wire", &since.to_wire().unwrap());
    line(
        "agreement.other.fingerprint",
        &hex(&since.fingerprint().unwrap()),
    );
    let mut cited = t.clone();
    cited.again = true;
    line("agreement.again.wire", &cited.to_wire().unwrap());
    line(
        "agreement.again.fingerprint",
        &hex(&cited.fingerprint().unwrap()),
    );
    let mut cites = cited.clone();
    cites.zone = [0xb2; 16];
    cites.host.key = hand(3).public();
    cites.host.exchange = exchange(13);
    cites.cites = cited.fingerprint().ok();
    line("agreement.cites.wire", &cites.to_wire().unwrap());
    line(
        "agreement.cites.fingerprint",
        &hex(&cites.fingerprint().unwrap()),
    );
    for (k, text) in refused_agreements() {
        let what = format!("{:?}", Agreement::from_wire(&text).unwrap_err());
        line(
            &format!("agreement.refused.{k}"),
            &json!([what, text]).to_string(),
        );
    }

    line("weak.signing", &WEAK_SIGNING.join(" "));
    line("weak.exchange", &WEAK_EXCHANGE.join(" "));

    let mut h = hand(1);
    let mut g = hand(2);
    let accepted = accept(&mut g, &t, "guest", 12, 0);
    // Coming back (A225): the ticket of the new connection, its fingerprint, then the guest's answer to `[09; 32]`.
    let ticket = "AAECAwQFBgcICQoLDA0ODw";
    let connection = connection_of(ticket).unwrap();
    line("return.ticket", ticket);
    line("return.connection", &hex(&connection));
    let asked = Return {
        challenge: [9; 32],
        until: at(120),
        connection,
    };
    let zone = Zone::new(terms(), g.public()).unwrap();
    let answer = g.come_back(&zone, &asked, at(0)).unwrap();
    line("return.answer", &answer);
    let accepts = accepted.gesture().fingerprint();
    let rights = Right::of_role(&t, "guest");
    let address = "https://two.example/door".to_string();
    let mut acts = vec![accepted];
    for act in [
        Act::Propose,
        Act::Admit { accept: accepts },
        Act::Decline,
        Act::Renew {
            until: at(PERIOD),
            rights,
        },
        Act::Withdraw { rights: vec![] },
        Act::Close,
        Act::TakeOver { address },
    ] {
        acts.push(h.sign(&t, act, at(0)).unwrap());
    }
    for s in &acts {
        let k = format!("gesture.{}", s.gesture().act.word());
        line(&k, &s.to_wire());
        line(
            &format!("{k}.fingerprint"),
            &hex(&s.gesture().fingerprint()),
        );
    }
    let good = acts[0].to_wire();
    let renewed = acts[4].to_wire();
    let small = hex(&hand(2).public());
    for (k, text) in [
        ("changed", good.replace(r#""number":1"#, r#""number":2"#)),
        (
            "weak_key",
            good.replace(&small, &format!("01{}", "00".repeat(31))),
        ),
        (
            "nature_any",
            good.replace(r#""nature":"person""#, r#""nature":"any""#),
        ),
        (
            "number_zero",
            good.replace(r#""number":1"#, r#""number":0"#),
        ),
        (
            "rights_order",
            renewed.replace(r#""receive:0","receive:2""#, r#""receive:2","receive:0""#),
        ),
        ("right_spelled", renewed.replace("receive:0", "receive:00")),
        ("other_act", acts[3].to_wire().replace("decline", "close")),
        ("address", acts[7].to_wire().replace("https", "http")),
        (
            "address_backslash",
            acts[7]
                .to_wire()
                .replace("two.example", r"evil.example\\.two.example"),
        ),
    ] {
        let what = format!("{:?}", SignedGesture::from_wire(&text).unwrap_err());
        line(
            &format!("gesture.refused.{k}"),
            &json!([what, text]).to_string(),
        );
    }

    meeting(&mut line);
    line("judge.statement", STATEMENT);
    line("judge.question", QUESTION);
    line("judge.reply", REPLY);
    for (k, story) in stories() {
        line(&format!("judge.story.{k}"), &story);
    }
    f
}

fn meeting(line: &mut impl FnMut(&str, &str)) {
    let i: Invitation = invitation();
    let none = BTreeSet::new();
    line("meeting.invitation", &i.to_wire().unwrap());
    line("meeting.invitation.fingerprint", &hex(&i.fingerprint()));
    let mut h = hand(1);
    let own = accept(&mut h, &terms(), "host", 11, 0);
    let mut d = Door::open(i.clone(), &none, [11; 32], own).unwrap();
    let (mut g, one) = Guest::arrive(
        &i,
        &none,
        hand(2),
        [12; 32],
        [22; 32],
        yes(),
        at(1),
        draw(31),
    )
    .unwrap();
    let two = step(d.arrive(&h, &one, [21; 32], at(2), draw(32)).unwrap());
    let GuestNext::Spend {
        envelope: three, ..
    } = g.receive(&two, &none, at(3), draw(33)).unwrap()
    else {
        panic!("the third step")
    };
    let four = step(d.receive(&h, &three, at(4), draw(34)).unwrap());
    let GuestNext::Compare(digits) = g.receive(&four, &none, at(5), draw(35)).unwrap() else {
        panic!("the digits")
    };
    let five = g.confirm(true, draw(35)).unwrap();
    d.receive(&h, &five, at(6), draw(36)).unwrap();
    let me = hand(2).public();
    d.confirm(&me, true).unwrap();
    let (six, seated) = d
        .seat(&mut h, &me, Some("t-1".into()), None, at(7), draw(36))
        .unwrap();
    let steps = [
        (&one, Side::Host),
        (&two, Side::Guest),
        (&three, Side::Host),
        (&four, Side::Guest),
        (&five, Side::Host),
        (&six, Side::Guest),
    ];
    for (n, (wire, to)) in steps.into_iter().enumerate() {
        let (secret, sender) = match to {
            Side::Host => ([11; 32], me),
            Side::Guest => ([12; 32], hand(1).public()),
        };
        let text = open_matter(wire, to, &secret, &sender, at(0)).unwrap();
        line(&format!("meeting.step.{}", n + 1), &text);
        line(&format!("meeting.envelope.{}", n + 1), wire);
    }
    let guest_exchange = hex(&exchange(12));
    line("meeting.guest_exchange", &guest_exchange);
    line("meeting.digits", &digits);
    line("meeting.seed", &hex(&seated.seed));
}

#[test]
fn a222_no_spelling_of_a_weak_key_is_taken() {
    let bytes = |text: &str| -> [u8; 32] {
        std::array::from_fn(|i| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).unwrap())
    };
    for weak in WEAK_SIGNING {
        assert!(!signing_key_holds(&bytes(weak)), "{weak}");
    }
    for weak in WEAK_EXCHANGE {
        assert!(!exchange_key_holds(&bytes(weak)), "{weak}");
    }
}

#[test]
#[ignore = "writes the file"]
fn write() {
    std::fs::write(PATH, file()).unwrap();
}

#[test]
fn a222_the_vectors_are_those_this_crate_writes() {
    let written = std::fs::read_to_string(PATH).unwrap().replace("\r\n", "\n");
    for (ours, theirs) in file().lines().zip(written.lines()) {
        assert_eq!(ours, theirs);
    }
    assert_eq!(file().lines().count(), written.lines().count());
}
