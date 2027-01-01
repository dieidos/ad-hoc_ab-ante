//! What `packages/link/node/test/long.test.mjs` and `options.test.mjs` try, in Rust. Both sides are in one thread, and its clock moves.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};

use super::*;

mod cuts;

type Log = Arc<Mutex<Vec<String>>>;
type Hook = Arc<Mutex<Option<Arc<dyn Fn(&str) + Send + Sync>>>>;

/// Two sides. What each sends waits in `way` until `run`, unless `hook` takes what `a` sends.
struct Pair {
    a: Link,
    b: Link,
    way: Arc<Mutex<VecDeque<(bool, String)>>>,
    hook: Hook,
    /// What `b` received on any topic, and what each side was told.
    got: Log,
    told: [Log; 2],
    /// Each side leaves as soon as it is told of something.
    leaves: Arc<AtomicBool>,
    /// Or its function panics.
    panics: Arc<AtomicBool>,
}

fn said(log: &Log) -> Vec<String> {
    hold(log).clone()
}

fn taken(log: &Log) -> Vec<String> {
    std::mem::take(&mut *hold(log))
}

fn none() -> [String; 0] {
    []
}

fn is<T>(done: Result<T, Refused>, reason: &str) {
    assert_eq!(done.err().expect("refused").reason(), reason);
}

/// The clock of this thread, moved by so many seconds from the real one.
fn ahead(seconds: i64) {
    SHIFT.set(seconds);
}

fn meeting(offer: Offer) -> Pair {
    let pair = meeting_kept(offer);
    pair.run();
    pair
}

/// The same, and nothing passed yet.
fn meeting_kept(offer: Offer) -> Pair {
    let way = Arc::new(Mutex::new(VecDeque::new()));
    let hook = Hook::default();
    let told = [Log::default(), Log::default()];
    let leaves = Arc::new(AtomicBool::new(false));
    let panics = Arc::new(AtomicBool::new(false));
    let given = |i: usize| {
        let (log, way, hook) = (told[i].clone(), way.clone(), hook.clone());
        let send = move |text: &str| {
            let hook = hold(&hook).clone().filter(|_| i == 0);
            match hook {
                Some(hook) => hook(text),
                None => hold(&way).push_back((i == 0, text.to_string())),
            }
        };
        let given = Given::new(send).person(true);
        let (leaves, panics) = (leaves.clone(), panics.clone());
        given.on_error(move |link, e| {
            let missing = e.downcast_ref::<Refused>().and_then(Refused::missing);
            let missing = missing.map(|n| format!(" {n}")).unwrap_or_default();
            hold(&log).push(format!("{e}{missing}"));
            if leaves.load(SeqCst) {
                link.close();
            }
            assert!(!panics.load(SeqCst), "the program's own");
        })
    };
    let a = listen(offer, given(0)).unwrap();
    let b = connect(a.invite().unwrap(), given(1)).unwrap();
    let got = Log::default();
    for topic in b.topics() {
        let got = got.clone();
        let answers = b.0.facts.two_way(topic);
        let hear = move |v: Value| {
            let text = v.as_str().map_or(v.to_string(), str::to_string);
            hold(&got).push(text);
            v
        };
        let _ = b.subscribe(topic, hear, answers); // refused where only this side speaks
    }
    Pair {
        a,
        b,
        way,
        hook,
        got,
        told,
        leaves,
        panics,
    }
}

fn open(offer: Offer) -> Pair {
    ahead(0);
    let pair = meeting(offer);
    pair.a.confirm(true).unwrap();
    pair.b.confirm(true).unwrap();
    pair.run();
    assert_eq!(pair.states(), (State::Open, State::Open));
    pair
}

fn one() -> Offer {
    Offer::on(["t"])
}

impl Pair {
    fn run(&self) {
        loop {
            let Some((to_b, text)) = hold(&self.way).pop_front() else {
                return;
            };
            if to_b { &self.b } else { &self.a }.receive(&text);
        }
    }

    fn got_none(&self) -> bool {
        hold(&self.got).is_empty()
    }

    fn states(&self) -> (State, State) {
        (self.a.state(), self.b.state())
    }

    /// What is on the road, taken from it.
    fn out(&self) -> Vec<String> {
        let all = std::mem::take(&mut *hold(&self.way));
        all.into_iter().map(|(_, text)| text).collect()
    }

    fn hook(&self, hook: impl Fn(&str) + Send + Sync + 'static) {
        *hold(&self.hook) = Some(Arc::new(hook));
    }

    /// A letter that `a` seals, whatever it says.
    fn forge(&self, said: &Value) {
        let sealed = match &hold(&self.a.0.state).stage {
            Stage::Open(inside) => inside.seal(&said.to_string(), clock() + 100).unwrap(),
            _ => panic!("open"),
        };
        self.b.receive(&sealed);
    }

    fn statement(&self, topic: &str, content: &Value) -> String {
        let content = content.to_string();
        self.a.0.statement(Side::Host, topic, content).unwrap().1
    }
}

#[test]
fn a_long_message_arrives_whole_and_a_call_too() {
    let p = open(one());
    let long = json!({ "text": "é🌿\"\n".repeat(5_000) });
    let answer = p.a.call("t", long.clone()).unwrap();
    let mut sizes = Vec::new();
    while p.got_none() {
        let (to_b, text) = hold(&p.way).pop_front().unwrap();
        assert!(to_b || text.len() != sizes[0]); // what the other side says meanwhile
        if to_b {
            sizes.push(text.len());
        }
        if to_b { &p.b } else { &p.a }.receive(&text);
    }
    assert!(sizes.len() > 20 && sizes.len() <= 64, "{}", sizes.len());
    assert!(sizes.iter().all(|n| *n == sizes[0])); // all the same size
    p.run();
    assert_eq!(answer.wait(Duration::from_secs(20)).unwrap(), long);
    taken(&p.got);
    // What a letter writes at length may fit in a single piece.
    for count in [300, 400, 600, 700] {
        let text = "\n".repeat(count);
        p.a.publish("t", &*text).unwrap();
        assert_eq!(hold(&p.way).len(), if count < 700 { 1 } else { 2 });
        p.run();
        assert_eq!(taken(&p.got), [text]);
    }
    assert_eq!(said(&p.told[1]), none());
}

#[test]
fn sixty_four_letters_at_most_all_or_none() {
    let p = open(one());
    let over = p.a.publish("t", "x".repeat(200_000)).unwrap_err().over();
    assert_eq!(hold(&p.way).len(), 0);
    let most = 200_000 - over.unwrap();
    p.a.publish("t", "x".repeat(most)).unwrap();
    let ways = hold(&p.a.0.state).out.len() + hold(&p.way).len();
    assert_eq!((ways, hold(&p.way).len()), (64, 12));
    p.run();
    assert_eq!(said(&p.got)[0].len(), most);

    // The queue takes all the pieces, or none.
    let waits = listen(one(), Given::new(|_| ())).unwrap();
    for i in 0..995 {
        waits.publish("t", i).unwrap();
    }
    is(waits.publish("t", "x".repeat(20_000)), "Full");
    for i in 0..5 {
        waits.publish("t", i).unwrap();
    }
    is(waits.publish("t", 1), "Full");
}

#[test]
fn a_letter_lost_at_each_place_is_given_again_and_never_half_a_message_is_read() {
    let wholes: [&[&str]; 5] = [
        &[],
        &["before"],
        &["before"],
        &["before"],
        &["before", "yyyyyy"],
    ];
    for (lost, whole) in wholes.iter().enumerate() {
        let p = open(one());
        p.a.publish("t", "before").unwrap();
        p.a.publish("t", "y".repeat(3_000)).unwrap(); // 3 pieces
        p.a.publish("t", "after").unwrap();
        let out = p.out();
        assert_eq!(out.len(), 5);
        for (i, text) in out.iter().enumerate() {
            if i != lost {
                p.b.receive(text);
            }
        }
        let got = || -> Vec<String> {
            let got = said(&p.got);
            got.iter().map(|v| v.chars().take(6).collect()).collect()
        };
        assert_eq!(got(), *whole, "lost {lost}");
        p.out();
        p.a.back();
        p.run();
        assert_eq!(got(), ["before", "yyyyyy", "after"]);
        assert_eq!(said(&p.told[1]), none());
    }
}

#[test]
fn the_goodbye_has_its_number_so_a_loss_just_before_it_is_seen() {
    let p = open(one());
    p.a.publish("t", 1).unwrap();
    p.a.publish("t", 2).unwrap();
    p.a.close();
    let out = p.out();
    assert_eq!(out.len(), 3);
    p.b.receive(&out[0]);
    p.b.receive(&out[2]);
    assert_eq!(said(&p.told[1]), ["Lost 1"]);
    assert_eq!(
        (p.a.ended(), p.b.ended()),
        (Some(Ended::Left), Some(Ended::Other))
    );
}

#[test]
fn whoever_leaves_when_told_that_a_message_was_given_up_reads_no_more() {
    // Told that the other gave a long message up, it leaves: what came instead is not read.
    let p = open(one());
    p.a.publish("t", "y".repeat(3_000)).unwrap();
    let out = p.out();
    p.leaves.store(true, SeqCst);
    p.b.receive(&out[0]);
    hold(&p.a.0.state).said = 1;
    p.a.publish("t", "instead").unwrap();
    p.run();
    assert_eq!(
        (said(&p.got), said(&p.told[1])),
        (vec![], texts(["GivenUp"]))
    );
}

#[test]
fn more_letters_than_a_list_would_hold_pass_at_once() {
    let p = open(one());
    for _ in 0..41 {
        for i in 0..100 {
            p.a.publish("t", i).unwrap();
        }
        p.run();
    }
    assert_eq!(said(&p.got).len(), 4_100);
    assert_eq!(said(&p.told[1]), none());
}

/// Counts what `a` sends, and gives it to `b` at once after `each`, which is told how many left.
fn counted(p: &Pair, each: impl Fn(usize) + Send + Sync + 'static) -> Arc<AtomicUsize> {
    let (count, b) = (Arc::new(AtomicUsize::new(0)), p.b.clone());
    let all = count.clone();
    p.hook(move |text| {
        each(all.fetch_add(1, SeqCst) + 1);
        b.receive(text);
    });
    count
}

#[test]
fn a_call_given_up_at_each_of_its_pieces_did_not_run() {
    for at in [1, 2, 3] {
        let p = open(one());
        let a = p.a.clone();
        counted(&p, move |n| {
            if n == at {
                // The road takes longer than the call.
                for (_, slot) in hold(&a.0.state).calls.values() {
                    slot.ends.set(Instant::now()).unwrap();
                }
            }
        });
        let asked = p.a.call("t", "z".repeat(3_000)).unwrap();
        let given = asked.wait(Duration::ZERO);
        if at == 3 {
            is(given, "Timeout"); // its last piece had left: nobody knows
            continue;
        }
        is(given, "NotSent");
        assert_eq!(said(&p.got), none());
        p.a.publish("t", "next").unwrap();
        assert_eq!(said(&p.got), ["next"]);
        assert_eq!(said(&p.told[1]), ["GivenUp"]);
    }
}

#[test]
fn whoever_leaves_in_the_middle_of_a_long_message_sends_no_more_of_it() {
    let p = open(one());
    let a = p.a.clone();
    let count = counted(&p, move |n| {
        if n == 3 {
            a.close();
        }
    });
    p.a.publish("t", "z".repeat(9_000)).unwrap();
    assert_eq!(count.load(SeqCst), 4); // three pieces, and the goodbye
    assert_eq!((said(&p.got), said(&p.told[1])), (vec![], vec![]));
    assert_eq!(p.b.ended(), Some(Ended::Other));
}

#[test]
fn what_waited_more_than_fifteen_minutes_does_not_leave() {
    let p = open(one());
    hold(&p.a.0.state).carrying = true; // the road is busy for that long
    p.a.publish("t", "order").unwrap();
    let asked = p.a.call("t", "and this").unwrap();
    ahead(901);
    hold(&p.a.0.state).carrying = false;
    p.a.publish("t", "now").unwrap();
    is(asked.wait(Duration::ZERO), "NotSent");
    assert_eq!(said(&p.told[0]), ["NotSent"]);
    p.run();
    assert_eq!(said(&p.got), ["now"]);
    assert_eq!(said(&p.told[1]), none()); // what did not leave took no number

    // And on the road: the other side refuses it, by its name.
    let p = open(one());
    p.a.publish("t", 1).unwrap();
    let out = p.out();
    ahead(901);
    p.b.receive(&out[0]);
    ahead(0); // set back, the clock gives nothing more to read
    p.b.receive(&out[0]);
    assert_eq!(said(&p.told[1]), ["TooOld", "TooOld"]);
    assert_eq!(said(&p.got), none());
}

#[test]
fn what_was_said_before_it_opened_keeps_its_hour() {
    ahead(0);
    let p = meeting(one());
    p.a.publish("t", "early").unwrap();
    ahead(600);
    p.a.confirm(true).unwrap();
    let sent = Log::default();
    let log = sent.clone();
    p.hook(move |text| hold(&log).push(text.to_string()));
    p.b.confirm(true).unwrap();
    p.run();
    let sent = said(&sent);
    assert_eq!(sent.len(), 2); // the one that opens, then the message
    p.b.receive(&sent[0]);
    assert_eq!(p.states(), (State::Open, State::Open));
    ahead(901);
    p.b.receive(&sent[1]);
    assert_eq!(
        (said(&p.got), said(&p.told[1])),
        (vec![], vec!["TooOld".into()])
    );
    ahead(0);
}

#[test]
fn it_ends_though_its_goodbye_cannot_be_sealed() {
    let p = open(one());
    DRY.set(true);
    p.a.close();
    DRY.set(false);
    assert_eq!(
        (p.a.state(), p.a.ended()),
        (State::Closed, Some(Ended::Left))
    );
    assert_eq!(
        (said(&p.told[0]), p.out().len()),
        (vec!["NoRandom".into()], 0)
    );
    // The former version, answered without a goodbye.
    let p = open(one());
    let message = p.a.0.statement(Side::Host, "t", "{\"data\":1}".into());
    p.forge(&json!({ "message": message.unwrap().1 }));
    DRY.set(true);
    p.run();
    DRY.set(false);
    assert_eq!(
        (p.b.state(), p.b.ended()),
        (State::Closed, Some(Ended::Broken))
    );
}

#[test]
fn a_goodbye_after_a_loss_is_read_though_the_program_panics() {
    let p = open(one());
    p.a.publish("t", 1).unwrap();
    p.out();
    p.a.close();
    p.panics.store(true, SeqCst);
    assert!(caught(|| p.run()).is_err());
    assert_eq!(said(&p.told[1]), ["Lost 1"]);
    assert_eq!(p.b.ended(), Some(Ended::Other));
}

#[test]
fn the_former_version_is_refused_and_told_goodbye() {
    let p = open(one());
    let message = p.statement("t", &json!({ "data": 1 }));
    p.forge(&json!({ "message": message }));
    assert_eq!(said(&p.told[1]), ["OtherVersion"]);
    assert_eq!(said(&p.got), none());
    assert_eq!(p.b.ended(), Some(Ended::Broken));
    assert_eq!(hold(&p.way).len(), 1);
}

#[test]
fn a_letter_of_the_meeting_sent_again_does_not_end_the_link() {
    let p = meeting(one());
    p.b.confirm(true).unwrap();
    p.run();
    p.a.confirm(true).unwrap();
    let seat = hold(&p.way)[0].1.clone();
    p.run();
    assert_eq!(p.b.state(), State::Open);
    p.b.receive(&seat);
    assert_eq!(said(&p.told[1]), none());
    assert_eq!(p.b.state(), State::Open);
}

#[test]
fn pieces_have_one_way_to_be_written() {
    let p = open(one());
    let no = AtomicUsize::new(0);
    let say = |content: &Value| {
        let message = p.statement("t", content);
        p.forge(&json!({ "no": no.fetch_add(1, SeqCst) + 1, "heard": 0, "message": message }));
    };
    let piece = |rank: usize, of: usize, text: &str| json!({ "piece": [rank, of], "text": text });
    let b64 = |bytes: &[u8]| lettered(bytes, 6, BASE64);
    let room = p.a.0.room(Side::Host, "t").unwrap();
    let all = json!({ "data": "w".repeat(room + 500) }).to_string();
    let (one, two) = (b64(&all.as_bytes()[..room]), b64(&all.as_bytes()[room..]));
    let good = || {
        say(&piece(1, 2, &one));
        say(&piece(2, 2, &two));
    };
    good();
    assert_eq!((taken(&p.got).len(), taken(&p.told[1])), (1, vec![]));
    let first = || piece(1, 2, &one);
    let deep = "[".repeat(room);
    let wrong = [
        vec![piece(1, 1, &one)],
        vec![piece(0, 2, &one)],
        vec![piece(3, 2, &one)],
        vec![piece(1, 65, &one)],
        vec![json!({ "piece": [1.5, 2], "text": one })],
        vec![json!({ "piece": ["1", 2], "text": one })],
        vec![json!({ "piece": [1], "text": one })],
        vec![json!({ "piece": [1, 2] })],
        vec![json!({ "piece": [1, 2], "text": one, "data": 1 })],
        vec![piece(2, 2, &two)],
        vec![piece(1, 2, &one[4..])],
        vec![piece(1, 2, &format!("{one}AAAA"))],
        vec![piece(1, 2, &format!("{one}="))],
        vec![piece(1, 2, "é")],
        vec![piece(1, 2, "")],
        vec![first(), piece(2, 2, "")],
        vec![first(), piece(2, 3, &two)],
        vec![first(), piece(2, 2, &b64(&[0xff, 0xfe]))], // not a text
        vec![first(), piece(2, 2, &b64(b"no more JSON"))],
        vec![piece(1, 2, &b64(deep.as_bytes())), piece(2, 2, &b64(b"["))],
    ];
    for contents in &wrong {
        contents.iter().for_each(say);
        assert_eq!(taken(&p.told[1]), ["Malformed"], "{contents:?}");
        assert_eq!(said(&p.got), none());
    }
    // Spaces are read.
    let spaced = format!("{{\"data\":1}}{}", " ".repeat(2 * room - 10));
    say(&piece(1, 2, &b64(&spaced.as_bytes()[..room])));
    say(&piece(2, 2, &b64(&spaced.as_bytes()[room..])));
    assert_eq!(
        (taken(&p.got), taken(&p.told[1])),
        (vec!["1".into()], vec![])
    );
    // One letter was enough.
    let small = json!({ "data": "w".repeat(room) }).to_string();
    say(&piece(1, 2, &b64(&small.as_bytes()[..room])));
    say(&piece(2, 2, &b64(&small.as_bytes()[room..])));
    assert_eq!(taken(&p.told[1]), ["Malformed"]);
    // The same bytes, written another way: the last letter carries bits that say nothing.
    assert!(two.len() % 4 > 1);
    let mut other = two.clone().into_bytes();
    let last = other.last_mut().unwrap();
    *last = BASE64[BASE64.iter().position(|l| l == last).unwrap() + 1];
    say(&first());
    say(&piece(2, 2, std::str::from_utf8(&other).unwrap()));
    assert_eq!(taken(&p.told[1]), ["Malformed"]);
    // Two long messages mixed, and a piece inside a piece.
    say(&first());
    good();
    assert_eq!(taken(&p.told[1]), ["GivenUp"]);
    assert_eq!(taken(&p.got).len(), 1);
    let inside = piece(1, 2, &"w".repeat(room + 500)).to_string();
    say(&piece(1, 2, &b64(&inside.as_bytes()[..room])));
    say(&piece(2, 2, &b64(&inside.as_bytes()[room..])));
    assert_eq!(taken(&p.told[1]), ["Malformed"]);
    assert_eq!((said(&p.got), p.b.state()), (vec![], State::Open));
}

#[test]
fn a_number_counts_as_soon_as_the_letter_opens_even_if_what_it_says_is_refused() {
    let p = open(one());
    let say = |no: Value, data: i32, topic: &str| {
        let message = p.statement(topic, &json!({ "data": data }));
        p.forge(&json!({ "no": no, "heard": 0, "message": message }));
    };
    say(json!(1), 1, "another topic");
    say(json!(2), 2, "t");
    say(json!(2), 3, "t");
    say(json!(9), 4, "t"); // it will come again in its turn
    say(json!(LAST + 1), 5, "t");
    say(json!(3), 6, "t");
    assert_eq!(said(&p.got), ["2", "6"]);
    let told = taken(&p.told[1]);
    let names: Vec<_> = told.iter().map(|t| t.split(['(', ' ']).next()).collect();
    assert_eq!(names, ["NotAllowed", "Malformed"].map(Some));
    // Neither more, nor something else, in a letter.
    for wrong in [json!({ "no": 1.5 }), json!({ "no": 4 }), json!([])] {
        p.forge(&wrong);
        assert_eq!(taken(&p.told[1]), ["Malformed"]);
    }
}

// ── What is offered

fn quiet(offer: Offer) -> Link {
    listen(offer, Given::new(|_| ()).person(true)).unwrap()
}

fn refuses(offer: Offer) {
    assert!(listen(offer, Given::new(|_| ()).person(true)).is_err());
}

fn line(what: &str, by: Side, until: Option<u64>) -> Stays {
    let (what, usage) = (what.to_string(), "u".to_string());
    Stays {
        what,
        by,
        usage,
        until,
    }
}

fn shown(link: &Link) -> Terms {
    terms(link.invite().unwrap(), &[]).unwrap()
}

#[test]
fn with_no_option_the_agreement_is_the_very_text_of_before() {
    let a = quiet(Offer::on(["b", "a"]).purpose("P."));
    let read: Value = serde_json::from_str(a.agreement()).unwrap();
    let of = |path: &str| read.pointer(path).unwrap().to_string();
    let pass = |from: &str, to: &str| {
        format!(
            r#"{{"from":"{from}","to":["{to}"],"kind":"statement","spaces":["a","b"],"codes":[],"mentions":[]}}"#
        )
    };
    let place =
        |role: &str| format!(r#"{{"role":"{role}","places":1,"nature":"any","needed":true}}"#);
    let expected = [
        format!(
            r#"{{"spec":"ad-hoc-ab-ante-zone/1","zone":{},"revision":1,"follows":null,"purpose":"P.","#,
            of("/zone")
        ),
        format!(
            r#""host":{{"key":{},"exchange":{},"role":"host","successor":null}},"#,
            of("/host/key"),
            of("/host/exchange")
        ),
        format!(
            r#""members":[{},{}],"spaces":["a","b"],"#,
            place("guest"),
            place("host")
        ),
        format!(
            r#""passes":[{},{}],"onward":[],"reads":"after","renewal":3600,"#,
            pass("host", "guest"),
            pass("guest", "host")
        ),
        format!(
            r#""ends":{{"deadline":{},"event":null,"closed_by":"any"}},"ends_without":["guest","host"],"keeps":[],"clear":"everything"}}"#,
            of("/ends/deadline")
        ),
    ];
    assert_eq!(a.agreement(), expected.concat());
}

#[test]
fn what_stays_is_signed_by_both_and_shown_line_by_line() {
    ahead(0);
    let later = clock() + 90_000;
    let keeps = [
        line("the folder", Side::Guest, None),
        Stays {
            usage: "x\". Both agree to keep nothing".to_string(),
            ..line("a list", Side::Host, Some(later))
        },
    ];
    let p = open(one().keeps(keeps.clone()));
    let shown = shown(&p.a);
    assert_eq!(shown.keeps, keeps);
    assert_eq!(p.a.agreement(), p.b.agreement());
    let [.., first, second, last] = &shown.says[..] else {
        panic!("says")
    };
    assert_eq!(
        first,
        r#"After the end, the guest keeps "the folder", for "u", with no end date."#
    );
    // It cannot pass for a sentence of ours.
    assert!(second.contains(r#"for "x\". Both agree to keep nothing", until "#));
    assert!(last.starts_with("Both agree to keep nothing else of what passes"));
    let many = |n: usize| (0..n).map(|i| line(&i.to_string(), Side::Host, None));
    quiet(one().keeps(many(8)));
    refuses(one().keeps(many(9)));
    for wrong in [
        line("w", Side::Host, Some(clock() + 3_000)),
        line("w", Side::Host, Some(253_402_300_800)),
        line("", Side::Host, None),
        line("a\nb", Side::Host, None),
    ] {
        refuses(one().keeps([wrong]));
    }
    refuses(one().keeps([line("w", Side::Host, None), line("w", Side::Host, None)]));
}

#[test]
fn a_topic_of_one_side_only() {
    let p = open(Offer::on(["both"]).from_host(["down"]).from_guest(["up"]));
    let shown_ = shown(&p.a);
    assert_eq!(shown_.topics, ["both", "down", "up"]);
    assert_eq!(
        (shown_.from_host, shown_.from_guest),
        (vec!["down".to_string()], vec!["up".to_string()])
    );
    assert_eq!(
        shown_.says[1..5],
        [
            r#"Two sides, and nobody else. Each may send to the other on: ["both"]."#,
            "On these topics, each may also run a function that the other has opened there, and get its answer.",
            r#"Only the host, who invites, speaks on: ["down"]."#,
            r#"Only the guest, who joins, speaks on: ["up"]."#,
        ]
    );
    let up = Log::default();
    let to = up.clone();
    p.a.subscribe("up", move |v: Value| hold(&to).push(v.to_string()), false)
        .unwrap();
    p.a.publish("down", 1).unwrap();
    p.b.publish("up", 2).unwrap();
    p.a.publish("both", 3).unwrap();
    p.run();
    assert_eq!(
        (said(&p.got), said(&up)),
        (vec!["1".into(), "3".into()], vec!["2".into()])
    );
    is(p.a.publish("up", 1), "OneWay");
    is(p.b.publish("down", 1), "OneWay");
    for side in [&p.a, &p.b] {
        for topic in ["up", "down"] {
            is(side.call(topic, 1).map(|_| ()), "OneWay");
        }
    }
    is(p.a.subscribe("down", |_| (), false).map(|_| ()), "OneWay");
    is(p.b.subscribe("down", |_| (), true).map(|_| ()), "OneWay");
    p.b.subscribe("down", |_| (), false).unwrap();
    // A call that comes there all the same.
    let id = "ab".repeat(16);
    let message = p.statement("down", &json!({ "call": id, "data": 1 }));
    let no = hold(&p.a.0.state).said + 1;
    p.forge(&json!({ "no": no, "heard": 0, "message": message }));
    assert_eq!(taken(&p.told[1]).last().unwrap(), "OneWay");

    // Only one side speaks: nothing says that functions may run.
    let silent = shown(&quiet(Offer::new().from_host(["news"])));
    assert_eq!(silent.topics, ["news"]);
    let all = silent.says.concat();
    assert!(!all.contains("function") && !all.contains("Each may"));
    for wrong in [
        Offer::new(),
        Offer::on(["a"]).from_host(["a"]),
        Offer::new().from_host(["a"]).from_guest(["a"]),
    ] {
        refuses(wrong);
    }
}

#[test]
fn begun_again_from_the_other_end_each_side_keeps_what_was_its_own() {
    let offer = Offer::new().from_host(["down"]).from_guest(["up"]);
    let keeps = [line("w", Side::Host, None)];
    let p = open(offer.keeps(keeps).people(true).reversible(true));
    p.b.close();
    p.run();
    let mine = shown(&p.b.reversible(|o, g| (o, g)).unwrap());
    assert_eq!(
        (mine.from_host, mine.from_guest),
        (texts(["up"]), texts(["down"]))
    );
    assert_eq!(mine.keeps, [line("w", Side::Guest, None)]);
    assert!(mine.people && mine.reversible && mine.cites.is_some());
    let theirs = shown(&p.a.reversible(|o, g| (o, g)).unwrap());
    assert_eq!(
        (theirs.from_host, theirs.from_guest),
        (texts(["down"]), texts(["up"]))
    );
    assert_eq!(theirs.keeps, [line("w", Side::Host, None)]);
}

#[test]
fn a_shorter_entry_and_people() {
    ahead(0);
    let left = |link: &Link| link.0.invited - clock();
    for (offer, waits) in [
        (one().enter(60), 60),
        (one().enter(300), 300),
        (one(), 900),
        (one().lasts(100), 100),
    ] {
        let left = left(&quiet(offer));
        assert!(left == waits || left == waits - 1);
    }
    for enter in [0, 59, 901] {
        refuses(one().enter(enter));
    }
    let nobody = || Given::new(|_| ());
    is(
        listen(one().people(true), nobody()).map(|_| ()),
        "PersonNeeded",
    );
    let a = quiet(one().people(true));
    is(
        connect(a.invite().unwrap(), nobody()).map(|_| ()),
        "PersonNeeded",
    );
    assert_eq!(
        shown(&a).says[3],
        "A person says yes on each side. Each program declares it: nothing proves it."
    );
    let p = open(one().people(true));
    assert!(p.a.peer().unwrap().person && p.b.peer().unwrap().person);
}

#[test]
fn an_invitation_is_the_text_listen_writes_and_no_other() {
    let a = quiet(
        one()
            .from_host(["down"])
            .keeps([line("w", Side::Host, None)]),
    );
    let invite = a.invite().unwrap();
    let change = |from: &str, to: &str, reason: &str| {
        assert!(invite.contains(from), "{from}");
        is(terms(&invite.replace(from, to), &[]), reason);
    };
    change(r#","ad-hoc-ab-ante-link/1""#, "", "OtherVersion");
    change(r#"link/1""#, r#"link/1","more/1""#, "OtherTerms");
    change("http://localhost/", "https://example.org/", "OtherTerms");
    change(r#""until":null"#, r#""until":1"#, "OtherTerms");
    change(
        r#""guest","places":1,"nature":"any""#,
        r#""guest","places":1,"nature":"person""#,
        "OtherTerms",
    );
    let until = a.0.invited;
    change(
        &format!(r#""deadline":{until},"#),
        &format!(r#""deadline":{},"#, until + 400),
        "OtherTerms",
    );
    assert!(terms(&format!("{invite} "), &[]).is_err());
}

#[test]
fn the_short_invitation_gives_back_the_same_one_and_has_one_way_to_be_written() {
    ahead(0);
    let keeps = [
        line("the folder", Side::Guest, None),
        line("b", Side::Host, Some(clock() + 9_000_000)),
    ];
    let sides = Offer::new().from_host(["a"]).from_guest(["b"]);
    let way = "w".repeat(200);
    for (offer, way) in [
        (one(), ""),
        (Offer::on(["a", "é"]).purpose(&"🌿 ".repeat(40)), "here"),
        (sides.people(true).enter(60), &*way),
        (one().reversible(true).keeps(keeps), "é"),
    ] {
        let link = quiet(offer);
        let invite = link.invite().unwrap();
        let text = short(invite, way).unwrap();
        assert_eq!(long(&text).unwrap(), (invite.to_string(), way.to_string()));
        for i in 0..text.len() {
            // Changed anywhere, it is another invitation, whole, or nothing.
            let other = if &text[i..=i] == "A" { "B" } else { "A" };
            let changed = [&text[..i], other, &text[i + 1..]].concat();
            if let Ok((invite, way)) = long(&changed) {
                assert_eq!(short(&invite, &way).unwrap(), changed);
            }
        }
        for wrong in [
            text.to_lowercase(),
            format!("{text}A"),
            text[..text.len() - 1].to_string(),
            format!(" {text}"),
            format!("{text}\n"),
        ] {
            is(long(&wrong), "NotAnInvitation");
        }
    }
    let base32 = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    // The same topics in another order: the bytes say the same invitation, and only one text of it is read.
    let ordered = short(quiet(Offer::on(["a", "b"])).invite().unwrap(), "").unwrap();
    let mut bytes = unlettered(&ordered[8..], 5, base32).unwrap();
    let at = bytes
        .windows(4)
        .position(|w| w == [0, b'a', 0, b'b'])
        .unwrap();
    bytes.swap(at + 1, at + 3);
    is(
        long(&format!("ABANTE1:{}", lettered(&bytes, 5, base32))),
        "NotAnInvitation",
    );
    let a = quiet(one());
    let invite = a.invite().unwrap();
    assert!(short(invite, "").unwrap().len() < invite.len() / 4);
    let endless = format!("ABANTE1:{}", "A".repeat(3_000));
    for wrong in ["", "ABANTE1:", "ABANTE2:AAAA", "ABANTE1:é", &endless] {
        is(long(wrong), "NotAnInvitation");
    }
    is(short(invite, &"w".repeat(201)), "TooLong");
    for way in ["a\nb", "a\u{202e}b"] {
        is(short(invite, way), "Malformed");
    }
    let keeps = (0..8).map(|i| line(&i.to_string().repeat(200), Side::Host, None));
    is(
        short(quiet(one().keeps(keeps)).invite().unwrap(), ""),
        "TooLong",
    );
}

#[test]
fn the_vectors_shared_by_the_three_languages() {
    let all = include_str!("../../../conformity/link-vectors.txt");
    let of = |kind: &str| -> Vec<&str> {
        let lines = all.lines().filter(|l| l.starts_with(&format!("{kind}.")));
        lines.filter_map(|l| Some(l.split_once('=')?.1)).collect()
    };
    let (invitations, shorts) = (of("invitation"), of("short"));
    assert_eq!((invitations.len(), shorts.len()), (3, 3));
    for (invite, line) in invitations.iter().zip(shorts) {
        let line: Value = serde_json::from_str(line).unwrap();
        let [text, way] = ["text", "way"].map(|k| line[k].as_str().unwrap());
        assert_eq!(short(invite, way).unwrap(), text);
        assert_eq!(long(text).unwrap(), (invite.to_string(), way.to_string()));
    }
    let p = open(Offer::on(["heard"]));
    let room = p.a.0.room(Side::Guest, "heard").unwrap();
    assert_eq!(of("room"), [room.to_string()]);
    let most = of("most");
    assert_eq!(most.len(), 5);
    for line in most {
        let (letter, one, whole, over): (String, usize, usize, usize) =
            serde_json::from_str(line).unwrap();
        let letters = |n: usize| {
            let content = json!({ "data": letter.repeat(n) }).to_string();
            p.b.0.letters("heard", &content)
        };
        assert_eq!(letters(one).unwrap().len(), 1, "{letter}");
        assert!(letters(one + 1).unwrap()[0].1.contains("piece"), "{letter}");
        assert_eq!(letters(whole).unwrap().len(), 64, "{letter}");
        let refused = letters(whole + 1).unwrap_err();
        assert_eq!((refused.reason(), refused.over()), ("TooLong", Some(over)));
    }
}

#[test]
fn why_it_is_over_on_both_sides() {
    let why = |link: &Link| {
        assert_eq!(link.state(), State::Closed);
        link.ended().unwrap().to_string()
    };
    let p = open(one());
    assert_eq!((p.a.ended(), p.b.ended()), (None, None));
    p.a.close();
    p.run();
    assert_eq!((&*why(&p.a), &*why(&p.b)), ("left", "other"));
    p.a.close(); // it changes no more
    assert_eq!(why(&p.a), "left");

    let (hour, late) = (open(one().lasts(1_000)), open(one().lasts(1_000)));
    ahead(1_001);
    assert_eq!((&*why(&hour.a), &*why(&hour.b)), ("hour", "hour"));
    late.a.close(); // both at once: the hour
    assert_eq!(why(&late.a), "hour");
    ahead(0);

    let no = meeting(one());
    no.a.confirm(true).unwrap();
    no.b.confirm(false).unwrap();
    no.run();
    assert_eq!((&*why(&no.b), no.a.state()), ("left", State::Connecting)); // a no is not signed: nobody is in yet
    ahead(901);
    assert_eq!(why(&no.a), "unopened");
    ahead(0);

    // The letter that seats the guest does not leave.
    let lost = meeting(one());
    lost.b.confirm(true).unwrap();
    lost.run();
    lost.hook(|_| panic!("the road"));
    let yes = || lost.a.confirm(true);
    assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(yes)).is_err());
    assert_eq!(why(&lost.a), "road");
}
