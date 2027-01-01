//! The held read (A212, chapter 13): a read kept open, each event verified as a push.

use std::collections::{BTreeMap, VecDeque};
use std::time::Duration;

use crate::{secret_from_text, verify, Half, HttpRefusal, Message, EVENT_MAX, TOLERANCE_S};
use serde_json::Value;
use zeroize::Zeroizing;

use super::{body_of, door, lent, refused, signed_headers, Attachment, ClientError, Failure};

/// What a held read keeps waiting before any verification, in bytes: one event not yet closed, or the body of a refusal. No writer
/// gives a longer event.
pub const HELD_PENDING_MAX: usize = EVENT_MAX;

/// The pause before opening again after an opening that gave nothing verified, in seconds: longer each time, held at the last.
pub const HELD_PAUSES_S: [u64; 6] = [1, 2, 4, 8, 16, 30];

/// An opening that lived this long and was closed cleanly was quiet, not failing: the next one opens at once (A221).
pub const HELD_QUIET_S: u64 = 30;

const DATA_KEYS: [&str; 4] = [
    "webhook-id",
    "webhook-timestamp",
    "webhook-signature",
    "body",
];

/// One event of the held read, verified.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldMessage {
    /// The cursor after it.
    pub cursor: String,
    /// Its `webhook-id`: the caller deduplicates on it.
    pub id: String,
    /// The message.
    pub message: Message,
}

/// What a held read gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Held {
    /// One event, verified.
    Message(Box<HeldMessage>),
    /// What followed the cursor is no longer kept. It is said, never skipped in silence, and the read starts again from none.
    Lapsed,
}

fn malformed(what: &'static str) -> HttpRefusal {
    HttpRefusal::Malformed(what)
}

/// Reads a held stream as it arrives, in pieces of any size, and gives each event verified. A comment line (the keep-alive) is skipped.
/// An event that is not one signed message of its kind is refused by its name, and never cleaned. Lines end in CRLF, LF or CR.
pub struct HeldReader {
    secret: Zeroizing<Vec<u8>>,
    line: Vec<u8>,
    after_cr: bool,
    fields: BTreeMap<String, String>,
    held: usize,
}

impl std::fmt::Debug for HeldReader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HeldReader").finish_non_exhaustive()
    }
}

impl HeldReader {
    /// `secret` is the attachment's, `whsec_<base64>`.
    pub fn new(secret: &str) -> Result<HeldReader, HttpRefusal> {
        Ok(HeldReader {
            secret: Zeroizing::new(secret_from_text(secret)?),
            line: Vec::new(),
            after_cr: false,
            fields: BTreeMap::new(),
            held: 0,
        })
    }

    /// The events this piece ends. After a refusal, drop the reader.
    pub fn feed(&mut self, piece: &[u8], now: u64) -> Result<Vec<HeldMessage>, HttpRefusal> {
        let mut out = Vec::new();
        for &byte in piece {
            // A CR ends its line at once; an LF right after it, even in the next piece, is the rest of a CRLF.
            let rest = std::mem::replace(&mut self.after_cr, byte == b'\r') && byte == b'\n';
            if rest {
                continue;
            }
            if byte == b'\r' || byte == b'\n' {
                let line = std::mem::take(&mut self.line);
                out.extend(self.ended(line, now)?);
                continue;
            }
            self.line.push(byte);
            if self.held + self.line.len() > HELD_PENDING_MAX {
                return Err(malformed("event"));
            }
        }
        Ok(out)
    }

    fn ended(&mut self, line: Vec<u8>, now: u64) -> Result<Option<HeldMessage>, HttpRefusal> {
        if line.is_empty() {
            self.held = 0;
            let fields = std::mem::take(&mut self.fields);
            if fields.is_empty() {
                return Ok(None);
            }
            return self.event(&fields, now).map(Some);
        }
        if line[0] == b':' {
            return Ok(None); // the keep-alive
        }
        self.held += line.len();
        let line = String::from_utf8(line).map_err(|_| malformed("event"))?;
        let (name, value) = line.split_once(':').unwrap_or((&line, ""));
        let value = value.strip_prefix(' ').unwrap_or(value);
        if !["id", "event", "data"].contains(&name) || self.fields.contains_key(name) {
            return Err(malformed("event"));
        }
        self.fields.insert(name.to_string(), value.to_string());
        Ok(None)
    }

    fn event(
        &self,
        fields: &BTreeMap<String, String>,
        now: u64,
    ) -> Result<HeldMessage, HttpRefusal> {
        let cursor = fields.get("id").filter(|c| !c.is_empty());
        let cursor = cursor.filter(|c| !c.contains('\0'));
        let cursor = cursor.ok_or(malformed("cursor"))?;
        let (Some(kind), Some(data)) = (fields.get("event"), fields.get("data")) else {
            return Err(malformed("event"));
        };
        let Ok(Value::Object(data)) = serde_json::from_str(data) else {
            return Err(malformed("data"));
        };
        let said = DATA_KEYS.map(|key| data.get(key).and_then(Value::as_str));
        let [Some(id), Some(timestamp), Some(signature), Some(body)] = said else {
            return Err(malformed("data"));
        };
        if data.len() != DATA_KEYS.len() {
            return Err(malformed("data"));
        }
        verify(
            &self.secret,
            id,
            timestamp,
            signature,
            body,
            now,
            TOLERANCE_S,
        )?;
        let message = Message::from_wire(body)?;
        if message.kind() != kind {
            return Err(malformed("event"));
        }
        Ok(HeldMessage {
            cursor: cursor.clone(),
            id: id.to_string(),
            message,
        })
    }
}

struct Opening<S> {
    pieces: S,
    reader: HeldReader,
    at: u64,
    /// It gave something verified.
    verified: bool,
    /// The events of the last piece, not yet given.
    ready: VecDeque<HeldMessage>,
    /// A piece was read, and its events are given: time to look at the hour.
    fed: bool,
}

/// Holds the read of one half open: an iterator that gives what comes, verified, in the order the stream wrote it.
///
/// `open(url, headers, body)` gives the status and the pieces of the answer, as they arrive; dropping the pieces closes the connection.
///
/// - Each opening is signed anew, and is opened again once its life has passed, as soon as a piece arrives: the consumer's keep-alive
///   brings one. A stream the consumer closes cleanly is opened again after the last cursor read.
/// - An opening that gave nothing verified and lived less than [`HELD_QUIET_S`] is followed by a pause ([`HELD_PAUSES_S`]).
/// - A cursor no longer kept is said by [`Held::Lapsed`]. A second such answer with no cursor sent, every other refusal, and a
///   connection that fails end the read by that error, given once: the caller decides whether to start again from [`HeldRead::cursor`].
pub struct HeldRead<O, S, C> {
    open: O,
    clock: C,
    a: Attachment,
    half: Half,
    last: Option<String>,
    max_s: u64,
    stop: Box<dyn FnMut() -> bool + Send>,
    sleep: Box<dyn FnMut(Duration) + Send>,
    /// The openings in a row that gave nothing verified.
    idle: usize,
    now: Option<Opening<S>>,
    over: bool,
}

impl<O, S, C> std::fmt::Debug for HeldRead<O, S, C> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HeldRead").finish_non_exhaustive()
    }
}

impl<O, S, C> HeldRead<O, S, C>
where
    O: FnMut(&str, &[(&str, &str)], &str) -> Result<(u16, S), Failure>,
    S: Iterator<Item = Result<Vec<u8>, Failure>>,
    C: FnMut() -> u64,
{
    /// From after `cursor`, or from the first kept.
    pub fn new(open: O, a: &Attachment, half: Half, cursor: Option<&str>, clock: C) -> Self {
        HeldRead {
            open,
            clock,
            a: a.clone(),
            half,
            last: cursor.map(str::to_string),
            max_s: TOLERANCE_S,
            stop: Box::new(|| false),
            sleep: Box::new(std::thread::sleep),
            idle: 0,
            now: None,
            over: false,
        }
    }

    /// How long one opening lives, in seconds: at most [`TOLERANCE_S`].
    pub fn max_s(mut self, seconds: u64) -> Self {
        self.max_s = seconds.min(TOLERANCE_S);
        self
    }

    /// Asked between two pieces, and before each opening: true ends the read.
    pub fn stop(mut self, stop: impl FnMut() -> bool + Send + 'static) -> Self {
        self.stop = Box::new(stop);
        self
    }

    /// How to pause, in place of the thread's own sleep.
    pub fn sleep(mut self, sleep: impl FnMut(Duration) + Send + 'static) -> Self {
        self.sleep = Box::new(sleep);
        self
    }

    /// The cursor after the last event given: to keep, and to start again from.
    pub fn cursor(&self) -> Option<&str> {
        self.last.as_deref()
    }

    /// One more opening, or [`Held::Lapsed`]; None when `stop` said so.
    fn opening(&mut self) -> Result<Option<Held>, ClientError> {
        if (self.stop)() {
            self.over = true;
            return Ok(None);
        }
        if self.idle > 0 {
            let pause = HELD_PAUSES_S[self.idle.min(HELD_PAUSES_S.len()) - 1];
            (self.sleep)(Duration::from_secs(pause));
            if (self.stop)() {
                self.over = true;
                return Ok(None);
            }
        }
        let reader = HeldReader::new(self.a.secret())?;
        let at = (self.clock)();
        let body = format!(r#"{{"half":"{}"}}"#, self.half.word());
        let mut headers = signed_headers(&self.a, &body, at)?;
        headers.push(("accept", "text/event-stream".to_string()));
        if let Some(last) = &self.last {
            headers.push(("last-event-id", last.clone()));
        }
        let url = door(&self.a.base, "read")?;
        let (status, pieces) =
            (self.open)(&url, &lent(&headers), &body).map_err(ClientError::Road)?;
        if status == 410 {
            if self.last.take().is_none() {
                let code = "READ_LAPSED".to_string();
                return Err(ClientError::Answered { status, code });
            }
            self.idle += 1;
            return Ok(Some(Held::Lapsed));
        }
        if !(200..300).contains(&status) {
            return Err(refusal(status, pieces));
        }
        self.now = Some(Opening {
            pieces,
            reader, // new: a part of an event left by a cut is dropped
            at,
            verified: false,
            ready: VecDeque::new(),
            fed: false,
        });
        Ok(None)
    }

    fn step(&mut self) -> Result<Option<Held>, ClientError> {
        let Some(now) = &mut self.now else {
            return self.opening();
        };
        if let Some(held) = now.ready.pop_front() {
            if held.message.half() != self.half {
                return Err(malformed("half").into());
            }
            now.verified = true;
            self.last = Some(held.cursor.clone());
            return Ok(Some(Held::Message(Box::new(held))));
        }
        if std::mem::take(&mut now.fed) {
            if (self.stop)() {
                self.over = true;
                return Ok(None);
            }
            if (self.clock)().saturating_sub(now.at) >= self.max_s {
                self.idle = 0;
                self.now = None;
                return Ok(None);
            }
        }
        match now.pieces.next() {
            Some(piece) => {
                let piece = piece.map_err(ClientError::Road)?;
                now.ready = now.reader.feed(&piece, (self.clock)())?.into();
                now.fed = true;
            }
            None => {
                let quiet = (self.clock)().saturating_sub(now.at) >= HELD_QUIET_S;
                self.idle = if now.verified || quiet {
                    0
                } else {
                    self.idle + 1
                };
                self.now = None;
            }
        }
        Ok(None)
    }
}

/// The name of a refusal: its body is read up to [`HELD_PENDING_MAX`], and no further.
fn refusal<S>(status: u16, pieces: S) -> ClientError
where
    S: Iterator<Item = Result<Vec<u8>, Failure>>,
{
    let mut body = Vec::new();
    for piece in pieces {
        match piece {
            Ok(piece) => body.extend(piece),
            Err(why) => return ClientError::Road(why),
        }
        if body.len() > HELD_PENDING_MAX {
            body.clear(); // what is past the bound is never read: the status names it
            break;
        }
    }
    let body = String::from_utf8(body).unwrap_or_default();
    refused(status, &body_of(&body))
}

impl<O, S, C> Iterator for HeldRead<O, S, C>
where
    O: FnMut(&str, &[(&str, &str)], &str) -> Result<(u16, S), Failure>,
    S: Iterator<Item = Result<Vec<u8>, Failure>>,
    C: FnMut() -> u64,
{
    type Item = Result<Held, ClientError>;

    fn next(&mut self) -> Option<Self::Item> {
        while !self.over {
            match self.step() {
                Ok(None) => {}
                Ok(Some(held)) => return Some(Ok(held)),
                Err(why) => {
                    self.over = true;
                    self.now = None; // the connection closes
                    return Some(Err(why));
                }
            }
        }
        self.now = None;
        None
    }
}
