//! The rules of `spec/18-hosting.md`, tried over any store. The same trials as
//! `packages/host/python/tests/test_host.py` and `packages/host/node/test/host.test.ts`, under the same names.

use ad_hoc_ab_ante_core::{Expiry, Lapse, Recipient, RoleName, Timestamp};
use ad_hoc_ab_ante_host::{
    covers, Application, Held, Host, HostRefusal, Invited, Kept, Room, Settings, Store, Unavailable,
};
use ad_hoc_ab_ante_http::{
    secret_from_text, sign, verify, Ask, Message, Notice, Observation, Origin, Outcome, Page,
    Reply, SolicitationMsg, StatementMsg, Thread, TOLERANCE_S,
};
use serde_json::{json, Map, Value};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

pub const T0: u64 = 1_700_000_000;
const TABLES: [&str; 7] = [
    "invitations",
    "participants",
    "tickets",
    "queues",
    "questions",
    "received",
    "seen",
];

/// A store seen by the host and by the trial.
struct Shared(Arc<dyn Store>);

impl Store for Shared {
    fn open(&self, work: &mut dyn FnMut(&mut dyn Kept) -> bool) -> Result<(), Unavailable> {
        self.0.open(work)
    }
}

/// What the application of the trials does next.
#[derive(Default)]
struct Desk {
    recorded: Mutex<Vec<(String, Message)>>,
    refusing: AtomicBool,
    panicking: AtomicBool,
    publishing: AtomicBool,
    /// What `record` gives, in place of its count.
    answer: Mutex<Option<Value>>,
    /// 0: yes. 1: no. 2: no answer. 3: a panic.
    may: AtomicU8,
}

struct Clerk(Arc<Desk>);

impl Application for Clerk {
    fn allowed(&self, _: &str, _: &Message) -> Result<bool, Unavailable> {
        match self.0.may.load(SeqCst) {
            0 => Ok(true),
            1 => Ok(false),
            2 => Err(Unavailable),
            _ => panic!("the trial asks for it"),
        }
    }

    fn record(
        &self,
        room: &mut Room<'_>,
        participant: &str,
        message: &Message,
        _: Option<&SolicitationMsg>,
    ) -> Result<Map<String, Value>, Unavailable> {
        if self.0.publishing.load(SeqCst) {
            room.publish(&statement(9, "board")).unwrap();
        }
        assert!(!self.0.panicking.load(SeqCst), "the trial asks for it");
        if self.0.refusing.load(SeqCst) {
            return Err(Unavailable);
        }
        if let Some(answer) = self.0.answer.lock().unwrap().clone() {
            return Ok(answer.as_object().unwrap().clone());
        }
        let mut recorded = self.0.recorded.lock().unwrap();
        recorded.push((participant.to_owned(), message.clone()));
        Ok(Map::from_iter([("kept".into(), recorded.len().into())]))
    }
}

pub struct Trial {
    pub host: Host,
    store: Arc<dyn Store>,
    desk: Arc<Desk>,
    time: Arc<AtomicU64>,
}

#[derive(Clone)]
pub struct Seat {
    attachment: String,
    secret: Vec<u8>,
}

type Said = Result<Map<String, Value>, String>;

fn statement(n: u32, space: &str) -> Message {
    Message::Statement(StatementMsg {
        receipt: None,
        id: format!("m-{n}"),
        session_id: "s".into(),
        author: "a".into(),
        content: format!("said {n}"),
        space: space.into(),
        thread: Thread::default(),
    })
}

fn yes() -> Reply {
    Reply {
        id: "r-1".into(),
        solicitation: "q-1".into(),
        answer: "token".into(),
        outcome: Outcome::Accept,
        expected: Some("yes".into()),
        codes: Default::default(),
        sentence: None,
        provenance: Origin::Generated,
        thread: Thread::default(),
    }
}

impl Trial {
    pub fn new(store: Arc<dyn Store>) -> Self {
        Self::keeping(store, 86_400)
    }

    pub fn keeping(store: Arc<dyn Store>, keep_s: u64) -> Self {
        let time = Arc::new(AtomicU64::new(T0));
        let desk = Arc::new(Desk::default());
        let clock = Arc::clone(&time);
        let settings = Settings {
            keep_s,
            unused_s: 60,
            observations: true,
            clock: Box::new(move || clock.load(SeqCst)),
        };
        Trial {
            host: Host::new(
                Shared(Arc::clone(&store)),
                Clerk(Arc::clone(&desk)),
                "room",
                settings,
            ),
            store,
            desk,
            time,
        }
    }

    pub fn now(&self) -> u64 {
        self.time.load(SeqCst)
    }

    fn at(&self, time: u64) {
        self.time.store(time, SeqCst);
    }

    fn recorded(&self) -> Vec<(String, Message)> {
        self.desk.recorded.lock().unwrap().clone()
    }

    fn post(&self, path: &str, headers: &[(&str, &str)], raw: &str) -> Said {
        let (status, body) = self.host.handle(path, headers, raw);
        let answer: Map<String, Value> = serde_json::from_str(&body).unwrap();
        if status == 200 {
            Ok(answer)
        } else {
            Err(answer["code"].as_str().unwrap().to_owned())
        }
    }

    pub fn attach(&self, key: &str) -> Result<Seat, String> {
        self.attach_to(key, "board")
    }

    fn attach_to(&self, key: &str, space: &str) -> Result<Seat, String> {
        let raw = json!({"platform": "webhook", "endpoint": null, "spaces": [space], "ab_ante": "pull", "ad_hoc": "pull"});
        let answer = self.post("key/attach", &[("X-Ab-Ante-Key", key)], &raw.to_string())?;
        assert_eq!(answer["observe"], "observations");
        Ok(Seat {
            attachment: answer["attachment"].as_str().unwrap().to_owned(),
            secret: secret_from_text(answer["secret"].as_str().unwrap()).unwrap(),
        })
    }

    fn detach(&self, key: &str, seat: &Seat) -> Said {
        let ticket = seat.attachment.split_once('/').unwrap().1;
        let raw = json!({ "ticket": ticket }).to_string();
        self.post("/key/detach", &[("x-ab-ante-key", key)], &raw)
    }

    pub fn seated(&self) -> (String, String, Seat) {
        let invited = self.host.invite(&["board"], T0 + 9_000, 1, false);
        let Invited { key, participant } = invited.unwrap();
        let seat = self.attach(&key).unwrap();
        (key, participant, seat)
    }

    pub fn question(&self, who: &str, n: u32) {
        let asked = SolicitationMsg {
            id: format!("q-{n}"),
            space: "board".into(),
            recipient: Recipient::Role(RoleName("guest".into())),
            reason: "check".into(),
            expected: vec!["yes".into(), "no".into()],
            codes: Default::default(),
            expiry: Expiry {
                deadline: Timestamp::from_raw(T0 + 5_000),
                lapse: Lapse::Remind,
            },
            sentence: Some("?".into()),
            answer: Some("token".into()),
            follows: None,
            thread: Thread::default(),
        };
        self.host.address(who, asked).unwrap();
    }

    pub fn say(&self, n: u32) {
        self.host.publish(&statement(n, "board")).unwrap();
    }

    fn signed(&self, seat: &Seat, raw: &str) -> [(&'static str, String); 4] {
        static CALLS: AtomicU64 = AtomicU64::new(0);
        let id = format!("msg_{}", CALLS.fetch_add(1, SeqCst));
        let signature = sign(&seat.secret, &id, self.now(), raw).unwrap();
        [
            ("X-Ab-Ante-Attachment", seat.attachment.clone()),
            ("webhook-id", id),
            ("webhook-timestamp", self.now().to_string()),
            ("webhook-signature", signature),
        ]
    }

    fn call(&self, seat: &Seat, path: &str, raw: &str) -> Said {
        self.post(path, &lent(&self.signed(seat, raw)), raw)
    }

    fn page(&self, seat: &Seat, half: &str, cursor: Option<&str>) -> Result<Page, String> {
        let raw = json!({"half": half, "cursor": cursor}).to_string();
        let answer = self.call(seat, "read", &raw)?;
        Ok(Page::from_wire(answer["page"].as_str().unwrap()).unwrap())
    }

    pub fn ids(
        &self,
        seat: &Seat,
        half: &str,
        cursor: Option<&str>,
    ) -> Result<Vec<String>, String> {
        let page = self.page(seat, half, cursor)?;
        Ok(page.messages.iter().map(|m| m.id().to_owned()).collect())
    }

    pub fn reply(&self, seat: &Seat) -> Said {
        self.reply_with(seat, yes())
    }

    fn reply_with(&self, seat: &Seat, reply: Reply) -> Said {
        self.call(seat, "reply", &Message::Reply(reply).to_wire().unwrap())
    }

    fn hold(&self, seat: &Seat, half: &str, cursor: Option<&str>) -> Held<'_> {
        let raw = json!({ "half": half }).to_string();
        let mut headers = self.signed(seat, &raw).to_vec();
        headers.extend(cursor.map(|c| ("Last-Event-ID", c.to_owned())));
        self.host.hold(&lent(&headers), &raw).ok().unwrap()
    }

    pub fn everything(&self) -> Vec<(String, Vec<(String, Value)>)> {
        let mut out = Vec::new();
        let read = &mut |kept: &mut dyn Kept| {
            for table in TABLES {
                out.push((table.to_owned(), kept.all(table, "").unwrap()));
            }
            false
        };
        self.store.open(read).unwrap();
        out
    }
}

fn lent<'a>(headers: &'a [(&'static str, String)]) -> Vec<(&'a str, &'a str)> {
    headers.iter().map(|(n, v)| (*n, v.as_str())).collect()
}

fn refused<T: std::fmt::Debug>(said: Result<T, String>) {
    refused_as(said, "ATTACHMENT_REFUSED");
}

fn refused_as<T: std::fmt::Debug>(said: Result<T, String>, code: &str) {
    assert_eq!(said.unwrap_err(), code);
}

fn kept(n: usize) -> Said {
    Ok(Map::from_iter([("kept".into(), n.into())]))
}

fn list(ids: &[&str]) -> Result<Vec<String>, String> {
    Ok(ids.iter().map(|i| (*i).to_owned()).collect())
}

pub fn h1_calls_sent_together_take_one_seat(t: &Trial) {
    let key = t.host.invite(&["board"], T0 + 9, 1, false).unwrap().key;
    let four: Vec<_> = thread::scope(|scope| {
        let all: Vec<_> = (0..4).map(|_| scope.spawn(|| t.attach(&key))).collect();
        all.into_iter().map(|one| one.join().unwrap()).collect()
    });
    assert_eq!(four.iter().filter(|s| s.is_ok()).count(), 1);
    for said in four.into_iter().filter(Result::is_err) {
        assert_eq!(said.err().unwrap(), "SESSION_FULL");
    }
}

pub fn h2_a_seat_comes_back_once(t: &Trial) {
    let (key, _, seat) = t.seated();
    refused_as(t.attach(&key).map(|_| ()), "SESSION_FULL");
    assert_eq!(t.detach(&key, &seat).unwrap()["detached"], true);
    refused(t.detach(&key, &seat));
    t.attach(&key).unwrap();
    refused_as(t.attach(&key).map(|_| ()), "SESSION_FULL");
}

pub fn h4_a_seat_nobody_used_is_freed_early(t: &Trial) {
    let (key, _, unused) = t.seated();
    t.at(T0 + 60);
    let used = t.attach(&key).unwrap();
    refused(t.ids(&unused, "ad_hoc", None));
    t.ids(&used, "ad_hoc", None).unwrap();
    t.at(T0 + 660);
    refused_as(t.attach(&key).map(|_| ()), "SESSION_FULL");
}

pub fn h5_reading_does_not_erase_and_coming_back_does(t: &Trial) {
    let (_, _, seat) = t.seated();
    t.say(1);
    t.say(2);
    let cursor = t.page(&seat, "ad_hoc", None).unwrap().cursor;
    assert_eq!(t.ids(&seat, "ad_hoc", None), list(&["m-1", "m-2"]));
    t.say(3);
    for _ in 0..2 {
        assert_eq!(t.ids(&seat, "ad_hoc", Some(&cursor)), list(&["m-3"]));
    }
    assert_eq!(t.ids(&seat, "ad_hoc", None), list(&["m-3"]));
}

pub fn an_empty_page_gives_a_cursor_that_misses_nothing(t: &Trial) {
    let (_, _, seat) = t.seated();
    let none = t.page(&seat, "ad_hoc", None).unwrap();
    assert!(none.messages.is_empty());
    t.say(1);
    assert_eq!(t.ids(&seat, "ad_hoc", Some(&none.cursor)), list(&["m-1"]));
}

/// The trial keeps a message a hundred seconds.
pub fn what_the_window_no_longer_keeps_is_said(t: &Trial) {
    let (_, _, seat) = t.seated();
    let cursor = t.page(&seat, "ad_hoc", None).unwrap().cursor;
    t.say(1);
    t.at(T0 + 100);
    t.say(2);
    refused_as(t.ids(&seat, "ad_hoc", Some(&cursor)), "READ_LAPSED");
    assert_eq!(t.ids(&seat, "ad_hoc", None), list(&["m-2"]));
}

pub fn a_cursor_is_of_no_use_to_another_ticket(t: &Trial) {
    let (_, _, one) = t.seated();
    let (_, _, other) = t.seated();
    t.say(1);
    let cursor = t.page(&one, "ad_hoc", None).unwrap().cursor;
    refused_as(t.ids(&other, "ad_hoc", Some(&cursor)), "READ_LAPSED");
}

pub fn h7_a_space_covers_its_levels_and_not_its_look_alikes(t: &Trial) {
    assert!(covers("board.wall", "board.wall") && covers("board.wall", "board.wall:d-1"));
    assert!(!covers("board.wall", "board.wallpaper") && !covers("board.wall", "board"));
    let (_, _, seat) = t.seated();
    t.host.publish(&statement(1, "boards")).unwrap();
    t.host.publish(&statement(2, "board:d-1")).unwrap();
    assert_eq!(t.ids(&seat, "ad_hoc", None), list(&["m-2"]));
    let key = t.host.invite(&["board"], T0 + 9, 1, false).unwrap().key;
    refused(t.attach_to(&key, "elsewhere").map(|_| ()));
}

pub fn h8_a_failed_record_leaves_the_question_open(t: &Trial) {
    let (_, who, seat) = t.seated();
    t.question(&who, 1);
    t.ids(&seat, "ab_ante", None).unwrap();
    let before = t.everything();
    t.desk.publishing.store(true, SeqCst); // what it published before it failed goes too
    for fails in [&t.desk.refusing, &t.desk.panicking] {
        fails.store(true, SeqCst);
        refused_as(t.reply(&seat), "UNAVAILABLE");
        assert_eq!(t.everything(), before, "all or nothing: not even the call");
        fails.store(false, SeqCst);
    }
    t.desk.publishing.store(false, SeqCst);
    assert_eq!(t.ids(&seat, "ab_ante", None), list(&["q-1"]));
    assert_eq!(t.reply(&seat), kept(1));
    assert_eq!(t.ids(&seat, "ab_ante", None), list(&[]));
}

pub fn another_token_does_not_answer(t: &Trial) {
    let (_, who, seat) = t.seated();
    t.question(&who, 1);
    for answer in ["another", "tokeN"] {
        let answer = answer.into();
        refused(t.reply_with(&seat, Reply { answer, ..yes() }));
    }
    assert!(t.recorded().is_empty());
}

pub fn h9_the_same_reply_again_and_after_coming_back(t: &Trial) {
    let (key, who, seat) = t.seated();
    t.question(&who, 1);
    assert_eq!(t.reply(&seat), kept(1));
    assert_eq!(t.reply(&seat), kept(1));
    t.detach(&key, &seat).unwrap();
    let again = t.attach(&key).unwrap();
    assert_eq!(t.reply(&again), kept(1));
    let expected = Some("no".into());
    refused(t.reply_with(&again, Reply { expected, ..yes() }));
    let id = "r-2".into();
    refused(t.reply_with(&again, Reply { id, ..yes() }));
    assert_eq!(t.recorded().len(), 1);
}

pub fn h9_replies_sent_together_are_recorded_once(t: &Trial) {
    let (_, who, seat) = t.seated();
    t.question(&who, 1);
    thread::scope(|scope| {
        for _ in 0..3 {
            scope.spawn(|| assert_eq!(t.reply(&seat), kept(1)));
        }
    });
    assert_eq!(t.recorded().len(), 1);
}

pub fn h10_cancelling_decides_nothing_and_leaves_room_to_answer(t: &Trial) {
    let (_, who, seat) = t.seated();
    t.question(&who, 1);
    for n in 0..3 {
        let cancel = Reply {
            id: format!("c-{n}"),
            outcome: Outcome::Cancel,
            expected: None,
            ..yes()
        };
        t.reply_with(&seat, cancel).unwrap();
    }
    assert_eq!(t.ids(&seat, "ab_ante", None), list(&["q-1"]));
    assert_eq!(t.reply(&seat), kept(4));
}

pub fn a_body_beyond_the_bound_is_refused_before_it_is_read(t: &Trial) {
    let (key, _, seat) = t.seated();
    // Good but for its length: one space more than the bound.
    let ticket = seat.attachment.split_once('/').unwrap().1;
    let raw = json!({ "ticket": ticket }).to_string();
    let long = format!("{raw}{}", " ".repeat(32_001 - raw.len()));
    refused(t.post("key/detach", &[("x-ab-ante-key", &key)], &long));
    let fits = &long[..32_000];
    t.post("key/detach", &[("x-ab-ante-key", &key)], fits)
        .unwrap();
}

pub fn recording_may_publish_while_a_read_is_held(t: &Trial) {
    let (_, who, seat) = t.seated();
    t.question(&who, 1);
    let mut held = t.hold(&seat, "ad_hoc", None);
    assert_eq!(held.next().unwrap(), ": \n");
    t.desk.publishing.store(true, SeqCst);
    let since = Instant::now();
    thread::scope(|scope| {
        let next = scope.spawn(move || held.next().unwrap());
        thread::sleep(Duration::from_millis(50));
        t.reply(&seat).unwrap();
        assert!(next.join().unwrap().contains("m-9"));
    });
    assert!(since.elapsed() < Duration::from_secs(10), "heard at once");
}

pub fn h11_the_provenance_reaches_the_record(t: &Trial) {
    let (_, who, seat) = t.seated();
    t.question(&who, 1);
    t.reply(&seat).unwrap();
    assert_eq!(t.recorded(), [(who, Message::Reply(yes()))]);
}

pub fn the_token_is_the_question_s_and_any_ticket_of_the_participant_answers(t: &Trial) {
    let invited = t.host.invite(&["board"], T0 + 9_000, 2, false).unwrap();
    t.attach(&invited.key).unwrap();
    t.question(&invited.participant, 1);
    t.reply(&t.attach(&invited.key).unwrap()).unwrap();
    let (_, _, stranger) = t.seated();
    let id = "r-9".into();
    refused(t.reply_with(&stranger, Reply { id, ..yes() }));
}

pub fn h12_a_captured_call_does_not_pass_twice(t: &Trial) {
    let (_, _, seat) = t.seated();
    let raw = r#"{"half":"ad_hoc","cursor":null}"#;
    let call = t.signed(&seat, raw);
    t.post("read", &lent(&call), raw).unwrap();
    for later in [0, 299] {
        t.at(T0 + later);
        refused(t.post("read", &lent(&call), raw));
    }
}

pub fn a_call_signed_by_another_ticket_or_changed_on_the_way_is_refused(t: &Trial) {
    let (_, _, seat) = t.seated();
    let (_, _, other) = t.seated();
    let mixed = Seat {
        attachment: other.attachment,
        secret: seat.secret.clone(),
    };
    refused(t.ids(&mixed, "ad_hoc", None));
    let call = t.signed(&seat, r#"{"half":"ad_hoc","cursor":null}"#);
    refused(t.post("read", &lent(&call), r#"{"half":"ab_ante","cursor":null}"#));
}

pub fn h13_h14_rights_are_read_when_it_leaves_and_silence_is_a_no(t: &Trial) {
    let (_, who, seat) = t.seated();
    t.say(1);
    t.question(&who, 1);
    t.desk.may.store(1, SeqCst);
    assert_eq!(t.ids(&seat, "ad_hoc", None), list(&[]));
    refused(t.reply(&seat));
    for silent in [2, 3] {
        t.desk.may.store(silent, SeqCst);
        refused_as(t.ids(&seat, "ad_hoc", None), "UNAVAILABLE");
    }
    t.desk.may.store(0, SeqCst);
    assert_eq!(t.ids(&seat, "ad_hoc", None), list(&["m-1"]));
}

pub fn a_question_waits_for_whoever_is_not_there_yet_and_lapses(t: &Trial) {
    let invited = t.host.invite(&["board"], T0 + 9_000, 1, false).unwrap();
    t.question(&invited.participant, 1);
    let seat = t.attach(&invited.key).unwrap();
    let cursor = t.page(&seat, "ab_ante", None).unwrap().cursor;
    t.ids(&seat, "ab_ante", Some(&cursor)).unwrap();
    assert_eq!(
        t.ids(&seat, "ab_ante", None),
        list(&["q-1"]),
        "read, and still to be answered"
    );
    t.at(T0 + 5_000);
    assert_eq!(t.ids(&seat, "ab_ante", None), list(&[]));
    refused(t.reply(&seat));
}

pub fn an_invitation_for_many_keeps_each_apart(t: &Trial) {
    let key = t.host.invite(&["board"], T0 + 9_000, 2, true).unwrap().key;
    let seats = [t.attach(&key).unwrap(), t.attach(&key).unwrap()];
    let who = t.host.participants().unwrap();
    t.question(&who[0], 1);
    let notice = Notice {
        id: "n-1".into(),
        space: "board".into(),
        fingerprint: "f".into(),
    };
    t.host.publish(&Message::Notice(notice)).unwrap();
    let mut got = seats.map(|s| t.ids(&s, "ab_ante", None).unwrap());
    got.sort_by_key(Vec::len);
    assert_eq!(got, [vec!["n-1"], vec!["q-1", "n-1"]]);
    t.host.revoke(&who[1]).unwrap();
    assert_eq!(t.host.participants().unwrap(), who[..1]);
}

pub fn the_end_is_told_to_the_genuine_key_and_everything_goes(t: &Trial) {
    let (key, who, seat) = t.seated();
    t.say(1);
    t.question(&who, 1);
    t.reply(&seat).unwrap();
    t.at(T0 + 9_000);
    refused_as(t.attach(&key).map(|_| ()), "INVITATION_ENDED");
    refused(t.attach("room/dk_nobody").map(|_| ()));
    refused(t.ids(&seat, "ad_hoc", None));
    t.host.sweep().unwrap();
    t.at(T0 + 9_000 + 86_400);
    t.host.sweep().unwrap();
    for (table, rows) in t.everything() {
        assert!(rows.is_empty(), "{table}");
    }
}

pub fn a210_no_key_ticket_or_identifier_is_kept(t: &Trial) {
    let (key, who, seat) = t.seated();
    t.question(&who, 1);
    t.reply(&seat).unwrap();
    for (table, rows) in t.everything() {
        if ["queues", "questions"].contains(&table.as_str()) {
            continue;
        }
        let rows = format!("{rows:?}");
        for said in [key.as_str(), &seat.attachment, "r-1", "q-1"] {
            assert!(!rows.contains(said), "{table} keeps {said}");
        }
    }
}

pub fn asks_and_observations_are_recorded_once(t: &Trial) {
    let (_, _, seat) = t.seated();
    let ask = |id: &str, space: &str| Ask {
        id: id.into(),
        space: space.into(),
        request: "raised_hand".into(),
        codes: Default::default(),
        sentence: None,
        thread: Thread::default(),
    };
    let asked = Message::Ask(ask("a-1", "board")).to_wire().unwrap();
    let observed = Observation {
        id: "o-1".into(),
        space: "board".into(),
        codes: [("level".to_owned(), "3".to_owned())].into(),
        provenance: Origin::Generated,
        thread: Thread::default(),
    };
    let observed = Message::Observation(observed).to_wire().unwrap();
    for _ in 0..2 {
        t.call(&seat, "ask", &asked).unwrap();
        t.call(&seat, "observations", &observed).unwrap();
    }
    refused(t.call(&seat, "ask", &observed));
    let ids: Vec<String> = t
        .recorded()
        .iter()
        .map(|(_, m)| m.id().to_owned())
        .collect();
    assert_eq!(ids, ["a-1", "o-1"]);
    let elsewhere = Message::Ask(ask("a-2", "else")).to_wire().unwrap();
    refused(t.call(&seat, "ask", &elsewhere));
}

pub fn an_unknown_path_is_refused(t: &Trial) {
    let (_, _, seat) = t.seated();
    for path in ["", "/", "key", "READ", "read/"] {
        refused(t.call(&seat, path, r#"{"half":"ad_hoc","cursor":null}"#));
    }
}

pub fn no_body_stops_the_host_and_none_changes_what_it_keeps(t: &Trial) {
    let (key, _, seat) = t.seated();
    let known = t.everything();
    let (deep, attach) = (
        "[".repeat(20_000),
        r#"{"platform":"webhook","endpoint":null,"spaces":["board.\ud800"],"ab_ante":"pull","ad_hoc":"pull"}"#,
    );
    let hostile = [
        r#"{"ticket":{"toString":null,"valueOf":null}}"#,
        r#"{"ticket":[]}"#,
        r#"{"ticket":{}}"#,
        r#"{"ticket":"\ud800"}"#,
        r#"{"half":{"toString":null},"cursor":null}"#,
        r#"{"half":"ad_hoc","cursor":[]}"#,
        r#"{"half":[]}"#,
        "null",
        "[]",
        "",
        "{",
        &deep,
        attach,
    ];
    for raw in hostile {
        let mut signed = t.signed(&seat, raw).to_vec();
        signed.push(("x-ab-ante-key", key.clone()));
        for headers in [vec![], lent(&signed)] {
            for path in [
                "key/attach",
                "key/detach",
                "read",
                "reply",
                "ask",
                "observations",
            ] {
                refused(t.post(path, &headers, raw));
            }
            assert_eq!(t.host.hold(&headers, raw).err().unwrap().0, 400);
        }
    }
    assert_eq!(t.everything(), known);
}

pub fn what_another_language_could_not_read_is_never_kept(t: &Trial) {
    for (until, seats) in [(1 << 53, 1), (T0 + 9, 1 << 53)] {
        let refused = t.host.invite(&["board"], until, seats, false).err();
        assert_eq!(refused, Some(HostRefusal::Invitation));
    }
    let (_, who, seat) = t.seated();
    t.question(&who, 1);
    let nested = |levels| (1..levels).fold(json!({}), |inside, _| json!({ "in": inside }));
    let most = (1_u64 << 53) - 1;
    let too_much = [
        json!({"a": [most + 1]}),
        json!({"a": -(1_i64 << 53)}),
        json!({"a": u64::MAX}),
        json!({"a": 1e300}),
        nested(33),
    ];
    for answer in too_much {
        *t.desk.answer.lock().unwrap() = Some(answer);
        refused_as(t.reply(&seat), "UNAVAILABLE");
    }
    let good = json!({"a": [most, 0.5, "\u{1f600}"], "in": nested(31)});
    *t.desk.answer.lock().unwrap() = Some(good.clone());
    assert_eq!(Value::Object(t.reply(&seat).unwrap()), good);
}

pub fn h6_a_held_read_picks_up_and_ends_with_its_ticket(t: &Trial) {
    let (key, _, seat) = t.seated();
    t.say(1);
    t.say(2);
    let first = t.hold(&seat, "ad_hoc", None).next().unwrap();
    assert!(first.contains("m-1"));
    let cursor = first.lines().next().unwrap().strip_prefix("id: ").unwrap();
    assert!(t
        .hold(&seat, "ad_hoc", Some(cursor))
        .next()
        .unwrap()
        .contains("m-2"));

    // The event is signed as its push would be.
    let data = first
        .lines()
        .find_map(|l| l.strip_prefix("data: "))
        .unwrap();
    let data: Value = serde_json::from_str(data).unwrap();
    let said = |name: &str| data[name].as_str().unwrap();
    let (id, time) = (said("webhook-id"), said("webhook-timestamp"));
    let signature = said("webhook-signature");
    verify(
        &seat.secret,
        id,
        time,
        signature,
        said("body"),
        t.now(),
        TOLERANCE_S,
    )
    .unwrap();

    let mut old = t.hold(&seat, "ad_hoc", None);
    let mut new = t.hold(&seat, "ad_hoc", None);
    assert_eq!(old.next(), None, "another one took its place");
    drop(old);
    assert!(
        new.next().unwrap().contains("m-1"),
        "and its end does not take it back"
    );
    t.detach(&key, &seat).unwrap();
    assert_eq!(new.next(), None);
}

pub fn a_store_keeps_everything_or_nothing(t: &Trial) {
    let write = |keep: bool| {
        let work = &mut |kept: &mut dyn Kept| {
            kept.put("seen", "a/1", &json!({"n": "é"})).unwrap();
            kept.put("seen", "a/2", &json!(2)).unwrap();
            kept.put("seen", "b/1", &json!(3)).unwrap();
            kept.put("received", "a/1", &json!(4)).unwrap();
            kept.erase("seen", "a/2").unwrap();
            kept.erase("seen", "nobody").unwrap();
            assert_eq!(kept.get("seen", "a/2").unwrap(), None);
            keep
        };
        t.store.open(work).unwrap();
    };
    write(false);
    assert!(t.everything().iter().all(|(_, rows)| rows.is_empty()));
    write(true);
    let look = &mut |kept: &mut dyn Kept| {
        assert_eq!(kept.get("seen", "a/1").unwrap(), Some(json!({"n": "é"})));
        let mine = vec![("a/1".to_owned(), json!({"n": "é"}))];
        assert_eq!(kept.all("seen", "a/").unwrap(), mine);
        assert_eq!(kept.all("seen", "").unwrap().len(), 2);
        false
    };
    t.store.open(look).unwrap();
}

/// Called from inside `record`, the host itself would wait for itself: it refuses.
pub fn the_host_called_from_inside_its_own_transaction_refuses(store: Arc<dyn Store>) {
    struct Loops(
        Arc<Mutex<Option<Arc<Host>>>>,
        Arc<Mutex<Option<HostRefusal>>>,
    );
    impl Application for Loops {
        fn allowed(&self, _: &str, _: &Message) -> Result<bool, Unavailable> {
            let host = self.0.lock().unwrap().clone().unwrap();
            *self.1.lock().unwrap() = host.publish(&statement(1, "board")).err();
            Ok(true)
        }
        fn record(
            &self,
            _: &mut Room<'_>,
            _: &str,
            _: &Message,
            _: Option<&SolicitationMsg>,
        ) -> Result<Map<String, Value>, Unavailable> {
            Err(Unavailable)
        }
    }
    let (place, said) = (Arc::new(Mutex::new(None)), Arc::new(Mutex::new(None)));
    let application = Loops(Arc::clone(&place), Arc::clone(&said));
    let settings = Settings {
        observations: true,
        clock: Box::new(|| T0),
        ..Settings::default()
    };
    let host = Arc::new(Host::new(
        Shared(Arc::clone(&store)),
        application,
        "room",
        settings,
    ));
    *place.lock().unwrap() = Some(Arc::clone(&host));
    let by_hand = Trial::new(store); // over the same store, for its calls
    let key = host.invite(&["board"], T0 + 9, 1, false).unwrap().key;
    let seat = by_hand.attach(&key).unwrap();
    host.publish(&statement(1, "board")).unwrap();
    let raw = r#"{"half":"ad_hoc","cursor":null}"#;
    assert_eq!(
        host.handle("read", &lent(&by_hand.signed(&seat, raw)), raw)
            .0,
        200
    );
    assert_eq!(*said.lock().unwrap(), Some(HostRefusal::Unavailable));
    *place.lock().unwrap() = None;
}

pub fn answering_for_long_refuses_nobody_and_keeps_a_bounded_memory(t: &Trial) {
    let (_, who, seat) = t.seated();
    let answer_to = |n: u32| {
        let reply = Reply {
            id: format!("r-{n}"),
            solicitation: format!("q-{n}"),
            ..yes()
        };
        t.reply_with(&seat, reply)
    };
    for n in 1..=260 {
        t.question(&who, n);
        assert_eq!(answer_to(n), kept(n as usize));
    }
    assert_eq!(answer_to(260), kept(260));
    refused(answer_to(1)); // forgotten, and its question is closed: never twice
    let received = t.everything().into_iter().find(|(t, _)| t == "received");
    assert_eq!((t.recorded().len(), received.unwrap().1.len()), (260, 256));
}

/// One trial a rule, over the stores of the file that calls it: `new_store()` gives one.
#[macro_export]
macro_rules! every_rule {
    () => {
        every_rule! {
            h1_calls_sent_together_take_one_seat
            h2_a_seat_comes_back_once
            h4_a_seat_nobody_used_is_freed_early
            h5_reading_does_not_erase_and_coming_back_does
            h6_a_held_read_picks_up_and_ends_with_its_ticket
            h7_a_space_covers_its_levels_and_not_its_look_alikes
            h8_a_failed_record_leaves_the_question_open
            h9_the_same_reply_again_and_after_coming_back
            h9_replies_sent_together_are_recorded_once
            h10_cancelling_decides_nothing_and_leaves_room_to_answer
            h11_the_provenance_reaches_the_record
            h12_a_captured_call_does_not_pass_twice
            h13_h14_rights_are_read_when_it_leaves_and_silence_is_a_no
            a210_no_key_ticket_or_identifier_is_kept
            a_body_beyond_the_bound_is_refused_before_it_is_read
            a_call_signed_by_another_ticket_or_changed_on_the_way_is_refused
            a_cursor_is_of_no_use_to_another_ticket
            a_store_keeps_everything_or_nothing
            a_question_waits_for_whoever_is_not_there_yet_and_lapses
            an_empty_page_gives_a_cursor_that_misses_nothing
            an_invitation_for_many_keeps_each_apart
            an_unknown_path_is_refused
            no_body_stops_the_host_and_none_changes_what_it_keeps
            what_another_language_could_not_read_is_never_kept
            another_token_does_not_answer
            asks_and_observations_are_recorded_once
            recording_may_publish_while_a_read_is_held
            the_end_is_told_to_the_genuine_key_and_everything_goes
            the_token_is_the_question_s_and_any_ticket_of_the_participant_answers
            answering_for_long_refuses_nobody_and_keeps_a_bounded_memory
        }

        #[test]
        fn what_the_window_no_longer_keeps_is_said() {
            rules::what_the_window_no_longer_keeps_is_said(&rules::Trial::keeping(new_store(), 100));
        }

        #[test]
        fn the_host_called_from_inside_its_own_transaction_refuses() {
            rules::the_host_called_from_inside_its_own_transaction_refuses(new_store());
        }
    };
    ($($rule:ident)+) => {
        $(#[test]
        fn $rule() {
            rules::$rule(&rules::Trial::new(new_store()));
        })+
    };
}
