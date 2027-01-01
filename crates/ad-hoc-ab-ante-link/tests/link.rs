//! The twelve words, both sides in this program: what `packages/link/node/test/link.test.mjs` tries, in Rust.

use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ad_hoc_ab_ante_link::*;
use serde_json::{json, Value};

const LONG: Duration = Duration::from_secs(20);

/// Used invitations of one trial.
#[derive(Clone, Default)]
struct Kept(Arc<Mutex<String>>);
impl Used for Kept {
    fn read(&self, _: u64) -> Result<String, Failure> {
        Ok(self.0.lock().unwrap().clone())
    }
    fn add(&self, line: &str, _: u64) -> Result<bool, Failure> {
        let mut all = self.0.lock().unwrap();
        let new = !all.contains(line);
        all.push_str(&format!("{line}\n"));
        Ok(new)
    }
}

type Log = Arc<Mutex<Vec<String>>>;
fn log() -> Log {
    Log::default()
}
fn said(log: &Log) -> Vec<String> {
    log.lock().unwrap().clone()
}
fn noted(log: &Log) -> impl Fn(&Link, &(dyn std::error::Error + 'static)) + Send + Sync {
    let log = log.clone();
    move |_, e| log.lock().unwrap().push(e.to_string())
}

/// A road: what one side sends, a thread gives to the other, in order. It keeps what it saw.
struct Road {
    out: Sender<String>,
    all: Receiver<String>,
    seen: Log,
}
fn road() -> Road {
    let (out, all) = channel();
    let seen = log();
    Road { out, all, seen }
}
impl Road {
    fn given(&self) -> Given {
        let (out, seen) = (self.out.clone(), self.seen.clone());
        Given::new(move |text| {
            seen.lock().unwrap().push(text.to_string());
            let _ = out.send(text.to_string());
        })
    }
    fn to(self, side: &Link) {
        let side = side.clone();
        std::thread::spawn(move || self.all.iter().for_each(|text| side.receive(&text)));
    }
}

fn until(what: impl Fn() -> bool) {
    let end = Instant::now() + LONG;
    while !what() {
        assert!(Instant::now() < end, "it never came");
        std::thread::sleep(Duration::from_millis(2));
    }
}
fn is<T>(done: Result<T, Refused>, reason: &str) {
    assert_eq!(done.err().expect("refused").reason(), reason);
}

struct Pair {
    a: Link,
    b: Link,
    seen: Log,
    codes: Log,
}
/// Two sides; `on` changes what each gives.
fn pair(offer: Offer, yes: [bool; 2], on: impl Fn(usize, Given) -> Given) -> Pair {
    let (there, back, codes) = (road(), road(), log());
    let seen = there.seen.clone();
    let ask = |i: usize| {
        let codes = codes.clone();
        move |digits: &str| {
            codes.lock().unwrap().push(digits.to_string());
            yes[i]
        }
    };
    let a = listen(offer, on(0, there.given().confirm(ask(0)))).unwrap();
    let guest = back.given().confirm(ask(1)).person(true);
    let guest = on(1, guest.used(Kept::default()));
    let b = connect(a.invite().unwrap(), guest).unwrap();
    there.to(&b);
    back.to(&a);
    if yes == [true, true] {
        until(|| a.state() == State::Open && b.state() == State::Open);
    }
    Pair { a, b, seen, codes }
}
fn same(_: usize, given: Given) -> Given {
    given
}
fn open(offer: Offer) -> Pair {
    pair(offer, [true, true], same)
}
fn two() -> Offer {
    Offer::on(["sum", "chat"])
}
fn sum(list: Value) -> Value {
    json!(list
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_u64)
        .sum::<u64>())
}

#[test]
fn the_whole_of_it() {
    let ended = Arc::new(AtomicUsize::new(0));
    let count = ended.clone();
    let p = pair(two().purpose("Try it."), [true, true], move |_, g| {
        let count = count.clone();
        g.on_close(move |_, _| {
            count.fetch_add(1, SeqCst);
        })
    });
    let codes = said(&p.codes);
    assert_eq!(codes[0], codes[1]);
    assert!(codes[0].len() == 6 && codes[0].bytes().all(|b| b.is_ascii_digit()));
    let t = terms(p.a.invite().unwrap(), &[]).unwrap();
    assert_eq!(t.topics, ["chat", "sum"]);
    assert_eq!(t.purpose, "Try it.");
    assert!(t.keeps.is_empty() && !t.reversible && t.cites.is_none());
    assert_eq!(
        t.says[1],
        r#"Two sides, and nobody else. Each may send to the other on: ["chat","sum"]."#
    );
    assert!(t.says[4]
        .starts_with("Both agree to keep nothing of what passes, once it ends. That is a promise"));
    let (
        Peer {
            key: b,
            person: true,
        },
        Peer {
            key: a,
            person: false,
        },
    ) = (p.a.peer().unwrap(), p.b.peer().unwrap())
    else {
        panic!("each says who speaks on the other side");
    };
    assert!(a.len() == 64 && b.len() == 64 && a != b);
    assert!(p.a.agreement().contains(&a));

    let heard = log();
    let into = heard.clone();
    p.b.subscribe(
        "chat",
        move |d| into.lock().unwrap().push(d.to_string()),
        false,
    )
    .unwrap();
    p.a.subscribe("sum", sum, true).unwrap();
    p.a.publish("chat", json!({"text": "héllo", "n": [1, null]}))
        .unwrap();
    assert_eq!(
        p.b.call("sum", json!([1, 2, 3]))
            .unwrap()
            .wait(LONG)
            .unwrap(),
        6
    );
    until(|| !said(&heard).is_empty());
    assert_eq!(said(&heard), [r#"{"n":[1,null],"text":"héllo"}"#]);
    assert!(!said(&p.seen).concat().contains("héllo"));

    p.b.close();
    assert_eq!(p.b.state(), State::Closed);
    until(|| p.a.state() == State::Closed && ended.load(SeqCst) == 2);
    is(p.a.publish("chat", 1), "Closed");
    p.a.close();
    std::thread::sleep(Duration::from_millis(30));
    assert_eq!(ended.load(SeqCst), 2);
}

#[test]
fn a_failure_says_nothing_of_why_and_a_function_answers_only_when_told() {
    let errors = [log(), log()];
    let on = errors.clone();
    let p = pair(two(), [true, true], move |i, g| g.on_error(noted(&on[i])));
    let fails = |_: Value| Err::<(), _>("my private path");
    p.b.subscribe("sum", fails, true).unwrap();
    is(p.a.call("sum", 1).unwrap().wait(LONG), "Failed");
    until(|| said(&errors[1]) == ["my private path"]);
    assert!(!said(&p.seen).concat().contains("private"));
    is(p.b.call("sum", 1).unwrap().wait(LONG), "Failed");
    let undo = p.a.subscribe("chat", |d| d, false).unwrap();
    is(p.b.call("chat", 1).unwrap().wait(LONG), "Failed");
    until(|| said(&errors[0]) == ["NoSubscriber", "AnswersNothing"]);
    p.a.subscribe("chat", |_| json!("new"), true).unwrap();
    Subscribed::undo(undo); // it undoes its own, never the next one
    assert_eq!(p.b.call("chat", 1).unwrap().wait(LONG).unwrap(), "new");
    // An answer too long to seal is a failure too, told on both sides.
    p.a.subscribe("chat", |_| json!("x".repeat(200_000)), true)
        .unwrap();
    is(p.b.call("chat", 1).unwrap().wait(LONG), "Failed");
    until(|| said(&errors[0]).last().unwrap() == "TooLong");

    // One that waits: too long, given up, then the link closes.
    let (go, wait) = channel::<()>();
    let wait = Mutex::new(wait);
    p.b.subscribe(
        "sum",
        move |_| wait.lock().unwrap().recv().unwrap_or(()),
        true,
    )
    .unwrap();
    is(
        p.a.call("sum", 1).unwrap().wait(Duration::from_millis(20)),
        "Timeout",
    );
    let last = p.a.call("sum", 1).unwrap();
    p.a.close();
    is(last.wait(LONG), "Closed");
    drop(go);
}

#[test]
fn an_answer_can_be_awaited() {
    struct Wake(std::thread::Thread);
    impl std::task::Wake for Wake {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }
    let p = open(two());
    p.a.subscribe("sum", sum, true).unwrap();
    let waker = Arc::new(Wake(std::thread::current())).into();
    let mut cx = std::task::Context::from_waker(&waker);
    let mut answer = std::pin::pin!(p.b.call("sum", json!([4, 5])).unwrap());
    let given = loop {
        match std::future::Future::poll(answer.as_mut(), &mut cx) {
            std::task::Poll::Ready(given) => break given,
            std::task::Poll::Pending => std::thread::park_timeout(LONG),
        }
    };
    assert_eq!(given.unwrap(), 9);
    // The link gone, nobody waits for ever.
    p.a.subscribe(
        "sum",
        |_| std::thread::sleep(Duration::from_millis(300)),
        true,
    )
    .unwrap();
    let last = p.b.call("sum", 1).unwrap();
    p.b.close();
    drop(p.b);
    is(last.wait(LONG), "Closed");
}

#[test]
fn only_the_topics_agreed_pass_and_only_so_long() {
    let p = open(two());
    is(p.a.publish("other", 1), "UnknownTopic");
    is(p.a.subscribe("other", |_| (), false), "UnknownTopic");
    is(p.a.call("other", 1), "UnknownTopic");
    is(p.a.publish("chat", "x".repeat(200_000)), "TooLong");
    let early = listen(Offer::on(["m"]), Given::new(|_| ())).unwrap();
    is(early.publish("m", "é".repeat(50_000)), "TooLong"); // said before it opens too
    for _ in 0..1_000 {
        early.publish("m", 1).unwrap();
    }
    is(early.publish("m", 1), "Full");
    p.a.publish("chat", "é".repeat(8_000)).unwrap();
    assert_eq!(p.a.state(), State::Open);
}

#[test]
fn a_no_ends_it_and_what_is_said_early_waits() {
    for yes in [[false, true], [true, false]] {
        let p = pair(two(), yes, same);
        until(|| [p.a.state(), p.b.state()].contains(&State::Closed) && said(&p.codes).len() == 2);
        std::thread::sleep(Duration::from_millis(30));
        assert!(![p.a.state(), p.b.state()].contains(&State::Open));
    }
    let a = listen(Offer::on(["m"]), Given::new(|_| panic!("something left"))).unwrap();
    is(a.confirm(true), "NothingToConfirm");
    a.publish("m", 1).unwrap(); // it waits, and nothing left

    let heard = log();
    let into = heard.clone();
    let p = pair(two(), [true, true], move |i, g| {
        let into = into.clone();
        g.on_open(move |link| {
            if i == 0 {
                let into = into.clone();
                let hear = move |d: Value| into.lock().unwrap().push(d.to_string());
                link.subscribe("chat", hear, false).unwrap();
            } else {
                link.publish("chat", "at once").unwrap(); // from inside its own function
            }
        })
    });
    is(p.a.confirm(true), "NothingToConfirm");
    until(|| said(&heard) == ["\"at once\""]);
}

#[test]
fn the_answer_to_the_digits_may_come_later() {
    let (there, back, shown) = (road(), road(), log());
    let show = |log: &Log| {
        let log = log.clone();
        move |_: &Link, digits: &str| log.lock().unwrap().push(digits.to_string())
    };
    let a = listen(two(), there.given().on_code(show(&shown))).unwrap();
    let guest = back.given().on_code(show(&shown)).used(Kept::default());
    let b = connect(a.invite().unwrap(), guest).unwrap();
    there.to(&b);
    back.to(&a);
    until(|| said(&shown).len() == 2);
    assert_eq!(said(&shown), [a.code().unwrap(), b.code().unwrap()]);
    a.confirm(true).unwrap();
    std::thread::sleep(Duration::from_millis(30));
    assert_eq!([a.state(), b.state()], [State::Connecting; 2]); // one yes is not two
    b.confirm(true).unwrap();
    until(|| [a.state(), b.state()] == [State::Open; 2]);
}

#[test]
fn a_question_that_panics_is_a_no() {
    let (there, back) = (road(), road());
    let a = listen(two(), there.given().confirm(|_| true)).unwrap();
    let ask = |_: &str| -> bool { panic!("nobody there") };
    let b = connect(
        a.invite().unwrap(),
        back.given().confirm(ask).used(Kept::default()),
    )
    .unwrap();
    there.to(&b);
    back.to(&a);
    until(|| b.state() == State::Closed);
    assert_ne!(a.state(), State::Open);
}

#[test]
fn a_road_that_gives_each_letter_twice_changes_nothing() {
    struct Once(Kept, Arc<AtomicUsize>);
    impl Used for Once {
        fn read(&self, until: u64) -> Result<String, Failure> {
            self.0.read(until)
        }
        fn add(&self, line: &str, until: u64) -> Result<bool, Failure> {
            self.1.fetch_add(1, SeqCst);
            self.0.add(line, until)
        }
    }
    let (there, back, asked) = (road(), road(), log());
    let added = Arc::new(AtomicUsize::new(0));
    // Each letter twice, and the one before it once more.
    let twice = |road: &Road| {
        let (out, before) = (road.out.clone(), Mutex::new(None::<String>));
        Given::new(move |text| {
            let mut before = before.lock().unwrap();
            for one in [
                Some(text.to_string()),
                Some(text.to_string()),
                before.take(),
            ] {
                let _ = one.map(|one| out.send(one));
            }
            *before = Some(text.to_string());
        })
    };
    let ask = |who: &'static str| {
        let asked = asked.clone();
        move |_: &str| {
            asked.lock().unwrap().push(who.to_string());
            true
        }
    };
    let quiet = |_: &Link, _: &(dyn std::error::Error + 'static)| {};
    let a = listen(two(), twice(&there).confirm(ask("a")).on_error(quiet)).unwrap();
    let store = Once(Kept::default(), added.clone());
    let guest = twice(&back).confirm(ask("b")).on_error(quiet).used(store);
    let b = connect(a.invite().unwrap(), guest).unwrap();
    there.to(&b);
    back.to(&a);
    until(|| a.state() == State::Open && b.state() == State::Open);
    let mut who = said(&asked);
    who.sort();
    assert_eq!((who, added.load(SeqCst)), (vec!["a".into(), "b".into()], 1));
    b.subscribe("sum", sum, true).unwrap();
    assert_eq!(a.call("sum", json!([1, 2])).unwrap().wait(LONG).unwrap(), 3);
}

#[test]
fn a_road_that_answers_at_once_is_a_road_too() {
    // Each `send` runs the other side in the same thread, which sends back before this one returned.
    let sides: Arc<Mutex<[Option<Link>; 2]>> = Arc::default();
    let first = log();
    let to = |i: usize| {
        let (sides, first) = (sides.clone(), first.clone());
        move |text: &str| {
            let side = sides.lock().unwrap()[i].clone();
            match side {
                Some(side) => side.receive(text),
                None => first.lock().unwrap().push(text.to_string()),
            }
        }
    };
    let a = listen(two(), Given::new(to(1)).confirm(|_| true)).unwrap();
    let guest = Given::new(to(0)).confirm(|_| true).used(Kept::default());
    let b = connect(a.invite().unwrap(), guest).unwrap();
    *sides.lock().unwrap() = [Some(a.clone()), Some(b.clone())];
    a.receive(&said(&first)[0]);
    assert_eq!([a.state(), b.state()], [State::Open, State::Open]);
    b.subscribe("sum", sum, true).unwrap();
    assert_eq!(a.call("sum", json!([1, 2])).unwrap().wait(LONG).unwrap(), 3);
    a.close();
    assert_eq!(b.state(), State::Closed);
    *sides.lock().unwrap() = [None, None];
}

#[test]
fn what_a_stranger_throws_on_the_road_changes_nothing() {
    let refused = log();
    let on = refused.clone();
    let p = pair(two(), [true, true], move |i, g| {
        if i == 1 {
            g.on_error(noted(&on))
        } else {
            g
        }
    });
    let heard = Arc::new(AtomicUsize::new(0));
    let count = heard.clone();
    let hear = move |_| {
        count.fetch_add(1, SeqCst);
    };
    p.b.subscribe("chat", hear, false).unwrap();
    p.a.publish("chat", 1).unwrap();
    until(|| heard.load(SeqCst) == 1);
    let seen = said(&p.seen);
    for bad in ["", "{}", "null", "é", "[[[["]
        .into_iter()
        .chain(seen.iter().map(String::as_str))
    {
        p.b.receive(bad);
    }
    assert_eq!(heard.load(SeqCst), 1);
    // The one that opened it, and the one it read, may come again: nothing is said.
    assert_eq!(said(&refused).len(), 5 + seen.len() - 2);
    assert_eq!(p.b.state(), State::Open);
}

#[test]
fn a_second_guest_cannot_take_the_digits_of_the_first() {
    let refused = log();
    let [out, one, two_] = [log(), log(), log()];
    let to = |log: &Log| {
        let log = log.clone();
        move |t: &str| log.lock().unwrap().push(t.to_string())
    };
    let next = |log: &Log| log.lock().unwrap().remove(0);
    let a = listen(two(), Given::new(to(&out)).on_error(noted(&refused))).unwrap();
    let invite = a.invite().unwrap();
    let b = connect(invite, Given::new(to(&one)).used(Kept::default())).unwrap();
    let c = connect(invite, Given::new(to(&two_)).used(Kept::default())).unwrap();
    a.receive(&next(&one));
    a.receive(&next(&two_));
    b.receive(&next(&out));
    c.receive(&next(&out));
    a.receive(&next(&one));
    let code = a.code();
    assert!(code.is_some());
    a.receive(&next(&two_));
    assert_eq!(
        (a.code(), said(&refused)),
        (code, vec!["Taken".to_string()])
    );
}

#[test]
fn an_invitation_serves_once_and_must_say_what_it_is() {
    let used = Kept::default();
    let keep = used.clone();
    let p = pair(two(), [true, true], move |i, g| {
        if i == 1 {
            g.used(keep.clone())
        } else {
            g
        }
    });
    let invite = p.a.invite().unwrap();
    is(connect(invite, Given::new(|_| ()).used(used)), "Spent");
    let changed = |from: &str, to: &str| {
        assert!(invite.contains(from));
        invite.replacen(from, to, 1)
    };
    is(
        terms(&changed(r#""onward":[]"#, r#""onward":["my cousin"]"#), &[]),
        "OtherTerms",
    );
    is(
        terms(&changed(r#""reads":"after""#, r#""reads":"state""#), &[]),
        "OtherTerms",
    );
    let ends = terms(invite, &[]).unwrap().ends;
    let later = changed(
        &format!(r#""ends":{{"deadline":{ends}"#),
        &format!(r#""ends":{{"deadline":{}"#, ends + 100_000),
    );
    is(connect(&later, Given::new(|_| ())), "OtherTerms");
    assert!(connect("", Given::new(|_| ())).is_err());

    /// A disk that is full, or a file where another program noted it a moment before.
    struct Broken(Result<bool, &'static str>);
    impl Used for Broken {
        fn read(&self, _: u64) -> Result<String, Failure> {
            Ok(String::new())
        }
        fn add(&self, _: &str, _: u64) -> Result<bool, Failure> {
            self.0.map_err(Into::into)
        }
    }
    for (added, why) in [(Err("full"), "NotKept"), (Ok(false), "Spent")] {
        let (there, back, refused) = (road(), road(), log());
        let a = listen(two(), there.given()).unwrap();
        let guest = back.given().used(Broken(added)).on_error(noted(&refused));
        let b = connect(a.invite().unwrap(), guest).unwrap();
        let sent = back.seen.clone();
        there.to(&b);
        back.to(&a);
        until(|| said(&refused) == [why]);
        assert_eq!(said(&sent).len(), 1); // the answer did not leave
        assert_eq!(b.ended(), Some(Ended::Broken));
    }
    // A list that cannot be read, or is damaged, is a refusal: never an empty one.
    let damaged = Kept(Arc::new(Mutex::new("not a fingerprint\n".to_string())));
    let new = listen(two(), Given::new(|_| ())).unwrap();
    let refused = connect(new.invite().unwrap(), Given::new(|_| ()).used(damaged)).unwrap_err();
    assert!(refused.reason().starts_with("Malformed"));
}

#[test]
fn it_ends_by_itself_at_the_hour_both_signed_and_goes_when_nobody_holds_it() {
    let ended = log();
    let on = |name: &'static str| {
        let ended = ended.clone();
        move |_: &Link, _| ended.lock().unwrap().push(name.to_string())
    };
    let note = [on("a"), on("b")];
    let p = pair(two().lasts(2), [true, true], move |i, g| {
        g.on_close(note[i].clone())
    });
    let alone = listen(two().lasts(2), Given::new(|_| ()).on_close(on("alone"))).unwrap();
    p.a.subscribe("chat", |_| (), false).unwrap();
    std::thread::sleep(Duration::from_millis(3_400)); // and nobody touches the links meanwhile
    let mut names = said(&ended);
    names.sort();
    assert_eq!(names, ["a", "alone", "b"]);
    assert_eq!(
        [p.a.state(), p.b.state(), alone.state()],
        [State::Closed; 3]
    );

    // Given up, it leaves nothing: neither what its functions held, nor its thread.
    let held = Arc::new(());
    let mine = held.clone();
    let gone = listen(two(), Given::new(move |_| drop(mine.clone()))).unwrap();
    assert_eq!(Arc::strong_count(&held), 2);
    drop(gone);
    assert_eq!(Arc::strong_count(&held), 1);
}

#[test]
fn an_agreement_cited_is_shown_for_what_it_is() {
    let p = open(two().reversible(true).purpose("The first."));
    let old = p.a.agreement();
    assert!(terms(p.a.invite().unwrap(), &[]).unwrap().reversible);
    let next = open(two().cites(Some(old))).a;
    let invite = next.invite().unwrap();
    let known = terms(invite, &[next.agreement(), old]).unwrap();
    assert_eq!(known.cites.as_ref().unwrap().len(), 64);
    let last = known.says.len() - 1;
    assert!(known.says[last - 1].contains(r#"kept here, "The first.""#));
    let unknown = terms(invite, &[]).unwrap();
    assert!(unknown.says[last - 1].contains("not known here"));
    for t in [known, unknown] {
        assert!(t.says[last].contains("does not prove who invites"));
    }
    is(
        listen(two().cites(Some(next.agreement())), Given::new(|_| ())),
        "NotCitable",
    );
}

#[test]
fn reversible_begins_again_from_the_other_end() {
    let p = open(two().reversible(true).purpose("Again and again."));
    p.b.subscribe("sum", |l: Value| json!(l.as_array().unwrap().len()), true)
        .unwrap();
    is(p.b.reversible(|o, g| (o, g)), "NotClosed");
    p.a.close();
    until(|| p.b.state() == State::Closed);
    let (there, back, codes) = (road(), road(), p.codes.clone());
    let send = there.given();
    let next =
        p.b.reversible(|offer, _| (offer, send.confirm(|_| true)))
            .unwrap();
    let t = terms(next.invite().unwrap(), &[p.a.agreement()]).unwrap();
    assert_eq!(
        (t.purpose.as_str(), t.reversible),
        ("Again and again.", true)
    );
    assert!(t.says.concat().contains(r#"kept here, "Again and again.""#));
    assert_eq!(next.state(), State::Connecting); // nothing of the old yes serves again
    let ask = move |digits: &str| {
        codes.lock().unwrap().push(digits.to_string());
        true
    };
    let guest = back.given().confirm(ask).used(Kept::default());
    let guest = connect(next.invite().unwrap(), guest).unwrap();
    there.to(&guest);
    back.to(&next);
    until(|| next.state() == State::Open && guest.state() == State::Open);
    assert_eq!(said(&p.codes).len(), 3);
    assert_ne!(next.agreement(), p.a.agreement());
    let answer = guest.call("sum", json!([1, 2, 3])).unwrap().wait(LONG);
    assert_eq!(answer.unwrap(), 3); // the same function, from the other end

    // Never open: nobody concluded it, so nobody cites it.
    let never = pair(two().reversible(true), [false, false], same);
    until(|| never.a.state() == State::Closed);
    let again = never.a.reversible(|o, g| (o, g)).unwrap();
    assert!(terms(again.invite().unwrap(), &[]).unwrap().cites.is_none());
    // Not signed: it begins again all the same, and cites nothing.
    let plain = open(two());
    plain.a.close();
    let again = plain.a.reversible(|o, g| (o, g)).unwrap();
    assert!(terms(again.invite().unwrap(), &[]).unwrap().cites.is_none());
}

/// Closes the link it is given, or panics.
fn hurt(link: &Link, close: bool) {
    if close {
        link.close();
        link.close();
    } else {
        panic!("mine");
    }
}

#[test]
fn closing_or_panicking_inside_any_function_leaves_the_link_whole() {
    for close in [true, false] {
        for place in ["code", "open", "close", "error", "topic"] {
            let on = move |here: &'static str| {
                move |link: &Link| {
                    if here == place {
                        hurt(link, close);
                    }
                }
            };
            let p = pair(two(), [true, false], |i, g| {
                if i == 0 {
                    return g.confirm(|_| true);
                }
                g.confirm(|_| true)
                    .on_code(move |l, _| on("code")(l))
                    .on_open(on("open"))
                    .on_close(move |l, _| on("close")(l))
                    .on_error(move |l, _| on("error")(l))
            });
            if place == "code" || (place == "open" && close) {
                if !close {
                    // The thread that carried the road is gone with the panic. The link is not: it says where it is, and closes.
                    std::thread::sleep(Duration::from_millis(100));
                    assert_eq!(p.b.state(), State::Connecting);
                    p.b.close();
                }
                until(|| p.b.state() == State::Closed);
                is(p.b.publish("chat", 1), "Closed");
                continue;
            }
            until(|| p.b.state() == State::Open);
            // From here this thread is the road: `receive` is called by hand, and a panic comes back to it.
            let me = p.b.clone();
            p.b.subscribe(
                "sum",
                move |_| {
                    if place == "topic" {
                        hurt(&me, close)
                    }
                },
                true,
            )
            .unwrap();
            let asked = p.a.call("sum", 1).unwrap();
            let bad = p.b.clone();
            let _ = std::thread::spawn(move || bad.receive("not a letter")).join();
            if place == "topic" {
                let why = asked.wait(LONG).unwrap_err();
                assert_eq!(
                    why.reason(),
                    if close { "Closed" } else { "Failed" },
                    "{place}"
                );
            }
            // Whatever happened, the state can be asked, and the link closed: its keys are not kept behind a panic.
            let end = p.b.clone();
            let _ = std::thread::spawn(move || end.close()).join();
            assert_eq!(p.b.state(), State::Closed, "{place}");
            until(|| p.a.state() == State::Closed);
        }
    }
}

#[test]
fn who_waits_for_an_answer_is_told_when_the_link_closes() {
    let p = open(two());
    p.a.subscribe(
        "sum",
        |_| std::thread::sleep(Duration::from_millis(400)),
        true,
    )
    .unwrap();
    let asked = p.b.call("sum", 1).unwrap();
    p.b.close();
    is(asked.wait(LONG), "Closed");
}

#[test]
fn what_arrives_while_it_closes_changes_nothing() {
    for _ in 0..20 {
        let p = open(two());
        let letters = {
            for n in 0..20 {
                p.a.publish("chat", n).unwrap();
            }
            said(&p.seen)
        };
        let b = p.b.clone();
        let late = std::thread::spawn(move || letters.iter().for_each(|l| b.receive(l)));
        p.b.close();
        late.join().unwrap();
        assert_eq!(p.b.state(), State::Closed);
        is(p.b.publish("chat", 1), "Closed");
    }
}
