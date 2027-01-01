//! The participant against a consumer that verifies like one: what `packages/http/python/tests` tries, in Rust.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use ad_hoc_ab_ante_http::client::*;
use ad_hoc_ab_ante_http::{
    held_event, secret_from_text, sign, verify, Half, HttpRefusal, Message, Origin, Outcome, Reply,
    SolicitationMsg, TOLERANCE_S,
};
use serde_json::json;

const BASE: &str = "https://consumer.example/base";
const NOW: u64 = 1_700_000_000;

/// A line of the conformity file. The secret is the vector's own, never written here (A31).
fn vector(key: &str) -> String {
    let all = include_str!("../../../conformity/http-vectors.txt");
    let line = all
        .lines()
        .find_map(|l| l.strip_prefix(key)?.strip_prefix('='));
    line.expect(key).to_string()
}
fn secret() -> String {
    vector("sig.secret")
}
fn attachment() -> Attachment {
    Attachment::new(BASE, "cab/tk-1", &secret())
}
fn codes(all: &[(&str, &str)]) -> BTreeMap<String, String> {
    all.iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

struct Seen {
    url: String,
    headers: BTreeMap<String, String>,
    body: String,
}
type Log = RefCell<Vec<Seen>>;

type Called = Result<(u16, String), Failure>;

/// A consumer that admits a key by its header, and verifies every signed call.
fn consumer(seen: &Log) -> impl FnMut(&str, &[(&str, &str)], &str) -> Called + '_ {
    |url, headers, body| {
        let headers = codes(headers);
        let path = url.rsplit("/base/").next().unwrap().to_string();
        let out = if path.starts_with("key/") {
            match (headers["x-ab-ante-key"].as_str(), path.as_str()) {
                ("cab/dk_1", "key/attach") => (
                    200,
                    json!({"ticket": "tk-1", "attachment": "cab/tk-1", "secret": secret(), "observe": "../shadow"}),
                ),
                ("cab/dk_1", _) => (200, json!({"detached": true})),
                _ => (401, json!({"code": "ATTACHMENT_REFUSED"})),
            }
        } else {
            let key = secret_from_text(&secret())?;
            let h = |k: &str| headers[k].as_str();
            verify(
                &key,
                h("webhook-id"),
                h("webhook-timestamp"),
                h("webhook-signature"),
                body,
                NOW,
                TOLERANCE_S,
            )?;
            if body.contains(r#""cursor":"c-0""#) {
                (410, json!({"code": "READ_LAPSED"}))
            } else {
                (
                    200,
                    json!({"ok": true, "page": r#"{"spec":"ad-hoc-ab-ante-http/1","messages":[],"cursor":"c-3"}"#}),
                )
            }
        };
        seen.borrow_mut().push(Seen {
            url: url.to_string(),
            headers,
            body: body.to_string(),
        });
        Ok((out.0, out.1.to_string()))
    }
}
fn wanted() -> Wanted {
    Wanted {
        platform: Platform::N8n,
        endpoint: None,
        spaces: vec!["board.solicitation".to_string()],
        ab_ante: Movement::Pull,
        ad_hoc: Movement::Pull,
    }
}
fn choice(expected: Option<&str>, with: &[(&str, &str)]) -> Choice {
    Choice {
        id: "r-1".to_string(),
        solicitation: "msg-2".to_string(),
        answer: "tok-1".to_string(),
        outcome: Outcome::Accept,
        expected: expected.map(str::to_string),
        codes: codes(with),
    }
}
#[track_caller]
fn answered<T: std::fmt::Debug>(done: Result<T, ClientError>, status: u16, code: &str) {
    match done {
        Err(ClientError::Answered { status: s, code: c }) => {
            assert_eq!((s, c.as_str()), (status, code))
        }
        other => panic!("{other:?}"),
    }
}
#[track_caller]
fn refused<T: std::fmt::Debug>(done: Result<T, ClientError>, why: HttpRefusal) {
    match done {
        Err(ClientError::Refused(said)) => assert_eq!(said, why),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_platform_subscribes_reads_replies_asks_observes_and_unsubscribes() {
    let seen = Log::default();
    let a = attach_by_key(consumer(&seen), BASE, "cab/dk_1", &wanted()).unwrap();
    assert_eq!(
        (a.attachment.as_str(), a.secret() == secret()),
        ("cab/tk-1", true)
    );
    assert!(!format!("{a:?}").contains(&secret()));
    assert_eq!(
        read(consumer(&seen), &a, Half::AbAnte, None, NOW)
            .unwrap()
            .cursor,
        "c-3"
    );
    reply(consumer(&seen), &a, choice(None, &[]), NOW).unwrap();
    reply(
        consumer(&seen),
        &a,
        choice(Some("yes"), &[("reaction", "joy"), ("idea", "i-12")]),
        NOW,
    )
    .unwrap();
    ask(
        consumer(&seen),
        &a,
        "a-1",
        "board.solicitation:x",
        "raised_hand",
        codes(&[("person", "pt-1")]),
        NOW,
    )
    .unwrap();
    observe(
        consumer(&seen),
        &a,
        "o-1",
        "board.effect",
        codes(&[("tool", "create"), ("person", "pt-1")]),
        Origin::Generated,
        NOW,
    )
    .unwrap();
    assert!(detach_by_key(consumer(&seen), &a.base, "cab/dk_1", &a.attachment).unwrap());
    let seen = seen.into_inner();
    let to: Vec<_> = seen
        .iter()
        .map(|s| s.url.trim_start_matches("https://consumer.example/"))
        .collect();
    assert_eq!(
        to,
        [
            "base/key/attach",
            "base/read",
            "base/reply",
            "base/reply",
            "base/ask",
            "shadow",
            "base/key/detach"
        ]
    );
    assert!(seen[1..6]
        .iter()
        .all(|s| s.headers["x-ab-ante-attachment"] == "cab/tk-1"));
    // The bytes of the TypeScript and Python participants.
    assert_eq!(seen[1].body, r#"{"half":"ab_ante","cursor":null}"#);
    assert_eq!(
        seen[2].body,
        r#"{"spec":"ad-hoc-ab-ante-http/1","kind":"reply","id":"r-1","solicitation":"msg-2","answer":"tok-1","outcome":"accept","expected":null,"sentence":null,"provenance":"dictated"}"#
    );
    assert!(seen[3]
        .body
        .contains(r#""expected":"yes","codes":{"idea":"i-12","reaction":"joy"},"sentence":null"#));
    assert!(seen[5]
        .body
        .contains(r#""codes":{"person":"pt-1","tool":"create"}"#));
    assert_eq!(seen[6].body, r#"{"ticket":"tk-1"}"#);
    let ids: std::collections::BTreeSet<_> = seen[1..6]
        .iter()
        .map(|s| &s.headers["webhook-id"])
        .collect();
    assert_eq!(ids.len(), 5);
}

#[test]
fn refusals_come_by_their_names() {
    let seen = Log::default();
    answered(
        attach_by_key(consumer(&seen), BASE, "cab/dk_x", &wanted()),
        401,
        "ATTACHMENT_REFUSED",
    );
    answered(
        read(
            consumer(&seen),
            &attachment(),
            Half::AbAnte,
            Some("c-0"),
            NOW,
        ),
        410,
        "READ_LAPSED",
    );
    let before = seen.borrow().len();
    let none = observe(
        consumer(&seen),
        &attachment(),
        "o",
        "s",
        codes(&[]),
        Origin::Generated,
        NOW,
    );
    answered(none, 0, "NO_OBSERVATION_DOOR");
    let bad = Attachment::new(BASE, "cab/tk-1", "whsec_c2hvcnQ=");
    refused(
        read(consumer(&seen), &bad, Half::AbAnte, None, NOW),
        HttpRefusal::Malformed("secret"),
    );
    assert_eq!(seen.borrow().len(), before);
    for (status, body, code) in [
        (500, "<html>", "refused"),
        (403, r#"{"error":"NO"}"#, "NO"),
        (302, "[]", "refused"),
    ] {
        let post = |_: &str, _: &[(&str, &str)], _: &str| Ok((status, body.to_string()));
        answered(
            read(post, &attachment(), Half::AdHoc, None, NOW),
            status,
            code,
        );
    }
    let nothing = |_: &str, _: &[(&str, &str)], _: &str| Ok((200, "{}".to_string()));
    refused(
        read(nothing, &attachment(), Half::AdHoc, None, NOW),
        HttpRefusal::Malformed("page"),
    );
    refused(
        attach_by_key(nothing, BASE, "k", &wanted()),
        HttpRefusal::Malformed("secret"),
    );
    let cut = |_: &str, _: &[(&str, &str)], _: &str| Err("cut".into());
    let done = read(cut, &attachment(), Half::AdHoc, None, NOW);
    assert!(matches!(done, Err(ClientError::Road(why)) if why.to_string() == "cut"));
}

#[test]
fn a_push_is_received_as_sent_and_a_tampered_one_is_refused() {
    let body = r#"{"spec":"ad-hoc-ab-ante-http/1","kind":"notice","id":"msg-1","space":"board.solicitation:d","fingerprint":"ab"}"#;
    let signature = sign(&secret_from_text(&secret()).unwrap(), "w-1", NOW, body).unwrap();
    let now = NOW.to_string();
    let headers = [
        ("Webhook-Id", "w-1"),
        ("Webhook-Timestamp", &now),
        ("Webhook-Signature", &signature),
    ];
    let (id, message) = receive(headers, body, &secret(), NOW).unwrap();
    assert_eq!((id.as_str(), message.kind()), ("w-1", "notice"));
    refused(
        receive(headers, &body.replace("ab\"", "cd\""), &secret(), NOW),
        HttpRefusal::Unsigned,
    );
    refused(
        receive(headers, body, &secret(), NOW + 301),
        HttpRefusal::Stale,
    );
    assert!(receive([], body, &secret(), NOW).is_err());
}

fn asked() -> SolicitationMsg {
    match Message::from_wire(&vector("wire.solicitation_codes")).unwrap() {
        Message::Solicitation(asked) => asked,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_checked_reply_leaves_only_after_the_local_yes() {
    let asked = asked();
    let deadline = asked.expiry.deadline.raw();
    let good = Reply {
        id: "r".to_string(),
        solicitation: asked.id.clone(),
        answer: asked.answer.clone().unwrap(),
        outcome: Outcome::Accept,
        expected: Some(asked.expected[0].clone()),
        codes: BTreeMap::new(),
        sentence: None,
        provenance: Origin::Generated,
        thread: Default::default(),
    };
    let sent = RefCell::new(Vec::new());
    let post = |url: &str, _: &[(&str, &str)], body: &str| {
        sent.borrow_mut()
            .push((url.to_string(), "cab/tk-1".to_string(), body.to_string()));
        Ok((200, "{}".to_string()))
    };
    let mut shown = None;
    let yes = |url: &str, ticket: &str, body: &str| {
        shown = Some((url.to_string(), ticket.to_string(), body.to_string()));
        true
    };
    checked_reply(post, &attachment(), &asked, &good, yes, || deadline - 1).unwrap();
    assert_eq!(sent.borrow_mut().pop(), shown);
    assert_eq!(
        shown.unwrap().2,
        Message::Reply(good.clone()).to_wire().unwrap()
    );

    let change = |with: fn(&mut Reply)| {
        let mut other = good.clone();
        with(&mut other);
        other
    };
    for wrong in [
        change(|r| r.answer = "other".to_string()),
        change(|r| r.solicitation = "other".to_string()),
        change(|r| r.expected = Some("maybe".to_string())),
        change(|r| r.outcome = Outcome::Decline),
        change(|r| {
            r.codes.insert("extra".to_string(), "one".to_string());
        }),
    ] {
        let never = |_: &str, _: &str, _: &str| -> bool { panic!("it was asked") };
        refused(
            checked_reply(post, &attachment(), &asked, &wrong, never, || 0),
            HttpRefusal::Unexpected,
        );
    }
    let no = checked_reply(post, &attachment(), &asked, &good, |_, _, _| false, || 0);
    refused(no, HttpRefusal::Unexpected);
    for times in [vec![deadline], vec![deadline - 1, deadline]] {
        let mut times = times.into_iter();
        let late = checked_reply(
            post,
            &attachment(),
            &asked,
            &good,
            |_, _, _| true,
            || times.next().unwrap(),
        );
        refused(late, HttpRefusal::Unexpected);
    }
    assert!(sent.borrow().is_empty());
}

// ── The held read

fn held(kind: &str) -> String {
    serde_json::from_str(&vector(&format!("held.{kind}"))).unwrap()
}
fn then() -> u64 {
    vector("sig.timestamp").parse().unwrap()
}

#[test]
fn held_events_read_back_whatever_the_pieces_and_the_line_ends() {
    let kinds = ["notice", "solicitation", "statement"];
    let stream = format!(": \n\n{}", kinds.map(held).join(": \n"));
    for text in [
        stream.clone(),
        stream.replace('\n', "\r\n"),
        stream.replace('\n', "\r"),
    ] {
        for size in [1, 7, text.len()] {
            let mut reader = HeldReader::new(&secret()).unwrap();
            let pieces = text.as_bytes().chunks(size);
            let got: Vec<_> = pieces
                .flat_map(|p| reader.feed(p, then()).unwrap())
                .collect();
            let got: Vec<_> = got
                .iter()
                .map(|h| (h.cursor.as_str(), h.id.clone(), h.message.kind()))
                .collect();
            assert_eq!(got, kinds.map(|k| ("c-41", vector("sig.id"), k)));
        }
    }
}

#[test]
fn a_held_event_is_refused_by_its_name_and_what_waits_is_bounded() {
    let notice = held("notice");
    let nul: String = serde_json::from_str(&vector("refuse.cursor_nul")).unwrap();
    let event = HttpRefusal::Malformed("event");
    for (from, to, late, why) in [
        (
            r#"fingerprint\":\"3f2a9c"#,
            r#"fingerprint\":\"3f2a9d"#,
            0,
            HttpRefusal::Unsigned,
        ),
        ("", "", 301, HttpRefusal::Stale),
        ("event: notice", "event: statement", 0, event),
        (
            "id: c-41",
            &format!("id: {nul}"),
            0,
            HttpRefusal::Malformed("cursor"),
        ),
        ("id: c-41\n", "", 0, HttpRefusal::Malformed("cursor")),
        ("event: notice\n", "event: notice\nretry: 1\n", 0, event),
        (
            "event: notice\n",
            "event: notice\nevent: notice\n",
            0,
            event,
        ),
        (
            r#""body":"#,
            r#""more":"x","body":"#,
            0,
            HttpRefusal::Malformed("data"),
        ),
        (
            r#""webhook-id":"#,
            r#""webhook-ID":"#,
            0,
            HttpRefusal::Malformed("data"),
        ),
    ] {
        assert!(notice.contains(from), "{from}");
        let text = notice.replacen(from, to, 1);
        let mut reader = HeldReader::new(&secret()).unwrap();
        assert_eq!(
            reader.feed(text.as_bytes(), then() + late),
            Err(why),
            "{from}"
        );
    }
    let new = || HeldReader::new(&secret()).unwrap();
    assert_eq!(new().feed(&[0xff, b'\n'], 0), Err(event));
    assert_eq!(new().feed(&vec![b'x'; HELD_PENDING_MAX], 0), Ok(vec![]));
    assert_eq!(new().feed(&vec![b'x'; HELD_PENDING_MAX + 1], 0), Err(event));
    let half = "x".repeat(HELD_PENDING_MAX / 2 + 1);
    let mut reader = new();
    reader
        .feed(format!("data: {half}\n").as_bytes(), 0)
        .unwrap();
    assert_eq!(
        reader.feed(format!("id: {half}\n").as_bytes(), 0),
        Err(event)
    );
}

type Pieces = Box<dyn Iterator<Item = Result<Vec<u8>, Failure>>>;
fn pieces(all: Vec<String>) -> Pieces {
    Box::new(all.into_iter().map(|p| Ok(p.into_bytes())))
}
fn sent(headers: &[(&str, &str)]) -> Option<String> {
    codes(headers).get("last-event-id").cloned()
}

#[test]
fn a_held_read_is_cut_resumed_and_says_what_lapsed() {
    let messages = [
        Message::from_wire(&vector("wire.notice")).unwrap(),
        Message::Solicitation(asked()),
    ];
    let opened = RefCell::new(Vec::new());
    let key = secret_from_text(&secret()).unwrap();
    let open = |url: &str, headers: &[(&str, &str)], body: &str| {
        assert_eq!(
            (url, body),
            (
                "https://consumer.example/base/read",
                r#"{"half":"ab_ante"}"#
            )
        );
        let h = codes(headers);
        assert_eq!(h["accept"], "text/event-stream");
        verify(
            &key,
            &h["webhook-id"],
            &h["webhook-timestamp"],
            &h["webhook-signature"],
            body,
            NOW,
            0,
        )?;
        let last = sent(headers);
        opened.borrow_mut().push(last.clone());
        let from = match last.as_deref() {
            None => 0,
            Some("c-1") => 1,
            Some("c-2") => 2,
            _ => return Ok((410, pieces(vec![r#"{"code":"READ_LAPSED"}"#.to_string()]))),
        };
        let mut all = vec![": \n\n".to_string()];
        if let Some(message) = messages.get(from) {
            let cursor = format!("c-{}", from + 1);
            all.push(held_event(
                &key,
                &format!("w-{from}"),
                NOW,
                message,
                &cursor,
            )?);
        } else {
            return Err("cut".into());
        }
        all.push("id: c-9\nda".to_string()); // a part of an event, dropped with the cut
        Ok((200, pieces(all)))
    };
    let paused = Arc::new(Mutex::new(Vec::new()));
    let pauses = paused.clone();
    let mut held = HeldRead::new(open, &attachment(), Half::AbAnte, Some("c-old"), || NOW)
        .sleep(move |s| pauses.lock().unwrap().push(s.as_secs()));
    let mut got = Vec::new();
    for one in held.by_ref() {
        got.push(match one {
            Ok(Held::Lapsed) => "lapsed".to_string(),
            Ok(Held::Message(h)) => {
                let HeldMessage {
                    cursor,
                    id,
                    message,
                } = *h;
                format!("{cursor} {id} {}", message.kind())
            }
            Err(why) => why.to_string(),
        });
    }
    assert_eq!(
        got,
        ["lapsed", "c-1 w-0 notice", "c-2 w-1 solicitation", "cut"]
    );
    assert_eq!(held.cursor(), Some("c-2"));
    assert!(held.next().is_none());
    assert_eq!(
        *opened.borrow(),
        [
            Some("c-old".to_string()),
            None,
            Some("c-1".to_string()),
            Some("c-2".to_string())
        ]
    );
    assert_eq!(*paused.lock().unwrap(), [1]);
}

#[test]
fn openings_that_give_nothing_are_paused_longer_each_time() {
    let longer = [&HELD_PAUSES_S[..], &[30, 30]].concat();
    assert_eq!(longer, [1, 2, 4, 8, 16, 30, 30, 30]);
    for (life, pauses) in [(0, longer), (HELD_QUIET_S, vec![])] {
        let count = RefCell::new(0);
        let open = |_: &str, _: &[(&str, &str)], _: &str| {
            *count.borrow_mut() += 1;
            if *count.borrow() == 9 {
                return Err("enough".into());
            }
            Ok((200, pieces(vec![": \n\n".to_string()])))
        };
        // Each opening lives `life` seconds: the hour moves at its second look.
        let looks = RefCell::new(0);
        let clock = || {
            *looks.borrow_mut() += 1;
            then() + if *looks.borrow() % 4 == 1 { 0 } else { life }
        };
        let paused = Arc::new(Mutex::new(Vec::new()));
        let log = paused.clone();
        let read = HeldRead::new(open, &attachment(), Half::AbAnte, None, clock)
            .sleep(move |s| log.lock().unwrap().push(s.as_secs()));
        assert_eq!(read.count(), 1);
        assert_eq!(*paused.lock().unwrap(), pauses);
    }
}

#[test]
fn a_held_read_stops_renews_itself_and_refuses_by_name() {
    // A second 410 with no cursor sent ends it by its name.
    let gone = |_: &str, _: &[(&str, &str)], _: &str| Ok((410, pieces(vec![])));
    let mut read =
        HeldRead::new(gone, &attachment(), Half::AbAnte, Some("c-old"), then).sleep(|_| ());
    assert!(matches!(read.next(), Some(Ok(Held::Lapsed))));
    answered(read.next().unwrap(), 410, "READ_LAPSED");
    assert!(read.next().is_none());

    // A refusal's body is read up to the bound, and no further.
    let pulled = Arc::new(Mutex::new(0));
    let open = |_: &str, _: &[(&str, &str)], _: &str| {
        let pulled = pulled.clone();
        let endless = std::iter::repeat_with(move || {
            *pulled.lock().unwrap() += 4096;
            Ok(vec![b'y'; 4096])
        });
        Ok((500, Box::new(endless) as Pieces))
    };
    answered(
        HeldRead::new(open, &attachment(), Half::AbAnte, None, then)
            .next()
            .unwrap(),
        500,
        "refused",
    );
    assert!(*pulled.lock().unwrap() <= HELD_PENDING_MAX + 4096);

    // An event of the other half ends it, after those that came before.
    let open = |_: &str, _: &[(&str, &str)], _: &str| {
        Ok((200, pieces(vec![held("notice") + &held("statement")])))
    };
    let mut read = HeldRead::new(open, &attachment(), Half::AbAnte, None, then);
    assert!(matches!(read.next(), Some(Ok(Held::Message(_)))));
    refused(read.next().unwrap(), HttpRefusal::Malformed("half"));

    // Its life over, it opens again at once, signed anew; `stop` ends it between two pieces.
    let opened = Arc::new(Mutex::new(0));
    let (count, seen) = (opened.clone(), opened.clone());
    let open = move |_: &str, _: &[(&str, &str)], _: &str| {
        *count.lock().unwrap() += 1;
        Ok((
            200,
            Box::new(std::iter::repeat_with(|| Ok(b": \n\n".to_vec()))) as Pieces,
        ))
    };
    let hour = RefCell::new(then());
    let clock = || {
        *hour.borrow_mut() += 10;
        *hour.borrow()
    };
    let read = HeldRead::new(open, &attachment(), Half::AbAnte, None, clock)
        .max_s(100)
        .stop(move || *seen.lock().unwrap() == 3)
        .sleep(|_| panic!("it paused"));
    assert_eq!(read.count(), 0);
    assert_eq!(*opened.lock().unwrap(), 3);
}

#[test]
fn an_answer_without_end_and_a_redirection_are_refused() {
    let a = attachment();
    let long = |_: &str, _: &[(&str, &str)], _: &str| Ok((200, "x".repeat(ANSWER_MAX + 1)));
    refused(
        read(long, &a, Half::AdHoc, None, NOW),
        HttpRefusal::Malformed("size"),
    );
    for status in [301, 302, 303, 307, 308] {
        let count = RefCell::new(0);
        let post = |_: &str, _: &[(&str, &str)], _: &str| {
            *count.borrow_mut() += 1;
            Ok((status, String::new()))
        };
        answered(read(post, &a, Half::AdHoc, None, NOW), status, "refused");
        assert_eq!(*count.borrow(), 1);
        let open = |_: &str, _: &[(&str, &str)], _: &str| Ok((status, pieces(vec![])));
        let mut held = HeldRead::new(open, &a, Half::AbAnte, None, then);
        answered(held.next().unwrap(), status, "refused");
        assert!(held.next().is_none());
    }
}

#[test]
fn the_secret_is_said_nowhere() {
    let a = attachment();
    let bytes = secret_from_text(&secret()).unwrap();
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    let forms = [
        secret()["whsec_".len()..].to_string(),
        hex,
        format!("{bytes:?}"),
    ];
    let nothing = |_: &str, _: &[(&str, &str)], _: &str| Ok((200, "{}".to_string()));
    let cut = |_: &str, _: &[(&str, &str)], _: &str| Err("cut".into());
    let open = |_: &str, _: &[(&str, &str)], _: &str| Ok((500, pieces(vec![])));
    let mut said = vec![
        format!("{a:?}"),
        format!("{:?}", HeldReader::new(a.secret()).unwrap()),
    ];
    said.push(format!(
        "{:?}",
        HeldRead::new(open, &a, Half::AbAnte, None, then)
    ));
    // Its last sign changed: refused as a secret, and not repeated.
    let bad = Attachment::new(BASE, "cab/tk-1", &format!("{}!", secret()));
    for why in [
        read(nothing, &a, Half::AdHoc, None, NOW).unwrap_err(),
        read(cut, &a, Half::AdHoc, None, NOW).unwrap_err(),
        read(nothing, &bad, Half::AdHoc, None, NOW).unwrap_err(),
        receive([], "", &format!("{}!", secret()), NOW).unwrap_err(),
        HeldRead::new(open, &a, Half::AbAnte, None, then)
            .next()
            .unwrap()
            .unwrap_err(),
        HeldRead::new(open, &bad, Half::AbAnte, None, then)
            .next()
            .unwrap()
            .unwrap_err(),
        observe(nothing, &a, "o", "s", codes(&[]), Origin::Generated, NOW).unwrap_err(),
    ] {
        said.extend([why.to_string(), format!("{why:?}")]);
    }
    for text in said {
        assert!(
            forms.iter().all(|form| !text.contains(form.as_str())),
            "{text}"
        );
    }
}

/// Refused for its address, whatever the call would have given.
fn in_clear<T>(said: Result<T, ClientError>, what: &str) {
    let why = said.err().unwrap_or_else(|| panic!("{what} passed"));
    let address = HttpRefusal::Malformed("address");
    assert!(
        matches!(why, ClientError::Refused(w) if w == address),
        "{what}"
    );
}

#[test]
fn an_address_passes_or_is_refused_as_the_shared_list_says() {
    let mut counted = [0, 0];
    for line in include_str!("../../../conformity/addresses.txt").lines() {
        let Some((passes, base)) = line.split_once('\t') else {
            continue;
        };
        // Four numbers joined by dashes are an IPv4 address.
        let host = base.split(['/', ':', '@', '.']).find(|part| {
            part.split('-').count() == 4 && part.split('-').all(|n| n.parse::<u8>().is_ok())
        });
        let dotted = host.map(|host| base.replace(host, &host.replace('-', ".")));
        let base = dotted.as_deref().unwrap_or(base);
        let told = RefCell::new(0);
        let post = |_: &str, _: &[(&str, &str)], _: &str| {
            *told.borrow_mut() += 1;
            Ok((200, r#"{"detached":true}"#.to_string()))
        };
        let said = detach_by_key(post, base, "cab/dk_1", "cab/tk-1");
        if passes == "yes" {
            assert!(said.unwrap(), "{base}");
        } else {
            in_clear(said, base);
        }
        let sent = usize::from(passes == "yes");
        assert_eq!(*told.borrow(), sent, "{base}");
        counted[1 - sent] += 1;
    }
    assert_eq!(counted, [9, 28]);
}

#[test]
fn no_call_leaves_in_clear_and_an_observation_goes_only_where_a_call_may() {
    let told = RefCell::new(Vec::new());
    let post = |url: &str, _: &[(&str, &str)], _: &str| {
        told.borrow_mut().push(url.to_string());
        Ok((200, "{}".to_string()))
    };
    let mut a = Attachment::new("http://consumer.example/base", "cab/tk-1", &secret());
    a.observe = Some("observe".to_string());
    let wanted = Wanted {
        platform: Platform::Webhook,
        endpoint: None,
        spaces: vec![],
        ab_ante: Movement::Pull,
        ad_hoc: Movement::Pull,
    };
    let choice = Choice {
        id: "r".to_string(),
        solicitation: "m".to_string(),
        answer: "t".to_string(),
        outcome: Outcome::Decline,
        expected: None,
        codes: codes(&[]),
    };
    let seen = |a: &Attachment| observe(post, a, "o", "s", codes(&[]), Origin::Generated, NOW);
    in_clear(attach_by_key(post, &a.base, "cab/dk_1", &wanted), "attach");
    in_clear(
        detach_by_key(post, &a.base, "cab/dk_1", &a.attachment),
        "detach",
    );
    in_clear(read(post, &a, Half::AdHoc, None, NOW), "read");
    in_clear(reply(post, &a, choice, NOW), "reply");
    in_clear(
        ask(post, &a, "a", "s", "raised_hand", codes(&[]), NOW),
        "ask",
    );
    in_clear(seen(&a), "observe");
    let open = |url: &str, _: &[(&str, &str)], _: &str| {
        told.borrow_mut().push(url.to_string());
        Ok((200, pieces(vec![])))
    };
    let mut held = HeldRead::new(open, &a, Half::AbAnte, None, then);
    in_clear(held.next().unwrap(), "held");
    assert!(held.next().is_none());

    a.base = BASE.to_string();
    for path in [
        "http://other.example/o",
        "HTTP://other.example/o",
        "http://localhost@other.example/",
        "ftp://other.example/o",
    ] {
        a.observe = Some(path.to_string());
        in_clear(seen(&a), path);
    }
    assert!(told.borrow().is_empty());
    for path in ["../o", "//other.example/o", "http://localhost:8080/o"] {
        a.observe = Some(path.to_string());
        seen(&a).unwrap();
    }
    assert_eq!(
        *told.borrow(),
        [
            "https://consumer.example/o",
            "https://other.example/o",
            "http://localhost:8080/o"
        ]
    );
}
