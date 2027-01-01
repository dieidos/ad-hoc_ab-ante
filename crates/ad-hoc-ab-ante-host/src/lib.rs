//! What stands behind the door (`spec/18-hosting.md`): seats, queues, open questions, and what was already seen.
//!
//! It knows no web framework: give [`Host::handle`] the path, the headers and the raw body of a `POST`, and send back the
//! status and the body it returns. It calls nobody, so it offers `pull` and held reads, and no `push`. It serves no TLS and
//! counts nothing per network address: what stands in front of it does (H3, H15).
//!
//! Everything a call checks and changes is one transaction of a [`Store`]. Nothing is kept of a key, a ticket or an
//! identifier but its fingerprint (A210).
//!
//! **Whoever reads the store can speak for every participant, and read what waits**: the attachments' secrets and the
//! messages are in it as they are. Let its owner alone read it, and keep it out of backups and synchronised folders. It is
//! not encrypted here: the key would lie beside it.
//!
//! One process at a time: a held read hears what this process receives, and not what another writes in the same file. The
//! application is asked inside the transaction, so **a slow [`Application`] holds everybody up**: let it read and write near
//! by, and never wait for a network.
//!
//! Every call blocks its thread, a held read above all: an asynchronous server gives each one a thread that may wait.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod store;

pub use store::{Kept, MemoryStore, Store, Unavailable};

use ad_hoc_ab_ante_http::{
    check_expected, held_event, verify, HttpRefusal, Message, Outcome, Page, SolicitationMsg,
    MESSAGE_MAX, TOLERANCE_S,
};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, ThreadId};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use subtle::ConstantTimeEq as _;

/// A held read says it is alive more often than the shortest idle limit on its path.
const KEEP_ALIVE: Duration = Duration::from_secs(15);
/// The most messages of one page: with the longest ones, a page stays under its bound.
const PAGE_MESSAGES: usize = 100;
/// What one participant may make the host keep.
const CALLS_MAX: usize = 2_000;
/// Beyond it the oldest answer is forgotten, and nobody refused.
const RECEIVED_MAX: usize = 256;
/// See [`CALLS_MAX`].
const QUEUE_MAX: usize = 1_000;
/// What a language of the three could not read back is never kept: a larger integer, or an answer nested deeper.
const INTEGER_MAX: u64 = (1 << 53) - 1;
/// See [`INTEGER_MAX`].
const DEEPEST: usize = 32;
/// An invitation that ended is still known for a day, to say so to whoever shows its key.
const ENDED_KNOWN_S: u64 = 86_400;

// ── What is kept ────────────────────────────────────────────────────────────────────────────────────────────────────

/// A half as the store writes it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    AbAnte,
    AdHoc,
}

impl Way {
    const BOTH: [Way; 2] = [Way::AbAnte, Way::AdHoc];

    const fn word(self) -> &'static str {
        match self {
            Way::AbAnte => "ab_ante",
            Way::AdHoc => "ad_hoc",
        }
    }

    fn of(word: &Value) -> Result<Way, Stop> {
        Way::BOTH
            .into_iter()
            .find(|w| word == w.word())
            .ok_or(Stop::Refused)
    }
}

#[derive(Serialize, Deserialize, Clone, Copy)]
struct PerHalf {
    ab_ante: u64,
    ad_hoc: u64,
}

impl PerHalf {
    fn of(&mut self, way: Way) -> &mut u64 {
        match way {
            Way::AbAnte => &mut self.ab_ante,
            Way::AdHoc => &mut self.ad_hoc,
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Invitation {
    spaces: Vec<String>,
    seats: usize,
    many: bool,
    until: u64,
}

#[derive(Serialize, Deserialize)]
struct Participant {
    spaces: Vec<String>,
    until: u64,
    next: PerHalf,
    lost: PerHalf,
}

impl Participant {
    fn new(spaces: &[String], until: u64) -> Self {
        Participant {
            spaces: spaces.to_vec(),
            until,
            next: PerHalf {
                ab_ante: 1,
                ad_hoc: 1,
            },
            lost: PerHalf {
                ab_ante: 0,
                ad_hoc: 0,
            },
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Ticket {
    invitation: String,
    participant: String,
    spaces: Vec<String>,
    secret: String,
    until: u64,
    since: u64,
    used: bool,
    tag: String,
    past: PerHalf,
}

impl Ticket {
    fn secret(&self) -> Result<Vec<u8>, Stop> {
        B64.decode(&self.secret).map_err(|_| Stop::Silent)
    }

    /// The rank in a cursor of this ticket.
    fn rank_after(&self, cursor: &str) -> Option<u64> {
        let (tag, rank) = cursor.split_once('-')?;
        let digits = (1..=16).contains(&rank.len()) && rank.bytes().all(|b| b.is_ascii_digit());
        (tag == self.tag && digits)
            .then(|| rank.parse().ok())
            .flatten()
    }
}

#[derive(Serialize, Deserialize)]
struct Question {
    wire: String,
    until: u64,
    closed: bool,
}

#[derive(Serialize, Deserialize)]
struct Waiting {
    wire: String,
    until: u64,
    question: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct Received {
    same: String,
    answer: Map<String, Value>,
    until: u64,
    rank: u64,
}

/// What ends at an hour: all that [`Host::sweep`] needs to read of it.
#[derive(Deserialize)]
struct Ends {
    until: u64,
}

fn get<T: DeserializeOwned>(
    kept: &dyn Kept,
    table: &str,
    key: &str,
) -> Result<Option<T>, Unavailable> {
    kept.get(table, key)?.map(typed).transpose()
}

fn all<T: DeserializeOwned>(
    kept: &dyn Kept,
    table: &str,
    start: &str,
) -> Result<Vec<(String, T)>, Unavailable> {
    let rows = kept.all(table, start)?;
    rows.into_iter().map(|(k, v)| Ok((k, typed(v)?))).collect()
}

fn typed<T: DeserializeOwned>(value: Value) -> Result<T, Unavailable> {
    serde_json::from_value(value).map_err(|_| Unavailable)
}

fn put<T: Serialize>(
    kept: &mut dyn Kept,
    table: &str,
    key: &str,
    value: &T,
) -> Result<(), Unavailable> {
    kept.put(
        table,
        key,
        &serde_json::to_value(value).map_err(|_| Unavailable)?,
    )
}

// ── The rules ───────────────────────────────────────────────────────────────────────────────────────────────────────

/// Why a call stops.
enum Stop {
    /// Said by its name, to whoever has proven something: a valid ticket, or a genuine key.
    Named(u16, &'static str),
    /// The store or the application did not answer.
    Silent,
    /// One refusal, the same for every cause (A211).
    Refused,
}

impl From<Unavailable> for Stop {
    fn from(_: Unavailable) -> Self {
        Stop::Silent
    }
}

impl From<HttpRefusal> for Stop {
    fn from(_: HttpRefusal) -> Self {
        Stop::Refused
    }
}

impl From<serde_json::Error> for Stop {
    fn from(_: serde_json::Error) -> Self {
        Stop::Refused
    }
}

impl Stop {
    fn said(&self) -> (u16, String) {
        let (status, code) = match self {
            Stop::Named(status, code) => (*status, *code),
            Stop::Silent => (503, "UNAVAILABLE"),
            Stop::Refused => (400, "ATTACHMENT_REFUSED"),
        };
        (status, json!({ "code": code }).to_string())
    }
}

/// Why a gesture of the application is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostRefusal {
    /// No space, no seat, or an end that is past.
    Invitation,
    /// Nobody there by that name, a question already asked, or one that has lapsed.
    Question,
    /// Neither a notice nor a statement, or a message that no reader would take.
    Message,
    /// The store did not answer, or the host was called from inside its own transaction: use [`Room`] there.
    Unavailable,
}

impl std::fmt::Display for HostRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let what = match self {
            HostRefusal::Invitation => "invitation",
            HostRefusal::Question => "question",
            HostRefusal::Message => "message",
            HostRefusal::Unavailable => return Unavailable.fmt(f),
        };
        write!(f, "refused: {what}")
    }
}

impl std::error::Error for HostRefusal {}

impl From<Unavailable> for HostRefusal {
    fn from(_: Unavailable) -> Self {
        HostRefusal::Unavailable
    }
}

/// What the application answers for. It is asked inside the transaction, where the host itself refuses to be called; a panic
/// there is no answer.
pub trait Application: Send + Sync {
    /// May this message still pass, at the instant it leaves or is received (H14): a withdrawal, an agreement? On an
    /// error, nothing passes (H13).
    fn allowed(&self, participant: &str, message: &Message) -> Result<bool, Unavailable>;

    /// Keeps a reply (with its question), an ask or an observation, and gives a JSON object. On an error nothing is kept and
    /// the token stays good. If the process stops between it and the end of the transaction the same message comes again:
    /// **recognise it by its `id`**. An answer the other languages could not read is refused as no answer: an integer beyond
    /// 2^53 - 1, or more than 32 levels.
    ///
    /// To publish from here, use `room`, which writes in the same transaction. The host itself would refuse.
    fn record(
        &self,
        room: &mut Room<'_>,
        participant: &str,
        message: &Message,
        question: Option<&SolicitationMsg>,
    ) -> Result<Map<String, Value>, Unavailable>;
}

/// The host, from inside [`Application::record`].
pub struct Room<'a> {
    kept: &'a mut dyn Kept,
    host: &'a Host,
}

impl Room<'_> {
    /// See [`Host::address`].
    pub fn address(
        &mut self,
        participant: &str,
        question: SolicitationMsg,
    ) -> Result<(), HostRefusal> {
        let (id, until) = (question.id.clone(), question.expiry.deadline.raw());
        let wire = Message::Solicitation(question)
            .to_wire()
            .map_err(|_| HostRefusal::Message)?;
        let place = format!("{participant}/{}", print(&[&id]));
        let who = get::<Participant>(self.kept, "participants", participant)?;
        let known = self.kept.get("questions", &place)?.is_some();
        let (Some(mut who), false) = (who, known || until <= self.host.now()) else {
            return Err(HostRefusal::Question);
        };
        let question = Question {
            wire: wire.clone(),
            until,
            closed: false,
        };
        put(self.kept, "questions", &place, &question)?;
        self.host.queue(
            self.kept,
            participant,
            &mut who,
            Way::AbAnte,
            &wire,
            Some(place),
        )?;
        Ok(())
    }

    /// See [`Host::publish`].
    pub fn publish(&mut self, message: &Message) -> Result<(), HostRefusal> {
        let (way, space) = match message {
            Message::Notice(m) => (Way::AbAnte, &m.space),
            Message::Statement(m) => (Way::AdHoc, &m.space),
            _ => return Err(HostRefusal::Message),
        };
        let wire = message.to_wire().map_err(|_| HostRefusal::Message)?;
        for (name, mut who) in all::<Participant>(self.kept, "participants", "")? {
            if covered(&who.spaces, space) {
                self.host
                    .queue(self.kept, &name, &mut who, way, &wire, None)?;
            }
        }
        Ok(())
    }
}

/// What a [`Host`] is given besides its store and its application.
pub struct Settings {
    /// How long a message, or the answer to one, is kept, in seconds: a day.
    pub keep_s: u64,
    /// After how long a seat nobody used is freed, in seconds (H4): 60.
    pub unused_s: u64,
    /// Whether participants may send observations: no.
    pub observations: bool,
    /// The hour, in seconds: this computer's clock.
    pub clock: Box<dyn Fn() -> u64 + Send + Sync>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            keep_s: 86_400,
            unused_s: 60,
            observations: false,
            clock: Box::new(|| {
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |d| d.as_secs())
            }),
        }
    }
}

/// An invitation, as the one who gives it sees it.
#[derive(Clone, PartialEq, Eq)]
pub struct Invited {
    /// The key to give, shown once.
    pub key: String,
    /// The participant it is for.
    pub participant: String,
}

/// The side that admits others.
pub struct Host {
    store: Box<dyn Store>,
    application: Box<dyn Application>,
    name: String,
    settings: Settings,
    /// Who is inside the transaction: called again from there, the host refuses rather than wait for itself.
    inside: Mutex<Option<ThreadId>>,
    news: (Mutex<u64>, Condvar),
    streams: Mutex<HashMap<String, Arc<()>>>,
}

impl Host {
    /// `name` begins every key and every ticket.
    pub fn new(
        store: impl Store + 'static,
        application: impl Application + 'static,
        name: &str,
        settings: Settings,
    ) -> Self {
        Host {
            store: Box::new(store),
            application: Box::new(application),
            name: name.to_owned(),
            settings,
            inside: Mutex::new(None),
            news: (Mutex::new(0), Condvar::new()),
            streams: Mutex::new(HashMap::new()),
        }
    }

    // — What the application does —

    /// An invitation: its key, shown once, and the participant it is for.
    ///
    /// One participant may hold several `seats`, one per tool they use: what they were asked, and what they answered, belongs
    /// to them and not to a ticket. With `many`, each seat is somebody else, known once it attaches.
    pub fn invite(
        &self,
        spaces: &[&str],
        until: u64,
        seats: usize,
        many: bool,
    ) -> Result<Invited, HostRefusal> {
        let whole = |n: u64| n <= INTEGER_MAX;
        if spaces.is_empty()
            || seats < 1
            || !whole(seats as u64)
            || until <= self.now()
            || !whole(until)
        {
            return Err(HostRefusal::Invitation);
        }
        let spaces: Vec<String> = spaces.iter().map(|s| (*s).to_owned()).collect();
        let key = format!("{}/dk_{}", self.name, hex(&drawn::<24>()?));
        let participant = print(&[&key]);
        self.within(|kept| {
            if !many {
                let who = Participant::new(&spaces, until);
                put(kept, "participants", &participant, &who)?;
            }
            let invitation = Invitation {
                spaces: spaces.clone(),
                seats,
                many,
                until,
            };
            Ok::<_, HostRefusal>(put(kept, "invitations", &participant, &invitation)?)
        })?;
        Ok(Invited { key, participant })
    }

    /// Ends an invitation, everything it attached, and what waited.
    pub fn revoke(&self, participant: &str) -> Result<(), Unavailable> {
        self.within(|kept| {
            for (name, ticket) in all::<Ticket>(kept, "tickets", "")? {
                if participant == ticket.invitation || participant == ticket.participant {
                    release(kept, &name, &ticket)?;
                }
            }
            forget(kept, participant)?;
            kept.erase("invitations", participant)
        })?;
        self.tell();
        Ok(())
    }

    /// Everybody known.
    pub fn participants(&self) -> Result<Vec<String>, Unavailable> {
        self.within(|kept| {
            let rows = kept.all("participants", "")?;
            Ok(rows.into_iter().map(|(name, _)| name).collect())
        })
    }

    /// A question to one participant. It waits for them, attached or not, until it is answered or lapses.
    pub fn address(&self, participant: &str, question: SolicitationMsg) -> Result<(), HostRefusal> {
        self.within(|kept| Room { kept, host: self }.address(participant, question.clone()))?;
        self.tell();
        Ok(())
    }

    /// A notice, or a statement, to everybody whose invitation covers its space, from now on.
    pub fn publish(&self, message: &Message) -> Result<(), HostRefusal> {
        self.within(|kept| Room { kept, host: self }.publish(message))?;
        self.tell();
        Ok(())
    }

    /// Erases what has ended. Called now and then: every reading judges by itself what has lapsed.
    pub fn sweep(&self) -> Result<(), Unavailable> {
        self.within(|kept| {
            let now = self.now();
            for (name, ticket) in all::<Ticket>(kept, "tickets", "")? {
                if !self.holds(&ticket, now) {
                    release(kept, &name, &ticket)?;
                }
            }
            for (name, who) in all::<Participant>(kept, "participants", "")? {
                if now >= who.until {
                    forget(kept, &name)?;
                } else {
                    self.trim(kept, &name, now)?;
                }
            }
            for (table, known) in [
                ("seen", 0),
                ("questions", 0),
                ("received", 0),
                ("invitations", ENDED_KNOWN_S),
            ] {
                for (name, one) in all::<Ends>(kept, table, "")? {
                    if now >= one.until.saturating_add(known) {
                        kept.erase(table, &name)?;
                    }
                }
            }
            Ok(())
        })
    }

    // — The door —

    /// Answers one `POST`: the path under the base address, and the body as received. Gives a status and a body.
    pub fn handle(&self, path: &str, headers: &[(&str, &str)], raw: &str) -> (u16, String) {
        let door = path.trim_start_matches('/');
        let answer = bounded(raw).and_then(|()| {
            self.within(|kept| match door {
                "key/attach" => self.attach(kept, headers, raw),
                "key/detach" => self.detach(kept, headers, raw),
                "read" => self.read(kept, headers, raw),
                "reply" => self.reply(kept, headers, raw),
                "ask" => self.incoming(kept, headers, raw, "ask"),
                "observations" if self.settings.observations => {
                    self.incoming(kept, headers, raw, "observation")
                }
                _ => Err(Stop::Refused),
            })
        });
        match answer {
            Ok(answer) => {
                if door != "read" {
                    self.tell();
                }
                (200, Value::Object(answer).to_string())
            }
            Err(stop) => stop.said(),
        }
    }

    /// A `read` kept open (`accept: text/event-stream`): the pieces to send as they come, each flushed, with the status 200;
    /// or a refusal's status and its body. Drop it when the reader has left.
    pub fn hold(&self, headers: &[(&str, &str)], raw: &str) -> Result<Held<'_>, (u16, String)> {
        let opened = bounded(raw).and_then(|()| {
            self.within(|kept| {
                let way = Way::of(&object(raw, ["half"])?["half"])?;
                let now = self.now();
                let (name, ticket) = self.admit(kept, headers, raw, now)?;
                let cursor = header(headers, "last-event-id").ok().map(str::to_owned);
                // Refused, or lapsed, before anything is answered.
                self.waiting(kept, &ticket, way, cursor.as_deref(), now)?;
                Ok::<_, Stop>((name, way, cursor, now))
            })
        });
        let (name, way, cursor, now) = opened.map_err(|stop| stop.said())?;
        let mine = Arc::new(());
        // One stream per ticket: this one takes the other's place (H6).
        locked(&self.streams).insert(name.clone(), Arc::clone(&mine));
        self.tell();
        Ok(Held {
            host: self,
            name,
            mine,
            way,
            cursor,
            end: now + TOLERANCE_S,
            quiet: None,
        })
    }

    fn tell(&self) {
        *locked(&self.news.0) += 1;
        self.news.1.notify_all();
    }

    fn now(&self) -> u64 {
        (self.settings.clock)()
    }

    /// One transaction: what `work` wrote is kept if it gives `Ok`, and undone otherwise.
    fn within<T, E: From<Unavailable>>(
        &self,
        mut work: impl FnMut(&mut dyn Kept) -> Result<T, E>,
    ) -> Result<T, E> {
        let me = thread::current().id();
        if *locked(&self.inside) == Some(me) {
            return Err(Unavailable.into());
        }
        let mut given = None;
        let opened = self.store.open(&mut |kept| {
            *locked(&self.inside) = Some(me);
            let _out = Leaves(&self.inside);
            let said = work(kept);
            let keep = said.is_ok();
            given = Some(said);
            keep
        });
        match given {
            Some(Err(stop)) => Err(stop),
            Some(Ok(said)) => opened.map(|()| said).map_err(E::from),
            None => Err(Unavailable.into()),
        }
    }

    // — Seats —

    /// A ticket nobody has used within a short time lapses, and its seat with it (H4).
    fn holds(&self, ticket: &Ticket, now: u64) -> bool {
        now < ticket.until && (ticket.used || now < ticket.since + self.settings.unused_s)
    }

    fn attach(
        &self,
        kept: &mut dyn Kept,
        headers: &[(&str, &str)],
        raw: &str,
    ) -> Result<Map<String, Value>, Stop> {
        let now = self.now();
        let name = print(&[header(headers, "x-ab-ante-key")?]);
        let invitation: Invitation = get(kept, "invitations", &name)?.ok_or(Stop::Refused)?;
        let said = object(raw, ["platform", "endpoint", "spaces", "ab_ante", "ad_hoc"])?;
        if now >= invitation.until {
            return Err(Stop::Named(410, "INVITATION_ENDED"));
        }
        let platforms = ["webhook", "n8n", "zapier", "make"];
        let asked = said["spaces"].as_array().ok_or(Stop::Refused)?;
        let asked: Option<Vec<&str>> = asked.iter().map(Value::as_str).collect();
        let asked = asked.ok_or(Stop::Refused)?;
        if !platforms.iter().any(|p| said["platform"] == *p)
            || !said["endpoint"].is_null()
            || said["ab_ante"] != "pull"
            || said["ad_hoc"] != "pull"
        {
            return Err(Stop::Refused);
        }
        let spaces: Vec<String> = asked
            .into_iter()
            .filter(|s| covered(&invitation.spaces, s))
            .map(str::to_owned)
            .collect();
        if spaces.is_empty() {
            return Err(Stop::Refused);
        }
        // The seats are counted from the tickets that hold, in the transaction that adds one: none is taken twice (H1),
        // and none stays taken by nobody (H2).
        let mut taken = 0;
        for (n, t) in all::<Ticket>(kept, "tickets", "")? {
            if t.invitation != name {
                continue;
            }
            if self.holds(&t, now) {
                taken += 1;
            } else {
                release(kept, &n, &t)?;
            }
        }
        if taken >= invitation.seats {
            return Err(Stop::Named(409, "SESSION_FULL"));
        }
        let attachment = format!("{}/{}", self.name, hex(&drawn::<16>()?));
        let secret = B64.encode(drawn::<32>()?);
        let held = print(&[&attachment]);
        if invitation.many {
            let who = Participant::new(&invitation.spaces, invitation.until);
            put(kept, "participants", &held, &who)?;
        }
        let participant = if invitation.many {
            held.clone()
        } else {
            name.clone()
        };
        let ticket = Ticket {
            invitation: name,
            participant,
            spaces,
            secret: secret.clone(),
            until: invitation.until,
            since: now,
            used: false,
            tag: hex(&drawn::<8>()?),
            past: PerHalf {
                ab_ante: 0,
                ad_hoc: 0,
            },
        };
        put(kept, "tickets", &held, &ticket)?;
        let mut answer = Map::new();
        answer.insert("attachment".into(), attachment.into());
        answer.insert("secret".into(), format!("whsec_{secret}").into());
        if self.settings.observations {
            answer.insert("observe".into(), "observations".into());
        }
        Ok(answer)
    }

    fn detach(
        &self,
        kept: &mut dyn Kept,
        headers: &[(&str, &str)],
        raw: &str,
    ) -> Result<Map<String, Value>, Stop> {
        let said = object(raw, ["ticket"])?;
        let ticket = said["ticket"].as_str().ok_or(Stop::Refused)?;
        let name = print(&[&format!("{}/{ticket}", self.name)]);
        let ticket: Ticket = get(kept, "tickets", &name)?.ok_or(Stop::Refused)?;
        let key = print(&[header(headers, "x-ab-ante-key")?]);
        if ticket.invitation != key || !self.holds(&ticket, self.now()) {
            return Err(Stop::Refused);
        }
        release(kept, &name, &ticket)?;
        Ok(Map::from_iter([("detached".to_owned(), true.into())]))
    }

    /// A signed call, accepted once (H12): remembered for twice the tolerance, its time being good before and after.
    fn admit(
        &self,
        kept: &mut dyn Kept,
        headers: &[(&str, &str)],
        raw: &str,
        now: u64,
    ) -> Result<(String, Ticket), Stop> {
        let name = print(&[header(headers, "x-ab-ante-attachment")?]);
        let mut ticket: Ticket = get(kept, "tickets", &name)?.ok_or(Stop::Refused)?;
        if !self.holds(&ticket, now) {
            return Err(Stop::Refused);
        }
        let call = header(headers, "webhook-id")?;
        let time = header(headers, "webhook-timestamp")?;
        let signature = header(headers, "webhook-signature")?;
        verify(
            &ticket.secret()?,
            call,
            time,
            signature,
            raw,
            now,
            TOLERANCE_S,
        )?;
        let mut calls = 0;
        for (known, seen) in all::<Ends>(kept, "seen", &format!("{name}/"))? {
            if now >= seen.until {
                kept.erase("seen", &known)?;
            } else {
                calls += 1;
            }
        }
        let place = format!("{name}/{}", print(&[call]));
        if kept.get("seen", &place)?.is_some() || calls >= CALLS_MAX {
            return Err(Stop::Refused);
        }
        kept.put("seen", &place, &json!({ "until": now + 2 * TOLERANCE_S }))?;
        if !ticket.used {
            ticket.used = true;
            put(kept, "tickets", &name, &ticket)?;
        }
        Ok((name, ticket))
    }

    // — Queues —

    fn queue(
        &self,
        kept: &mut dyn Kept,
        participant: &str,
        who: &mut Participant,
        way: Way,
        wire: &str,
        question: Option<String>,
    ) -> Result<(), Unavailable> {
        let rank = *who.next.of(way);
        *who.next.of(way) = rank + 1;
        put(kept, "participants", participant, who)?;
        let waiting = Waiting {
            wire: wire.to_owned(),
            until: self.now().saturating_add(self.settings.keep_s),
            question,
        };
        let place = format!("{participant}/{}/{rank:016}", way.word());
        put(kept, "queues", &place, &waiting)?;
        self.trim(kept, participant, self.now()).map(|_| ())
    }

    /// Drops what everybody read, and what the window no longer keeps: the second is a loss, and is said.
    fn trim(
        &self,
        kept: &mut dyn Kept,
        participant: &str,
        now: u64,
    ) -> Result<Participant, Unavailable> {
        let mut who: Participant = get(kept, "participants", participant)?.ok_or(Unavailable)?;
        let mut tickets: Vec<Ticket> = all::<Ticket>(kept, "tickets", "")?
            .into_iter()
            .map(|(_, t)| t)
            .filter(|t| t.participant == participant && self.holds(t, now))
            .collect();
        for way in Way::BOTH {
            let past = tickets.iter_mut().map(|t| *t.past.of(way)).min();
            let entries: Vec<(String, Waiting)> =
                all(kept, "queues", &format!("{participant}/{}/", way.word()))?;
            let over = entries.len().saturating_sub(QUEUE_MAX);
            for (n, (name, entry)) in entries.iter().enumerate() {
                let rank = rank_of(name)?;
                let (done, lost) = if let Some(place) = &entry.question {
                    // It waits for its answer.
                    let question: Option<Question> = get(kept, "questions", place)?;
                    let over = question.map_or(true, |q| q.closed || now >= q.until);
                    (over, false)
                } else {
                    let done = rank <= past.unwrap_or(0);
                    (done, !done && (now >= entry.until || n < over))
                };
                if done || lost {
                    kept.erase("queues", name)?;
                }
                if lost {
                    *who.lost.of(way) = rank.max(*who.lost.of(way));
                }
            }
        }
        put(kept, "participants", participant, &who)?;
        Ok(who)
    }

    /// What follows a cursor. The cursor is this ticket's, and of no use to another.
    fn waiting(
        &self,
        kept: &mut dyn Kept,
        ticket: &Ticket,
        way: Way,
        cursor: Option<&str>,
        now: u64,
    ) -> Result<Vec<(String, Message)>, Stop> {
        let mut who = self.trim(kept, &ticket.participant, now)?;
        let after = match cursor {
            None => 0,
            Some(cursor) => ticket
                .rank_after(cursor)
                .filter(|after| (*who.lost.of(way)..*who.next.of(way)).contains(after))
                .ok_or(Stop::Named(410, "READ_LAPSED"))?,
        };
        let mut out = Vec::new();
        let start = format!("{}/{}/", ticket.participant, way.word());
        for (name, entry) in all::<Waiting>(kept, "queues", &start)? {
            let rank = rank_of(&name)?;
            if rank <= after {
                continue;
            }
            let message = Message::from_wire(&entry.wire)?;
            // Judged now, and not when it was queued (H14).
            if space_of(&message).is_some_and(|s| covered(&ticket.spaces, s))
                && self.allowed(&ticket.participant, &message)?
            {
                out.push((format!("{}-{rank}", ticket.tag), message));
                if out.len() == PAGE_MESSAGES {
                    break;
                }
            }
        }
        Ok(out)
    }

    fn read(
        &self,
        kept: &mut dyn Kept,
        headers: &[(&str, &str)],
        raw: &str,
    ) -> Result<Map<String, Value>, Stop> {
        let said = object(raw, ["half", "cursor"])?;
        let now = self.now();
        let (name, mut ticket) = self.admit(kept, headers, raw, now)?;
        let way = Way::of(&said["half"])?;
        let cursor = match &said["cursor"] {
            Value::Null => None,
            Value::String(cursor) => Some(cursor.as_str()),
            _ => return Err(Stop::Refused),
        };
        let waiting = self.waiting(kept, &ticket, way, cursor, now)?;
        // Coming back with a cursor says that what came before was applied (H5).
        if let Some(after) = cursor.and_then(|c| ticket.rank_after(c)) {
            *ticket.past.of(way) = after.max(*ticket.past.of(way));
            put(kept, "tickets", &name, &ticket)?;
        }
        let last = match (waiting.last(), cursor) {
            (Some((last, _)), _) => last.clone(),
            (None, Some(cursor)) => cursor.to_owned(),
            (None, None) => {
                let who = get::<Participant>(kept, "participants", &ticket.participant)?;
                let mut who = who.ok_or(Stop::Silent)?;
                format!("{}-{}", ticket.tag, who.lost.of(way))
            }
        };
        let page = Page {
            messages: waiting.into_iter().map(|(_, m)| m).collect(),
            cursor: last,
        };
        Ok(Map::from_iter([(
            "page".to_owned(),
            page.to_wire()?.into(),
        )]))
    }

    // — What comes in —

    fn reply(
        &self,
        kept: &mut dyn Kept,
        headers: &[(&str, &str)],
        raw: &str,
    ) -> Result<Map<String, Value>, Stop> {
        let now = self.now();
        let (_, ticket) = self.admit(kept, headers, raw, now)?;
        let message = Message::from_wire(raw)?;
        let Message::Reply(reply) = &message else {
            return Err(Stop::Refused);
        };
        let participant = &ticket.participant;
        let place = format!("{participant}/{}", print(&[message.kind(), &reply.id]));
        if let Some(answer) = known(kept, &place, raw)? {
            return Ok(answer);
        }
        let name = format!("{participant}/{}", print(&[&reply.solicitation]));
        let mut asked: Question = get(kept, "questions", &name)?.ok_or(Stop::Refused)?;
        let Message::Solicitation(question) = Message::from_wire(&asked.wire)? else {
            return Err(Stop::Silent);
        };
        let token = question.answer.as_deref().ok_or(Stop::Refused)?;
        let same: bool = token.as_bytes().ct_eq(reply.answer.as_bytes()).into();
        if asked.closed || now >= asked.until || !same {
            return Err(Stop::Refused);
        }
        check_expected(reply, &question)?;
        let answer = self.keep(kept, &place, participant, &message, raw, Some(&question))?;
        // Cancelling decides nothing (H10).
        if reply.outcome != Outcome::Cancel {
            asked.closed = true; // after the record, in the same transaction (H8)
            put(kept, "questions", &name, &asked)?;
        }
        Ok(answer)
    }

    fn incoming(
        &self,
        kept: &mut dyn Kept,
        headers: &[(&str, &str)],
        raw: &str,
        kind: &str,
    ) -> Result<Map<String, Value>, Stop> {
        let (_, ticket) = self.admit(kept, headers, raw, self.now())?;
        let message = Message::from_wire(raw)?;
        let covers_it = space_of(&message).is_some_and(|s| covered(&ticket.spaces, s));
        if message.kind() != kind || !covers_it {
            return Err(Stop::Refused);
        }
        let participant = &ticket.participant;
        let place = format!("{participant}/{}", print(&[kind, message.id()]));
        match known(kept, &place, raw)? {
            Some(answer) => Ok(answer),
            None => self.keep(kept, &place, participant, &message, raw, None),
        }
    }

    fn keep(
        &self,
        kept: &mut dyn Kept,
        place: &str,
        participant: &str,
        message: &Message,
        raw: &str,
        question: Option<&SolicitationMsg>,
    ) -> Result<Map<String, Value>, Stop> {
        if !self.allowed(participant, message)? {
            return Err(Stop::Refused);
        }
        let answer = {
            let mut room = Room {
                kept: &mut *kept,
                host: self,
            };
            let record = || {
                self.application
                    .record(&mut room, participant, message, question)
            };
            catch_unwind(AssertUnwindSafe(record)).map_err(|_| Unavailable)??
        };
        if !answer.values().all(|value| fits(value, 1)) {
            return Err(Stop::Silent);
        }
        let now = self.now();
        let mut former: Vec<(String, Received)> =
            all(kept, "received", &format!("{participant}/"))?;
        former.sort_by_key(|(_, one)| one.rank);
        let rank = former.last().map_or(1, |(_, last)| last.rank + 1);
        for (n, (name, one)) in former.iter().enumerate() {
            if now >= one.until || n + RECEIVED_MAX <= former.len() {
                kept.erase("received", name)?;
            }
        }
        let received = Received {
            same: print(&[raw]),
            answer: answer.clone(),
            until: now.saturating_add(self.settings.keep_s),
            rank,
        };
        put(kept, "received", place, &received)?;
        Ok(answer)
    }

    fn allowed(&self, participant: &str, message: &Message) -> Result<bool, Unavailable> {
        let asked = || self.application.allowed(participant, message);
        catch_unwind(AssertUnwindSafe(asked)).map_err(|_| Unavailable)?
    }
}

/// The pieces of a held read, one after the other. Asking for the next one waits: for a message, or for the time to say that
/// the stream is alive. It ends with its ticket, when another one takes its place, or after the tolerance.
pub struct Held<'a> {
    host: &'a Host,
    name: String,
    mine: Arc<()>,
    way: Way,
    cursor: Option<String>,
    end: u64,
    /// What had been told when nothing was left to send.
    quiet: Option<u64>,
}

impl Iterator for Held<'_> {
    type Item = String;

    fn next(&mut self) -> Option<String> {
        let host = self.host;
        if let Some(heard) = self.quiet.take() {
            let count = locked(&host.news.0);
            let same = |count: &mut u64| *count == heard;
            drop(host.news.1.wait_timeout_while(count, KEEP_ALIVE, same));
        }
        // The count is read before the store, and the two locks are never held together.
        let heard = *locked(&host.news.0);
        let next = host.within(|kept| {
            // Asked again at every event and every line: a stream never outlives what admitted it (D24).
            let now = host.now();
            let ticket: Ticket = get(kept, "tickets", &self.name)?.ok_or(Stop::Refused)?;
            if now >= self.end || !self.holds_its_place() || !host.holds(&ticket, now) {
                return Err(Stop::Refused);
            }
            let waiting = host.waiting(kept, &ticket, self.way, self.cursor.as_deref(), now)?;
            let Some((cursor, message)) = waiting.into_iter().next() else {
                return Ok(None);
            };
            // The same, written again.
            let id = print(&[&self.name, message.kind(), message.id()]);
            let id = format!("msg_{}", &id[..24]);
            let event = held_event(&ticket.secret()?, &id, now, &message, &cursor)?;
            Ok(Some((cursor, event)))
        });
        match next {
            Ok(Some((cursor, event))) => {
                self.cursor = Some(cursor);
                Some(event)
            }
            Ok(None) => {
                self.quiet = Some(heard);
                Some(": \n".to_owned())
            }
            Err(_) => None, // the next opening says why
        }
    }
}

impl Held<'_> {
    fn holds_its_place(&self) -> bool {
        let streams = locked(&self.host.streams);
        streams
            .get(&self.name)
            .is_some_and(|now| Arc::ptr_eq(now, &self.mine))
    }
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        if self.holds_its_place() {
            locked(&self.host.streams).remove(&self.name);
        }
    }
}

/// Says, whatever happens, that nobody is inside any more.
struct Leaves<'a>(&'a Mutex<Option<ThreadId>>);

impl Drop for Leaves<'_> {
    fn drop(&mut self) {
        *locked(self.0) = None;
    }
}

/// A space covers itself and its own levels, never its look-alikes (H7).
pub fn covers(space: &str, asked: &str) -> bool {
    asked
        .strip_prefix(space)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', ':']))
}

fn covered(spaces: &[String], asked: &str) -> bool {
    spaces.iter().any(|s| covers(s, asked))
}

fn space_of(message: &Message) -> Option<&str> {
    match message {
        Message::Notice(m) => Some(&m.space),
        Message::Solicitation(m) => Some(&m.space),
        Message::Statement(m) => Some(&m.space),
        Message::Observation(m) => Some(&m.space),
        Message::Ask(m) => Some(&m.space),
        Message::Reply(_) => None,
    }
}

/// The answer given to the same message before, if any. It is known by its own `id`, within its participant (H9).
fn known(kept: &dyn Kept, place: &str, raw: &str) -> Result<Option<Map<String, Value>>, Stop> {
    match get::<Received>(kept, "received", place)? {
        None => Ok(None),
        Some(before) => {
            let same: bool = before
                .same
                .as_bytes()
                .ct_eq(print(&[raw]).as_bytes())
                .into();
            same.then_some(Some(before.answer)).ok_or(Stop::Refused)
        }
    }
}

fn release(kept: &mut dyn Kept, name: &str, ticket: &Ticket) -> Result<(), Unavailable> {
    kept.erase("tickets", name)?;
    erase_all(kept, "seen", name)?;
    if ticket.participant == name {
        forget(kept, name)?;
    }
    Ok(())
}

fn forget(kept: &mut dyn Kept, participant: &str) -> Result<(), Unavailable> {
    kept.erase("participants", participant)?;
    for table in ["queues", "questions", "received"] {
        erase_all(kept, table, participant)?;
    }
    Ok(())
}

fn erase_all(kept: &mut dyn Kept, table: &str, of: &str) -> Result<(), Unavailable> {
    for (name, _) in kept.all(table, &format!("{of}/"))? {
        kept.erase(table, &name)?;
    }
    Ok(())
}

/// Whether the three languages read this JSON value back as it is.
fn fits(value: &Value, deep: usize) -> bool {
    match value {
        Value::Number(n) => match (n.as_i64(), n.as_u64(), n.as_f64()) {
            (Some(n), _, _) => n.unsigned_abs() <= INTEGER_MAX,
            (None, None, Some(n)) => n.fract() != 0.0 || n.abs() <= INTEGER_MAX as f64,
            _ => false,
        },
        Value::Array(all) => deep < DEEPEST && all.iter().all(|one| fits(one, deep + 1)),
        Value::Object(all) => deep < DEEPEST && all.values().all(|one| fits(one, deep + 1)),
        _ => true,
    }
}

fn rank_of(name: &str) -> Result<u64, Unavailable> {
    let rank = name.rsplit('/').next().and_then(|rank| rank.parse().ok());
    rank.ok_or(Unavailable)
}

/// Looked at before anything is read. What stands in front should refuse it sooner, before receiving it all.
fn bounded(raw: &str) -> Result<(), Stop> {
    if raw.len() > MESSAGE_MAX {
        Err(Stop::Refused)
    } else {
        Ok(())
    }
}

fn header<'a>(headers: &[(&str, &'a str)], name: &str) -> Result<&'a str, Stop> {
    let found = headers
        .iter()
        .rev()
        .find(|(n, _)| n.eq_ignore_ascii_case(name));
    found.map(|(_, value)| *value).ok_or(Stop::Refused)
}

/// A JSON object with these keys and no other.
fn object<const N: usize>(raw: &str, keys: [&str; N]) -> Result<Map<String, Value>, Stop> {
    let said: Map<String, Value> = serde_json::from_str(raw)?;
    if said.len() == N && keys.iter().all(|k| said.contains_key(*k)) {
        Ok(said)
    } else {
        Err(Stop::Refused)
    }
}

/// The fingerprint of an identifier or a key (A210). Each part is preceded by its length.
fn print(parts: &[&str]) -> String {
    let mut hash = Sha256::new();
    for part in parts {
        hash.update((part.len() as u32).to_be_bytes());
        hash.update(part);
    }
    hex(&hash.finalize())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn drawn<const N: usize>() -> Result<[u8; N], Unavailable> {
    let mut bytes = [0; N];
    getrandom::getrandom(&mut bytes).map_err(|_| Unavailable)?;
    Ok(bytes)
}

/// What these locks guard is whole between two lines: a panic elsewhere breaks nothing in it.
fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
