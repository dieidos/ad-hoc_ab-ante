//! A222 — two pages that never met, by the browser target alone: `wasm-pack test --node crates/ad-hoc-ab-ante-wasm`

use ad_hoc_ab_ante_wasm::zone::{
    agreement_cites, agreement_fingerprint, connection_of, invitation_terms, MeetingGuest,
    MeetingHost, Member, Resumed, ZoneView,
};
use serde_json::Value;
use wasm_bindgen_test::*;

const FILE: &str = include_str!("../../../conformity/zone-vectors.txt");
const T0: u64 = 1_700_000_000;

fn v(key: &str) -> &'static str {
    FILE.lines()
        .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
        .unwrap_or_else(|| panic!("`{key}` is missing"))
        .trim_end()
}

fn random(seed: u8, n: usize) -> Vec<u8> {
    (0..n)
        .map(|i| seed.wrapping_mul(31).wrapping_add(i as u8))
        .collect()
}

fn json(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap()
}

#[wasm_bindgen_test]
fn two_pages_meet_agree_talk_and_leave() {
    let zone = "a1".repeat(16);
    let mut host = MeetingHost::new(&zone, &mut random(1, 64)).unwrap();
    // The page writes the terms with the host's keys: here, those of the vectors, its keys changed.
    let old = json(v("agreement.wire"));
    let invitation = v("meeting.invitation")
        .replace(s(&old["host"], "key"), &host.key())
        .replace(s(&old["host"], "exchange"), &host.exchange());
    let terms = invitation_terms(&invitation).unwrap().unwrap();
    assert_eq!(agreement_fingerprint(&terms).unwrap().len(), 64);
    let own = host.open(&invitation, "person", T0 + 100, T0).unwrap();

    let mut drawn = random(2, 152);
    let mut guest = MeetingGuest::new(
        &invitation,
        "",
        "guest",
        "person",
        None,
        T0 + 100,
        T0,
        &mut drawn,
    )
    .unwrap();
    assert!(drawn.iter().all(|b| *b == 0), "the page's bytes are zeroed");

    let a = json(&host.arrive(&guest.first(), T0, &mut random(3, 88)).unwrap());
    let b = json(
        &guest
            .receive(s(&a, "envelope"), "", T0, &mut random(4, 56))
            .unwrap(),
    );
    assert_eq!(s(&b, "next"), "spend");
    let c = json(
        &host
            .receive(s(&b, "envelope"), T0, &mut random(5, 56))
            .unwrap(),
    );
    let d = json(
        &guest
            .receive(s(&c, "envelope"), "", T0, &mut random(6, 56))
            .unwrap(),
    );
    assert_eq!(s(&c, "digits"), s(&d, "digits"));
    let five = guest.confirm(true, &mut random(7, 56)).unwrap();
    let e = json(&host.receive(&five, T0, &mut random(8, 56)).unwrap());
    let who = s(&e, "guest").to_string();
    host.confirm(&who, true).unwrap();
    let f = json(&host.seat(&who, None, None, T0, &mut random(9, 56)).unwrap());
    let g = json(
        &guest
            .receive(s(&f, "envelope"), "", T0, &mut random(10, 56))
            .unwrap(),
    );
    assert_eq!(s(&f, "seed"), s(&g, "seed"));

    let mut view = ZoneView::new(&terms, &host.key()).unwrap();
    for k in ["host", "guest", "admit"] {
        assert!(view.receive(s(&g, k), T0).unwrap());
    }
    assert!(!view.receive(&own, T0).unwrap());
    assert_eq!(json(&view.holds(T0).unwrap())["revision"], 1);

    // An acceptance is not a seat: a door that seated nobody makes a member of nobody.
    let other = MeetingHost::new(&"a1".repeat(16), &mut random(1, 64)).unwrap();
    assert!(other.member(s(&g, "guest")).is_err());
    let mut guest: Member = guest.member().unwrap();
    let mut host: Member = host.member(s(&g, "guest")).unwrap();
    let sealed = host
        .seal("{\"n\":1}", T0 + 900, &mut random(11, 56))
        .unwrap();
    assert_eq!(guest.open(&sealed, T0 + 1).unwrap(), "{\"n\":1}");
    assert!(host.open(&sealed, T0 + 1).is_err());
    assert!(guest.open(&sealed, T0 + 2).is_err(), "not twice");

    // The page is loaded anew: what it kept gives the same member, and an envelope opened before is still a double.
    let mut mine = ZoneView::new(&terms, &guest.key()).unwrap();
    for k in ["host", "guest", "admit"] {
        mine.receive(s(&g, k), T0).unwrap();
    }
    let (wrap, nonce, late) = (|| random(70, 32), || random(12, 24), T0 + 2);
    let text = guest
        .keep(&mine, &mut wrap(), 1, "beside", late, &mut nonce())
        .unwrap();
    assert!(Resumed::new(&text, &mut random(71, 32), 0, late).is_err());
    let mut back = Resumed::new(&text, &mut wrap(), 1, late).unwrap();
    assert_eq!((back.beside().as_str(), back.count()), ("beside", 1));
    let mut again = back.member().unwrap();
    assert!(back.member().is_none() && back.view().is_some());
    assert_eq!(again.key(), guest.key());
    assert!(again.open(&sealed, late).is_err());
    // The host is not: these terms leave a place free, and so a door to keep.
    let kept = host.keep(&view, &mut wrap(), 1, "", late, &mut nonce());
    assert!(kept.is_err());
    // It proves its return on the connection that each side sees by itself, and one question serves once.
    let named = |t: &str| connection_of(&t.repeat(22)).unwrap();
    let (new, other) = (named("n"), named("o"));
    let question = host.ask_return(&new, late, &mut random(14, 32)).unwrap();
    assert!(host.ask_return(&new, late, &mut random(15, 32)).is_err());
    // A stranger asks too: the true question stays.
    host.ask_return(&other, late, &mut random(16, 32)).unwrap();
    let elsewhere = again.come_back(&mine, &question, &other, late).unwrap();
    assert!(host.came_back(&view, &elsewhere, late).is_err());
    let answer = again.come_back(&mine, &question, &new, late).unwrap();
    let back = json(&host.came_back(&view, &answer, late).unwrap());
    assert_eq!(s(&back, "key"), guest.key());
    assert_eq!(s(&back, "connection"), new);
    assert!(host.came_back(&view, &answer, late).is_err());

    let statement = v("judge.statement");
    let both = (guest.key(), host.key());
    assert!(view.allowed(&both.0, statement, None, &both.1, T0).is_ok());
    let gone = guest.withdraw(&terms, "", T0 + 2).unwrap();
    view.receive(&gone, T0 + 2).unwrap();
    assert!(view
        .allowed(&both.0, statement, None, &both.1, T0 + 2)
        .is_err());
    let again = ZoneView::restored(&view.state().unwrap()).unwrap();
    assert!(again
        .allowed(&both.1, statement, None, &both.0, T0 + 2)
        .is_err());
}

#[wasm_bindgen_test]
fn bytes_that_were_never_drawn_are_refused() {
    assert!(MeetingHost::new(&"a1".repeat(16), &mut [0; 64]).is_err());
    assert!(MeetingHost::new(&"a1".repeat(16), &mut random(1, 63)).is_err());
}

/// One guest through the whole meeting, on a door that stays open. Gives its member and the seat's gestures.
fn seated(host: &mut MeetingHost, invitation: &str, role: &str, n: u8) -> (Member, Value) {
    let (until, mut r) = (T0 + 100, random(n, 152));
    let mut guest =
        MeetingGuest::new(invitation, "", role, "person", None, until, T0, &mut r).unwrap();
    let a = json(
        &host
            .arrive(&guest.first(), T0, &mut random(n + 1, 88))
            .unwrap(),
    );
    let b = guest.receive(s(&a, "envelope"), "", T0, &mut random(n + 2, 56));
    let b = json(&b.unwrap());
    let c = host.receive(s(&b, "envelope"), T0, &mut random(n + 3, 56));
    let c = json(&c.unwrap());
    guest
        .receive(s(&c, "envelope"), "", T0, &mut random(n + 4, 56))
        .unwrap();
    let five = guest.confirm(true, &mut random(n + 5, 56)).unwrap();
    host.receive(&five, T0, &mut random(n + 6, 56)).unwrap();
    let who = s(&a, "guest");
    host.confirm(who, true).unwrap();
    let f = json(
        &host
            .seat(who, None, None, T0, &mut random(n + 7, 56))
            .unwrap(),
    );
    guest
        .receive(s(&f, "envelope"), "", T0, &mut random(n + 8, 56))
        .unwrap();
    (guest.member().unwrap(), f)
}

#[wasm_bindgen_test]
fn one_host_speaks_with_several_members_and_they_speak_with_each_other() {
    let mut host = MeetingHost::new(&"a1".repeat(16), &mut random(1, 64)).unwrap();
    let old = json(v("agreement.wire"));
    let invitation = v("meeting.invitation")
        .replace(s(&old["host"], "key"), &host.key())
        .replace(s(&old["host"], "exchange"), &host.exchange());
    let terms = invitation_terms(&invitation).unwrap().unwrap();
    host.open(&invitation, "person", T0 + 100, T0).unwrap();
    let (mut guest, one) = seated(&mut host, &invitation, "guest", 20);
    let (mut checker, two) = seated(&mut host, &invitation, "checker", 40);
    let view = |own: &str| {
        let mut view = ZoneView::new(&terms, own).unwrap();
        for seat in [&one, &two] {
            for k in ["host", "guest", "admit"] {
                view.receive(s(seat, k), T0).unwrap();
            }
        }
        view
    };
    let mut views = [view(&host.key()), view(&guest.key()), view(&checker.key())];
    let (h, g, c) = (host.key(), guest.key(), checker.key());
    let until = T0 + 900;
    let statement = v("judge.statement");

    let wire = host
        .seal_to(
            &mut views[0],
            &c,
            statement,
            None,
            until,
            T0,
            &mut random(60, 56),
        )
        .unwrap();
    let read = checker.open_from(&views[2], &h, &wire, T0 + 1).unwrap();
    assert_eq!(read, statement);
    assert!(guest.open_from(&views[1], &h, &wire, T0 + 1).is_err());
    assert!(checker.open_from(&views[2], &h, &wire, T0 + 1).is_err());

    // Two guests, without the host in between. The message is judged: the checker's role may send nothing.
    let wire = guest
        .seal_to(
            &mut views[1],
            &c,
            statement,
            None,
            until,
            T0,
            &mut random(61, 56),
        )
        .unwrap();
    assert_eq!(
        checker.open_from(&views[2], &g, &wire, T0).unwrap(),
        statement
    );
    assert!(checker
        .seal_to(
            &mut views[2],
            &g,
            statement,
            None,
            until,
            T0,
            &mut random(62, 56)
        )
        .is_err());

    // One hand: a gesture of the host reaches both, under the next number.
    let end = host.close(&terms, T0 + 2).unwrap();
    for (n, to) in [&g, &c].into_iter().enumerate() {
        let wire = host
            .seal_to(
                &mut views[0],
                to,
                &end,
                None,
                until,
                T0 + 2,
                &mut random(63 + n as u8, 56),
            )
            .unwrap();
        let member = if n == 0 { &mut guest } else { &mut checker };
        let told = member.open_from(&views[n + 1], &h, &wire, T0 + 2).unwrap();
        assert!(views[n + 1].receive(&told, T0 + 2).unwrap());
    }
    assert_eq!(json(&views[1].holds(T0 + 2).unwrap())["closed"], "members");
}

#[wasm_bindgen_test]
fn a_host_of_two_takes_its_place_again_on_its_own_side() {
    let mut host = MeetingHost::new(&"a1".repeat(16), &mut random(1, 64)).unwrap();
    let terms = |host: &MeetingHost, more: &str| {
        format!(
            r#"{{"spec":"ad-hoc-ab-ante-zone/1","zone":"{}","revision":1,"follows":null,"purpose":"A trial.","host":{{"key":"{}","exchange":"{}","role":"host","successor":null}},"members":[{{"role":"guest","places":1,"nature":"person","needed":true}},{{"role":"host","places":1,"nature":"person","needed":true}}],"spaces":["talk"],"passes":[],"onward":[],"reads":"after","renewal":100,"ends":{{"deadline":{},"event":null,"closed_by":"any"}},"ends_without":["guest","host"],"keeps":[],"clear":"everything"{more}}}"#,
            "a1".repeat(16),
            host.key(),
            host.exchange(),
            T0 + 1_000
        )
    };
    let text = terms(&host, r#","again":true"#);
    let invitation = format!(
        r#"{{"spec":"ad-hoc-ab-ante-meeting/1","host":"http://localhost/","offer":{text},"offer_at":null,"bindings":["ad-hoc-ab-ante-http/1"],"deadline":{},"key":"{}"}}"#,
        T0 + 300,
        "5e".repeat(32)
    );
    host.open(&invitation, "person", T0 + 100, T0).unwrap();
    let (mut guest, seat) = seated(&mut host, &invitation, "guest", 20);
    let mut host = host.member(s(&seat, "guest")).unwrap();
    let mut view = ZoneView::new(&text, &host.key()).unwrap();
    for k in ["host", "guest", "admit"] {
        view.receive(s(&seat, k), T0).unwrap();
    }
    let (wrap, late) = (|| random(70, 32), T0 + 2);
    // What the application wrote beside says another side: nobody listens to it.
    let kept = host
        .keep(
            &view,
            &mut wrap(),
            1,
            r#"{"side":"guest"}"#,
            late,
            &mut random(12, 24),
        )
        .unwrap();
    let before = guest
        .seal("{\"n\":1}", T0 + 900, &mut random(74, 56))
        .unwrap();
    host.open(&before, late).unwrap();
    let mut back = Resumed::new(&kept, &mut wrap(), 1, late).unwrap();
    let mut again = back.member().unwrap();
    assert_eq!(again.key(), host.key());
    let sealed = again
        .seal("{\"n\":2}", T0 + 900, &mut random(72, 56))
        .unwrap();
    assert_eq!(guest.open(&sealed, late).unwrap(), "{\"n\":2}");
    let sealed = guest
        .seal("{\"n\":3}", T0 + 900, &mut random(73, 56))
        .unwrap();
    assert_eq!(again.open(&sealed, late).unwrap(), "{\"n\":3}");
    // A store older than the last thing read opens that thing twice: the page stores first, then shows.
    assert!(again.open(&before, late).is_ok() && again.open(&before, late).is_err());

    // Citing what is over: allowed by the old text, and proof of nobody.
    let other = MeetingHost::new(&"b2".repeat(16), &mut random(9, 64)).unwrap();
    let print = agreement_fingerprint(&text).unwrap();
    let next = terms(&other, &format!(r#","cites":"{print}""#))
        .replace(&"a1".repeat(16), &"b2".repeat(16));
    assert!(agreement_cites(&next, &text).unwrap());
    assert!(!agreement_cites(&text, &next).unwrap());
    assert!(agreement_cites(&next, "{}").is_err());
}
