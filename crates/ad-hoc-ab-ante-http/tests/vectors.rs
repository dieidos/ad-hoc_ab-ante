//! The HTTP binding's cross-implementation vector (A197): `conformity/http-vectors.txt`, written by hand from the
//! golden values below and confronted here (Rust), by `packages/http/node` (TypeScript) and by `packages/http/python`.
//!
//! The first signature is **the Standard Webhooks specification's own example**: if it holds, any library of that
//! standard verifies what this binding signs.

use std::collections::BTreeMap;
use std::net::IpAddr;

use ad_hoc_ab_ante_core::{Actor, Expiry, Lapse, Recipient, RoleName, Timestamp};
use ad_hoc_ab_ante_http::{
    check_expected, destination_allowed, held_event, secret_from_text, sign, verify, Ask, Checked,
    Half, HttpRefusal, Link, Mention, Message, Notice, Observation, Origin, Outcome, Page, Piece,
    Receipt, Reply, Seen, SolicitationMsg, StatementMsg, CURSOR_MAX, EVENT_MAX, MENTIONS_MAX,
    MESSAGE_MAX, NAME_MAX, PAGE_MAX, PIECES_MAX, SENTENCE_MAX, SPEC, TOLERANCE_S,
};
use base64::{engine::general_purpose::STANDARD, Engine as _};

fn vectors() -> BTreeMap<String, String> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../conformity/http-vectors.txt"
    );
    let text = std::fs::read_to_string(path).expect("conformity/http-vectors.txt is readable");
    text.lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| {
            let (k, v) = l.split_once('=').expect("key=value");
            (k.to_string(), v.to_string())
        })
        .collect()
}

fn v(key: &str) -> String {
    vectors()
        .get(key)
        .unwrap_or_else(|| panic!("the vector `{key}` is missing"))
        .clone()
}

fn golden() -> Vec<(&'static str, Message)> {
    let mut codes = BTreeMap::new();
    codes.insert("event".to_string(), "mail_received".to_string());
    codes.insert("count".to_string(), "3".to_string());
    vec![
        (
            "wire.notice",
            Message::Notice(Notice {
                id: "msg-1".into(),
                space: "board.solicitation:d-12".into(),
                fingerprint: "3f2a9c".into(),
            }),
        ),
        (
            "wire.solicitation",
            Message::Solicitation(SolicitationMsg {
                id: "msg-2".into(),
                space: "board.solicitation:d-12".into(),
                recipient: Recipient::Person(Actor("p-7".into())),
                reason: "your_turn".into(),
                expected: vec!["yes".into(), "no".into()],
                codes: Default::default(),
                expiry: Expiry {
                    deadline: Timestamp::from_raw(1_700_000_060),
                    lapse: Lapse::Remind,
                },
                sentence: None,
                answer: Some("tok-1".into()),
                follows: None,
                thread: Default::default(),
            }),
        ),
        (
            "wire.solicitation_role",
            Message::Solicitation(SolicitationMsg {
                id: "msg-3".into(),
                space: "board.solicitation:d-12".into(),
                recipient: Recipient::Role(RoleName("reviewer".into())),
                reason: "classement".into(),
                expected: vec!["a".into(), "b".into(), "c".into()],
                codes: Default::default(),
                expiry: Expiry {
                    deadline: Timestamp::from_raw(1_700_000_120),
                    lapse: Lapse::Escalate,
                },
                sentence: Some("A question waits for whoever knows, before noon.".into()),
                answer: Some("tok-2".into()),
                follows: Some("msg-2".into()),
                thread: Default::default(),
            }),
        ),
        (
            "wire.statement",
            Message::Statement(StatementMsg {
                receipt: None,
                id: "msg-4".into(),
                session_id: "s".into(),
                author: "witness".into(),
                content: "one".into(),
                space: "test.thing".into(),
                thread: Default::default(),
            }),
        ),
        (
            "wire.reply",
            Message::Reply(Reply {
                id: "r-1".into(),
                solicitation: "msg-2".into(),
                answer: "tok-1".into(),
                outcome: Outcome::Accept,
                expected: Some("yes".into()),
                codes: Default::default(),
                sentence: None,
                provenance: Origin::Dictated,
                thread: Default::default(),
            }),
        ),
        (
            "wire.observation",
            Message::Observation(Observation {
                id: "o-1".into(),
                space: "board.effect:d-12:i-3".into(),
                codes,
                provenance: Origin::Generated,
                thread: Default::default(),
            }),
        ),
        (
            "wire.ask",
            Message::Ask(Ask {
                id: "a-1".into(),
                space: "board.solicitation:d-12".into(),
                request: "raised_hand".into(),
                codes: [("person".to_string(), "pt-1".to_string())]
                    .into_iter()
                    .collect(),
                sentence: None,
                thread: Default::default(),
            }),
        ),
    ]
}

#[test]
fn the_standard_webhooks_example_is_signed_and_verified_as_the_standard_says() {
    let secret = secret_from_text(&v("sig.secret")).unwrap();
    let ts: u64 = v("sig.timestamp").parse().unwrap();
    let signature = sign(&secret, &v("sig.id"), ts, &v("sig.body")).unwrap();
    assert_eq!(signature, v("sig.signature"));
    assert_eq!(
        verify(
            &secret,
            &v("sig.id"),
            &v("sig.timestamp"),
            &signature,
            &v("sig.body"),
            ts,
            TOLERANCE_S
        ),
        Ok(())
    );
}

#[test]
fn a_rotated_header_verifies_with_either_signature_and_a_tampered_body_with_none() {
    let secret = secret_from_text(&v("sig.secret")).unwrap();
    let ts: u64 = v("sig.timestamp").parse().unwrap();
    let header = format!("v1,AAAA {}", v("sig.signature"));
    assert_eq!(
        verify(
            &secret,
            &v("sig.id"),
            &v("sig.timestamp"),
            &header,
            &v("sig.body"),
            ts,
            TOLERANCE_S
        ),
        Ok(())
    );
    assert_eq!(
        verify(
            &secret,
            &v("sig.id"),
            &v("sig.timestamp"),
            &header,
            "{}",
            ts,
            TOLERANCE_S
        ),
        Err(HttpRefusal::Unsigned)
    );
}

#[test]
fn a_timestamp_outside_the_tolerance_is_stale_either_way() {
    let secret = secret_from_text(&v("sig.secret")).unwrap();
    let ts: u64 = v("sig.timestamp").parse().unwrap();
    let sig = v("sig.signature");
    for now in [ts + TOLERANCE_S + 1, ts - TOLERANCE_S - 1] {
        assert_eq!(
            verify(
                &secret,
                &v("sig.id"),
                &v("sig.timestamp"),
                &sig,
                &v("sig.body"),
                now,
                TOLERANCE_S
            ),
            Err(HttpRefusal::Stale)
        );
    }
}

#[test]
fn every_kind_has_the_bytes_of_the_file_both_ways() {
    for (key, message) in golden() {
        assert!(
            v(key).starts_with(&format!(r#"{{"spec":"{SPEC}","#)),
            "{key}: carries the spec"
        );
        assert_eq!(message.to_wire(), Ok(v(key)), "{key}: written");
        assert_eq!(Message::from_wire(&v(key)), Ok(message), "{key}: read");
    }
}

#[test]
fn the_halves_and_the_directions_are_those_of_the_spec() {
    let halves: Vec<(Half, bool)> = golden()
        .iter()
        .map(|(_, m)| (m.half(), m.comes_in()))
        .collect();
    assert_eq!(
        halves,
        vec![
            (Half::AbAnte, false),
            (Half::AbAnte, false),
            (Half::AbAnte, false),
            (Half::AdHoc, false),
            (Half::AdHoc, true),
            (Half::AdHoc, true),
            (Half::AdHoc, true),
        ]
    );
}

#[test]
fn a_page_has_the_bytes_of_the_file_both_ways() {
    let page = Page {
        messages: golden().into_iter().take(2).map(|(_, m)| m).collect(),
        cursor: "c-41".into(),
    };
    assert_eq!(page.to_wire(), Ok(v("wire.page")));
    assert_eq!(Page::from_wire(&v("wire.page")), Ok(page));
}

#[test]
fn strict_reading_names_what_is_wrong() {
    let cases = [
        ("refuse.extra_key", HttpRefusal::Malformed("wire keys")),
        ("refuse.other_spec", HttpRefusal::Malformed("spec")),
        ("refuse.unknown_kind", HttpRefusal::Malformed("kind")),
        ("refuse.by_hand", HttpRefusal::Malformed("provenance")),
        ("refuse.ask_generated", HttpRefusal::Malformed("provenance")),
    ];
    for (key, refusal) in cases {
        assert_eq!(Message::from_wire(&v(key)), Err(refusal), "{key}");
    }
}

#[test]
fn a_reply_is_read_against_what_was_expected() {
    let Message::Solicitation(expected) = Message::from_wire(&v("wire.solicitation")).unwrap()
    else {
        panic!("a solicitation")
    };
    let Message::Reply(reply) = Message::from_wire(&v("wire.reply")).unwrap() else {
        panic!("a reply")
    };
    assert_eq!(check_expected(&reply, &expected), Ok(()));
    let mut off = reply.clone();
    off.expected = Some("maybe".into());
    assert_eq!(
        check_expected(&off, &expected),
        Err(HttpRefusal::Unexpected)
    );
    let mut declined = reply.clone();
    declined.outcome = Outcome::Decline;
    assert_eq!(
        check_expected(&declined, &expected),
        Err(HttpRefusal::Unexpected)
    );
    declined.expected = None;
    assert_eq!(check_expected(&declined, &expected), Ok(()));
}

#[test]
fn the_destinations_of_the_file_are_allowed_or_refused_as_it_says() {
    for text in v("dest.refused_text").split(',') {
        assert!(text.replace('-', ".").parse::<IpAddr>().is_err(), "{text}");
    }
    for (key, allowed) in [
        ("dest.allowed", true),
        ("dest.refused", false),
        ("dest.refused_ipv6", false),
    ] {
        for text in v(key).split(',') {
            // An IPv4 address is written with dashes in the vector (A31); `-` reads as `.`.
            let ip: IpAddr = text.replace('-', ".").parse().unwrap();
            assert_eq!(destination_allowed(ip), allowed, "{key}: {text}");
        }
    }
}

#[test]
fn a214_a_reply_with_codes_reads_back_strictly_and_one_without_keeps_the_wire_of_before() {
    // A214 — codes on the wire, keys ascending; absent when empty, so that `wire.reply` does not move.
    let with = Message::from_wire(&v("wire.reply_codes")).expect("a reply with codes reads back");
    assert_eq!(with.to_wire(), Ok(v("wire.reply_codes")));
    match &with {
        Message::Reply(r) => {
            assert_eq!(r.codes.get("idea").map(String::as_str), Some("i-12"));
            assert_eq!(r.codes.len(), 3);
        }
        other => panic!("not a reply: {other:?}"),
    }
    match Message::from_wire(&v("wire.reply")).unwrap() {
        Message::Reply(r) => assert!(r.codes.is_empty(), "absent reads as no codes"),
        other => panic!("not a reply: {other:?}"),
    }
    assert_eq!(
        Message::from_wire(&v("refuse.reply_empty_codes")),
        Err(HttpRefusal::Malformed("codes")),
        "one form on the wire: empty codes are written by their absence, never as {{}}"
    );
}

#[test]
fn a212_a_held_event_is_the_push_signed_as_a_push() {
    use ad_hoc_ab_ante_http::held_event;
    let secret = secret_from_text(&v("sig.secret")).unwrap();
    let ts: u64 = v("sig.timestamp").parse().unwrap();
    for kind in ["notice", "solicitation", "statement"] {
        let message = Message::from_wire(&v(&format!("wire.{kind}"))).unwrap();
        let expected: String =
            serde_json::from_str(&v(&format!("held.{kind}"))).expect("held.* is a JSON string");
        let event = held_event(&secret, &v("sig.id"), ts, &message, "c-41").unwrap();
        assert_eq!(event, expected, "held.{kind}");
        // The signature inside is the push signature of the body, verified as a push would be.
        let data: serde_json::Value = serde_json::from_str(
            event
                .lines()
                .find_map(|l| l.strip_prefix("data: "))
                .unwrap(),
        )
        .unwrap();
        let body = data["body"].as_str().unwrap();
        assert_eq!(Ok(body.to_string()), message.to_wire());
        assert_eq!(
            data["webhook-signature"],
            sign(&secret, &v("sig.id"), ts, body).unwrap()
        );
        assert_eq!(
            verify(
                &secret,
                &v("sig.id"),
                &v("sig.timestamp"),
                data["webhook-signature"].as_str().unwrap(),
                body,
                ts,
                TOLERANCE_S
            ),
            Ok(())
        );
        assert!(event.starts_with("id: c-41\n") && event.ends_with("\n\n"));
    }
    // ⛔ A line break in the cursor or an empty id would write a field of its own: refused, never cleaned.
    let notice = Message::from_wire(&v("wire.notice")).unwrap();
    for cursor in ["c-41\ndata: forged", ""] {
        assert_eq!(
            held_event(&secret, "x", ts, &notice, cursor),
            Err(HttpRefusal::Malformed("cursor"))
        );
    }
    for key in ["refuse.cursor_cr", "refuse.cursor_nul"] {
        let cursor: String = serde_json::from_str(&v(key)).expect("a JSON string");
        assert_eq!(
            held_event(&secret, "x", ts, &notice, &cursor),
            Err(HttpRefusal::Malformed("cursor")),
            "{key}"
        );
    }
    assert_eq!(
        held_event(&secret, "", ts, &notice, "c-41"),
        Err(HttpRefusal::Malformed("id"))
    );
}

#[test]
fn a214_a_solicitation_names_the_codes_and_their_bounds_and_the_reply_is_held_to_them() {
    let asked = Message::from_wire(&v("wire.solicitation_codes"))
        .expect("a solicitation with codes reads back");
    assert_eq!(
        asked.to_wire(),
        Ok(v("wire.solicitation_codes")),
        "the same bytes, keys ascending"
    );
    let Message::Solicitation(asked) = asked else {
        panic!("a solicitation")
    };
    assert_eq!(asked.codes.get("path"), Some(&12));
    // Without codes, a solicitation keeps the bytes of before.
    let Message::Solicitation(plain) = Message::from_wire(&v("wire.solicitation")).unwrap() else {
        panic!()
    };
    assert!(plain.codes.is_empty());
    assert_eq!(
        Message::Solicitation(plain).to_wire(),
        Ok(v("wire.solicitation"))
    );
    let Message::Reply(holds) = Message::from_wire(&v("wire.reply_codes")).unwrap() else {
        panic!("a reply")
    };
    assert_eq!(check_expected(&holds, &asked), Ok(()));
    for key in [
        "check.unexpected_key",
        "check.too_long",
        "check.not_printable",
    ] {
        let Message::Reply(r) =
            Message::from_wire(&v(key)).unwrap_or_else(|e| panic!("{key} reads: {e:?}"))
        else {
            panic!("{key}: a reply")
        };
        assert_eq!(
            check_expected(&r, &asked),
            Err(HttpRefusal::Unexpected),
            "{key}"
        );
    }
    // A reply with codes to a solicitation that named none: every key is one it did not name.
    let Message::Solicitation(none) = Message::from_wire(&v("wire.solicitation")).unwrap() else {
        panic!()
    };
    let mut guess = holds.clone();
    guess.expected = Some("yes".into());
    assert_eq!(check_expected(&guess, &none), Err(HttpRefusal::Unexpected));
    // One form on the wire: empty codes, or a bound of zero, are refused at reading.
    for key in [
        "refuse.solicitation_empty_codes",
        "refuse.solicitation_zero_bound",
        "refuse.reply_codes_key_underscore",
        "refuse.observation_codes_key_underscore",
        "refuse.ask_codes_key_underscore",
    ] {
        assert_eq!(
            Message::from_wire(&v(key)),
            Err(HttpRefusal::Malformed("codes")),
            "{key}"
        );
    }
}

/// A215 — an attachment's secret is 24 to 64 bytes decoded: the standard's own example (24) is read, one of 23 and one
/// of 65 are refused.
#[test]
fn a215_an_attachment_secret_is_24_to_64_bytes() {
    assert_eq!(secret_from_text(&v("sig.secret")).unwrap().len(), 24);
    for key in ["refuse.secret_short", "refuse.secret_long"] {
        assert_eq!(
            secret_from_text(&v(key)),
            Err(HttpRefusal::Malformed("secret")),
            "{key}"
        );
    }
}

/// A219 — the writer refuses what its reader refuses in `codes`: each `refuse.*_codes_key_underscore` line gives its
/// key to a message that reads back, and that message is refused at writing as its line is at reading.
#[test]
fn a219_the_writer_refuses_the_codes_its_reader_refuses() {
    for (refused, holds) in [
        ("refuse.reply_codes_key_underscore", "wire.reply_codes"),
        (
            "refuse.observation_codes_key_underscore",
            "wire.observation",
        ),
        ("refuse.ask_codes_key_underscore", "wire.ask"),
    ] {
        let line: serde_json::Value = serde_json::from_str(&v(refused)).unwrap();
        let (key, value) = line["codes"].as_object().unwrap().iter().next().unwrap();
        let value = value.as_str().unwrap().to_string();
        let mut message = Message::from_wire(&v(holds)).expect(holds);
        match &mut message {
            Message::Reply(m) => m.codes.insert(key.clone(), value),
            Message::Observation(m) => m.codes.insert(key.clone(), value),
            Message::Ask(m) => m.codes.insert(key.clone(), value),
            _ => panic!("{holds}"),
        };
        assert_eq!(
            message.to_wire(),
            Err(HttpRefusal::Malformed("codes")),
            "{refused}"
        );
    }
    // An empty value, and a bound of zero: refused at writing too.
    let Message::Ask(mut ask) = Message::from_wire(&v("wire.ask")).unwrap() else {
        panic!("an ask")
    };
    ask.codes.insert("person".into(), String::new());
    assert_eq!(
        Message::Ask(ask).to_wire(),
        Err(HttpRefusal::Malformed("codes"))
    );
    let Message::Solicitation(mut asked) =
        Message::from_wire(&v("wire.solicitation_codes")).unwrap()
    else {
        panic!("a solicitation")
    };
    let first = asked.codes.keys().next().unwrap().clone();
    asked.codes.insert(first, 0);
    let page = Page {
        messages: vec![Message::Solicitation(asked)],
        cursor: "c-41".into(),
    };
    assert_eq!(
        page.to_wire(),
        Err(HttpRefusal::Malformed("codes")),
        "a page refuses as its message"
    );
}

fn malformed<T: std::fmt::Debug>(r: Result<T, HttpRefusal>, what: &str) {
    assert!(matches!(r, Err(HttpRefusal::Malformed(_))), "{what}: {r:?}");
}

#[test]
fn a221_one_message_has_one_text() {
    let all = vectors();
    let forms: Vec<_> = all
        .iter()
        .filter(|(k, _)| k.starts_with("form.") && !v(k).starts_with('['))
        .collect();
    assert!(forms.len() >= 15, "the file holds the forms");
    for (key, text) in forms {
        malformed(Message::from_wire(text), key);
        // The same text inside a page is refused with it.
        malformed(
            Page::from_wire(&format!(
                r#"{{"spec":"{SPEC}","messages":[{text}],"cursor":"c"}}"#
            )),
            key,
        );
    }
    malformed(Message::from_wire(&"[".repeat(10_000)), "nesting");
    let escapes = v("text.escapes");
    assert_eq!(
        Message::from_wire(&escapes).and_then(|m| m.to_wire()),
        Ok(escapes)
    );
}

#[test]
fn a221_a_writer_refuses_what_its_reader_refuses_in_every_field() {
    for (name, golden) in golden() {
        let wire = golden.to_wire().unwrap();
        assert_eq!(Message::from_wire(&wire), Ok(golden), "{name}");
    }
    let statement = |content: &str| {
        Message::Statement(StatementMsg {
            receipt: None,
            id: "s".into(),
            session_id: "s".into(),
            author: "a".into(),
            content: content.into(),
            space: "s.x".into(),
            thread: Default::default(),
        })
    };
    assert_eq!(
        statement("").to_wire(),
        Err(HttpRefusal::Malformed("content"))
    );
    // The bound is on the bytes of the whole message.
    let room = MESSAGE_MAX - statement("x").to_wire().unwrap().len() + 1;
    let longest = statement(&"x".repeat(room));
    assert_eq!(longest.to_wire().unwrap().len(), MESSAGE_MAX);
    assert_eq!(
        statement(&"x".repeat(room + 1)).to_wire(),
        Err(HttpRefusal::Malformed("size"))
    );
    // What a pull serves, a held read serves: even when every character doubles.
    let quotes = statement(&"\"".repeat(room / 2));
    let page = Page {
        messages: vec![quotes.clone()],
        cursor: "c".into(),
    };
    assert!(page.to_wire().is_ok());
    let event = held_event(
        &[1; 32],
        &"i".repeat(64),
        1,
        &quotes,
        &"c".repeat(CURSOR_MAX),
    );
    assert!(event.is_ok_and(|e| e.len() <= EVENT_MAX));
    let page = Page {
        messages: vec![longest; PAGE_MAX / MESSAGE_MAX + 1],
        cursor: "c".into(),
    };
    assert_eq!(page.to_wire(), Err(HttpRefusal::Malformed("size")));
}

#[test]
fn a221_a_timestamp_and_an_id_have_one_spelling() {
    let secret = [7u8; 32];
    let list = |key: &str| -> Vec<String> { serde_json::from_str(&v(key)).unwrap() };
    for text in list("form.timestamps") {
        malformed(
            verify(&secret, "m", &text, "v1,x", "b", 1_614_265_330, 300),
            &text,
        );
    }
    for id in list("form.webhook_ids") {
        malformed(sign(&secret, &id, 1, "b"), &id);
        malformed(verify(&secret, &id, "1", "v1,x", "b", 1, 300), &id);
    }
    malformed(sign(&secret, "m", 1 << 53, "b"), "a time too large");
    let notice = Message::from_wire(&v("wire.notice")).unwrap();
    for cursor in list("form.cursors") {
        malformed(held_event(&secret, "m", 1, &notice, &cursor), &cursor);
        let page = Page {
            messages: vec![],
            cursor: cursor.clone(),
        };
        malformed(page.to_wire(), &cursor);
    }
    for text in list("form.secrets") {
        malformed(secret_from_text(&text), "a secret of the list");
    }
    assert_eq!(
        verify(
            &secret,
            "m",
            "0",
            &sign(&secret, "m", 0, "b").unwrap(),
            "b",
            0,
            0
        ),
        Ok(())
    );
}

/// A222 — the link: its bytes, the fingerprint two recipients share, and what is refused.
#[test]
fn a222_a_message_says_what_it_builds_on() {
    let hex = |b: [u8; 32]| b.iter().map(|b| format!("{b:02x}")).collect::<String>();
    for name in ["a", "b", "reply", "statement"] {
        let text = v(&format!("link.{name}"));
        let m = Message::from_wire(&text).unwrap();
        assert_eq!(m.to_wire().unwrap(), text);
        assert_eq!(
            hex(m.fingerprint().unwrap()),
            v(&format!("link.{name}.fingerprint"))
        );
    }
    assert_eq!(v("link.a.fingerprint"), v("link.b.fingerprint"));
    let mut tried = 0;
    for (k, line) in vectors() {
        if k.starts_with("link.refused.") {
            let (why, text): (String, String) = serde_json::from_str(&line).unwrap();
            match Message::from_wire(&text) {
                Err(HttpRefusal::Malformed(what)) => assert_eq!(what, why, "{k}"),
                other => panic!("{k}: {other:?}"),
            }
            tried += 1;
        }
    }
    assert_eq!(tried, 12);
}

/// A222 — a mention holds to one message, whole; a message without a salt cannot be mentioned; a writer refuses what
/// its reader refuses.
#[test]
fn a222_a_mention_holds_to_one_message() {
    let text = v("link.statement");
    let said = Message::from_wire(&text).unwrap();
    let mention = Mention {
        id: said.id().to_string(),
        fingerprint: said.fingerprint().unwrap(),
        link: Link::of_word("supports").unwrap(),
        unchecked: None,
    };
    assert!(mention.holds(&said));
    let Message::Statement(mut other) = said else {
        panic!("a statement")
    };
    other.content.push('!');
    assert!(!mention.holds(&Message::Statement(other.clone())));
    other.thread.builds_on = vec![mention.clone(), mention.clone()];
    let doubled = Message::Statement(other.clone());
    assert_eq!(doubled.to_wire(), Err(HttpRefusal::Malformed("builds_on")));
    // As many mentions as the limit says, and not one more.
    let many = |n: usize| {
        let mut m = other.clone();
        m.thread.builds_on = (0..n)
            .map(|i| Mention {
                id: format!("m-{i}"),
                ..mention.clone()
            })
            .collect();
        Message::Statement(m).to_wire().map(|_| ())
    };
    assert_eq!(many(MENTIONS_MAX), Ok(()));
    assert_eq!(
        many(MENTIONS_MAX + 1),
        Err(HttpRefusal::Malformed("builds_on"))
    );
    other.thread = Default::default();
    let bare = Message::Statement(other);
    assert_eq!(bare.thread().map(|t| t.builds_on.len()), Some(0));
    assert_eq!(bare.fingerprint(), Err(HttpRefusal::Malformed("salt")));
    assert_eq!(Link::OutcomeOf.word(), "outcome_of");
}

/// The receipt (chapter 17): its bytes, what a mention holds to, what is refused, and what a reader is told, piece by piece.
#[test]
fn a_receipt_is_read_compared_and_never_a_verdict() {
    let hex = |b: [u8; 32]| b.iter().map(|b| format!("{b:02x}")).collect::<String>();
    let read = |k: &str| match Message::from_wire(&v(k)) {
        Ok(Message::Statement(m)) => m,
        other => panic!("{k}: {other:?}"),
    };
    let joined = Message::Statement(read("receipt.joiners"));
    assert_eq!(joined.to_wire().unwrap(), v("receipt.joiners"));
    for k in ["receipt.statement", "receipt.verifies"] {
        let m = Message::Statement(read(k));
        assert_eq!(m.to_wire().unwrap(), v(k));
        let print = hex(m.fingerprint().unwrap());
        assert_eq!(print, v(&format!("{k}.fingerprint")));
    }
    let said = read("receipt.statement");
    let mention = read("receipt.verifies").thread.builds_on.remove(0);
    assert!(mention.holds(&Message::Statement(said.clone())));
    let mut other = said.clone();
    other.receipt.as_mut().unwrap().how = "Otherwise.".into();
    assert!(!mention.holds(&Message::Statement(other.clone())));
    other.receipt = None;
    assert!(!mention.holds(&Message::Statement(other)));

    let mut tried = 0;
    for (k, line) in vectors() {
        if k.starts_with("receipt.half_") {
            assert!(Message::from_wire(&line).is_err(), "{k}");
        } else if k.starts_with("receipt.refused.") {
            let (why, text): (String, String) = serde_json::from_str(&line).unwrap();
            match Message::from_wire(&text) {
                Err(HttpRefusal::Malformed(what)) => assert_eq!(what, why, "{k}"),
                other => panic!("{k}: {other:?}"),
            }
            tried += 1;
        }
    }
    assert_eq!(tried, 52);

    let receipt = said.receipt.clone().unwrap();
    let named = |name: &str, how: &str| {
        let mut m = said.clone();
        let of = vec![Piece::of(name, b"")];
        m.receipt = Some(Receipt {
            of,
            how: how.into(),
            with: receipt.with.clone(),
        });
        Message::Statement(m).to_wire().map(|_| ())
    };
    let refused = Err(HttpRefusal::Malformed("receipt"));
    assert_eq!(named("../a", "a"), refused);
    assert_eq!(
        named(&"\u{e9}".repeat(NAME_MAX / 2), &"a".repeat(SENTENCE_MAX)),
        Ok(())
    );
    assert_eq!(PIECES_MAX, 16);

    let held: std::collections::BTreeMap<String, String> =
        serde_json::from_str(&v("receipt.held")).unwrap();
    let held: Vec<(String, Vec<u8>)> = held
        .into_iter()
        .map(|(k, b)| (k, STANDARD.decode(b).unwrap()))
        .collect();
    let held = held.iter().map(|(k, b)| (k.as_str(), &b[..])).collect();
    let word = |seen: Seen| match seen {
        Seen::Same => "same",
        Seen::Other => "other",
        Seen::NotHeld => "not_held",
    };
    let told: Checked = receipt.check(&held);
    let told: Vec<(String, String)> = told
        .of
        .into_iter()
        .chain(told.with)
        .map(|(name, seen)| (name, word(seen).to_string()))
        .collect();
    let expected: Vec<(String, String)> = serde_json::from_str(&v("receipt.checked")).unwrap();
    assert_eq!(told, expected);
    let nothing = receipt.check(&Default::default());
    let mut all = nothing.of.iter().chain(&nothing.with);
    assert!(all.all(|(_, seen)| *seen == Seen::NotHeld));
}
