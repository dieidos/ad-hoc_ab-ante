//! A road that is cut and comes back: what `packages/link/node/test/cut.test.mjs` tries, in Rust. The time of this thread passes only when `go` says so.

use super::*;

/// Passes or not: whether this text, sent by this side, goes on.
type Passes = Box<dyn Fn(bool, usize) -> bool>;

struct Road {
    p: Pair,
    now: Duration,
    /// What each side gave to the road.
    left: [Vec<String>; 2],
    passes: Option<Passes>,
    /// What does not pass is kept here.
    held: Vec<(bool, String)>,
}

fn millis(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn upto(n: usize) -> Vec<String> {
    (1..=n).map(|v| v.to_string()).collect()
}

impl Road {
    fn new(pair: impl FnOnce() -> Pair) -> Road {
        ahead(0);
        PASSED.set(Some(Duration::from_secs(1_000)));
        Road {
            p: pair(),
            now: Duration::from_secs(1_000),
            left: Default::default(),
            passes: None,
            held: Vec::new(),
        }
    }

    fn open() -> Road {
        Road::new(|| open(one().lasts(100_000)))
    }

    /// Carries all there is, as `passes` says.
    fn run(&mut self) {
        loop {
            let Some((to_b, text)) = hold(&self.p.way).pop_front() else {
                return;
            };
            let side = usize::from(!to_b);
            self.left[side].push(text.clone());
            let goes = self.passes.as_ref().map_or(true, |p| p(to_b, self.count()));
            if goes {
                if to_b { &self.p.b } else { &self.p.a }.receive(&text);
            } else {
                self.held.push((to_b, text));
            }
        }
    }

    fn count(&self) -> usize {
        self.left[0].len() + self.left[1].len()
    }

    fn lens(&self) -> (usize, usize) {
        (self.left[0].len(), self.left[1].len())
    }

    /// So many milliseconds pass, and what was to happen meanwhile happens in its order.
    fn go(&mut self, ms: u64) {
        let end = self.now + millis(ms);
        loop {
            self.run();
            let wait = |link: &Link| match link.state() {
                State::Closed => Duration::MAX,
                _ => hold(&link.0.state).wait(),
            };
            let next = wait(&self.p.a).min(wait(&self.p.b));
            self.run();
            if next > end - self.now {
                break;
            }
            self.at(self.now + next);
            self.p.states(); // what the thread of each link does
        }
        self.at(end);
    }

    fn at(&mut self, now: Duration) {
        self.now = now;
        PASSED.set(Some(now));
        ahead(i64::try_from(now.as_secs()).unwrap() - 1_000);
    }

    fn cut(&mut self) {
        self.run();
        self.passes = Some(Box::new(|_, _| false));
    }

    fn again(&mut self) {
        self.passes = None;
        self.p.a.back();
        self.p.b.back();
        self.run();
    }

    fn clear(&mut self) {
        self.run();
        self.left = Default::default();
        self.held.clear();
    }

    fn told(&self) -> [Vec<String>; 2] {
        [said(&self.p.told[0]), said(&self.p.told[1])]
    }

    fn quiet(&self) {
        assert_eq!(self.told(), [vec![], Vec::<String>::new()]);
    }

    fn say(&self, data: impl Into<Value>) {
        self.p.a.publish("t", data).unwrap();
    }
}

#[test]
fn cut_after_each_letter_of_the_meeting_it_goes_on() {
    for lost in 1..=6 {
        for only in ["ab", "a", "b"] {
            let mut r = Road::new(|| {
                // Nothing passes yet, not even the first text.
                let p = meeting_kept(one());
                p.a.publish("t", "early").unwrap();
                p
            });
            r.passes = Some(Box::new(move |_, n| n < lost));
            let yes = |r: &mut Road| {
                for side in [&r.p.a, &r.p.b] {
                    if side.code().is_some() {
                        let _ = side.confirm(true); // once: then it is refused
                    }
                }
                r.run();
            };
            r.run();
            yes(&mut r);
            r.go(3_000);
            assert_ne!(r.p.states(), (State::Open, State::Open));
            r.passes = None;
            for side in only.chars() {
                if side == 'a' { &r.p.a } else { &r.p.b }.back();
            }
            r.go(1_100);
            yes(&mut r);
            for _ in 0..3 {
                r.again(); // when one side alone saw the cut; then for nothing
                r.again();
                yes(&mut r);
                r.go(1_100);
            }
            let states = (State::Open, State::Open);
            assert_eq!(r.p.states(), states, "{lost} {only}");
            assert_eq!(said(&r.p.got), ["early"]);
            r.quiet();
        }
    }
}

#[test]
fn the_same_arrival_gets_its_welcome_once_a_second_and_another_is_refused() {
    let mut r = Road::new(|| meeting_kept(one()));
    let first = hold(&r.p.way).pop_front().unwrap().1;
    for _ in 0..1_001 {
        r.p.a.receive(&first);
    }
    r.passes = Some(Box::new(|_, _| false));
    r.go(5_000);
    assert_eq!(r.left[0].len(), 3);
    assert!(r.left[0].iter().all(|t| *t == r.left[0][0]));
    r.quiet();
    // Once digits are shown, they are those of this guest and of no other.
    let sent = Log::default();
    let log = sent.clone();
    let send = move |text: &str| hold(&log).push(text.to_string());
    let _other = connect(r.p.a.invite().unwrap(), Given::new(send)).unwrap();
    r.p.a.receive(&said(&sent)[0]);
    r.go(0);
    assert_eq!(r.left[0].len(), 4);
    r.p.b.receive(&r.left[0][0]);
    r.passes = None;
    r.run();
    r.p.a.receive(&said(&sent)[0]);
    assert_eq!(said(&r.p.told[0]), ["Taken"]);
}

#[test]
fn the_letter_that_opens_is_lost_and_those_that_come_before_it_come_again() {
    let mut r = Road::new(|| meeting_kept(one()));
    r.run();
    r.p.b.confirm(true).unwrap();
    r.run();
    r.passes = Some(Box::new(|to_b, _| !to_b));
    r.p.a.confirm(true).unwrap();
    r.run();
    r.passes = None;
    (1..=6).for_each(|v| r.say(v));
    r.run();
    assert_eq!(r.p.states(), (State::Open, State::Connecting));
    assert_eq!(
        r.told(),
        [vec![], vec![r#"Malformed("step")"#.to_string(); 6]]
    );
    r.p.a.back();
    r.go(6_000);
    assert_eq!(r.p.states(), (State::Open, State::Open));
    assert_eq!(said(&r.p.got), upto(6));
    let [a, b] = r.told();
    assert!(a.is_empty() && b.iter().all(|e| e == r#"Malformed("step")"#));
}

#[test]
fn cut_while_people_compare_the_hour_of_the_invitation_does_not_move() {
    let mut r = Road::new(|| meeting(one()));
    let codes = (r.p.a.code(), r.p.b.code());
    r.cut();
    r.p.b.confirm(true).unwrap();
    r.go(60_000);
    r.again();
    assert_eq!((r.p.a.code(), r.p.b.code()), codes);
    r.p.a.confirm(true).unwrap();
    r.run();
    assert_eq!(r.p.states(), (State::Open, State::Open));
    let mut late = Road::new(|| meeting(one()));
    late.cut();
    late.p.b.confirm(true).unwrap();
    late.p.a.confirm(true).unwrap();
    late.go(901_000);
    late.again();
    let ended = Some(Ended::Unopened);
    assert_eq!((late.p.a.ended(), late.p.b.ended()), (ended, ended));
}

#[test]
fn cut_at_each_letter_and_each_piece_both_ways() {
    let long = "é\n".repeat(4_000);
    for at in 1..=12 {
        let mut r = Road::open();
        let back = Log::default();
        let log = back.clone();
        let hear = move |v: Value| hold(&log).push(v.to_string().chars().take(3).collect());
        r.p.a.subscribe("t", hear, false).unwrap();
        r.passes = Some(Box::new(move |_, n| n < at));
        for v in [json!(1), json!(long), json!(2)] {
            r.say(v);
        }
        for v in [json!(3), json!(long), json!(4)] {
            r.p.b.publish("t", v).unwrap();
        }
        let asked = r.p.a.call("t", "asked").unwrap();
        r.go(3_000);
        r.again();
        r.go(10_000);
        assert_eq!(said(&r.p.got), ["1", &long, "2", "asked"], "{at}");
        assert_eq!(said(&back), ["3", "\"é\\", "4"]);
        assert_eq!(asked.wait(Duration::ZERO).unwrap(), "asked");
        r.quiet();
    }
}

#[test]
fn only_one_side_saw_the_cut() {
    let mut r = Road::open();
    r.cut();
    r.say(1);
    r.say(2);
    r.go(6_000);
    r.passes = None;
    r.p.b.back();
    r.go(100);
    assert_eq!(said(&r.p.got), ["1", "2"]);
    r.quiet();
}

#[test]
fn twice_mixed_held_then_given_back() {
    let mut r = Road::open();
    r.cut();
    (1..=8).for_each(|v| r.say(v));
    r.run();
    let all: Vec<_> = r.held.drain(..).map(|(_, text)| text).collect();
    r.passes = None;
    for i in [0, 0, 2, 1, 3, 7, 5] {
        r.p.b.receive(&all[i]);
    }
    assert_eq!(said(&r.p.got), ["1", "2"]);
    for _ in 0..2 {
        r.go(20_000);
        assert_eq!(said(&r.p.got), upto(8));
        r.quiet();
        all.iter().for_each(|text| r.p.b.receive(text));
    }
}

#[test]
fn thirteen_letters_that_nobody_reads() {
    let mut r = Road::open();
    r.cut();
    (1..=12).for_each(|v| r.say(v));
    let asked = r.p.a.call("t", 13).unwrap();
    r.run();
    assert_eq!(r.left[0].len(), 12);
    is(asked.wait(Duration::ZERO), "NotSent"); // it can still be taken back
    r.say(14);
    r.passes = None;
    for (_, text) in std::mem::take(&mut r.held) {
        r.p.b.receive(&text);
    }
    r.go(3_000);
    let mut all = upto(12);
    all.push("14".into());
    assert_eq!(said(&r.p.got), all);
}

#[test]
fn the_first_word_that_says_read_is_lost() {
    let mut r = Road::open();
    r.say(1);
    r.clear();
    r.passes = Some(Box::new(|to_b, _| to_b));
    r.go(2_500);
    assert_eq!(r.lens(), (0, 1));
    r.passes = None;
    r.go(3_500);
    assert_eq!(r.lens(), (1, 2));
    r.go(600_000);
    assert_eq!(r.lens(), (1, 2)); // then nothing more
    assert_eq!(said(&r.p.got), ["1"]);
}

#[test]
fn ten_minutes_of_silence() {
    let mut r = Road::open();
    r.go(600_000);
    assert_eq!(r.lens(), (0, 0));
    r.say(1);
    r.p.b.publish("t", 2).unwrap();
    r.go(10_000);
    let left = r.lens();
    assert!(r.count() <= 4, "{left:?}");
    r.go(600_000);
    assert_eq!(r.lens(), left);
}

#[test]
fn one_side_alone_speaks() {
    let mut r = Road::open();
    (0..1_000).for_each(|v| r.say(v));
    r.run();
    assert_eq!((said(&r.p.got).len(), r.left[0].len()), (1_000, 1_000));
    assert!(r.left[1].len() <= 1_000 / 6 + 1);
    r.say("x".repeat(80_000));
    r.run();
    assert_eq!(said(&r.p.got)[1_000].len(), 80_000);
}

#[test]
fn one_letter_a_second_and_one_is_lost_the_next_ones_are_not_late_for_ever() {
    let mut r = Road::open();
    r.clear();
    let lost = std::cell::Cell::new(0);
    r.passes = Some(Box::new(move |to_b, _| {
        lost.set(lost.get() + usize::from(to_b));
        !to_b || lost.get() != 3
    }));
    for v in 1..=30 {
        r.say(v);
        r.go(1_000);
    }
    assert_eq!(said(&r.p.got), upto(30));
    r.quiet();
    assert!(r.lens().0 <= 30 + 10, "{:?}", r.lens()); // nor twice
}

#[test]
fn new_letters_mixed_with_old_ones() {
    let mut r = Road::open();
    for _ in 0..50 {
        (0..6).for_each(|v| r.say(v));
        r.go(50);
        for text in r.left[0].iter().rev().take(20) {
            r.p.b.receive(text);
        }
        r.go(50);
    }
    assert_eq!(said(&r.p.got).len(), 300);
    // A word for six new ones at most, and one a second: five seconds passed.
    let words = r.left[1].len();
    assert!((50..=56).contains(&words), "{words}");
}

/// Two letters said, and the first one lost.
fn first_is_lost() -> Road {
    let mut r = Road::open();
    r.clear();
    r.passes = Some(Box::new(|to_b, n| !to_b || n != 1));
    r.say(1);
    r.say(2);
    r.run();
    r.passes = None;
    r
}

#[test]
fn a_letter_too_far_shown_a_thousand_times_calls_for_one_word_a_second_at_most() {
    let mut r = first_is_lost();
    for _ in 0..1_000 {
        r.p.b.receive(&r.left[0][1]);
        r.go(3);
    }
    assert!(said(&r.p.got).is_empty());
    assert!((3..=4).contains(&r.lens().1), "{:?}", r.lens());
}

#[test]
fn asked_again_and_again_a_letter_does_not_leave_twice_in_less_than_five_seconds() {
    let mut r = first_is_lost();
    let two = [r.left[0][0].clone(), r.left[0][1].clone()];
    let times = |r: &Road| {
        two.each_ref()
            .map(|one| r.left[0].iter().filter(|text| *text == one).count())
    };
    for _ in 0..49 {
        r.p.b.receive(&two[1]); // `far`
        r.p.b.back(); // `ask`
        r.go(100);
    }
    assert!(r.lens().1 >= 4, "{:?}", r.lens());
    assert_eq!(times(&r), [1, 1]);
    assert!(said(&r.p.got).is_empty());
    r.go(200);
    assert_eq!(times(&r), [2, 2]);
    assert_eq!(said(&r.p.got), upto(2));
    r.quiet();
}

#[test]
fn a_word_for_another_cause_just_after_the_one_that_six_letters_called() {
    let mut r = Road::open();
    (0..6).for_each(|v| r.say(v));
    r.run();
    assert_eq!(r.left[1].len(), 1);
    r.p.b.receive(&r.left[0][0]);
    r.go(900);
    assert_eq!(r.left[1].len(), 1);
    r.go(110);
    assert_eq!(r.left[1].len(), 2);
}

#[test]
fn a_link_that_nobody_holds_is_given_up_with_its_unread_letters() {
    let r = Road::open();
    r.p.b.publish("t", 1).unwrap();
    r.p.b.back();
    let sides = [&r.p.a, &r.p.b].map(|side| Arc::downgrade(&side.0));
    drop(r);
    let end = std::time::Instant::now() + Duration::from_secs(5);
    while sides.iter().any(|side| side.strong_count() > 0) && std::time::Instant::now() < end {
        std::thread::sleep(Duration::from_millis(5)); // its own thread may be looking at it
    }
    assert!(sides.iter().all(|side| side.strong_count() == 0));
}

#[test]
fn nobody_reads_it_is_asked_less_and_less() {
    let mut r = Road::open();
    r.cut();
    r.say(1);
    let steps = [
        (4_900, 1),
        (200, 2),
        (9_800, 2),
        (300, 3),
        (20_000, 4),
        (40_000, 5),
        (60_000, 6),
        (60_000, 7),
    ];
    for (ms, count) in steps {
        r.go(ms);
        assert_eq!(r.left[0].len(), count, "{ms}");
    }
    r.go(800_000);
    let left = r.lens();
    r.go(600_000);
    assert_eq!(r.lens(), left);
    assert!(hold(&r.p.a.0.state).kept.is_empty());
}

#[test]
fn words_that_cross_or_come_twice_stop_by_themselves() {
    let mut r = Road::open();
    for _ in 0..50 {
        r.p.a.back();
        r.p.b.back();
    }
    r.run();
    assert_eq!(r.lens(), (2, 1)); // the letter that opens the guest, and a word from each
    r.go(5_000);
    let (a, b) = r.lens();
    assert!((3..=5).contains(&a) && (2..=3).contains(&b), "{a} {b}"); // the second `back` was not lost: it waited
    r.go(60_000);
    assert_eq!(r.lens(), (a, b));
    for _ in 0..500 {
        r.left[0].iter().for_each(|text| r.p.b.receive(text));
    }
    r.go(5_000);
    assert!(r.left[1].len() <= 4);
    r.quiet();
}

#[test]
fn an_old_letter_given_a_thousand_times() {
    let mut r = Road::open();
    r.say(1);
    r.run();
    let old = r.left[0][0].clone();
    r.go(10_000);
    r.clear();
    for _ in 0..1_000 {
        r.p.b.receive(&old);
        r.go(10);
    }
    assert!((9..=11).contains(&r.left[1].len()), "{:?}", r.lens());
    assert_eq!(said(&r.p.got), ["1"]);
    r.quiet();
}

#[test]
fn a_letter_that_became_too_old_during_the_cut() {
    let mut r = Road::open();
    r.cut();
    r.say(1);
    r.say(2);
    r.go(600_000);
    r.say(3);
    r.go(301_000);
    for _ in 0..2 {
        r.again();
        r.go(10_000);
        assert_eq!(said(&r.p.got), ["3"]);
        assert_eq!(said(&r.p.told[1]), ["Lost 2"]); // told once
    }
}

#[test]
fn from_is_lost_then_another_letter_comes() {
    let mut r = Road::open();
    r.cut();
    r.say(1);
    r.go(901_000);
    r.p.a.back();
    r.go(2_000);
    r.passes = None;
    r.say(2);
    r.go(10_000);
    assert_eq!(said(&r.p.got), ["2"]);
    assert_eq!(said(&r.p.told[1]), ["Lost 1"]);
}

#[test]
fn a_long_message_survives_a_cut_and_not_a_loss() {
    let long = "w".repeat(9_000);
    let begun = || {
        let mut r = Road::open();
        r.passes = Some(Box::new(|to_b, n| !to_b || n <= 3));
        r.say(&*long);
        r
    };
    let mut r = begun();
    r.go(1_000);
    assert_eq!(said(&r.p.got), none());
    r.again();
    r.go(3_000);
    assert_eq!(said(&r.p.got), [&*long]);
    r.quiet();
    let mut r = begun();
    r.go(901_000);
    r.say("next");
    r.again();
    r.go(10_000);
    assert_eq!(said(&r.p.got), ["next"]);
    let told = said(&r.p.told[1]);
    assert!(told.len() == 1 && told[0].starts_with("Lost "), "{told:?}");
}

#[test]
fn whoever_leaves_during_the_cut_gives_nothing_again() {
    let mut r = Road::open();
    r.cut();
    r.say(1);
    r.p.a.close();
    r.clear();
    r.again();
    r.go(100_000);
    assert_eq!((r.left[0].len(), said(&r.p.got).len()), (0, 0));
    assert_eq!(r.p.states(), (State::Closed, State::Open));
    assert!(hold(&r.p.a.0.state).kept.is_empty());
}

#[test]
fn a_goodbye_after_a_hole_is_read_and_the_hole_told_first() {
    let mut r = Road::open();
    r.cut();
    r.say(1);
    r.say(2);
    r.clear();
    r.passes = None;
    r.p.a.close();
    r.go(10_000);
    assert_eq!(said(&r.p.told[1]), ["Lost 2"]);
    assert_eq!((r.p.b.ended(), r.left[1].len()), (Some(Ended::Other), 0));
}

/// The road of `a` panics on its text number `at`, and carries the others.
fn breaks(r: &Road, at: usize) -> Arc<AtomicUsize> {
    let (way, count) = (r.p.way.clone(), Arc::new(AtomicUsize::new(0)));
    let all = count.clone();
    r.p.hook(move |text| {
        assert!(all.fetch_add(1, SeqCst) + 1 != at, "the road");
        hold(&way).push_back((true, text.to_string()));
    });
    count
}

#[test]
fn a_road_that_fails_on_a_letter_or_a_piece() {
    for (first, got) in [("one", &["one", "next"][..]), ("", &["next"])] {
        let mut r = Road::open();
        let count = breaks(&r, 2);
        if !first.is_empty() {
            r.say(first);
        }
        let second = || r.say("z".repeat(if first.is_empty() { 5_000 } else { 1 }));
        assert!(caught(second).is_err());
        assert_eq!(count.load(SeqCst), 2); // the next pieces stay
        r.say("next");
        r.go(10_000);
        assert_eq!(said(&r.p.got), got);
        assert_eq!(said(&r.p.told[1]), ["Lost 1"]);
    }
}

#[test]
fn a_failure_of_a_letter_given_again_does_not_undo_it() {
    let mut r = Road::open();
    r.p.hook(|_| {}); // lost
    r.say(1);
    r.p.hook(|_| panic!("the road"));
    assert!(caught(|| r.p.a.back()).is_err()); // it is not back yet
    *hold(&r.p.hook) = None;
    r.go(2_000);
    r.again();
    r.go(2_000);
    assert_eq!(said(&r.p.got), ["1"]);
    assert_eq!(said(&r.p.told[1]), none());
}

#[test]
fn a_road_that_brings_back_read_while_it_carries_is_believed() {
    let mut r = Road::open();
    let (b, way) = (r.p.b.clone(), r.p.way.clone());
    let a = Arc::downgrade(&r.p.a.0);
    r.p.hook(move |text| {
        b.receive(text);
        while let Some((_, text)) = hold(&way).pop_front() {
            Link(a.upgrade().unwrap()).receive(&text);
        }
    });
    (1..=40).for_each(|v| r.say(v));
    assert_eq!(said(&r.p.got), upto(40));
    r.go(5_000);
    r.quiet();
}

#[test]
fn a_slow_road_and_a_long_message() {
    let mut r = Road::open();
    r.cut();
    let long = "w".repeat(30_000);
    r.say(&*long);
    let mut left = 0;
    for _ in 0..150 {
        // Two seconds for each text, one at a time.
        r.go(2_000);
        if !r.held.is_empty() {
            let (to_b, text) = r.held.remove(0);
            left += usize::from(to_b);
            if to_b { &r.p.b } else { &r.p.a }.receive(&text);
        }
    }
    r.quiet();
    assert_eq!(said(&r.p.got), [long]);
    let once: std::collections::BTreeSet<_> = r.left[0].iter().collect();
    assert_eq!(once.len(), r.left[0].len()); // none left twice
    assert!(left <= 30, "{left}");
}

#[test]
fn a_guest_who_says_nothing_after_the_opening() {
    let mut r = Road::new(|| meeting(one().lasts(100_000)));
    r.p.a.confirm(true).unwrap();
    r.passes = Some(Box::new(|to_b, _| !to_b));
    r.p.b.confirm(true).unwrap();
    r.run();
    assert_eq!(r.p.states(), (State::Open, State::Connecting));
    r.clear();
    r.go(100_000);
    assert_eq!(r.lens(), (0, 0));
    r.say(1);
    r.run();
    r.passes = None;
    r.p.b.back();
    r.go(10_000);
    assert_eq!(said(&r.p.got), ["1"]);
    r.quiet();
}

#[test]
fn the_forms_of_what_says_where_the_other_is() {
    let mut r = Road::open();
    r.cut();
    let p = &r.p;
    let word = |change: &[(&str, Value)]| {
        let mut said = json!({ "back": 1, "heard": 0, "from": 1, "far": false, "ask": false });
        for (name, value) in change {
            said[*name] = value.clone();
        }
        p.forge(&said);
    };
    let letter = |no: u64, heard: u64| {
        let message = p.statement("t", &json!({ "data": no }));
        p.forge(&json!({ "no": no, "heard": heard, "message": message }));
    };
    let wrong = [
        ("back", json!(0)),
        ("back", json!(1.5)),
        ("back", json!("1")),
        ("heard", json!(-1)),
        ("heard", Value::Null),
        ("from", json!(0)),
        ("from", json!(LAST + 1)),
        ("far", json!(0)),
        ("ask", Value::Null),
        ("more", json!(1)),
        ("no", json!(1)),
    ];
    for change in wrong {
        word(&[change]);
        assert_eq!(taken(&p.told[1]), ["Malformed"]);
    }
    p.forge(&json!({ "back": 1, "heard": 0, "from": 1, "far": false }));
    p.b.publish("t", "x").unwrap();
    word(&[("heard", json!(2)), ("ask", json!(true))]);
    letter(1, 2);
    assert_eq!(taken(&p.told[1]), ["Malformed"; 3]);
    assert_eq!(hold(&p.b.0.state).kept.len(), 1); // nothing is forgotten
    letter(2, 1);
    letter(3, 0); // an older one says nothing
    assert!(hold(&p.b.0.state).kept.is_empty());
    word(&[("from", json!(6))]);
    word(&[("from", json!(9))]); // the same number again says nothing
    letter(6, 0);
    assert_eq!(said(&p.got), ["2", "3", "6"]);
    assert_eq!(said(&p.told[1]), ["Lost 2"]);
}

#[test]
fn the_thread_of_a_link_gives_what_is_due_though_nobody_uses_it() {
    PASSED.set(None); // the real time
    let p = open(one());
    p.a.publish("t", 1).unwrap();
    let text = p.out().remove(0);
    p.b.receive(&text);
    std::thread::sleep(Duration::from_millis(1_500));
    assert_eq!(hold(&p.way).len(), 0);
    std::thread::sleep(Duration::from_millis(900));
    assert_eq!(hold(&p.way).len(), 1); // two seconds after, it says that it read
    p.run();
    assert!(hold(&p.a.0.state).kept.is_empty());
}
