//! What happens around the opening: a road that delivers at once, one that breaks, a call given up, and what data may cross.

use std::collections::VecDeque;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ad_hoc_ab_ante_link::*;
use serde_json::{json, Value};

const LONG: Duration = Duration::from_secs(20);

struct Kept;
impl Used for Kept {
    fn read(&self, _: u64) -> Result<String, Failure> {
        Ok(String::new())
    }
    fn add(&self, _: &str, _: u64) -> Result<bool, Failure> {
        Ok(true)
    }
}

#[derive(Default)]
struct Sides {
    a: Mutex<Option<Link>>,
    b: Mutex<Option<Link>>,
    way: Mutex<VecDeque<(bool, String)>>,
    breaks: AtomicUsize,
    opened: AtomicUsize,
    later: AtomicBool,
}
/// Two sides in one thread. The road gives each text at once, inside `send`, or keeps it until `run`.
#[derive(Clone, Default)]
struct Road(Arc<Sides>);
impl Road {
    fn new(later: bool) -> (Road, Link, Link) {
        let road = Road::default();
        road.0.later.store(later, SeqCst);
        let opened = road.0.clone();
        let a = listen(Offer::on(["t"]), Given::new(road.to(true))).unwrap();
        *road.0.a.lock().unwrap() = Some(a.clone());
        let given = Given::new(road.to(false)).used(Kept).on_open(move |_| {
            opened.opened.fetch_add(1, SeqCst);
        });
        let b = connect(a.invite().unwrap(), given).unwrap();
        *road.0.b.lock().unwrap() = Some(b.clone());
        road.run();
        (road, a, b)
    }
    fn side(&self, b: bool) -> Option<Link> {
        let side = if b { &self.0.b } else { &self.0.a };
        side.lock().unwrap().clone()
    }
    fn to(&self, b: bool) -> impl Fn(&str) + Send + Sync + 'static {
        let road = self.clone();
        move |text| {
            if !b && road.0.breaks.load(SeqCst) > 0 {
                road.0.breaks.fetch_sub(1, SeqCst);
                panic!("the road");
            }
            match road.side(b).filter(|_| road.side(true).is_some()) {
                Some(side) if !road.0.later.load(SeqCst) => side.receive(text),
                _ => road.0.way.lock().unwrap().push_back((b, text.to_string())),
            }
        }
    }
    fn run(&self) {
        loop {
            let Some((b, text)) = self.0.way.lock().unwrap().pop_front() else {
                return;
            };
            self.side(b).unwrap().receive(&text);
        }
    }
    fn yes(&self, a: &Link, b: &Link) {
        a.confirm(true).unwrap();
        b.confirm(true).unwrap();
        self.run();
        assert_eq!((a.state(), b.state()), (State::Open, State::Open));
    }
}
fn heard(link: &Link) -> Arc<Mutex<Vec<Value>>> {
    let all = Arc::new(Mutex::new(Vec::new()));
    let to = all.clone();
    link.subscribe("t", move |v| to.lock().unwrap().push(v), false)
        .unwrap();
    all
}

#[test]
fn what_was_said_early_arrives_in_order_whether_the_road_delivers_at_once_or_later() {
    for later in [false, true] {
        let (road, a, b) = Road::new(later);
        let (at_a, at_b) = (heard(&a), heard(&b));
        for n in 1..4 {
            a.publish("t", n).unwrap();
            b.publish("t", n).unwrap();
        }
        road.yes(&a, &b);
        b.publish("t", 4).unwrap();
        road.run();
        assert_eq!(*at_a.lock().unwrap(), [1, 2, 3, 4], "later: {later}");
        assert_eq!(*at_b.lock().unwrap(), [1, 2, 3], "later: {later}");
    }
}

#[test]
fn a_call_given_up_before_the_opening_never_leaves() {
    let (road, a, b) = Road::new(true);
    let ran = Arc::new(Mutex::new(Vec::new()));
    let to = ran.clone();
    b.subscribe("t", move |v| to.lock().unwrap().push(v), true)
        .unwrap();
    let early = a.call("t", 1).unwrap().wait(Duration::from_millis(5));
    assert_eq!(early.unwrap_err().reason(), "NotSent");
    drop(a.call("t", 2).unwrap());
    let kept = a.call("t", 3).unwrap();
    road.yes(&a, &b);
    assert_eq!(kept.wait(LONG).unwrap(), Value::Null);
    assert_eq!(*ran.lock().unwrap(), [3]);

    // It left: nobody knows whether it ran.
    let late = a.call("t", 4).unwrap().wait(Duration::from_millis(5));
    assert_eq!(late.unwrap_err().reason(), "Timeout");
    road.run();
    assert_eq!(*ran.lock().unwrap(), [3, 4]);
}

#[test]
fn a_road_that_breaks_at_the_opening_does_not_hold_back_the_next_texts() {
    let (road, a, b) = Road::new(true);
    let at_a = heard(&a);
    for n in 1..4 {
        b.publish("t", n).unwrap();
    }
    a.confirm(true).unwrap();
    b.confirm(true).unwrap();
    // The host reads the yes, and its last letter opens the other side, whose first text breaks the road.
    let first = road.0.way.lock().unwrap().pop_front().unwrap();
    a.receive(&first.1);
    road.0.breaks.store(1, SeqCst);
    let broke = catch_unwind(AssertUnwindSafe(|| road.run()));
    assert!(broke.is_err());
    // The first will not come: the others, come too early, are given again once their time has passed.
    let end = Instant::now() + LONG;
    while at_a.lock().unwrap().len() < 2 && Instant::now() < end {
        road.run();
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(*at_a.lock().unwrap(), [2, 3]);
    assert_eq!((b.state(), road.0.opened.load(SeqCst)), (State::Open, 1));
}

#[test]
fn a_host_whose_last_letter_is_lost_does_not_believe_it_is_open() {
    let out = Arc::new(Mutex::new(Vec::new()));
    let (to, ended) = (out.clone(), Arc::new(AtomicUsize::new(0)));
    let closed = ended.clone();
    let given = Given::new(move |text| {
        let mut out = to.lock().unwrap_or_else(|e| e.into_inner());
        assert!(out.len() < 2, "the road");
        out.push(text.to_string());
    });
    let given = given.on_close(move |_, _| {
        closed.fetch_add(1, SeqCst);
    });
    let a = listen(Offer::on(["t"]), given).unwrap();
    let to = a.clone();
    let b = Given::new(move |text| to.receive(text)).used(Kept);
    let b = connect(a.invite().unwrap(), b).unwrap();
    let waits = a.call("t", 1).unwrap();
    for n in 0..2 {
        let text = out.lock().unwrap()[n].clone();
        b.receive(&text);
    }
    b.confirm(true).unwrap();
    assert!(catch_unwind(AssertUnwindSafe(|| a.confirm(true))).is_err());
    assert_eq!((a.state(), ended.load(SeqCst)), (State::Closed, 1));
    assert_eq!(waits.wait(LONG).unwrap_err().reason(), "Closed");
}

#[test]
fn what_waits_behind_a_slow_road_is_counted() {
    let (road, a, b) = Road::new(false);
    road.yes(&a, &b);
    let (all, side) = (Arc::new(AtomicUsize::new(0)), b.clone());
    let got = all.clone();
    a.subscribe(
        "t",
        move |v| {
            got.fetch_add(1, SeqCst);
            if v == "go" {
                // Inside the `send` of `b`.
                for n in 0..1_000 {
                    side.publish("t", n).unwrap();
                }
                assert_eq!(side.publish("t", 0).unwrap_err().reason(), "Full");
            }
        },
        false,
    )
    .unwrap();
    b.publish("t", "go").unwrap();
    assert_eq!(all.load(SeqCst), 1_001);
}

#[test]
fn what_was_not_given_to_the_road_when_you_give_up_or_leave_never_is() {
    let (road, a, b) = Road::new(false);
    road.yes(&a, &b);
    let (got, side) = (Arc::new(Mutex::new(Vec::new())), b.clone());
    let to = got.clone();
    a.subscribe(
        "t",
        move |v| {
            to.lock().unwrap().push(v);
            // Inside the `send` of `b`: the road is taken, these wait.
            let late = side.call("t", 2).unwrap().wait(Duration::from_millis(20));
            assert_eq!(late.unwrap_err().reason(), "NotSent");
            side.publish("t", 3).unwrap();
            let closed = side.call("t", 4).unwrap();
            side.close();
            assert_eq!(closed.wait(LONG).unwrap_err().reason(), "Closed");
        },
        true,
    )
    .unwrap();
    b.publish("t", 1).unwrap();
    assert_eq!(*got.lock().unwrap(), [1]);
    assert_eq!((a.state(), b.state()), (State::Closed, State::Closed));
}

#[test]
fn what_was_not_given_to_the_road_at_the_hour_agreed_never_is() {
    let sides = Arc::new(Mutex::new(Vec::<Link>::new()));
    let to = |n: usize| {
        let sides = sides.clone();
        move |text: &str| {
            let side = sides.lock().unwrap().get(n).cloned();
            side.unwrap().receive(text)
        }
    };
    let offer = Offer::on(["t"]).lasts(3);
    let a = listen(offer, Given::new(to(1))).unwrap();
    // The first text of `b` waits until both sides are there.
    let (first, early) = (Arc::new(Mutex::new(None)), Arc::new(AtomicBool::new(true)));
    let (kept, waits, send) = (first.clone(), early.clone(), to(0));
    let road = move |text: &str| match waits.swap(false, SeqCst) {
        true => *kept.lock().unwrap() = Some(text.to_string()),
        false => send(text),
    };
    let b = connect(a.invite().unwrap(), Given::new(road).used(Kept)).unwrap();
    sides.lock().unwrap().extend([a.clone(), b.clone()]);
    let first = first.lock().unwrap().take().unwrap();
    a.receive(&first);
    a.confirm(true).unwrap();
    b.confirm(true).unwrap();
    assert_eq!(b.state(), State::Open);
    let (got, side) = (Arc::new(AtomicUsize::new(0)), b.clone());
    let all = got.clone();
    a.subscribe(
        "t",
        move |_| {
            all.fetch_add(1, SeqCst);
            side.publish("t", 2).unwrap();
            while side.state() != State::Closed {
                std::thread::sleep(Duration::from_millis(50));
            }
        },
        false,
    )
    .unwrap();
    b.publish("t", 1).unwrap();
    assert_eq!(got.load(SeqCst), 1);
}

#[test]
fn a_guest_stops_waiting_at_the_hour_of_the_invitation() {
    let a = listen(Offer::on(["t"]), Given::new(|_| {})).unwrap();
    let invite = a.invite().unwrap();
    let (before, key) = invite.rsplit_once(",\"key\":").unwrap();
    let (before, ends) = before.rsplit_once(':').unwrap();
    let soon = ends.parse::<u64>().unwrap() - 900 + 3;
    let invite = format!("{before}:{soon},\"key\":{key}");
    let b = connect(&invite, Given::new(|_| {}).used(Kept)).unwrap();
    assert_eq!(b.state(), State::Connecting);
    std::thread::sleep(Duration::from_secs(4));
    assert_eq!((a.state(), b.state()), (State::Connecting, State::Closed));
}

#[test]
fn the_invitations_of_the_vectors_are_the_very_text_this_language_writes() {
    let all = include_str!("../../../conformity/link-vectors.txt");
    let whole = |l: &'static str| l.strip_prefix("invitation.")?.split_once('=');
    let all: Vec<_> = all.lines().filter_map(whole).collect();
    assert_eq!(all.len(), 3);
    for (_, invite) in all {
        terms(invite, &[]).unwrap();
    }
}

#[test]
fn a_number_the_other_languages_would_round_is_refused() {
    let (road, a, b) = Road::new(false);
    b.subscribe("t", |v| v, true).unwrap();
    road.yes(&a, &b);
    let refused = |data: Value| a.publish("t", data).unwrap_err().reason().to_string();
    for n in [
        json!(9_007_199_254_740_992_u64),
        json!(-9_007_199_254_740_993_i64),
        json!({ "id": [u64::MAX] }),
        json!(1e300),
    ] {
        assert_eq!(refused(n), "BadNumber");
    }
    let deep = |n: usize| (0..n).fold(json!(1), |inside, _| json!([inside]));
    assert_eq!(refused(deep(101)), "TooDeep");
    for same in [
        json!(9_007_199_254_740_991_i64),
        json!(-9_007_199_254_740_991_i64),
        json!(0.1),
        json!(122.416_294_033_786_58),
        json!(5e-324),
        json!("9007199254740993"),
        json!({ "é": ["\"", "\\", "\n", "🌿", "\u{0}", "\u{2028}", null, true] }),
        deep(100),
    ] {
        assert_eq!(a.call("t", same.clone()).unwrap().wait(LONG).unwrap(), same);
    }
    b.subscribe("t", |_| json!(1e300), true).unwrap();
    let said = a.call("t", 1).unwrap().wait(LONG);
    assert_eq!(said.unwrap_err().reason(), "Failed");
}

#[test]
fn too_long_says_by_how_much() {
    let (road, a, b) = Road::new(false);
    road.yes(&a, &b);
    let over = |n: usize| match a.publish("t", "x".repeat(n)) {
        Ok(()) => 0,
        Err(e) => e.over().expect("TooLong"),
    };
    let most = 90_000 - over(90_000);
    assert_eq!((over(most), over(most + 1)), (0, 1));
}

#[test]
fn a_program_reads_a_short_invitation_and_keeps_it_used_in_a_folder() {
    let line = Stays {
        what: "the score".into(),
        by: Side::Host,
        usage: "the ranking".into(),
        until: None,
    };
    let offer = Offer::on(["t"]).from_guest(["up"]).keeps([line]).enter(60);
    let a = listen(offer, Given::new(|_| {})).unwrap();
    let text = short(a.invite().unwrap(), "here").unwrap();
    let (invite, way) = long(&text).unwrap();
    assert_eq!((Some(&*invite), &*way), (a.invite(), "here"));
    let shown = terms(&invite, &[]).unwrap();
    assert_eq!(shown.keeps[0].usage, "the ranking");
    assert_eq!((&*shown.from_guest[0], shown.people), ("up", false));

    let name = &a.agreement()[40..72]; // the zone, drawn at random
    let folder = std::env::temp_dir().join(format!("ab-ante-opening-{name}"));
    let used = || UsedFolder::new(&folder).unwrap();
    drop(connect(&invite, Given::new(|_| {}).used(used())).unwrap());
    std::fs::write(folder.join("ab".repeat(32)), "1").unwrap();
    used().sweep().unwrap(); // its hour came long ago
    let left: Vec<_> = std::fs::read_dir(&folder).unwrap().collect();
    assert_eq!(left.len(), 1); // the floor
    used().clock_checked().unwrap();
    let again = Given::new(|_| {}).used(used());
    assert_eq!(
        connect(&invite, again).unwrap_err().reason(),
        "InvitationEnded"
    );
    std::fs::remove_dir_all(&folder).unwrap();
}
