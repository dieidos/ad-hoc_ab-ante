//! The host behind a real door, for a participant in another language: `serve_host <port> <file>`. It serves the trials, on
//! this computer only: no TLS, no limit, and just enough HTTP for them.
//!
//! One JSON object a line on the standard input: `{"invite": true}`, `{"say": id}`, `{"ask": id, "to": participant}`. One a
//! line on the standard output: what was done, and each message recorded.

use ad_hoc_ab_ante_core::{Expiry, Lapse, Recipient, RoleName, Timestamp};
use ad_hoc_ab_ante_host::{Application, Host, Room, Settings, Unavailable};
use ad_hoc_ab_ante_host_sqlite::SqliteStore;
use ad_hoc_ab_ante_http::{Message, SolicitationMsg, StatementMsg, Thread, MESSAGE_MAX};
use serde_json::{json, Map, Value};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn tell(said: Value) {
    println!("{said}");
}

fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.expect("the clock is after 1970").as_secs()
}

struct Tells;

impl Application for Tells {
    fn allowed(&self, _: &str, _: &Message) -> Result<bool, Unavailable> {
        Ok(true)
    }

    fn record(
        &self,
        _: &mut Room<'_>,
        _: &str,
        message: &Message,
        _: Option<&SolicitationMsg>,
    ) -> Result<Map<String, Value>, Unavailable> {
        let value = match message {
            Message::Reply(reply) => reply.expected.clone(),
            _ => None,
        };
        tell(json!({ "recorded": message.id(), "value": value }));
        Ok(Map::from_iter([("kept".to_owned(), message.id().into())]))
    }
}

fn door(host: &Host, stream: TcpStream) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(20)))?;
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut out = stream;
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let path = line.split(' ').nth(1).unwrap_or("/").to_owned();
    let mut headers = Vec::new();
    loop {
        line.clear();
        reader.read_line(&mut line)?;
        match line.trim_end().split_once(':') {
            Some((name, value)) => headers.push((name.to_lowercase(), value.trim().to_owned())),
            None => break,
        }
    }
    let said = |name: &str| {
        headers
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    };
    let size = said("content-length")
        .and_then(|n| n.parse().ok())
        .unwrap_or(0);
    if size > MESSAGE_MAX {
        return answer(&mut out, 400, "{}");
    }
    let mut raw = vec![0; size];
    reader.read_exact(&mut raw)?;
    let Ok(raw) = String::from_utf8(raw) else {
        return answer(&mut out, 400, "{}");
    };
    let given: Vec<(&str, &str)> = headers
        .iter()
        .map(|(n, v)| (n.as_str(), v.as_str()))
        .collect();
    if said("accept") != Some("text/event-stream") {
        let (status, body) = host.handle(&path, &given, &raw);
        return answer(&mut out, status, &body);
    }
    match host.hold(&given, &raw) {
        Err((status, body)) => answer(&mut out, status, &body),
        Ok(pieces) => {
            out.write_all(b"HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ncache-control: no-store\r\nconnection: close\r\n\r\n")?;
            for piece in pieces {
                out.write_all(piece.as_bytes())?;
                out.flush()?;
            }
            Ok(())
        }
    }
}

fn answer(out: &mut TcpStream, status: u16, body: &str) -> io::Result<()> {
    let size = body.len();
    write!(out, "HTTP/1.1 {status} \r\ncontent-type: application/json\r\ncontent-length: {size}\r\nconnection: close\r\n\r\n{body}")?;
    out.flush()
}

fn main() {
    let given: Vec<String> = std::env::args().collect();
    let store = SqliteStore::open_file(&given[2], Duration::from_secs(10)).expect("a file");
    let host = Arc::new(Host::new(store, Tells, "room", Settings::default()));
    let listener =
        TcpListener::bind(("localhost", given[1].parse().expect("a port"))).expect("a free port");
    tell(json!({ "port": TcpListener::local_addr(&listener).expect("a port").port() }));
    let at_the_door = Arc::clone(&host);
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let host = Arc::clone(&at_the_door);
            // A reader that left is no fault.
            thread::spawn(move || door(&host, stream).ok());
        }
    });
    for line in io::stdin().lines().map_while(Result::ok) {
        let order: Value = serde_json::from_str(&line).expect("an order");
        if let Some(id) = order["say"].as_str() {
            let said = StatementMsg {
                receipt: None,
                id: id.to_owned(),
                session_id: "s".into(),
                author: "host".into(),
                content: format!("said {id}"),
                space: "board".into(),
                thread: Thread::default(),
            };
            host.publish(&Message::Statement(said)).expect("said");
            tell(json!({ "said": id }));
        } else if let Some(id) = order["ask"].as_str() {
            let asked = SolicitationMsg {
                id: id.to_owned(),
                space: "board".into(),
                recipient: Recipient::Role(RoleName("guest".into())),
                reason: "check".into(),
                expected: vec!["yes".into(), "no".into()],
                codes: Default::default(),
                expiry: Expiry {
                    deadline: Timestamp::from_raw(now() + 300),
                    lapse: Lapse::Remind,
                },
                sentence: Some("Is it right?".into()),
                answer: Some("token".into()),
                follows: None,
                thread: Thread::default(),
            };
            host.address(order["to"].as_str().expect("to"), asked)
                .expect("asked");
            tell(json!({ "asked": id }));
        } else {
            let invited = host
                .invite(&["board"], now() + 600, 1, false)
                .expect("invited");
            tell(json!({ "key": invited.key, "participant": invited.participant }));
        }
    }
}
