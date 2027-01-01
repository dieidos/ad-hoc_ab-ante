//! The rules of chapter 18, over [`SqliteStore`], and what a file adds: a stop, an erasure, another program in it.

#[path = "../../ad-hoc-ab-ante-host/tests/rules/mod.rs"]
#[macro_use]
mod rules;

use ad_hoc_ab_ante_host::{HostRefusal, Store};
use ad_hoc_ab_ante_host_sqlite::SqliteStore;
use ad_hoc_ab_ante_http::{Message, StatementMsg, Thread};
use rules::{Trial, T0};
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// A path of this run and of no other, in cargo's own folder for trials.
fn new_path() -> PathBuf {
    static N: AtomicU32 = AtomicU32::new(0);
    let n = N.fetch_add(1, Ordering::SeqCst);
    let path =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("host-{}-{n}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    path
}

fn opened(path: &Path) -> Arc<dyn Store> {
    Arc::new(SqliteStore::open_file(path, Duration::from_millis(50)).unwrap())
}

fn new_store() -> Arc<dyn Store> {
    opened(&new_path())
}

every_rule!();

#[test]
fn what_is_erased_is_no_longer_in_the_file() {
    let path = new_path();
    let t = Trial::new(opened(&path));
    let (_, who, _) = t.seated();
    let private = StatementMsg {
        receipt: None,
        id: "m-1".into(),
        session_id: "s".into(),
        author: "a".into(),
        content: "a very private sentence ".repeat(20),
        space: "board".into(),
        thread: Thread::default(),
    };
    t.host.publish(&Message::Statement(private)).unwrap();
    let tickets = t.everything().into_iter().find(|(t, _)| t == "tickets");
    let secret = tickets.unwrap().1[0].1["secret"]
        .as_str()
        .unwrap()
        .to_owned();
    let there = |what: &str| {
        let file = std::fs::read(&path).unwrap();
        file.windows(what.len()).any(|w| w == what.as_bytes())
    };
    assert!(there("a very private sentence") && there(&secret));
    t.host.revoke(&who).unwrap();
    t.host.sweep().unwrap();
    assert!(!there("a very private sentence") && !there(&secret));
}

#[test]
fn a_refused_commit_is_undone_and_a_silent_store_is_said_by_its_name() {
    let path = new_path();
    let t = Trial::new(opened(&path));
    let (_, _, seat) = t.seated();
    let before = t.everything();
    let other = Connection::open(&path).unwrap();
    other.execute_batch("BEGIN").unwrap();
    let rows: u32 = other
        .query_row("SELECT count(*) FROM kept", [], |r| r.get(0))
        .unwrap();
    assert!(rows > 0);
    let refused = t.host.invite(&["board"], T0 + 9, 1, false).err();
    assert_eq!(refused, Some(HostRefusal::Unavailable));
    other.execute_batch("COMMIT").unwrap();
    assert_eq!(t.everything(), before);
    t.host.invite(&["board"], T0 + 9, 1, false).unwrap();
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    assert_eq!(t.ids(&seat, "ad_hoc", None).unwrap_err(), "UNAVAILABLE");
    other.execute_batch("ROLLBACK").unwrap();
    assert!(t.ids(&seat, "ad_hoc", None).unwrap().is_empty());
}

#[test]
fn a_stop_loses_nothing_the_tickets_depend_on() {
    let path = new_path();
    let t = Trial::new(opened(&path));
    let (_, who, seat) = t.seated();
    t.question(&who, 1);
    t.say(1);
    let kept = t.reply(&seat);
    drop(t);
    let t = Trial::new(opened(&path));
    assert_eq!(t.reply(&seat), kept);
    assert_eq!(t.ids(&seat, "ad_hoc", None).unwrap(), ["m-1"]);
}
