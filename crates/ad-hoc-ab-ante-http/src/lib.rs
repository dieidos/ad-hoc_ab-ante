//! The HTTP binding of ad hoc & ab ante (A197) — `spec/12-http-binding.md`.
//!
//! A receiver that **cannot hold a connection open** — an automation tool, a workflow engine, another product's
//! server — is called (`push`) or comes to read (`pull`). This crate gives the bytes of that exchange and nothing
//! else:
//!
//! - **the two doors on the wire** ([`Message`]): the *ab ante* door carries what was prepared for someone
//!   ([`Notice`], [`SolicitationMsg`]); the *ad hoc* door carries what is situated — the [`StatementMsg`] towards the
//!   receiver, and from it the [`Reply`], the [`Observation`] and the [`Ask`];
//! - **the signature**, in the Standard Webhooks shape, both ways ([`sign`], [`verify`]);
//! - **strict reading**: a key more, a key missing, a word unknown is [`HttpRefusal::Malformed`] and names what;
//! - **two consumer checks** every implementation must make the same way: a reply read against what was expected
//!   ([`check_expected`]), and a destination refused when it is private ([`destination_allowed`]).
//!
//! It reads **no clock** (`now` is given), opens **no socket**, keeps **nothing**: the consumer carries, files and
//! retries. *The crate holds the bytes; the consumer holds the promises.*
//!
//! The option `client` adds the ready participant, in `client`. It alone draws random bytes: without it, this crate draws nothing.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

use std::collections::BTreeMap;
use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use ad_hoc_ab_ante_core::{Actor, Expiry, Lapse, Recipient, RoleName, Timestamp};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine as _;
use hmac::{Hmac, Mac};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use zeroize::Zeroize;

#[cfg(feature = "client")]
pub mod client;

/// The wire identifier of this binding, carried by every message (`"spec"`).
pub const SPEC: &str = "ad-hoc-ab-ante-http/1";

/// The default tolerance of a signature's timestamp, in seconds.
pub const TOLERANCE_S: u64 = 300;

/// The longest message on the wire, in UTF-8 bytes (A221). Written again inside a held event, where every quote and
/// backslash doubles, it still fits [`EVENT_MAX`]: what a `pull` serves, a held read serves.
pub const MESSAGE_MAX: usize = 32_000;

/// The longest page on the wire, in UTF-8 bytes (A221). A host with more to say answers in several pages.
pub const PAGE_MAX: usize = 4_194_304;

/// The longest event of a held read, in UTF-8 bytes (A221).
pub const EVENT_MAX: usize = 65_536;
/// The longest cursor a consumer may give (A221).
pub const CURSOR_MAX: usize = 256;

/// The most mentions one message carries (A222).
pub const MENTIONS_MAX: usize = 16;

/// The most pieces in each list of a receipt.
pub const PIECES_MAX: usize = 16;
/// The longest name of a piece, in bytes.
pub const NAME_MAX: usize = 128;
/// The longest sentence of a receipt's `how`, and of a mention's `unchecked`, in bytes.
pub const SENTENCE_MAX: usize = 512;

/// The largest integer on the wire: 2^53 - 1, the last one every language of the ports holds exactly (A221).
const INTEGER_MAX: u64 = (1 << 53) - 1;

/// Why a message, a signature, a page or a destination is refused. A refusal says **what** stopped, never the data
/// it stopped on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HttpRefusal {
    /// The bytes do not have the shape — the field named is missing, extra, of the wrong type or unknown.
    Malformed(&'static str),
    /// No signature of the header matches the body under the secret.
    Unsigned,
    /// The timestamp is outside the tolerance, before or after `now`.
    Stale,
    /// A cursor older than what the consumer still keeps (A201): the receiver starts again from null.
    ReadLapsed,
    /// A reply whose value is not in the expected list of the solicitation it answers (A200).
    Unexpected,
    /// A destination that is private, loopback, link-local or otherwise not public (A201).
    DestinationRefused,
}

impl fmt::Display for HttpRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HttpRefusal::Malformed(what) => write!(f, "http message refused: malformed {what}"),
            HttpRefusal::Unsigned => write!(f, "http message refused: no signature matches"),
            HttpRefusal::Stale => {
                write!(f, "http message refused: timestamp outside the tolerance")
            }
            HttpRefusal::ReadLapsed => write!(f, "read refused: the cursor has lapsed"),
            HttpRefusal::Unexpected => write!(f, "reply refused: not an expected value"),
            HttpRefusal::DestinationRefused => {
                write!(f, "destination refused: not a public address")
            }
        }
    }
}

impl std::error::Error for HttpRefusal {}

/// The half a message belongs to (A199): what was **prepared** for someone, or what is **situated**.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Half {
    /// The prepared, addressed matter — pushed by default (A201).
    AbAnte,
    /// The situated matter — read by default when it goes to the receiver (A201).
    AdHoc,
}

impl Half {
    /// The half's word on the wire and in a cursor request: `ab_ante` or `ad_hoc`.
    pub const fn word(self) -> &'static str {
        match self {
            Half::AbAnte => "ab_ante",
            Half::AdHoc => "ad_hoc",
        }
    }
}

/// Who wrote what comes in. **Never by hand** (A200): a machine's signature attests a machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Origin {
    /// A tool relays a person's words.
    Dictated,
    /// A tool produced them.
    Generated,
}

impl Origin {
    /// The word on the wire.
    pub const fn word(self) -> &'static str {
        match self {
            Origin::Dictated => "dictated",
            Origin::Generated => "generated",
        }
    }
}

/// A reply's outcome — **three, never two** (A14).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Outcome {
    /// The receiver answers with one of the expected values.
    Accept,
    /// The receiver declines.
    Decline,
    /// Nothing is attributed; the solicitation stays pending.
    Cancel,
}

impl Outcome {
    /// The word on the wire.
    pub const fn word(self) -> &'static str {
        match self {
            Outcome::Accept => "accept",
            Outcome::Decline => "decline",
            Outcome::Cancel => "cancel",
        }
    }
}

/// How a message uses the one it mentions (A222): a closed list. None of them settles a disagreement, and none proves
/// an approval.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Link {
    /// It answers it.
    Answers,
    /// It brings something in its favour.
    Supports,
    /// It disagrees with it. Both stay.
    Contests,
    /// It checked it, and says in its own words what it did not check.
    Verifies,
    /// It goes on from it.
    Continues,
    /// It says what came of it.
    OutcomeOf,
}

impl Link {
    /// The word on the wire.
    pub const fn word(self) -> &'static str {
        match self {
            Link::Answers => "answers",
            Link::Supports => "supports",
            Link::Contests => "contests",
            Link::Verifies => "verifies",
            Link::Continues => "continues",
            Link::OutcomeOf => "outcome_of",
        }
    }

    /// The link of a word of the wire, or nothing when the word is not in the list.
    pub fn of_word(word: &str) -> Option<Link> {
        [
            Link::Answers,
            Link::Supports,
            Link::Contests,
            Link::Verifies,
            Link::Continues,
            Link::OutcomeOf,
        ]
        .into_iter()
        .find(|link| link.word() == word)
    }
}

/// One earlier message this one builds on (A222). It carries no content and opens no right.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mention {
    /// The id of the message mentioned.
    pub id: String,
    /// Its [`Message::fingerprint`].
    pub fingerprint: [u8; 32],
    /// How it is used.
    pub link: Link,
    /// What was **not** checked, in its author's words: always there with [`Link::Verifies`], and with no other link.
    pub unchecked: Option<String>,
}

impl Mention {
    /// Whether `message` is the one mentioned: the same id, and the same content for everybody who received it.
    pub fn holds(&self, message: &Message) -> bool {
        message.id() == self.id && message.fingerprint() == Ok(self.fingerprint)
    }
}

/// What ties a message to others (A222), chapter 17. Empty by default, and then absent from the wire: a message without
/// a thread keeps the bytes of before.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Thread {
    /// 32 random bytes drawn for this message alone, kept when it is written again. **Without them it cannot be
    /// mentioned**: the fingerprint of a short sentence is found by trying sentences.
    pub salt: Option<[u8; 32]>,
    /// What this message builds on, [`MENTIONS_MAX`] at most, no two alike.
    pub builds_on: Vec<Mention>,
}

/// One thing a receipt names: a label, and the SHA-256 of its bytes. It carries none of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    /// **A label, never a path**: nothing is looked for, nor opened, by this name.
    pub name: String,
    /// The SHA-256 of its bytes. ⚠️ That of a small file can be found by trying contents.
    pub fingerprint: [u8; 32],
}

impl Piece {
    /// The piece these bytes are.
    pub fn of(name: &str, bytes: &[u8]) -> Piece {
        Piece {
            name: name.to_string(),
            fingerprint: Sha256::digest(bytes).into(),
        }
    }
}

/// What a result was measured on, how, and with what, **according to its author** (chapter 17). It proves neither that the
/// result is right nor that anything was measured: it lets somebody else do it again, on the same things.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Receipt {
    /// What was measured, [`PIECES_MAX`] at most. No name comes twice in a receipt.
    pub of: Vec<Piece>,
    /// How, in its author's words. ⛔ To be shown as such: neither a finding of the protocol, nor an instruction to an agent.
    pub how: String,
    /// The programs it was measured with. ⛔ The protocol neither looks for them nor runs them.
    pub with: Vec<Piece>,
}

/// What the reader's own bytes say of a piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Seen {
    /// The reader holds these very bytes.
    Same,
    /// The reader holds others under that name.
    Other,
    /// The reader holds none: nothing was compared.
    NotHeld,
}

/// What [`Receipt::check`] says, piece by piece, in the order of the receipt. **It is not a verdict.**
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checked {
    /// The things measured.
    pub of: Vec<(String, Seen)>,
    /// The programs.
    pub with: Vec<(String, Seen)>,
}

impl Receipt {
    /// Compares each piece with the bytes the application gives under its name. It opens nothing and runs nothing. Doing the
    /// measure again, then saying [`Link::Verifies`] or [`Link::Contests`], belongs to the application.
    pub fn check(&self, held: &BTreeMap<&str, &[u8]>) -> Checked {
        let look = |pieces: &[Piece]| {
            let each = pieces.iter().map(|piece| {
                let seen = match held.get(piece.name.as_str()) {
                    None => Seen::NotHeld,
                    Some(bytes) if Piece::of("", bytes).fingerprint == piece.fingerprint => {
                        Seen::Same
                    }
                    Some(_) => Seen::Other,
                };
                (piece.name.clone(), seen)
            });
            each.collect()
        };
        Checked {
            of: look(&self.of),
            with: look(&self.with),
        }
    }
}

/// *Ab ante* — the witness that a look took place: it knocks and carries nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// The message's id, kept when it is sent again.
    pub id: String,
    /// The space the look bears on.
    pub space: String,
    /// A fingerprint of what moved — never a label.
    pub fingerprint: String,
}

/// *Ab ante* — an addressed solicitation, projected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolicitationMsg {
    /// The message's id, kept when it is sent again.
    pub id: String,
    /// The space it is filed in.
    pub space: String,
    /// A person or a role (A58).
    pub recipient: Recipient,
    /// Why — a code of the consumer's closed list.
    pub reason: String,
    /// The expected values, declared and finite (A59).
    pub expected: Vec<String>,
    /// The codes a reply may carry (A214): each key with the longest value it admits, in bytes. Written in ascending
    /// key order, and **absent from the wire when empty**: a solicitation without codes keeps the bytes of before.
    pub codes: BTreeMap<String, u64>,
    /// By when, and what then.
    pub expiry: Expiry,
    /// The sentence, read aloud — only where the consumer's rule of the clear lets it travel.
    pub sentence: Option<String>,
    /// The single-use token a reply must carry, or none when no reply is awaited.
    pub answer: Option<String>,
    /// The solicitation this one follows, when it is a suite (A191).
    pub follows: Option<String>,
    /// What ties it to others ([`Thread`]), absent from the wire when empty.
    pub thread: Thread,
}

/// *Ad hoc*, towards the receiver — what crossed to the collective: the four fields (A195).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatementMsg {
    /// The message's id, kept when it is sent again.
    pub id: String,
    /// The session that wrote it.
    pub session_id: String,
    /// The author as written — **never a proof**.
    pub author: String,
    /// What was said.
    pub content: String,
    /// Where it was said.
    pub space: String,
    /// What a result it gives was measured on ([`Receipt`]), absent from the wire when there is none.
    pub receipt: Option<Receipt>,
    /// What ties it to others ([`Thread`]), absent from the wire when empty.
    pub thread: Thread,
}

/// *Ad hoc*, from the receiver — the answer to a solicitation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    /// The receiver's own id: the same id sent again is recorded once.
    pub id: String,
    /// The solicitation answered.
    pub solicitation: String,
    /// The single-use token the solicitation carried.
    pub answer: String,
    /// Accept, decline or cancel.
    pub outcome: Outcome,
    /// The value chosen, when the outcome is accept.
    pub expected: Option<String>,
    /// What the decision bears, by codes the consumer gave (A214) — written in ascending key order, and **absent from
    /// the wire when empty**: a reply without codes is, byte for byte, the reply of before A214.
    pub codes: BTreeMap<String, String>,
    /// A sentence, when the consumer's rule allows it.
    pub sentence: Option<String>,
    /// Who wrote it.
    pub provenance: Origin,
    /// What ties it to others ([`Thread`]), absent from the wire when empty.
    pub thread: Thread,
}

/// *Ad hoc*, from the receiver — what was written without being published, observed (`Locally → Observant`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Observation {
    /// The receiver's own id.
    pub id: String,
    /// The space observed.
    pub space: String,
    /// The codes, declared by the consumer — written in ascending key order.
    pub codes: BTreeMap<String, String>,
    /// Who wrote it.
    pub provenance: Origin,
    /// What ties it to others ([`Thread`]), absent from the wire when empty.
    pub thread: Thread,
}

/// *Ad hoc*, from the receiver — a person asks (`User 2 → Ask`); nothing opens until they confirm.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask {
    /// The receiver's own id.
    pub id: String,
    /// The space the request bears on.
    pub space: String,
    /// The kind of request — a code of the consumer's closed list.
    pub request: String,
    /// The codes, declared by the consumer — written in ascending key order (A205): the consumer reads from them whose
    /// hand is raised, by a code it gave the receiver; never a name.
    pub codes: BTreeMap<String, String>,
    /// A sentence, when the consumer's rule allows it.
    pub sentence: Option<String>,
    /// What ties it to others ([`Thread`]), absent from the wire when empty.
    pub thread: Thread,
}

/// One message on the wire, in either direction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// See [`Notice`].
    Notice(Notice),
    /// See [`SolicitationMsg`].
    Solicitation(SolicitationMsg),
    /// See [`StatementMsg`].
    Statement(StatementMsg),
    /// See [`Reply`].
    Reply(Reply),
    /// See [`Observation`].
    Observation(Observation),
    /// See [`Ask`].
    Ask(Ask),
}

impl Message {
    /// The `kind` word on the wire.
    pub const fn kind(&self) -> &'static str {
        match self {
            Message::Notice(_) => "notice",
            Message::Solicitation(_) => "solicitation",
            Message::Statement(_) => "statement",
            Message::Reply(_) => "reply",
            Message::Observation(_) => "observation",
            Message::Ask(_) => "ask",
        }
    }

    /// The half the message belongs to.
    pub const fn half(&self) -> Half {
        match self {
            Message::Notice(_) | Message::Solicitation(_) => Half::AbAnte,
            _ => Half::AdHoc,
        }
    }

    /// True for what comes **from** the receiver.
    pub const fn comes_in(&self) -> bool {
        matches!(
            self,
            Message::Reply(_) | Message::Observation(_) | Message::Ask(_)
        )
    }

    /// The message's id.
    pub fn id(&self) -> &str {
        match self {
            Message::Notice(m) => &m.id,
            Message::Solicitation(m) => &m.id,
            Message::Statement(m) => &m.id,
            Message::Reply(m) => &m.id,
            Message::Observation(m) => &m.id,
            Message::Ask(m) => &m.id,
        }
    }

    /// The message's thread; a notice has none, since it carries nothing.
    pub fn thread(&self) -> Option<&Thread> {
        match self {
            Message::Notice(_) => None,
            Message::Solicitation(m) => Some(&m.thread),
            Message::Statement(m) => Some(&m.thread),
            Message::Reply(m) => Some(&m.thread),
            Message::Observation(m) => Some(&m.thread),
            Message::Ask(m) => Some(&m.thread),
        }
    }

    /// What a [`Mention`] of this message carries (A222): SHA-256 of `ad-hoc-ab-ante message v1`, a line feed, and the
    /// message as written **without its `answer` and its `recipient`**, the two fields that differ from one recipient
    /// to another. A message without a salt is refused, `Malformed("salt")`.
    pub fn fingerprint(&self) -> Result<[u8; 32], HttpRefusal> {
        self.to_wire()?;
        if self.thread().and_then(|t| t.salt).is_none() {
            return Err(HttpRefusal::Malformed("salt"));
        }
        let mut hash = Sha256::new();
        hash.update(b"ad-hoc-ab-ante message v1\n");
        hash.update(self.text(true));
        Ok(hash.finalize().into())
    }

    /// The message on the wire: one JSON object, its keys in a fixed order, the same bytes from every
    /// implementation (`conformity/http-vectors.txt`). **It refuses what its own reader refuses**, by the same name,
    /// in every field, and writes nothing (A219, A221): it reads back what it is about to give.
    pub fn to_wire(&self) -> Result<String, HttpRefusal> {
        let text = self.written();
        Message::from_wire(&text)?;
        Ok(text)
    }

    /// The bytes of this message, whatever its fields hold. Never given out unread.
    fn written(&self) -> String {
        self.text(false)
    }

    /// The bytes on the wire, or, `shared`, what every recipient of the message has in common.
    fn text(&self, shared: bool) -> String {
        let head = format!(
            r#"{{"spec":"{SPEC}","kind":"{}","id":{}"#,
            self.kind(),
            js(self.id())
        );
        let tail = match self {
            Message::Notice(m) => format!(
                r#","space":{},"fingerprint":{}"#,
                js(&m.space),
                js(&m.fingerprint)
            ),
            Message::Solicitation(m) => {
                let (who, name) = match &m.recipient {
                    Recipient::Person(a) => ("person", a.0.as_str()),
                    Recipient::Role(r) => ("role", r.0.as_str()),
                };
                let expected: Vec<String> = m.expected.iter().map(|e| js(e)).collect();
                // A214 — absent when empty, so that the wire of a solicitation without codes does not move.
                let codes = if m.codes.is_empty() {
                    String::new()
                } else {
                    let bounds: Vec<String> = m
                        .codes
                        .iter()
                        .map(|(k, n)| format!("{}:{n}", js(k)))
                        .collect();
                    format!(r#","codes":{{{}}}"#, bounds.join(","))
                };
                let (recipient, answer) = if shared {
                    (String::new(), String::new())
                } else {
                    (
                        format!(r#","recipient":{{"{who}":{}}}"#, js(name)),
                        format!(r#","answer":{}"#, opt(&m.answer)),
                    )
                };
                format!(
                    r#","space":{}{recipient},"reason":{},"expected":[{}]{codes},"expiry":{{"deadline":{},"lapse":"{}"}},"sentence":{}{answer},"follows":{}"#,
                    js(&m.space),
                    js(&m.reason),
                    expected.join(","),
                    m.expiry.deadline.raw(),
                    lapse_word(m.expiry.lapse),
                    opt(&m.sentence),
                    opt(&m.follows)
                )
            }
            Message::Statement(m) => format!(
                r#","session_id":{},"author":{},"content":{},"space":{}{}"#,
                js(&m.session_id),
                js(&m.author),
                js(&m.content),
                js(&m.space),
                receipt_wire(&m.receipt)
            ),
            Message::Reply(m) => format!(
                r#","solicitation":{}{},"outcome":"{}","expected":{}{},"sentence":{},"provenance":"{}""#,
                js(&m.solicitation),
                if shared {
                    String::new()
                } else {
                    format!(r#","answer":{}"#, js(&m.answer))
                },
                m.outcome.word(),
                opt(&m.expected),
                // A214 — absent when empty, so that the wire of a reply without codes does not move.
                if m.codes.is_empty() {
                    String::new()
                } else {
                    format!(r#","codes":{}"#, codes_wire(&m.codes))
                },
                opt(&m.sentence),
                m.provenance.word()
            ),
            Message::Observation(m) => {
                let codes: Vec<String> = m
                    .codes
                    .iter()
                    .map(|(k, v)| format!("{}:{}", js(k), js(v)))
                    .collect();
                format!(
                    r#","space":{},"codes":{{{}}},"provenance":"{}""#,
                    js(&m.space),
                    codes.join(","),
                    m.provenance.word()
                )
            }
            Message::Ask(m) => {
                let codes: Vec<String> = m
                    .codes
                    .iter()
                    .map(|(k, v)| format!("{}:{}", js(k), js(v)))
                    .collect();
                format!(
                    r#","space":{},"request":{},"codes":{{{}}},"sentence":{},"provenance":"dictated""#,
                    js(&m.space),
                    js(&m.request),
                    codes.join(","),
                    opt(&m.sentence)
                )
            }
        };
        let thread = self.thread().map(thread_wire).unwrap_or_default();
        format!("{head}{tail}{thread}}}")
    }

    /// Reads a message — **strictly**: a key more or missing, a type wrong, a word unknown, another `spec`, is
    /// [`HttpRefusal::Malformed`] and names what. Reading does not verify the signature: [`verify`] does, on the raw
    /// body, before.
    ///
    /// ⛳ **One message has one text** (A221). What was read is written again and compared: a key written twice, a
    /// number spelled otherwise, a space, another order, a needless escape are `Malformed("wire form")`. *Two readers
    /// that see two contents in the same bytes make one signature vouch for two messages.*
    pub fn from_wire(text: &str) -> Result<Message, HttpRefusal> {
        let m = message_of(&parsed(text, MESSAGE_MAX)?)?;
        if m.written() == text {
            Ok(m)
        } else {
            Err(HttpRefusal::Malformed("wire form"))
        }
    }
}

/// A page read by a receiver (`pull`): the messages its ticket covers since its cursor, and the next cursor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// The messages, in no order the protocol vouches for (A177).
    pub messages: Vec<Message>,
    /// Where this receiver stopped reading — opaque, **never an order**.
    pub cursor: String,
}

impl Page {
    /// The page on the wire: `{"spec":…,"messages":[…],"cursor":…}` — refused as its first message is (A219), and
    /// beyond [`PAGE_MAX`].
    pub fn to_wire(&self) -> Result<String, HttpRefusal> {
        for m in &self.messages {
            m.to_wire()?;
        }
        let text = self.written();
        Page::from_wire(&text)?;
        Ok(text)
    }

    fn written(&self) -> String {
        let messages: Vec<String> = self.messages.iter().map(Message::written).collect();
        format!(
            r#"{{"spec":"{SPEC}","messages":[{}],"cursor":{}}}"#,
            messages.join(","),
            js(&self.cursor)
        )
    }

    /// Reads a page, strictly, every message included — one page has one text, as one message has (A221).
    pub fn from_wire(text: &str) -> Result<Page, HttpRefusal> {
        let v = parsed(text, PAGE_MAX)?;
        let o = keys(&v, &["spec", "messages", "cursor"])?;
        spec_of(o)?;
        let messages = o["messages"]
            .as_array()
            .ok_or(HttpRefusal::Malformed("messages"))?
            .iter()
            .map(message_of)
            .collect::<Result<Vec<_>, _>>()?;
        let page = Page {
            messages,
            cursor: string(o, "cursor")?,
        };
        cursor_of(&page.cursor)?;
        if page
            .messages
            .iter()
            .any(|m| m.written().len() > MESSAGE_MAX)
        {
            return Err(HttpRefusal::Malformed("size"));
        }
        if page.written() == text {
            Ok(page)
        } else {
            Err(HttpRefusal::Malformed("wire form"))
        }
    }
}

/// The signature of a body, in the Standard Webhooks shape: `v1,<base64(HMAC-SHA256(secret, "{id}.{timestamp}.{body}"))>`.
///
/// It refuses what [`verify`] refuses (A221): an `id` that could be cut in two ways, a time beyond 2^53 - 1.
pub fn sign(secret: &[u8], id: &str, timestamp: u64, body: &str) -> Result<String, HttpRefusal> {
    signed_id(id)?;
    if timestamp > INTEGER_MAX {
        return Err(HttpRefusal::Malformed("timestamp"));
    }
    Ok(format!(
        "v1,{}",
        B64.encode(mac(secret, id, timestamp, body))
    ))
}

/// A `webhook-id` is visible ASCII **without a dot** (A221): with one, `{id}.{timestamp}.{body}` could be cut in two
/// ways, and one signature would vouch for both.
fn signed_id(id: &str) -> Result<(), HttpRefusal> {
    if !id.is_empty() && id.bytes().all(|b| b.is_ascii_graphic() && b != b'.') {
        Ok(())
    } else {
        Err(HttpRefusal::Malformed("id"))
    }
}

/// A `webhook-timestamp` has one spelling (A221): `0`, or a digit from 1 to 9 followed by ASCII digits, 2^53 - 1 at
/// most. Checked on the text, before any number is made of it.
fn timestamp_of(text: &str) -> Result<u64, HttpRefusal> {
    let one_spelling = text == "0"
        || (text.len() <= 16
            && !text.is_empty()
            && !text.starts_with('0')
            && text.bytes().all(|b| b.is_ascii_digit()));
    one_spelling
        .then(|| text.parse::<u64>().ok())
        .flatten()
        .filter(|n| *n <= INTEGER_MAX)
        .ok_or(HttpRefusal::Malformed("timestamp"))
}

/// A cursor travels in a header, in a line of a stream and in JSON: visible ASCII, [`CURSOR_MAX`] at most, so that
/// each of the three gives it back as it was (A221).
fn cursor_of(cursor: &str) -> Result<(), HttpRefusal> {
    if (1..=CURSOR_MAX).contains(&cursor.len()) && cursor.bytes().all(|b| b.is_ascii_graphic()) {
        Ok(())
    } else {
        Err(HttpRefusal::Malformed("cursor"))
    }
}

/// The JSON value of a text within its bound, the bound looked at **before** anything is parsed (A221).
fn parsed(text: &str, longest: usize) -> Result<Value, HttpRefusal> {
    if text.len() > longest {
        return Err(HttpRefusal::Malformed("size"));
    }
    serde_json::from_str(text).map_err(|_| HttpRefusal::Malformed("wire"))
}

/// One event of the held read (A212, chapter 13): `message` as a Server-Sent Event, signed exactly as its `push` would
/// be, its SSE `id` the opaque `cursor` after it. The crate writes these bytes and nothing else: the connection, its
/// idle comment and its flush are the consumer's.
///
/// ```text
/// id: <cursor>
/// event: <kind>
/// data: {"webhook-id":…,"webhook-timestamp":"…","webhook-signature":"v1,…","body":"<the wire text>"}
/// ```
///
/// ⛔ A cursor carrying a line break would write a field of its own into the stream; one with a space at its edge would
/// come back without it. What is not a cursor is refused ([`HttpRefusal::Malformed`]), never cleaned — *a cursor changed in silence is a resumption skipped in silence*.
pub fn held_event(
    secret: &[u8],
    id: &str,
    timestamp: u64,
    message: &Message,
    cursor: &str,
) -> Result<String, HttpRefusal> {
    cursor_of(cursor)?;
    let body = message.to_wire()?;
    let signature = sign(secret, id, timestamp, &body)?;
    let data = format!(
        r#"{{"webhook-id":{},"webhook-timestamp":"{}","webhook-signature":{},"body":{}}}"#,
        js(id),
        timestamp,
        js(&signature),
        js(&body)
    );
    let event = format!("id: {cursor}\nevent: {}\ndata: {data}\n\n", message.kind());
    if event.len() > EVENT_MAX {
        return Err(HttpRefusal::Malformed("size"));
    }
    Ok(event)
}

/// Verifies a body **as received**: the timestamp within `tolerance_s` of `now`, before or after, and at least one
/// `v1,` signature of the space-separated header matching, in constant time. A rotated secret is verified by calling
/// again with the other secret.
pub fn verify(
    secret: &[u8],
    id: &str,
    timestamp: &str,
    signatures: &str,
    body: &str,
    now: u64,
    tolerance_s: u64,
) -> Result<(), HttpRefusal> {
    signed_id(id)?;
    let ts = timestamp_of(timestamp)?;
    if ts.abs_diff(now) > tolerance_s {
        return Err(HttpRefusal::Stale);
    }
    let content = format!("{id}.{ts}.{body}");
    for candidate in signatures.split(' ') {
        let Some(b64) = candidate.strip_prefix("v1,") else {
            continue;
        };
        let Ok(given) = B64.decode(b64) else {
            continue;
        };
        let mut m =
            <Hmac<Sha256> as Mac>::new_from_slice(secret).expect("HMAC takes any key length");
        m.update(content.as_bytes());
        if m.verify_slice(&given).is_ok() {
            return Ok(());
        }
    }
    Err(HttpRefusal::Unsigned)
}

/// The secret's bytes from its written form `whsec_<base64>`. A secret refused for its length is still a secret: its
/// decoded bytes are zeroed before the refusal.
pub fn secret_from_text(text: &str) -> Result<Vec<u8>, HttpRefusal> {
    let b64 = text
        .strip_prefix("whsec_")
        .ok_or(HttpRefusal::Malformed("secret"))?;
    let secret = B64
        .decode(b64)
        .map_err(|_| HttpRefusal::Malformed("secret"))?;
    // A215 — the range of the standard this binding follows, and no constant of our own.
    if !(SECRET_MIN..=SECRET_MAX).contains(&secret.len()) {
        let mut secret = secret;
        secret.zeroize();
        return Err(HttpRefusal::Malformed("secret"));
    }
    Ok(secret)
}

/// The shortest and the longest attachment secret, in decoded bytes: Standard Webhooks' range (A215).
const SECRET_MIN: usize = 24;
/// See [`SECRET_MIN`].
const SECRET_MAX: usize = 64;

/// A key of any `codes` — a reply's, a solicitation's (A214), an observation's or an ask's (A218): it begins with an ASCII letter or digit, and goes on in
/// printable ASCII without a space — so no key can be a name a reader's language keeps for itself (`__proto__`).
fn code_key(k: &str) -> bool {
    k.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
        && k.bytes().all(|b| b.is_ascii_graphic())
}

/// Reads a reply against the solicitation it answers (A200, A214): accept requires one value of its expected list;
/// decline and cancel carry none. Its codes are read against the solicitation's codes: a key it did not name, a value
/// longer than the bound it gave, or a value that is not printable ASCII without a space. Anything else is
/// [`HttpRefusal::Unexpected`].
pub fn check_expected(reply: &Reply, asked: &SolicitationMsg) -> Result<(), HttpRefusal> {
    match (reply.outcome, &reply.expected) {
        (Outcome::Accept, Some(value)) if asked.expected.iter().any(|e| e == value) => {}
        (Outcome::Decline | Outcome::Cancel, None) => {}
        _ => return Err(HttpRefusal::Unexpected),
    }
    for (key, value) in &reply.codes {
        let bound = asked.codes.get(key).ok_or(HttpRefusal::Unexpected)?;
        let printable = value.bytes().all(|b| b.is_ascii_graphic());
        if value.is_empty() || !printable || value.len() as u64 > *bound {
            return Err(HttpRefusal::Unexpected);
        }
    }
    Ok(())
}

/// True when a destination may be called (A201): **false** for any address that is private, loopback, link-local,
/// unspecified, multicast, broadcast, shared (RFC 6598), documentation, or an IPv6 unique-local — including an
/// IPv4 address mapped into IPv6. The consumer asks it at attachment, at every delivery after resolution, **and at
/// every redirection followed**.
pub fn destination_allowed(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4_public(v4),
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => v4_public(v4),
            None => v6_public(v6),
        },
    }
}

fn v4_public(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !(ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_multicast()
        || ip.is_broadcast()
        || ip.is_documentation()
        || a == 0
        || (a == 100 && (64..=127).contains(&b))
        || (a == 192 && b == 0 && c == 0)
        || (a == 192 && b == 88 && c == 99)
        || (a == 198 && (18..=19).contains(&b))
        || a >= 240)
}

/// IPv6: **refused unless known to be public** (A221). Global unicast is `2000::/3`; out of it come the ranges the
/// IANA special-purpose registry (read 2026-12-21) does not give to ordinary hosts, and those that wrap an IPv4 address
/// this guard would never see: Teredo in `2001::/23`, 6to4. NAT64 and IPv4-compatible forms are outside `2000::/3`.
fn v6_public(ip: Ipv6Addr) -> bool {
    let [first, second, ..] = ip.segments();
    (first & 0xe000) == 0x2000
        && !(first == 0x2001 && second < 0x0200)
        && !(first == 0x2001 && second == 0x0db8)
        && first != 0x2002
        && !(first == 0x3fff && second < 0x1000)
}

fn mac(secret: &[u8], id: &str, timestamp: u64, body: &str) -> Vec<u8> {
    let mut m = <Hmac<Sha256> as Mac>::new_from_slice(secret).expect("HMAC takes any key length");
    m.update(format!("{id}.{timestamp}.{body}").as_bytes());
    m.finalize().into_bytes().to_vec()
}

fn js(s: &str) -> String {
    Value::from(s).to_string()
}

/// `{"k":"v",…}`, keys ascending (a `BTreeMap` is already in that order).
fn codes_wire(codes: &BTreeMap<String, String>) -> String {
    let pairs: Vec<String> = codes
        .iter()
        .map(|(k, v)| format!("{}:{}", js(k), js(v)))
        .collect();
    format!("{{{}}}", pairs.join(","))
}

fn hex(bytes: &[u8; 32]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// 32 bytes in lowercase hexadecimal, the one spelling.
fn hex32(text: &str) -> Option<[u8; 32]> {
    if text.len() != 64
        || !text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}

/// The two last keys of a message, each absent when empty (A222).
fn thread_wire(thread: &Thread) -> String {
    let salt = thread
        .salt
        .as_ref()
        .map(|salt| format!(r#","salt":"{}""#, hex(salt)))
        .unwrap_or_default();
    if thread.builds_on.is_empty() {
        return salt;
    }
    let mentions: Vec<String> = thread
        .builds_on
        .iter()
        .map(|m| {
            let unchecked = match &m.unchecked {
                Some(said) => format!(r#","unchecked":{}"#, js(said)),
                None => String::new(),
            };
            format!(
                r#"{{"id":{},"fingerprint":"{}","as":"{}"{unchecked}}}"#,
                js(&m.id),
                hex(&m.fingerprint),
                m.link.word()
            )
        })
        .collect();
    format!(r#"{salt},"builds_on":[{}]"#, mentions.join(","))
}

fn thread_of(o: &Map<String, Value>) -> Result<Thread, HttpRefusal> {
    let salt = match o.get("salt") {
        None => None,
        Some(v) => Some(
            v.as_str()
                .and_then(hex32)
                .ok_or(HttpRefusal::Malformed("salt"))?,
        ),
    };
    let refused = HttpRefusal::Malformed("builds_on");
    let mut builds_on: Vec<Mention> = Vec::new();
    if let Some(v) = o.get("builds_on") {
        let mentions = v
            .as_array()
            .filter(|a| (1..=MENTIONS_MAX).contains(&a.len()))
            .ok_or(refused)?;
        for m in mentions {
            let m = m.as_object().ok_or(refused)?;
            let word = |k: &str| m.get(k).and_then(Value::as_str);
            let link = word("as").and_then(Link::of_word).ok_or(refused)?;
            // A check says where it stops, or it is read as covering everything.
            let unchecked = match link {
                Link::Verifies => Some(
                    word("unchecked")
                        .filter(|said| plain(said, SENTENCE_MAX))
                        .ok_or(refused)?
                        .to_string(),
                ),
                _ => None,
            };
            if m.len() != 3 + usize::from(unchecked.is_some()) {
                return Err(refused);
            }
            let mention = Mention {
                id: word("id")
                    .filter(|s| !s.is_empty())
                    .ok_or(refused)?
                    .to_string(),
                fingerprint: word("fingerprint").and_then(hex32).ok_or(refused)?,
                link,
                unchecked,
            };
            if builds_on
                .iter()
                .any(|b| b.id == mention.id && b.link == mention.link)
            {
                return Err(refused);
            }
            builds_on.push(mention);
        }
    }
    Ok(Thread { salt, builds_on })
}

/// What would hide something from whoever reads: a control, a line break, a mark that turns the direction of writing or leaves
/// no trace. Two joiners, U+200C and U+200D, are not there: some scripts need them.
const HIDING: [(char, char); 21] = [
    ('\u{0}', '\u{1f}'),
    ('\u{7f}', '\u{9f}'),
    ('\u{ad}', '\u{ad}'),
    ('\u{34f}', '\u{34f}'),
    ('\u{61c}', '\u{61c}'),
    ('\u{115f}', '\u{1160}'),
    ('\u{17b4}', '\u{17b5}'),
    ('\u{180b}', '\u{180f}'),
    ('\u{200b}', '\u{200b}'),
    ('\u{200e}', '\u{200f}'),
    ('\u{2028}', '\u{202e}'),
    ('\u{2060}', '\u{206f}'),
    ('\u{2800}', '\u{2800}'),
    ('\u{3164}', '\u{3164}'),
    ('\u{fe00}', '\u{fe0f}'),
    ('\u{feff}', '\u{feff}'),
    ('\u{ffa0}', '\u{ffa0}'),
    ('\u{fff0}', '\u{fffb}'),
    ('\u{1bca0}', '\u{1bca3}'),
    ('\u{1d173}', '\u{1d17a}'),
    ('\u{e0000}', '\u{e0fff}'),
];

/// A text of one line, `longest` bytes at most, that hides nothing from whoever reads it: no control, no line break, no mark
/// that turns the direction of writing or leaves no trace.
fn plain(text: &str, longest: usize) -> bool {
    (1..=longest).contains(&text.len())
        && !text.chars().any(|c| {
            HIDING
                .iter()
                .any(|(first, last)| (*first..=*last).contains(&c))
        })
}

fn receipt_wire(receipt: &Option<Receipt>) -> String {
    let Some(receipt) = receipt else {
        return String::new();
    };
    let list = |pieces: &[Piece]| {
        let each: Vec<String> = pieces
            .iter()
            .map(|p| {
                format!(
                    r#"{{"name":{},"fingerprint":"{}"}}"#,
                    js(&p.name),
                    hex(&p.fingerprint)
                )
            })
            .collect();
        each.join(",")
    };
    format!(
        r#","receipt":{{"of":[{}],"how":{},"with":[{}]}}"#,
        list(&receipt.of),
        js(&receipt.how),
        list(&receipt.with)
    )
}

fn receipt_of(o: &Map<String, Value>) -> Result<Option<Receipt>, HttpRefusal> {
    let refused = HttpRefusal::Malformed("receipt");
    let Some(v) = o.get("receipt") else {
        return Ok(None);
    };
    let r = v.as_object().filter(|r| r.len() == 3).ok_or(refused)?;
    let mut names: Vec<String> = Vec::new();
    let mut list = |k: &str| {
        let pieces = r
            .get(k)
            .and_then(Value::as_array)
            .filter(|a| (1..=PIECES_MAX).contains(&a.len()))
            .ok_or(refused)?;
        let mut read = Vec::new();
        for piece in pieces {
            let piece = piece.as_object().filter(|p| p.len() == 2).ok_or(refused)?;
            let word = |k: &str| piece.get(k).and_then(Value::as_str);
            let name = word("name")
                .filter(|n| plain(n, NAME_MAX) && !n.contains(['/', '\\', ':']))
                .filter(|n| !matches!(*n, "." | "..") && !names.iter().any(|seen| seen == n))
                .ok_or(refused)?
                .to_string();
            names.push(name.clone());
            read.push(Piece {
                name,
                fingerprint: word("fingerprint").and_then(hex32).ok_or(refused)?,
            });
        }
        Ok::<_, HttpRefusal>(read)
    };
    let (of, with) = (list("of")?, list("with")?);
    let how = r
        .get("how")
        .and_then(Value::as_str)
        .filter(|how| plain(how, SENTENCE_MAX))
        .ok_or(refused)?
        .to_string();
    Ok(Some(Receipt { of, how, with }))
}

fn opt(s: &Option<String>) -> String {
    match s {
        Some(v) => js(v),
        None => "null".to_string(),
    }
}

fn lapse_word(l: Lapse) -> &'static str {
    match l {
        Lapse::Remind => "remind",
        Lapse::Escalate => "escalate",
        Lapse::Proceed => "proceed",
    }
}

fn lapse_of(w: &str) -> Option<Lapse> {
    match w {
        "remind" => Some(Lapse::Remind),
        "escalate" => Some(Lapse::Escalate),
        "proceed" => Some(Lapse::Proceed),
        _ => None,
    }
}

fn keys<'a>(v: &'a Value, wanted: &[&str]) -> Result<&'a Map<String, Value>, HttpRefusal> {
    let o = v.as_object().ok_or(HttpRefusal::Malformed("wire"))?;
    // A222 — the two keys of the thread may be there, on every message but a notice; they are read by `thread_of`.
    let threaded = wanted.contains(&"kind") && !wanted.contains(&"fingerprint");
    let extra = ["salt", "builds_on"]
        .iter()
        .filter(|k| threaded && o.contains_key(**k))
        .count()
        // A statement, and no other message, may carry a receipt; it is read by `receipt_of`.
        + usize::from(wanted.contains(&"session_id") && o.contains_key("receipt"));
    if o.len() != wanted.len() + extra || !wanted.iter().all(|k| o.contains_key(*k)) {
        return Err(HttpRefusal::Malformed("wire keys"));
    }
    Ok(o)
}

fn spec_of(o: &Map<String, Value>) -> Result<(), HttpRefusal> {
    if o["spec"].as_str() == Some(SPEC) {
        Ok(())
    } else {
        Err(HttpRefusal::Malformed("spec"))
    }
}

fn string(o: &Map<String, Value>, k: &'static str) -> Result<String, HttpRefusal> {
    o[k].as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .ok_or(HttpRefusal::Malformed(k))
}

fn nullable(o: &Map<String, Value>, k: &'static str) -> Result<Option<String>, HttpRefusal> {
    match &o[k] {
        Value::Null => Ok(None),
        Value::String(s) if !s.is_empty() => Ok(Some(s.clone())),
        _ => Err(HttpRefusal::Malformed(k)),
    }
}

fn origin(o: &Map<String, Value>) -> Result<Origin, HttpRefusal> {
    match o["provenance"].as_str() {
        Some("dictated") => Ok(Origin::Dictated),
        Some("generated") => Ok(Origin::Generated),
        _ => Err(HttpRefusal::Malformed("provenance")),
    }
}

fn message_of(v: &Value) -> Result<Message, HttpRefusal> {
    let kind = v
        .get("kind")
        .and_then(Value::as_str)
        .ok_or(HttpRefusal::Malformed("kind"))?;
    let o = match kind {
        "notice" => keys(v, &["spec", "kind", "id", "space", "fingerprint"])?,
        // A214 — `codes` may be there, and then it is not empty; absent, it reads as no codes.
        "solicitation" if v.get("codes").is_some() => keys(
            v,
            &[
                "spec",
                "kind",
                "id",
                "space",
                "recipient",
                "reason",
                "expected",
                "codes",
                "expiry",
                "sentence",
                "answer",
                "follows",
            ],
        )?,
        "solicitation" => keys(
            v,
            &[
                "spec",
                "kind",
                "id",
                "space",
                "recipient",
                "reason",
                "expected",
                "expiry",
                "sentence",
                "answer",
                "follows",
            ],
        )?,
        "statement" => keys(
            v,
            &[
                "spec",
                "kind",
                "id",
                "session_id",
                "author",
                "content",
                "space",
            ],
        )?,
        // A214 — `codes` may be there, and then it is not empty; absent, it reads as no codes.
        "reply" if v.get("codes").is_some() => keys(
            v,
            &[
                "spec",
                "kind",
                "id",
                "solicitation",
                "answer",
                "outcome",
                "expected",
                "codes",
                "sentence",
                "provenance",
            ],
        )?,
        "reply" => keys(
            v,
            &[
                "spec",
                "kind",
                "id",
                "solicitation",
                "answer",
                "outcome",
                "expected",
                "sentence",
                "provenance",
            ],
        )?,
        "observation" => keys(v, &["spec", "kind", "id", "space", "codes", "provenance"])?,
        "ask" => keys(
            v,
            &[
                "spec",
                "kind",
                "id",
                "space",
                "request",
                "codes",
                "sentence",
                "provenance",
            ],
        )?,
        _ => return Err(HttpRefusal::Malformed("kind")),
    };
    spec_of(o)?;
    let id = string(o, "id")?;
    let thread = thread_of(o)?;
    Ok(match kind {
        "notice" => Message::Notice(Notice {
            id,
            space: string(o, "space")?,
            fingerprint: string(o, "fingerprint")?,
        }),
        "solicitation" => {
            let r = o["recipient"]
                .as_object()
                .filter(|r| r.len() == 1)
                .ok_or(HttpRefusal::Malformed("recipient"))?;
            let recipient = match (
                r.get("person").and_then(Value::as_str),
                r.get("role").and_then(Value::as_str),
            ) {
                (Some(p), None) if !p.is_empty() => Recipient::Person(Actor(p.to_string())),
                (None, Some(q)) if !q.is_empty() => Recipient::Role(RoleName(q.to_string())),
                _ => return Err(HttpRefusal::Malformed("recipient")),
            };
            let expected = o["expected"]
                .as_array()
                .ok_or(HttpRefusal::Malformed("expected"))?
                .iter()
                .map(|e| {
                    e.as_str()
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .ok_or(HttpRefusal::Malformed("expected"))
                })
                .collect::<Result<Vec<_>, _>>()?;
            let e = o["expiry"]
                .as_object()
                .filter(|e| e.len() == 2)
                .ok_or(HttpRefusal::Malformed("expiry"))?;
            let deadline = e
                .get("deadline")
                .and_then(Value::as_u64)
                .filter(|n| *n <= INTEGER_MAX)
                .ok_or(HttpRefusal::Malformed("deadline"))?;
            let lapse = e
                .get("lapse")
                .and_then(Value::as_str)
                .and_then(lapse_of)
                .ok_or(HttpRefusal::Malformed("lapse"))?;
            Message::Solicitation(SolicitationMsg {
                id,
                space: string(o, "space")?,
                recipient,
                reason: string(o, "reason")?,
                expected,
                codes: if o.contains_key("codes") {
                    bounds_of(o)?
                } else {
                    BTreeMap::new()
                },
                expiry: Expiry {
                    deadline: Timestamp::from_raw(deadline),
                    lapse,
                },
                sentence: nullable(o, "sentence")?,
                answer: nullable(o, "answer")?,
                follows: nullable(o, "follows")?,
                thread,
            })
        }
        "statement" => Message::Statement(StatementMsg {
            id,
            session_id: string(o, "session_id")?,
            author: string(o, "author")?,
            content: string(o, "content")?,
            space: string(o, "space")?,
            receipt: receipt_of(o)?,
            thread,
        }),
        "reply" => Message::Reply(Reply {
            id,
            solicitation: string(o, "solicitation")?,
            answer: string(o, "answer")?,
            outcome: match o["outcome"].as_str() {
                Some("accept") => Outcome::Accept,
                Some("decline") => Outcome::Decline,
                Some("cancel") => Outcome::Cancel,
                _ => return Err(HttpRefusal::Malformed("outcome")),
            },
            expected: nullable(o, "expected")?,
            codes: if o.contains_key("codes") {
                // ⛳ One form on the wire: empty codes are written by their absence, never as `{}` (A214).
                let codes = codes_of(o)?;
                if codes.is_empty() {
                    return Err(HttpRefusal::Malformed("codes"));
                }
                codes
            } else {
                BTreeMap::new()
            },
            sentence: nullable(o, "sentence")?,
            provenance: origin(o)?,
            thread,
        }),
        "observation" => {
            let codes = codes_of(o)?;
            Message::Observation(Observation {
                id,
                space: string(o, "space")?,
                codes,
                provenance: origin(o)?,
                thread,
            })
        }
        _ => {
            if origin(o)? != Origin::Dictated {
                return Err(HttpRefusal::Malformed("provenance"));
            }
            Message::Ask(Ask {
                id,
                space: string(o, "space")?,
                request: string(o, "request")?,
                codes: codes_of(o)?,
                sentence: nullable(o, "sentence")?,
                thread,
            })
        }
    })
}

/// The `codes` of a solicitation (A214): each key with the longest value a reply may give it — a non-empty object of
/// non-empty keys and whole numbers of at least 1, read strictly. Empty codes are written by their absence, never as
/// `{}`: one form on the wire.
fn bounds_of(o: &Map<String, Value>) -> Result<BTreeMap<String, u64>, HttpRefusal> {
    let bounds = o["codes"]
        .as_object()
        .ok_or(HttpRefusal::Malformed("codes"))?
        .iter()
        .map(|(k, v)| {
            v.as_u64()
                .filter(|n| (1..=INTEGER_MAX).contains(n) && code_key(k))
                .map(|n| (k.clone(), n))
                .ok_or(HttpRefusal::Malformed("codes"))
        })
        .collect::<Result<BTreeMap<_, _>, _>>()?;
    if bounds.is_empty() {
        return Err(HttpRefusal::Malformed("codes"));
    }
    Ok(bounds)
}

/// The `codes` of an observation, an ask (A205) or a reply: an object of non-empty strings, read strictly, whose every
/// key follows [`code_key`] (A214, A218).
fn codes_of(
    o: &serde_json::Map<String, serde_json::Value>,
) -> Result<BTreeMap<String, String>, HttpRefusal> {
    o["codes"]
        .as_object()
        .ok_or(HttpRefusal::Malformed("codes"))?
        .iter()
        .map(|(k, v)| {
            v.as_str()
                .filter(|s| !s.is_empty() && code_key(k))
                .map(|s| (k.clone(), s.to_string()))
                .ok_or(HttpRefusal::Malformed("codes"))
        })
        .collect()
}
