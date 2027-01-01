//! A participant in its own process, over a socket: the Rust half of `packages/host/node/test/two-languages.test.ts`.
//!
//! `participant <base> <key> <how many>`: it subscribes, hears that many statements through any cut, answers yes to the question that
//! waits, twice as after a lost answer, and unsubscribes. One JSON line for each thing done.
//!
//! ⛔ For one computer only: plain HTTP/1.0, without encryption. An application gives its own HTTP client.

use std::error::Error;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ad_hoc_ab_ante_http::client::{
    attach_by_key, detach_by_key, read, reply, Choice, ClientError, Failure, Held, HeldRead,
    Movement, Platform, Wanted, ANSWER_MAX,
};
use ad_hoc_ab_ante_http::{Half, Message, Outcome};
use serde_json::json;

fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.unwrap_or_default().as_secs()
}

/// `localhost` has two addresses, and a host often listens on one: the one that answered is asked first.
fn socket(host: &str) -> std::io::Result<TcpStream> {
    static ANSWERED: OnceLock<SocketAddr> = OnceLock::new();
    if let Some(at) = ANSWERED.get() {
        return TcpStream::connect(at);
    }
    let socket = TcpStream::connect(host)?;
    let _ = ANSWERED.set(socket.peer_addr()?);
    Ok(socket)
}

/// The status, and the rest of the answer to read.
fn call(url: &str, headers: &[(&str, &str)], body: &str) -> Result<(u16, impl Read), Failure> {
    let rest = url.strip_prefix("http://").ok_or("not plain HTTP")?;
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let mut socket = socket(host)?;
    socket.set_read_timeout(Some(Duration::from_secs(40)))?;
    let mut text = format!("POST /{path} HTTP/1.0\r\nhost: {host}\r\n");
    for (name, value) in headers {
        text += &format!("{name}: {value}\r\n");
    }
    text += &format!("content-length: {}\r\n\r\n{body}", body.len());
    socket.write_all(text.as_bytes())?;
    let mut answer = BufReader::new(socket);
    let mut line = String::new();
    answer.read_line(&mut line)?;
    let status = line.split(' ').nth(1).ok_or("cut before the status")?;
    let status = status.parse()?;
    while line.trim_end() != "" {
        line.clear();
        if answer.read_line(&mut line)? == 0 {
            return Err("cut in the headers".into());
        }
    }
    Ok((status, answer))
}

fn post(url: &str, headers: &[(&str, &str)], body: &str) -> Result<(u16, String), Failure> {
    let (status, answer) = call(url, headers, body)?;
    let mut text = String::new();
    answer
        .take(ANSWER_MAX as u64 + 1)
        .read_to_string(&mut text)?;
    Ok((status, text))
}

/// The pieces of an answer, as they arrive.
struct Pieces<R>(R);
impl<R: Read> Iterator for Pieces<R> {
    type Item = Result<Vec<u8>, Failure>;
    fn next(&mut self) -> Option<Self::Item> {
        let mut piece = vec![0; 4096];
        match self.0.read(&mut piece) {
            Ok(0) => None,
            Ok(n) => {
                piece.truncate(n);
                Some(Ok(piece))
            }
            Err(e) => Some(Err(e.into())),
        }
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let given: Vec<String> = std::env::args().skip(1).collect();
    let [base, key, many] = given.as_slice() else {
        return Err("participant <base> <key> <how many>".into());
    };
    let many: usize = many.parse()?;
    let wanted = Wanted {
        platform: Platform::Webhook,
        endpoint: None,
        spaces: vec!["board".to_string()],
        ab_ante: Movement::Pull,
        ad_hoc: Movement::Pull,
    };
    let a = attach_by_key(post, base, key, &wanted)?;
    println!("{}", json!({ "attached": true }));

    let mut heard = 0;
    let mut cursor: Option<String> = None;
    while heard < many {
        let open = |url: &str, headers: &[(&str, &str)], body: &str| {
            call(url, headers, body).map(|(status, answer)| (status, Pieces(answer)))
        };
        let mut held = HeldRead::new(open, &a, Half::AdHoc, cursor.as_deref(), now);
        while heard < many {
            match held.next() {
                Some(Ok(Held::Message(one))) => {
                    heard += 1;
                    println!("{}", json!({ "heard": one.message.id() }));
                }
                Some(Ok(Held::Lapsed)) => return Err("the cursor lapsed".into()),
                Some(Err(ClientError::Road(_))) => {
                    println!("{}", json!({ "cut": true }));
                    std::thread::sleep(Duration::from_millis(100));
                    break;
                }
                Some(Err(why)) => return Err(why.into()),
                None => return Err("the read ended".into()),
            }
        }
        cursor = held.cursor().map(str::to_string);
    }

    let page = read(post, &a, Half::AbAnte, None, now())?;
    let Some(Message::Solicitation(asked)) = page.messages.first() else {
        return Err("no question waits".into());
    };
    let choice = Choice {
        id: "r-1".to_string(),
        solicitation: asked.id.clone(),
        answer: asked.answer.clone().ok_or("no token")?,
        outcome: Outcome::Accept,
        expected: Some("yes".to_string()),
        codes: Default::default(),
    };
    let first = reply(post, &a, choice.clone(), now())?;
    let same = reply(post, &a, choice, now())? == first;
    println!("{}", json!({ "replied": same }));
    let gone = detach_by_key(post, base, key, &a.attachment)?;
    let refused = matches!(
        read(post, &a, Half::AdHoc, None, now()),
        Err(ClientError::Answered { .. })
    );
    println!("{}", json!({ "detached": gone && refused }));
    Ok(())
}
