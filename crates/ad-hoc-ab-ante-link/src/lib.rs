//! ad hoc & ab ante: a private link between two programs, over any road that carries text.
//!
//! ```no_run
//! # use ad_hoc_ab_ante_link::*; use std::time::Duration;
//! # fn send(_: &str) {} fn ask(_: &str) -> bool { true } fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let a = listen(Offer::on(["chat"]), Given::new(send).confirm(ask))?; // a.invite(): give it to the other side
//! # let invite = a.invite().unwrap().to_string();
//! let b = connect(&invite, Given::new(send).confirm(ask))?; // terms(&invite, &[]) says what it allows
//! a.subscribe("chat", |data| println!("{data}"), false)?;
//! b.publish("chat", "hello")?;
//! a.subscribe("chat", |list| list, true)?;
//! let answer = b.call("chat", 3)?.wait(Duration::from_secs(30))?;
//! a.close();
//! let next = b.reversible(|offer, given| (offer, given))?; // over, and from the other end this time: next.invite()
//! # Ok(()) }
//! ```
//!
//! `send(text)` carries a text to the other side; give [`Link::receive`] what comes from it, in order. `confirm(digits)` asks the person
//! whether the other side reads the same six digits, and gives true or false. A road that was cut and carries again calls [`Link::back`]: what the
//! other side did not read is given again.
//!
//! At the hour both signed, a thread of the link's own ends it and erases its keys, with nobody having to act.
//!
//! In Rust, the keys are zeroed when the link ends. Texts, and copies the compiler left on the stack, may stay in memory for a while.
//!
//! The words are those of the Node and Python packages, and so are the refusals. A link in Rust and a link there understand each other.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

use std::collections::{BTreeMap, VecDeque};
use std::error::Error;
use std::fmt;
use std::future::Future;
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::pin::Pin;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError, Weak};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use ad_hoc_ab_ante_core::Timestamp;
use ad_hoc_ab_ante_http::{Message, StatementMsg, Thread};
use ad_hoc_ab_ante_zone::{Agreement, GuestNext, HostNext};
use serde_json::value::RawValue;
use serde_json::Map;
use zeroize::Zeroizing;

/// What crosses a link, and how to write it.
pub use serde_json::{json, Value};

mod agreed;
mod meeting;
mod used;

use agreed::{invitation, lettered, read, unlettered, waits, Facts, Invited, INVITE};
pub use agreed::{long, short, terms, Side, Stays, Terms};
use meeting::{Arriving, AtDoor, Inside};
pub use used::{Used, UsedFolder, UsedHere};

/// How long a sealed text may take on the road.
const LETTER: u64 = 900;
/// The longest text to seal, in bytes: all are filled up to it, so that no size says anything.
const MATTER: usize = ad_hoc_ab_ante_zone::MATTER;
/// The most texts that wait for the link to open.
const WAITING: usize = 1_000;
/// The greatest number the three languages read alike: 2^53 - 1.
const MOST: f64 = 9_007_199_254_740_991.0;
/// The most levels, one inside the other.
const DEEP: usize = 100;
/// The greatest number of a letter.
const LAST: u64 = 9_007_199_254_740_991;
/// The most letters one message may take.
const PIECES: usize = 64;
/// The most letters given to the road that the other side has not read yet.
const UNREAD: usize = 12;
/// The letters read after which the other side is told so.
const MANY: usize = 6;
/// How long after the last letter read the other side is told so.
const SOON: Duration = Duration::from_secs(2);
/// The least time between two service words, unless so many letters were read, and between two answers of the meeting given again.
const EVERY: Duration = Duration::from_secs(1);
/// The least time before the same letter is given again, unless the road came back.
const TWICE: Duration = Duration::from_secs(5);
/// How many seconds what is not read waits before the other side is asked, then asked again.
const ASKS: [u64; 5] = [5, 10, 20, 40, 60];
/// The letters of a piece: they cost nothing once inside a text.
const BASE64: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Why something was refused, by name: the names of the protocol, the same in every language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    reason: String,
    over: Option<usize>,
    missing: Option<u64>,
}

impl Refused {
    fn new(reason: &str) -> Refused {
        Refused {
            reason: reason.to_string(),
            over: None,
            missing: None,
        }
    }

    /// For `Lost`: how many letters never came.
    pub fn missing(&self) -> Option<u64> {
        self.missing
    }

    /// For `TooLong`: how many bytes too many.
    pub fn over(&self) -> Option<usize> {
        self.over
    }

    /// The name, for example `Closed` or `UnknownTopic`.
    pub fn reason(&self) -> &str {
        &self.reason
    }
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.reason)
    }
}

impl Error for Refused {}

/// What your own functions may fail with.
pub type Failure = Box<dyn Error + Send + Sync>;

// ── Hours, random bytes, texts

#[cfg(test)]
thread_local! {
    /// How many seconds the clock of this thread is set ahead, in a trial.
    static SHIFT: std::cell::Cell<i64> = const { std::cell::Cell::new(0) };
    /// The time passed for this thread, in a trial that makes it pass.
    static PASSED: std::cell::Cell<Option<Duration>> = const { std::cell::Cell::new(None) };
    /// Whether the system of this thread gives no random bytes, in a trial.
    static DRY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn since() -> Duration {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    #[cfg(test)]
    let now = Duration::from_secs(now.as_secs().saturating_add_signed(SHIFT.get()));
    now
}

fn clock() -> u64 {
    since().as_secs()
}

/// The time passed since the first look: it never goes back, whatever is done to the clock.
fn passed() -> Duration {
    #[cfg(test)]
    if let Some(passed) = PASSED.get() {
        return passed;
    }
    static FIRST: OnceLock<Instant> = OnceLock::new();
    FIRST.get_or_init(Instant::now).elapsed()
}

fn at(seconds: u64) -> Timestamp {
    Timestamp::from_raw(seconds)
}

fn now() -> Timestamp {
    at(clock())
}

/// Random bytes from the system. Without them the step stops: nothing replaces them.
fn fill(out: &mut [u8]) -> Result<(), Refused> {
    #[cfg(test)]
    if DRY.get() {
        return Err(Refused::new("NoRandom"));
    }
    getrandom::getrandom(out).map_err(|_| Refused::new("NoRandom"))
}

fn random<const N: usize>() -> Result<Zeroizing<[u8; N]>, Refused> {
    let mut out = Zeroizing::new([0u8; N]);
    fill(&mut *out)?;
    Ok(out)
}

/// What is given, as the three languages all read it, or a refusal: nothing is ever rounded on the way.
fn common(value: &Value) -> Result<(), Refused> {
    let mut left = vec![(value, 0)];
    while let Some((value, deep)) = left.pop() {
        let inside: Vec<&Value> = match value {
            Value::Number(n) if !n.as_f64().is_some_and(|n| n.abs() <= MOST) => {
                return Err(Refused::new("BadNumber"));
            }
            Value::Array(all) => all.iter().collect(),
            Value::Object(all) => all.values().collect(),
            _ => continue,
        };
        if deep == DEEP {
            return Err(Refused::new("TooDeep"));
        }
        left.extend(inside.into_iter().map(|one| (one, deep + 1)));
    }
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Option<[u8; 32]> {
    let digit = |b: u8| match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        _ => None,
    };
    let mut out = [0u8; 32];
    if text.len() != 64 {
        return None;
    }
    for (byte, two) in out.iter_mut().zip(text.as_bytes().chunks(2)) {
        *byte = digit(two[0])? << 4 | digit(two[1])?;
    }
    Some(out)
}

/// What came from outside, as an object, or a refusal: nothing is read in it before its shape is known.
fn shape(text: &str) -> Result<Map<String, Value>, Refused> {
    match serde_json::from_str(text) {
        Ok(Value::Object(read)) => Ok(read),
        _ => Err(Refused::new("Malformed")),
    }
}

/// The names of a content, and its `data`, or why it is refused.
type Content = (Map<String, Value>, Result<Value, Refused>);

/// What a statement holds, its `data` apart: what this language cannot read in it refuses that data alone, so that who called is told.
fn content(text: &str) -> Result<Content, Refused> {
    let all: BTreeMap<String, Box<RawValue>> =
        serde_json::from_str(text).map_err(|_| Refused::new("Malformed"))?;
    let with_data = all.contains_key("data");
    let mut rest = Map::new();
    let mut data = Ok(Value::Null);
    for (name, inside) in all {
        let read = serde_json::from_str::<Value>(inside.get()).map_err(|e| {
            let why = e.to_string();
            Refused::new(if why.starts_with("number out of range") {
                "BadNumber"
            } else if why.starts_with("recursion limit") {
                "TooDeep"
            } else {
                "Malformed"
            })
        });
        if name == "data" {
            data = read.and_then(|data| common(&data).map(|()| data));
        } else if ["call", "reply", "error"].contains(&name.as_str()) {
            rest.insert(name, read.map_err(|_| Refused::new("Malformed"))?);
        }
    }
    // One of the four forms, and nothing between two of them. A name that says nothing here is left aside.
    let id = |name| rest.get(name).map(|v| v.as_str().is_some_and(is_id));
    let formed = match (id("call"), id("reply"), rest.get("error")) {
        (None, None, None) | (Some(true), None, None) | (None, Some(true), None) => true,
        (None, Some(true), Some(error)) => *error == Value::Bool(true) && !with_data,
        _ => false,
    };
    if !formed {
        return Err(Refused::new("Malformed"));
    }
    Ok((rest, data))
}

/// One piece of a long content: its rank, how many there are, and its letters.
type Piece = (usize, usize, String);

/// The piece that a content is, if it is one, written in the one way there is.
fn piece(text: &str) -> Result<Option<Piece>, Refused> {
    let all: BTreeMap<String, Box<RawValue>> =
        serde_json::from_str(text).map_err(|_| malformed())?;
    let Some(rank) = all.get("piece") else {
        return Ok(None);
    };
    let [rank, of]: [usize; 2] = serde_json::from_str(rank.get()).map_err(|_| malformed())?;
    let text = all.get("text").ok_or_else(malformed)?;
    let text = serde_json::from_str(text.get()).map_err(|_| malformed())?;
    if all.len() != 2 || !(1..=of).contains(&rank) || of > PIECES {
        return Err(malformed());
    }
    Ok(Some((rank, of, text)))
}

/// How many bytes a message takes once in a letter, whatever its number.
fn size(message: &str) -> usize {
    json!({ "no": LAST, "heard": LAST, "message": message })
        .to_string()
        .len()
}

/// A number that the three languages count alike.
fn counts(said: Option<&Value>, least: u64) -> Option<u64> {
    said?.as_u64().filter(|n| (least..=LAST).contains(n))
}

fn malformed() -> Refused {
    Refused::new("Malformed")
}

fn is_id(text: &str) -> bool {
    let small = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
    text.len() == 32 && text.bytes().all(small)
}

// ── What a program gives

/// What [`listen`] proposes to the other side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    both: Vec<String>,
    host: Vec<String>,
    guest: Vec<String>,
    purpose: String,
    lasts: u64,
    enter: Option<u64>,
    keeps: Vec<Stays>,
    people: bool,
    reversible: bool,
    cites: Option<String>,
}

impl Default for Offer {
    fn default() -> Offer {
        Offer {
            both: Vec::new(),
            host: Vec::new(),
            guest: Vec::new(),
            purpose: "Talk together.".to_string(),
            lasts: 3_600,
            enter: None,
            keeps: Vec::new(),
            people: false,
            reversible: false,
            cites: None,
        }
    }
}

fn texts<T: Into<String>>(all: impl IntoIterator<Item = T>) -> Vec<String> {
    all.into_iter().map(Into::into).collect()
}

impl Offer {
    /// No topic yet: for what one side only says, [`Offer::from_host`] and [`Offer::from_guest`].
    pub fn new() -> Offer {
        Offer::default()
    }

    /// The topics on which something may pass, in both directions, and nothing else.
    pub fn on<T: Into<String>>(topics: impl IntoIterator<Item = T>) -> Offer {
        Offer {
            both: texts(topics),
            ..Offer::default()
        }
    }

    /// The topics on which only this side speaks: it publishes, and nobody calls.
    pub fn from_host<T: Into<String>>(mut self, topics: impl IntoIterator<Item = T>) -> Offer {
        self.host = texts(topics);
        self
    }

    /// Those on which only the other side speaks.
    pub fn from_guest<T: Into<String>>(mut self, topics: impl IntoIterator<Item = T>) -> Offer {
        self.guest = texts(topics);
        self
    }

    /// What it is for, in a sentence the other person will read.
    pub fn purpose(mut self, purpose: &str) -> Offer {
        self.purpose = purpose.to_string();
        self
    }

    /// How long the invitation waits, 60 to 900 seconds: fifteen minutes unless said.
    pub fn enter(mut self, seconds: u64) -> Offer {
        self.enter = Some(seconds);
        self
    }

    /// What stays after the end, signed by both, eight lines at most: nothing unless said.
    pub fn keeps(mut self, lines: impl IntoIterator<Item = Stays>) -> Offer {
        self.keeps = lines.into_iter().collect();
        self
    }

    /// True: a person is asked for on both sides, this one included. See [`Given::person`].
    pub fn people(mut self, yes: bool) -> Offer {
        self.people = yes;
        self
    }

    /// How long it lasts, in seconds: an hour unless said, 31 days at most.
    pub fn lasts(mut self, seconds: u64) -> Offer {
        self.lasts = seconds;
        self
    }

    /// True: once it is over, a later invitation may cite this agreement. [`terms`] says so to the other side.
    pub fn reversible(mut self, yes: bool) -> Offer {
        self.reversible = yes;
        self
    }

    /// The text of an agreement that is over ([`Link::agreement`]) and allowed it. Whoever saw that agreement, or the invitation that
    /// carried it, can then tell that the two go together: say it to the person before they choose it.
    pub fn cites(mut self, agreement: Option<&str>) -> Offer {
        self.cites = agreement.map(str::to_string);
        self
    }
}

/// Where used invitations are kept unless a program says.
static HERE: UsedHere = UsedHere::new();

struct Here;

impl Used for Here {
    fn read(&self, until: u64) -> Result<String, Failure> {
        HERE.read(until)
    }
    fn add(&self, line: &str, until: u64) -> Result<bool, Failure> {
        HERE.add(line, until)
    }
}

/// What a store failed with: its refusal, or that it could not keep.
fn kept(e: Failure) -> Refused {
    match e.downcast::<Refused>() {
        Ok(refused) => *refused,
        Err(_) => Refused::new("NotKept"),
    }
}

type Told<T> = Arc<dyn Fn(&Link, T) + Send + Sync>;
type Shown = Arc<dyn Fn(&Link, &str) + Send + Sync>;
type Missed = Arc<dyn Fn(&Link, &(dyn Error + 'static)) + Send + Sync>;
type Ask = Arc<dyn Fn(&str) -> bool + Send + Sync>;

/// What this program gives to a link: the road, the question to the person, and what to do when something happens.
///
/// The functions are called by the thread that calls [`Link::receive`]; `on_close`, at the hour agreed, by a thread of its own.
#[derive(Clone)]
pub struct Given {
    send: Arc<dyn Fn(&str) + Send + Sync>,
    ask: Option<Ask>,
    person: bool,
    used: Arc<dyn Used>,
    on_code: Option<Shown>,
    on_open: Option<Told<()>>,
    on_close: Option<Told<Ended>>,
    on_error: Option<Missed>,
}

impl Given {
    /// `send` carries a text to the other side.
    pub fn new(send: impl Fn(&str) + Send + Sync + 'static) -> Given {
        Given {
            send: Arc::new(send),
            ask: None,
            person: false,
            used: Arc::new(Here),
            on_code: None,
            on_open: None,
            on_close: None,
            on_error: None,
        }
    }

    /// Another road, all the rest unchanged: for [`Link::reversible`].
    pub fn send(mut self, send: impl Fn(&str) + Send + Sync + 'static) -> Given {
        self.send = Arc::new(send);
        self
    }

    /// Asks the person whether the other side reads the same six digits. Only true is a yes.
    pub fn confirm(mut self, ask: impl Fn(&str) -> bool + Send + Sync + 'static) -> Given {
        self.ask = Some(Arc::new(ask));
        self
    }

    /// True only when a person speaks here, and not a program.
    pub fn person(mut self, yes: bool) -> Given {
        self.person = yes;
        self
    }

    /// Where used invitations are kept, for [`connect`]: this program's memory unless given.
    pub fn used(mut self, used: impl Used + 'static) -> Given {
        self.used = Arc::new(used);
        self
    }

    /// Without a `confirm` function: called with the six digits. Ask the person, then call [`Link::confirm`].
    pub fn on_code(mut self, told: impl Fn(&Link, &str) + Send + Sync + 'static) -> Given {
        self.on_code = Some(Arc::new(told));
        self
    }

    /// It is open.
    pub fn on_open(mut self, told: impl Fn(&Link) + Send + Sync + 'static) -> Given {
        self.on_open = Some(Arc::new(move |link: &Link, ()| told(link)));
        self
    }

    /// It is over, and why.
    pub fn on_close(mut self, told: impl Fn(&Link, Ended) + Send + Sync + 'static) -> Given {
        self.on_close = Some(Arc::new(told));
        self
    }

    /// What came and was refused ([`Refused`]), and what your own subscribed functions failed with. The link goes on. Without it, both
    /// stay silent.
    pub fn on_error(
        mut self,
        told: impl Fn(&Link, &(dyn Error + 'static)) + Send + Sync + 'static,
    ) -> Given {
        self.on_error = Some(Arc::new(told));
        self
    }
}

impl fmt::Debug for Given {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Given").finish_non_exhaustive()
    }
}

/// What a subscribed function may give back: nothing, a value, or either with a failure.
pub trait Gives {
    /// What goes back to who called, if the function answers.
    fn given(self) -> Result<Value, Failure>;
}

impl Gives for () {
    fn given(self) -> Result<Value, Failure> {
        Ok(Value::Null)
    }
}

impl Gives for Value {
    fn given(self) -> Result<Value, Failure> {
        Ok(self)
    }
}

impl<T: Gives, E: Into<Failure>> Gives for Result<T, E> {
    fn given(self) -> Result<Value, Failure> {
        self.map_err(Into::into).and_then(Gives::given)
    }
}

// ── The answer to a call

/// The answer once it came, and who to wake.
type Coming = (Option<Result<Value, Refused>>, Option<Waker>);

#[derive(Default)]
struct Slot {
    held: Mutex<Coming>,
    ready: Condvar,
    /// When the wait ends: the link looks at it too, whatever the thread that waits is doing.
    ends: OnceLock<Instant>,
}

impl Slot {
    fn late(&self) -> bool {
        self.ends.get().is_some_and(|ends| Instant::now() >= *ends)
    }

    fn tell(&self, said: Result<Value, Refused>) {
        let mut held = hold(&self.held);
        held.0 = Some(said);
        let waker = held.1.take();
        drop(held);
        self.ready.notify_all();
        if let Some(waker) = waker {
            waker.wake();
        }
    }
}

/// The answer to a [`Link::call`], to come. [`Answer::wait`] for it, or `.await` it in a program that has a runtime. Dropped, the
/// question is forgotten, and does not leave if it had not left.
#[must_use = "the answer comes here: wait for it, or await it"]
pub struct Answer {
    id: String,
    slot: Arc<Slot>,
    link: Weak<Inner>,
}

impl Answer {
    /// Waits, at most this long. Past it, `NotSent`: it never left, and never will. Or `Timeout`: it left, and nobody knows whether the
    /// function ran. ⛔ Not in the thread that calls [`Link::receive`]: the answer comes by it.
    pub fn wait(self, longest: Duration) -> Result<Value, Refused> {
        let mut until = Instant::now().checked_add(longest);
        if let Some(until) = until {
            let _ = self.slot.ends.set(until); // the only wait: it takes the answer with it
        }
        let mut held = hold(&self.slot.held);
        loop {
            if let Some(said) = held.0.take() {
                return said;
            }
            let left = match until {
                Some(until) => until.saturating_duration_since(Instant::now()),
                None => Duration::from_secs(3_600),
            };
            if left.is_zero() {
                drop(held);
                let Some(link) = self.link.upgrade() else {
                    return Err(Refused::new("Closed"));
                };
                let given_up = hold(&link.state).forget(&self.id);
                match given_up {
                    Some(true) => return Err(Refused::new("Timeout")),
                    Some(false) => return Err(Refused::new("NotSent")),
                    None => until = None, // what became of it is coming at this very moment
                }
                held = hold(&self.slot.held);
                continue;
            }
            let waited = self.slot.ready.wait_timeout(held, left);
            held = waited.unwrap_or_else(PoisonError::into_inner).0;
        }
    }
}

impl Future for Answer {
    type Output = Result<Value, Refused>;
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let mut held = hold(&self.slot.held);
        match held.0.take() {
            Some(said) => Poll::Ready(said),
            None => {
                held.1 = Some(cx.waker().clone());
                Poll::Pending
            }
        }
    }
}

impl Drop for Answer {
    fn drop(&mut self) {
        if let Some(link) = self.link.upgrade() {
            hold(&link.state).forget(&self.id);
        }
    }
}

impl fmt::Debug for Answer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Answer").finish_non_exhaustive()
    }
}

/// What [`Link::subscribe`] gives. Dropped, the function stays subscribed.
pub struct Subscribed {
    link: Weak<Inner>,
    topic: String,
    held: Arc<Held>,
}

impl Subscribed {
    /// Undoes this subscription, and never one that took its place.
    pub fn undo(self) {
        let Some(link) = self.link.upgrade() else {
            return;
        };
        let mut now = hold(&link.state);
        let mine = |held: &Arc<Held>| Arc::ptr_eq(held, &self.held);
        if now.topics.get(&self.topic).is_some_and(mine) {
            now.topics.remove(&self.topic);
        }
    }
}

impl fmt::Debug for Subscribed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Subscribed").finish_non_exhaustive()
    }
}

// ── The link

/// Runs a function of the program. Nothing is held meanwhile, so a panic leaves nothing half done here.
fn caught<T>(run: impl FnOnce() -> T) -> std::thread::Result<T> {
    catch_unwind(AssertUnwindSafe(run))
}

fn hold<T: ?Sized>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    // A function of the program that panicked holds none of these: what is inside is whole.
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Where a link stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Nobody yet, or the digits are not confirmed on both sides.
    Connecting,
    /// Both said yes.
    Open,
    /// Over: what comes is no longer read, and the keys are erased.
    Closed,
}

/// Why a link is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    /// This side left.
    Left,
    /// The other side signed that it leaves.
    Other,
    /// The hour both signed came.
    Hour,
    /// The invitation ended first.
    Unopened,
    /// The meeting could not go on, for a text did not leave.
    Road,
    /// This side could not open, or go on.
    Broken,
}

impl fmt::Display for Ended {
    /// In one word, the same in every language: `left`, `other`, `hour`, `unopened`, `road`, `broken`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Ended::Left => "left",
            Ended::Other => "other",
            Ended::Hour => "hour",
            Ended::Unopened => "unopened",
            Ended::Road => "road",
            Ended::Broken => "broken",
        })
    }
}

/// The other side, once open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Peer {
    /// Its public key, for this link only.
    pub key: String,
    /// Whether a person says they speak there.
    pub person: bool,
}

enum Stage {
    Host(Box<AtDoor>),
    Guest(Box<Arriving>),
    Open(Box<Inside>),
    Over,
}

type Function = Arc<dyn Fn(Value) -> Result<Value, Failure> + Send + Sync>;

struct Held {
    run: Function,
    answers: bool,
}

/// What is left to do with a letter, once the program was told what it had to know first.
type Next = Box<dyn FnOnce(&Inner, &mut Moving) -> Result<(), Refused> + Send>;

/// What to do once nothing is held: each runs a function of the program, or goes on after one.
enum Then {
    Next(Next),
    Compare(String),
    Open,
    Closed(Ended),
    Tell(Arc<Slot>, Result<Value, Refused>),
    Error(Refused),
    Run(
        Option<Arc<Held>>,
        String,
        Result<Value, Refused>,
        Option<String>,
    ),
}

/// A text to send.
struct Leaving {
    text: String,
    sort: Sort,
}

enum Sort {
    /// A step of the meeting.
    Step,
    /// The goodbye: the only text that leaves once the link is over.
    Bye,
    /// The link lives only if it leaves.
    Vital,
    /// A message of the program, or a piece of one: sealed as it leaves, so that what was thrown away before leaves no hole in the numbers.
    Said {
        /// The call it is, if it is one.
        call: Option<String>,
        /// The same for all the pieces of one message.
        group: u64,
        /// When it was said: its time counts from there.
        at: u64,
    },
}

impl From<String> for Leaving {
    fn from(text: String) -> Leaving {
        Leaving {
            text,
            sort: Sort::Step,
        }
    }
}

/// A letter given to the road, that the other side has not read.
struct Kept {
    no: u64,
    text: String,
    /// When it was said.
    at: u64,
    /// When it was last given.
    given: Duration,
    again: Again,
    /// The road did not carry it: it never will be given again.
    gone: bool,
}

/// Whether a letter is to be given again.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Again {
    No,
    /// Once its time has passed.
    Soon,
    /// The road came back.
    Now,
}

/// Why a service word is to be given.
#[derive(Clone, Copy, Default)]
struct Due {
    far: bool,
    ask: bool,
    /// The other side waits for letters that will not come.
    from: bool,
}

/// What leaves now.
enum Turn {
    /// A step of the meeting, the goodbye, or what the program said.
    First(Leaving),
    /// A letter of the meeting, again.
    Echo(String),
    /// A service word.
    Word(Due),
    /// The letter of this number, again.
    Again(u64),
}

/// Said before the link opens.
struct Waiting {
    topic: String,
    content: String,
    call: Option<String>,
    letters: usize,
    /// When it was said.
    at: u64,
}

/// A long message that is coming.
struct Part {
    topic: String,
    of: usize,
    came: usize,
    bytes: Vec<u8>,
}

struct Moving {
    stage: Stage,
    /// When it ends by itself: a link nobody opened ends too.
    until: u64,
    code: Option<String>,
    peer: Option<Peer>,
    /// The guest this host compares digits with.
    who: Option<([u8; 32], String)>,
    /// Who came: their first text, and its answer.
    arrived: BTreeMap<String, (String, String)>,
    /// The guest wrote that the invitation is used.
    served: bool,
    yes: bool,
    /// The guest said yes.
    sure: bool,
    waiting: Vec<Waiting>,
    ended: Option<Ended>,
    /// The other side left.
    gone: bool,
    /// The number of the last letter given to the road, and of the last one read here, with all those before it.
    said: u64,
    heard: u64,
    // A road may be cut, and come back. What the other side may not have is kept until it says so, in memory only.
    /// The last letter of the meeting that left.
    last: Option<String>,
    /// The one that opens the other side, until something comes from there.
    opener: Option<String>,
    /// The text that opened this side: it may come again.
    met: Option<String>,
    /// The answer that unveils this side's value.
    shown: Option<String>,
    /// Letters of the meeting to give again, and not before.
    echoes: VecDeque<String>,
    echo_at: Duration,
    kept: VecDeque<Kept>,
    /// Nothing before this number will be given again.
    from: u64,
    /// The last number the other side says it read.
    told: u64,
    /// The number of the last service word given, and of the last one that came.
    words: u64,
    words_heard: u64,
    /// A service word to give, and not before.
    due: Option<Due>,
    word_at: Duration,
    /// Letters read, that the other side does not know of, and when the last one was.
    unsaid: usize,
    read_at: Duration,
    asks: usize,
    ask_at: Duration,
    part: Option<Part>,
    /// The rest of a long message that was lost is left aside.
    skip: bool,
    groups: u64,
    topics: BTreeMap<String, Arc<Held>>,
    calls: BTreeMap<String, (String, Arc<Slot>)>,
    /// To send before all the rest: the letters of the meeting, and the goodbye.
    steps: VecDeque<Leaving>,
    /// What the program said, to send in order, and whether somebody is sending.
    out: VecDeque<Leaving>,
    carrying: bool,
    then: Vec<Then>,
    /// Wakes the thread that watches the hour, and what is due before. Dropped, it stops it.
    watch: Option<Sender<()>>,
    /// When that thread looks next.
    looks: Duration,
}

struct Inner {
    side: Side,
    facts: Facts,
    /// The invitation's own hour.
    invited: u64,
    terms: Agreement,
    text: String,
    invite: Option<String>,
    given: Given,
    state: Mutex<Moving>,
}

/// One side of a private link. A clone is the same link. Its methods may be called from any thread.
#[derive(Clone)]
pub struct Link(Arc<Inner>);

impl fmt::Debug for Link {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Link").finish_non_exhaustive()
    }
}

impl Moving {
    fn state(&mut self) -> State {
        let over = match &mut self.stage {
            Stage::Over => return State::Closed,
            Stage::Open(inside) => {
                if !inside.closed() {
                    return State::Open;
                }
                true
            }
            _ => clock() >= self.until,
        };
        if !over {
            return State::Connecting;
        }
        self.end(match self.stage {
            Stage::Open(_) if self.gone => Ended::Other,
            Stage::Open(_) => Ended::Hour,
            _ => Ended::Unopened,
        });
        State::Closed
    }

    /// The keys go with the stage.
    fn end(&mut self, why: Ended) {
        if self.ended.is_some() {
            return;
        }
        self.ended = Some(why);
        self.stage = Stage::Over;
        self.part = None;
        self.watch = None;
        self.waiting.clear();
        // What was not given to the road stays here, the letters of the meeting too, and nothing is given again.
        self.steps.clear();
        self.out.clear();
        self.kept.clear();
        self.echoes.clear();
        self.arrived.clear();
        (self.last, self.opener, self.met, self.shown) = (None, None, None, None);
        self.due = None;
        for (_, (_, slot)) in std::mem::take(&mut self.calls) {
            self.then
                .push(Then::Tell(slot, Err(Refused::new("Closed"))));
        }
        self.then.push(Then::Closed(why));
    }

    /// Ends it, and says goodbye.
    fn leave(&mut self, why: Ended) -> Result<(), Refused> {
        // If the letter that opens the other side is still here, it stays here, and there is nobody to say goodbye to.
        let alone = self.steps.iter().any(|one| matches!(one.sort, Sort::Vital));
        let last = match &mut self.stage {
            Stage::Open(inside) if !alone => inside.leave().and_then(|gesture| {
                self.said += 1;
                let said = json!({ "no": self.said, "gesture": gesture }).to_string();
                inside.seal(&said, clock() + LETTER).map(Some)
            }),
            _ => Ok(None),
        };
        self.end(why); // whatever happens
        self.steps.extend(last?.map(|text| Leaving {
            text,
            sort: Sort::Bye,
        }));
        Ok(())
    }

    /// Tells this, with nothing held, and only then goes on, if the link still lives.
    fn first(
        &mut self,
        e: Refused,
        next: impl FnOnce(&Inner, &mut Moving) -> Result<(), Refused> + Send + 'static,
    ) {
        self.then.push(Then::Error(e));
        self.then.push(Then::Next(Box::new(next)));
    }

    /// What leaves now: a step of the meeting, a service word, a letter to give again, then what the program said.
    fn next(&mut self) -> Option<Turn> {
        if self.state() == State::Closed {
            // The hour may have come while the road was busy.
            self.steps.retain(|one| matches!(one.sort, Sort::Bye));
            return self.steps.pop_front().map(Turn::First);
        }
        if let Some(step) = self.steps.pop_front() {
            return Some(Turn::First(step));
        }
        let now = passed();
        if now >= self.echo_at {
            if let Some(echo) = self.echoes.pop_front() {
                self.echo_at = now + EVERY;
                return Some(Turn::Echo(echo));
            }
        }
        if !matches!(self.stage, Stage::Open(_)) {
            return None;
        }
        let hour = clock();
        while let Some(old) = self.kept.front() {
            if !old.gone && old.at + LETTER > hour {
                break;
            }
            self.from = old.no + 1;
            self.kept.pop_front();
        }
        if self.unsaid >= MANY || (self.unsaid > 0 && now >= self.read_at + SOON) {
            self.owe(Due::default());
        }
        if !self.kept.is_empty() && now >= self.ask_at {
            self.owe(Due {
                ask: true,
                ..Due::default()
            });
            self.asks = (self.asks + 1).min(ASKS.len() - 1);
            self.ask_at = now + Duration::from_secs(ASKS[self.asks]);
        }
        // Nothing new while one is to be given again: come too early, it would be given twice too, and so would the next ones, without end.
        let again = self.kept.iter().any(|one| one.again != Again::No);
        let speaks = self.kept.len() < UNREAD && !again && !self.out.is_empty();
        if let Some(due) = self.due {
            let waits = speaks && !(due.far || due.ask || due.from); // a letter that leaves says as much
            if !waits && (now >= self.word_at || self.unsaid >= MANY) {
                self.due = None;
                return Some(Turn::Word(due));
            }
        }
        if let Some(one) = self.kept.iter_mut().find(|one| one.again != Again::No) {
            if one.again == Again::Now || now >= one.given + TWICE {
                one.again = Again::No;
                return Some(Turn::Again(one.no));
            }
        }
        if !speaks {
            return None;
        }
        self.out.pop_front().map(Turn::First)
    }

    /// The text to give to the road, now that its turn came. It is noted as given before the road has it: a road may bring back at once that it was read.
    fn ready(&mut self, turn: &Turn) -> Result<String, Refused> {
        let one = match turn {
            Turn::Echo(text) => return Ok(text.clone()),
            Turn::Again(no) => {
                let kept = self.kept.iter().find(|one| one.no == *no);
                return kept.map(|one| one.text.clone()).ok_or_else(malformed);
            }
            Turn::Word(due) => {
                (self.unsaid, self.word_at) = (0, passed() + EVERY);
                self.words += 1;
                let said = json!({ "back": self.words, "heard": self.heard, "from": self.from, "far": due.far, "ask": due.ask });
                return self.seal(&said, clock());
            }
            Turn::First(one) => one,
        };
        let at = match one.sort {
            Sort::Said { at, .. } => at,
            Sort::Step => {
                self.last = Some(one.text.clone());
                return Ok(one.text.clone());
            }
            Sort::Vital => {
                self.opener = Some(one.text.clone());
                return Ok(one.text.clone());
            }
            Sort::Bye => return Ok(one.text.clone()),
        };
        if at + LETTER <= clock() {
            return Err(Refused::new("NotSent")); // it waited too long: what it says may no longer be true
        }
        let no = self.said + 1;
        let said = json!({ "no": no, "heard": self.heard, "message": one.text });
        let text = self.seal(&said, at)?;
        self.said = no;
        if self.kept.is_empty() {
            self.patient();
        }
        self.kept.push_back(Kept {
            no,
            text: text.clone(),
            at,
            given: passed(),
            again: Again::No,
            gone: false,
        });
        self.unsaid = 0;
        self.due = self.due.filter(|due| due.far || due.ask || due.from);
        Ok(text)
    }

    fn seal(&self, said: &Value, at: u64) -> Result<String, Refused> {
        let Stage::Open(inside) = &self.stage else {
            return Err(Refused::new("Closed"));
        };
        inside.seal(&said.to_string(), at + LETTER)
    }

    /// The road had this one, or did not carry it. What had been given before may arrive all the same: it stays.
    fn given(&mut self, turn: &Turn, no: u64, failed: bool) {
        if let Some(one) = self.kept.iter_mut().find(|one| one.no == no) {
            one.given = passed();
            if failed && matches!(turn, Turn::First(_)) {
                // Its number is closed by the next `from`.
                (one.gone, one.again) = (true, Again::No);
                one.text.clear();
            }
        }
        let (Turn::First(one), true) = (turn, failed) else {
            return;
        };
        self.without(&one.sort);
        match one.sort {
            Sort::Vital => self.end(Ended::Road),
            Sort::Step if self.last.as_ref() == Some(&one.text) => self.last = None,
            _ => {}
        }
    }

    /// A service word is to be given. It waits for its turn, and is never lost: it says what is so when it leaves.
    fn owe(&mut self, why: Due) {
        let due = self.due.unwrap_or_default();
        self.due = Some(Due {
            far: due.far || why.far,
            ask: due.ask || why.ask,
            from: due.from || why.from,
        });
    }

    /// What is not read yet has its time again before the other side is asked.
    fn patient(&mut self) {
        (self.asks, self.ask_at) = (0, passed() + Duration::from_secs(ASKS[0]));
    }

    /// The other side may not have a letter of the meeting: the same again.
    fn echo(&mut self, text: Option<String>) {
        let Some(text) = text else { return };
        if !self.echoes.contains(&text) && !self.steps.iter().any(|one| one.text == text) {
            self.echoes.push_back(text);
        }
    }

    /// What is not read is to be given again, each letter once its time has passed.
    fn again(&mut self) {
        for one in &mut self.kept {
            if !one.gone && one.again == Again::No {
                one.again = Again::Soon;
            }
        }
    }

    /// The other side read everything up to this number. An older one says nothing.
    fn knows(&mut self, heard: u64) {
        if heard > self.told {
            self.told = heard;
            self.kept.retain(|one| one.no > heard);
            self.patient();
        }
        if self.told + 1 < self.from {
            // It waits for what will not come.
            self.owe(Due {
                from: true,
                ..Due::default()
            });
        }
    }

    /// Everything is read up to this number, but so many letters that never will be: told first.
    fn up_to(
        &mut self,
        inner: &Inner,
        no: u64,
        missing: u64,
        then: impl FnOnce(&Inner, &mut Moving, Option<Part>) -> Result<(), Refused> + Send + 'static,
    ) -> Result<(), Refused> {
        self.heard = no;
        let part = self.part.take();
        self.skip |= part.is_some() || missing > 0;
        if missing == 0 {
            return then(inner, self, part);
        }
        let mut lost = Refused::new("Lost");
        lost.missing = Some(missing);
        self.first(lost, move |inner, now| then(inner, now, None));
        Ok(())
    }

    /// A service word: where the other side is, and what it lacks.
    fn service(&mut self, inner: &Inner, said: &Map<String, Value>) -> Result<(), Refused> {
        let number = |name: &str, least| counts(said.get(name), least).ok_or_else(malformed);
        let whether = |name: &str| {
            let said = said.get(name).and_then(Value::as_bool);
            said.ok_or_else(malformed)
        };
        let (back, heard, from) = (number("back", 1)?, number("heard", 0)?, number("from", 1)?);
        let (far, ask) = (whether("far")?, whether("ask")?);
        if said.len() != 5 {
            return Err(malformed());
        }
        self.opener = None;
        if back <= self.words_heard {
            return Ok(());
        }
        if heard > self.said {
            return Err(malformed()); // it cannot have read what was not given: nothing is forgotten here
        }
        self.words_heard = back;
        self.knows(heard);
        if far || ask {
            self.again();
        }
        if ask {
            self.owe(Due::default());
        }
        if from > self.heard + 1 {
            return self.up_to(inner, from - 1, from - 1 - self.heard, |_, _, _| Ok(()));
        }
        Ok(())
    }

    /// How long until something is due here, though nothing comes and nobody speaks.
    fn wait(&self) -> Duration {
        let now = passed();
        let left = Duration::from_secs(self.until).saturating_sub(since());
        let hour = if left.is_zero() {
            Duration::from_secs(1)
        } else {
            (left + Duration::from_millis(20)).min(Duration::from_secs(3_600))
        };
        if self.carrying {
            return hour; // whoever is in the road looks at all this when they come back
        }
        let mut due = vec![now + hour];
        if !self.echoes.is_empty() {
            due.push(self.echo_at);
        }
        if self.due.is_some() {
            due.push(self.word_at);
        }
        if self.unsaid > 0 {
            due.push(self.read_at + SOON);
        }
        if let Some(first) = self.kept.front() {
            due.push(self.ask_at);
            due.push(now + Duration::from_secs(first.at + LETTER).saturating_sub(since()));
        }
        if let Some(one) = self.kept.iter().find(|one| one.again != Again::No) {
            due.push(one.given + TWICE);
        }
        let first = due.into_iter().min().unwrap_or_default();
        first.saturating_sub(now).max(Duration::from_millis(10))
    }

    /// Wakes the thread that watches, if something is due before it looks.
    fn arm(&mut self) {
        let next = passed() + self.wait();
        if let Some(watch) = self.watch.as_ref().filter(|_| next < self.looks) {
            self.looks = next;
            let _ = watch.send(());
        }
    }

    /// What a piece that did not leave makes useless: the next ones.
    fn without(&mut self, sort: &Sort) {
        if let Sort::Said { group: gone, .. } = sort {
            self.out
                .retain(|one| !matches!(&one.sort, Sort::Said { group, .. } if group == gone));
        }
    }

    /// Gives up a call. `Some(false)` when it was not given to `send` yet: then it never is. `None` when what became of it is being told.
    fn forget(&mut self, id: &str) -> Option<bool> {
        self.calls.remove(id)?;
        let before = self.waiting.len() + self.out.len();
        self.waiting.retain(|one| one.call.as_deref() != Some(id));
        self.out
            .retain(|one| !matches!(&one.sort, Sort::Said { call: Some(call), .. } if call == id));
        Some(self.waiting.len() + self.out.len() == before)
    }

    fn compare(&mut self, digits: String) {
        if self.code.is_some() {
            return; // the same letter came again: a person is asked once
        }
        self.code = Some(digits.clone());
        self.then.push(Then::Compare(digits));
    }
}

impl Inner {
    /// One step of the host at its door.
    fn at_door(&self, now: &mut Moving, text: &str) -> Result<(), Refused> {
        let Stage::Host(door) = &mut now.stage else {
            return Ok(());
        };
        let sent = shape(text)?.remove("sender");
        let Some(Value::String(who)) = sent else {
            return Err(Refused::new("Malformed"));
        };
        // One guest at a time: once digits are shown, they are those of this guest and of no other.
        if matches!(&now.who, Some((_, first)) if *first != who) {
            return Err(Refused::new("Taken"));
        }
        let Some((first, welcome)) = now.arrived.get(&who) else {
            let answer = door.arrive(text)?;
            now.arrived.insert(who, (text.to_string(), answer.clone()));
            now.steps.push_back(answer.into());
            return Ok(());
        };
        if first == text {
            let welcome = Some(welcome.clone());
            now.echo(welcome);
            return Ok(());
        }
        match door.receive(text)? {
            HostNext::Compare {
                guest,
                envelope,
                digits,
            } => {
                if now.shown.is_some() {
                    now.echo(now.shown.clone());
                    return Ok(());
                }
                now.who = Some((guest, who));
                now.shown = Some(envelope.clone());
                now.echoes.clear();
                now.steps.push_back(envelope.into());
                now.compare(digits);
            }
            HostNext::Confirmed { .. } => {
                (now.sure, now.met, now.last) = (true, Some(text.to_string()), None);
                now.echoes.clear();
                self.seat(now)?;
            }
            HostNext::Answer { .. } => {}
        }
        Ok(())
    }

    fn seat(&self, now: &mut Moving) -> Result<(), Refused> {
        let (true, true, Some((guest, _))) = (now.yes, now.sure, &now.who) else {
            return Ok(());
        };
        let Stage::Host(door) = &mut now.stage else {
            return Ok(());
        };
        let (letter, seated) = door.seat(guest)?;
        // Without this letter, the other side never opens: neither does this one.
        now.steps.push_back(Leaving {
            text: letter,
            sort: Sort::Vital,
        });
        let Stage::Host(door) = std::mem::replace(&mut now.stage, Stage::Over) else {
            return Ok(());
        };
        let inside = door.member(self.terms.clone(), seated);
        self.open(now, inside)
    }

    fn arriving(&self, now: &mut Moving, text: &str) -> Result<(), Refused> {
        let Stage::Guest(guest) = &mut now.stage else {
            return Ok(());
        };
        let spent = self.given.used.read(self.invited).map_err(kept)?;
        match guest.receive(text, &spent)? {
            // The same letter again gets the same answer, and marks nothing more.
            GuestNext::Spend { envelope, .. } if now.served => now.echo(Some(envelope)),
            GuestNext::Spend { spent, envelope } => {
                // Kept before the answer leaves. Refused or not kept, it does not leave, and this link is of no more use.
                let refused = match self.given.used.add(&hex(&spent), self.invited) {
                    Ok(true) => None,
                    Ok(false) => Some(Refused::new("Spent")),
                    Err(e) => Some(kept(e)),
                };
                if let Some(e) = refused {
                    now.end(Ended::Broken);
                    return Err(e);
                }
                now.served = true;
                now.steps.push_back(envelope.into());
            }
            // The same letter again: it does not have this side's yes, if there is one.
            GuestNext::Compare(_) if now.code.is_some() => now.echo(now.last.clone()),
            GuestNext::Compare(digits) => {
                now.last = None; // it has what this side sent
                now.echoes.clear();
                now.compare(digits);
            }
            GuestNext::Seated(seated) => {
                let Stage::Guest(guest) = std::mem::replace(&mut now.stage, Stage::Over) else {
                    return Ok(());
                };
                now.met = Some(text.to_string());
                let inside = guest.member(self.terms.clone(), *seated);
                self.open(now, inside)?;
            }
        }
        Ok(())
    }

    fn open(&self, now: &mut Moving, inside: Result<Inside, Refused>) -> Result<(), Refused> {
        let inside = match inside {
            Ok(inside) => inside,
            Err(e) => {
                now.end(Ended::Broken);
                return Err(e);
            }
        };
        now.peer = Some(Peer {
            key: hex(&inside.other()),
            person: inside.person,
        });
        now.stage = Stage::Open(Box::new(inside));
        now.last = None;
        now.echoes.clear();
        now.until = self.terms.ends.deadline.raw();
        for Waiting {
            topic,
            content,
            call,
            at,
            ..
        } in std::mem::take(&mut now.waiting)
        {
            // One that cannot leave is told, and does not hold back the next ones.
            if let Err(e) = self.put(now, &topic, content, call.clone(), Some(at)) {
                let asked = call.and_then(|id| now.calls.remove(&id));
                now.then.push(match asked {
                    Some((_, slot)) => Then::Tell(slot, Err(e)),
                    None => Then::Error(e),
                });
            }
        }
        now.then.push(Then::Open);
        Ok(())
    }

    fn say(
        &self,
        now: &mut Moving,
        topic: &str,
        content: String,
        call: Option<String>,
    ) -> Result<(), Refused> {
        self.put(now, topic, content, call, None)
    }

    fn statement(
        &self,
        side: Side,
        topic: &str,
        content: String,
    ) -> Result<(Message, String), Refused> {
        let message = Message::Statement(StatementMsg {
            id: hex(&*random::<16>()?),
            session_id: hex(&self.terms.zone),
            author: side.name().to_string(),
            content,
            space: topic.to_string(),
            receipt: None,
            thread: Thread::default(),
        });
        let wire = message.to_wire().map_err(|_| Refused::new("TooLong"))?;
        Ok((message, wire))
    }

    /// Whether this content leaves as it is, in one letter.
    fn single(
        &self,
        side: Side,
        topic: &str,
        content: &str,
    ) -> Result<Option<(Message, String)>, Refused> {
        if content.len() > MATTER {
            return Ok(None);
        }
        let one = self.statement(side, topic, content.to_string())?;
        Ok((size(&one.1) <= MATTER).then_some(one))
    }

    /// How many bytes of a long content one piece holds, on this topic and from this side: the same number for who reads it.
    fn room(&self, side: Side, topic: &str) -> Result<usize, Refused> {
        let empty = json!({ "piece": [PIECES, PIECES], "text": "" }).to_string();
        let taken = size(&self.statement(side, topic, empty)?.1);
        Ok(MATTER.saturating_sub(taken) / 4 * 3)
    }

    /// A content as the letters that carry it: one, or as many pieces as it takes, all full but the last. One piece may be enough for what a letter writes
    /// at length, such as many line ends.
    fn letters(&self, topic: &str, content: &str) -> Result<Vec<(Message, String)>, Refused> {
        if let Some(one) = self.single(self.side, topic, content)? {
            return Ok(vec![one]);
        }
        let room = self.room(self.side, topic)?;
        if content.len() > PIECES * room {
            let mut refused = Refused::new("TooLong");
            refused.over = Some(content.len() - PIECES * room);
            return Err(refused);
        }
        let pieces = content.as_bytes().chunks(room);
        let of = pieces.len();
        let piece = |(i, bytes): (usize, &[u8])| {
            let text = lettered(bytes, 6, BASE64);
            let said = json!({ "piece": [i + 1, of], "text": text }).to_string();
            self.statement(self.side, topic, said)
        };
        pieces.enumerate().map(piece).collect()
    }

    /// `early`: it waited for the opening, and was counted then.
    fn put(
        &self,
        now: &mut Moving,
        topic: &str,
        content: String,
        call: Option<String>,
        early: Option<u64>,
    ) -> Result<(), Refused> {
        let state = now.state();
        if state == State::Closed {
            return Err(Refused::new("Closed"));
        }
        self.known(topic)?;
        // An answer would go the other way: on a topic of one side only, nothing is asked.
        if !self.facts.speaks(self.side, topic) || (call.is_some() && !self.facts.two_way(topic)) {
            return Err(Refused::new("OneWay"));
        }
        let letters = self.letters(topic, &content)?;
        let Stage::Open(inside) = &now.stage else {
            let waiting: usize = now.waiting.iter().map(|one| one.letters).sum();
            if waiting + letters.len() > WAITING {
                return Err(Refused::new("Full"));
            }
            now.waiting.push(Waiting {
                topic: topic.to_string(),
                content,
                call,
                letters: letters.len(),
                at: clock(),
            });
            return Ok(());
        };
        if now.out.len() + letters.len() > WAITING && early.is_none() {
            return Err(Refused::new("Full")); // the road is slower than what is said
        }
        for (message, _) in &letters {
            inside.allowed(message, true)?;
        }
        now.groups += 1;
        let (group, at) = (now.groups, early.unwrap_or_else(clock));
        now.out.extend(letters.into_iter().map(|(_, text)| Leaving {
            text,
            sort: Sort::Said {
                call: call.clone(),
                group,
                at,
            },
        }));
        Ok(())
    }

    /// One text of the other side, once the link is open: a letter, or a service word. The number of a letter that comes in its turn counts as soon as it
    /// opens, whatever becomes of what it says.
    fn hear(&self, now: &mut Moving, text: &str) -> Result<(), Refused> {
        if now.met.as_deref() == Some(text) {
            // The road brings again what opened this side. Here at a host, its guest may not have the answer.
            if now.opener.is_some() {
                now.echo(now.opener.clone());
                now.again();
            }
            return Ok(());
        }
        let Stage::Open(inside) = &mut now.stage else {
            return Ok(());
        };
        let mut said = shape(&inside.hear(text)?)?;
        if said.contains_key("back") {
            return now.service(self, &said);
        }
        let (no, heard) = (said.remove("no"), said.remove("heard"));
        let mine = now.said;
        let known = match (said.len(), said.remove("gesture"), said.remove("message")) {
            (1, Some(Value::String(gesture)), _) if heard.is_none() => Some((true, gesture)),
            (1, _, Some(Value::String(message))) => Some((false, message)),
            _ => None,
        };
        let Some(no) = no else {
            // A letter of the meeting opens too, when somebody sends it again: it is none of these.
            known.filter(|_| heard.is_none()).ok_or_else(malformed)?;
            now.leave(Ended::Broken)?;
            return Err(Refused::new("OtherVersion")); // it numbers nothing: what it lost would not be seen
        };
        let no = counts(Some(&no), 1).ok_or_else(malformed)?;
        now.opener = None; // the other side is open
        if no <= now.heard {
            now.owe(Due::default()); // it came again: the other side does not know that it was read
            return Ok(());
        }
        let missing = no - now.heard - 1;
        if missing > 0 && !matches!(known, Some((true, _))) {
            // Neither read nor counted: it will come again in its turn.
            now.owe(Due {
                far: true,
                ..Due::default()
            });
            return Ok(());
        }
        now.unsaid += 1;
        now.read_at = passed();
        now.up_to(self, no, missing, move |inner, now, part| {
            let (gesture, said) = known.ok_or_else(malformed)?;
            if !gesture {
                let heard = counts(heard.as_ref(), 0).filter(|heard| *heard <= mine);
                now.knows(heard.ok_or_else(malformed)?);
            }
            inner.read(now, gesture, &said, part)
        })
    }

    fn read(
        &self,
        now: &mut Moving,
        gesture: bool,
        said: &str,
        part: Option<Part>,
    ) -> Result<(), Refused> {
        let Stage::Open(inside) = &mut now.stage else {
            return Ok(());
        };
        if gesture {
            inside.learn(said)?;
            now.gone = clock() < now.until;
            now.state(); // the other left: this one ends too
            return Ok(());
        }
        let message = Message::from_wire(said).map_err(|e| Refused::new(&format!("{e:?}")))?;
        inside.allowed(&message, false)?;
        let Message::Statement(message) = message else {
            return Err(malformed());
        };
        let (topic, content) = (message.space, message.content);
        let piece = piece(&content)?;
        if part.is_some() && !matches!(piece, Some((rank, ..)) if rank > 1) {
            now.first(Refused::new("GivenUp"), move |inner, now| {
                inner.content(now, topic, content, piece, None)
            });
            return Ok(());
        }
        self.content(now, topic, content, piece, part)
    }

    fn content(
        &self,
        now: &mut Moving,
        topic: String,
        said: String,
        piece: Option<Piece>,
        part: Option<Part>,
    ) -> Result<(), Refused> {
        let said = match piece {
            None => {
                now.skip = false;
                said
            }
            Some(one) => match self.piece(now, &topic, one, part)? {
                Some(whole) => whole,
                None => return Ok(()),
            },
        };
        let (mut content, data) = content(&said)?;
        if content.contains_key("call") && !self.facts.two_way(&topic) {
            return Err(Refused::new("OneWay"));
        }
        if let Some(reply) = content.remove("reply") {
            let asked = reply
                .as_str()
                .and_then(|id| now.calls.get(id).map(|c| (id, c)));
            let Some((id, slot)) = asked
                .filter(|(_, (on, _))| *on == topic)
                .map(|(id, (_, slot))| (id, slot.clone()))
            else {
                return Err(Refused::new("NotAsked"));
            };
            now.calls.remove(id);
            if slot.late() {
                now.then
                    .push(Then::Tell(slot, Err(Refused::new("Timeout"))));
                return Err(Refused::new("NotAsked"));
            }
            let told = if content.contains_key("error") {
                Err(Refused::new("Failed"))
            } else {
                data
            };
            now.then.push(Then::Tell(slot, told));
            return Ok(());
        }
        let call = match content.remove("call") {
            Some(Value::String(id)) => Some(id),
            _ => None,
        };
        let data = match (data, &call) {
            (Err(e), None) => return Err(e),
            (data, _) => data,
        };
        let held = now.topics.get(&topic).cloned();
        now.then.push(Then::Run(held, topic, data, call));
        Ok(())
    }

    /// One piece of a long message. Gives the whole text once all came, and never a part of it.
    fn piece(
        &self,
        now: &mut Moving,
        topic: &str,
        (rank, of, text): Piece,
        part: Option<Part>,
    ) -> Result<Option<String>, Refused> {
        let mut part = match part {
            _ if rank == 1 => Part {
                topic: topic.to_string(),
                of,
                came: 0,
                bytes: Vec::new(),
            },
            None if now.skip => return Ok(None), // what came before it was lost, and told
            Some(part) if (&*part.topic, part.of, part.came + 1) == (topic, of, rank) => part,
            _ => return Err(malformed()),
        };
        now.skip = true; // until all is there
        let bytes = unlettered(&text, 6, BASE64).ok_or_else(malformed)?;
        let other = self.side.other();
        let room = self.room(other, topic)?;
        let full = bytes.len() == room;
        if bytes.is_empty() || bytes.len() > room || (rank < of && !full) {
            return Err(malformed());
        }
        part.bytes.extend(bytes);
        part.came = rank;
        if rank < of {
            now.part = Some(part);
            return Ok(None);
        }
        now.skip = false;
        let whole = String::from_utf8(part.bytes).map_err(|_| malformed())?;
        if self.single(other, topic, &whole)?.is_some() {
            return Err(malformed()); // one letter was enough
        }
        if piece(&whole)?.is_some() {
            return Err(malformed());
        }
        Ok(Some(whole))
    }

    fn known(&self, topic: &str) -> Result<(), Refused> {
        if self.terms.spaces.iter().any(|t| t == topic) {
            return Ok(());
        }
        Err(Refused::new("UnknownTopic"))
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        let now = self.state.get_mut().unwrap_or_else(PoisonError::into_inner);
        for (_, (_, slot)) in std::mem::take(&mut now.calls) {
            slot.tell(Err(Refused::new("Closed")));
        }
    }
}

impl Link {
    fn begin(
        given: Given,
        stage: Stage,
        facts: Facts,
        invite: Option<String>,
        ends: u64,
    ) -> Result<Link, Refused> {
        let terms = facts.agreement();
        // `ends`: the invitation's own hour, the same on both sides.
        let until = terms.ends.deadline.raw().min(clock() + INVITE).min(ends);
        let (wake, woken) = channel();
        let link = Link(Arc::new(Inner {
            side: if invite.is_some() {
                Side::Host
            } else {
                Side::Guest
            },
            facts,
            invited: ends,
            text: terms.to_wire()?,
            terms,
            invite,
            given,
            state: Mutex::new(Moving {
                stage,
                until,
                code: None,
                peer: None,
                who: None,
                arrived: BTreeMap::new(),
                served: false,
                yes: false,
                sure: false,
                waiting: Vec::new(),
                ended: None,
                gone: false,
                said: 0,
                heard: 0,
                last: None,
                opener: None,
                met: None,
                shown: None,
                echoes: VecDeque::new(),
                echo_at: Duration::ZERO,
                kept: VecDeque::new(),
                from: 1,
                told: 0,
                words: 0,
                words_heard: 0,
                due: None,
                word_at: Duration::ZERO,
                unsaid: 0,
                read_at: Duration::ZERO,
                asks: 0,
                ask_at: Duration::ZERO,
                part: None,
                skip: false,
                groups: 0,
                topics: BTreeMap::new(),
                calls: BTreeMap::new(),
                steps: VecDeque::new(),
                out: VecDeque::new(),
                carrying: false,
                then: Vec::new(),
                watch: Some(wake),
                looks: Duration::ZERO,
            }),
        }));
        // Ends the link at its hour, though nobody uses it, and gives what is due before. This thread holds neither the link nor the program, and looks
        // again at least every hour: a computer sleeps, and its clock may be set.
        let held = Arc::downgrade(&link.0);
        let watch = move || loop {
            let Some(link) = held.upgrade().map(Link) else {
                return;
            };
            let wait = {
                let mut now = hold(&link.0.state);
                let wait = now.wait();
                now.looks = passed() + wait;
                wait
            };
            drop(link);
            match woken.recv_timeout(wait) {
                Ok(()) => continue,
                Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => {}
            }
            let Some(link) = held.upgrade().map(Link) else {
                return;
            };
            // A function of the program that panics here stops neither this thread nor what is due next.
            if matches!(caught(|| link.state()), Ok(State::Closed)) {
                return;
            }
        };
        std::thread::Builder::new()
            .name("ab-ante-hour".to_string())
            .spawn(watch)
            .map_err(|_| Refused::new("NoThread"))?;
        Ok(link)
    }

    /// Does one thing while the link is held, then sends, then runs the program's functions, with nothing held.
    fn act<T>(&self, what: impl FnOnce(&mut Moving) -> T) -> T {
        let mut now = hold(&self.0.state);
        let given = what(&mut now);
        let mut then = std::mem::take(&mut now.then);
        drop(now);
        // Who waits for an answer is told first: a function of the program that is slow, or panics, does not leave them waiting.
        let tell = |then: &mut Vec<Then>| {
            then.retain(|one| match one {
                Then::Tell(slot, said) => {
                    slot.tell(said.clone());
                    false
                }
                _ => true,
            });
        };
        tell(&mut then);
        let mut panic = self.carry();
        // The end of the link, if its hour came meanwhile, or if a text it could not live without did not leave.
        then.append(&mut hold(&self.0.state).then);
        tell(&mut then);
        // One function of the program that panics holds back none of the next ones, such as the goodbye that follows a loss.
        for one in then {
            panic = caught(|| self.then(one)).err().or(panic);
        }
        if let Some(panic) = panic {
            resume_unwind(panic);
        }
        given
    }

    /// Sends what may leave, in order, one sender at a time. `send` may call this link again. If it panics, the next texts leave all the same, and
    /// the first panic is given back.
    fn carry(&self) -> Option<Box<dyn std::any::Any + Send>> {
        let mut first = None;
        loop {
            let mut now = hold(&self.0.state);
            if now.carrying {
                return first;
            }
            let Some(one) = now.next() else {
                now.arm();
                return first;
            };
            let call = match &one {
                Turn::First(Leaving {
                    sort: Sort::Said { call, .. },
                    ..
                }) => call.as_ref(),
                _ => None,
            };
            let late = call
                .and_then(|id| now.calls.get(id))
                .is_some_and(|(_, slot)| slot.late());
            let text = if late {
                Err(Refused::new("NotSent"))
            } else {
                now.ready(&one)
            };
            let text = match text {
                Ok(text) => text,
                Err(e) => {
                    if let Turn::First(one) = &one {
                        now.without(&one.sort);
                    }
                    match call {
                        Some(id) => {
                            let asked = now.calls.remove(id);
                            drop(now);
                            if let Some((_, slot)) = asked {
                                slot.tell(Err(e));
                            }
                        }
                        None => now.then.push(Then::Error(e)),
                    }
                    continue;
                }
            };
            let no = match &one {
                Turn::Again(no) => *no,
                Turn::First(Leaving {
                    sort: Sort::Said { .. },
                    ..
                }) => now.said,
                _ => 0,
            };
            now.carrying = true;
            drop(now);
            let sent = caught(|| (self.0.given.send)(&text));
            let mut now = hold(&self.0.state);
            now.carrying = false;
            now.given(&one, no, sent.is_err());
            drop(now);
            first = first.or(sent.err());
        }
    }

    fn then(&self, what: Then) {
        let given = &self.0.given;
        match what {
            Then::Compare(digits) => {
                if let Some(told) = &given.on_code {
                    told(self, &digits);
                }
                if let Some(ask) = &given.ask {
                    // No answer is a no: also when the question panics.
                    let same = caught(|| ask(&digits));
                    if self.state() == State::Connecting && !hold(&self.0.state).yes {
                        if let Err(e) = self.confirm(matches!(same, Ok(true))) {
                            self.error(&e);
                        }
                    }
                    if let Err(panic) = same {
                        resume_unwind(panic);
                    }
                }
            }
            Then::Open => {
                if let (Some(told), State::Open) = (&given.on_open, self.state()) {
                    told(self, ());
                }
            }
            Then::Error(e) => self.error(&e),
            Then::Next(next) => {
                let done = self.act(|now| match now.state() {
                    State::Closed => Ok(()),
                    _ => next(&self.0, now),
                });
                if let Err(e) = done {
                    self.error(&e);
                }
            }
            Then::Closed(why) => {
                if let Some(told) = &given.on_close {
                    told(self, why);
                }
            }
            Then::Tell(slot, said) => slot.tell(said),
            Then::Run(held, topic, data, call) => self.run(held, &topic, data, call),
        }
    }

    /// Runs a subscribed function. Its failure goes to `on_error` here; the other side learns that it failed, never why.
    fn run(
        &self,
        held: Option<Arc<Held>>,
        topic: &str,
        data: Result<Value, Refused>,
        call: Option<String>,
    ) {
        let Some(call) = call else {
            if let (Some(h), Ok(data)) = (held, data) {
                let Err(e) = (h.run)(data) else { return };
                self.error(&*e);
            }
            return;
        };
        let said = match (held, data) {
            (None, _) => Err(Refused::new("NoSubscriber").into()),
            (Some(h), _) if !h.answers => Err(Refused::new("AnswersNothing").into()),
            (_, Err(bad)) => Err(bad.into()),
            (Some(h), Ok(data)) => match caught(|| (h.run)(data)) {
                Ok(said) => said,
                Err(panic) => {
                    // The other side learns that it failed; the panic goes on, here.
                    let failed = json!({ "reply": call, "error": true }).to_string();
                    if self.state() == State::Open {
                        let _ = self.act(|now| self.0.say(now, topic, failed, None));
                    }
                    resume_unwind(panic)
                }
            },
        };
        let reply = |content: Value| {
            if self.state() != State::Open {
                return Ok(());
            }
            self.act(|now| self.0.say(now, topic, content.to_string(), None))
        };
        let said: Result<(), Failure> = said
            .and_then(|data| common(&data).map(|()| data).map_err(Failure::from))
            .and_then(|data| reply(json!({ "reply": call, "data": data })).map_err(Failure::from));
        if let Err(e) = said {
            let _ = reply(json!({ "reply": call, "error": true }));
            self.error(&*e);
        }
    }

    fn error(&self, e: &(dyn Error + 'static)) {
        if let Some(told) = &self.0.given.on_error {
            told(self, e);
        }
    }

    /// Where it stands.
    pub fn state(&self) -> State {
        self.act(Moving::state)
    }

    /// Why it is over. `None` while it lives.
    pub fn ended(&self) -> Option<Ended> {
        self.state();
        hold(&self.0.state).ended
    }

    /// What the other side needs to [`connect`]; only from [`listen`].
    pub fn invite(&self) -> Option<&str> {
        self.0.invite.as_deref()
    }

    /// The text both sides sign. Keep it only to cite it later, and only if the person asked.
    pub fn agreement(&self) -> &str {
        &self.0.text
    }

    /// The topics both sides agreed on.
    pub fn topics(&self) -> &[String] {
        &self.0.terms.spaces
    }

    /// The six digits to compare by voice, once known.
    pub fn code(&self) -> Option<String> {
        hold(&self.0.state).code.clone()
    }

    /// The other side, once open.
    pub fn peer(&self) -> Option<Peer> {
        hold(&self.0.state).peer.clone()
    }

    /// Give it every text that comes from the other side. What is not right is refused, told to `on_error`, and changes nothing.
    pub fn receive(&self, text: &str) {
        let done = self.act(|now| match (now.state(), &now.stage) {
            (State::Closed, _) => Ok(()),
            (_, Stage::Open(_)) => self.0.hear(now, text),
            (_, Stage::Host(_)) => self.0.at_door(now, text),
            _ => self.0.arriving(now, text),
        });
        if let Err(e) = done {
            self.error(&e);
        }
    }

    /// The person compared the six digits by voice: the same, or not.
    pub fn confirm(&self, same: bool) -> Result<(), Refused> {
        self.act(|now| {
            if now.state() != State::Connecting || now.code.is_none() || now.yes {
                return Err(Refused::new("NothingToConfirm"));
            }
            if !same {
                now.end(Ended::Left);
                return Ok(());
            }
            now.yes = true;
            match &mut now.stage {
                Stage::Guest(guest) => {
                    let letter = guest.confirm()?;
                    now.steps.push_back(letter.into());
                    Ok(())
                }
                Stage::Host(door) => {
                    if let Some((guest, _)) = &now.who {
                        door.confirm(guest)?;
                    }
                    self.0.seat(now)
                }
                _ => Ok(()),
            }
        })
    }

    /// Sends to who subscribed on the other side. Before the link is open, it waits.
    ///
    /// The three languages read the same data: a number beyond 2^53 - 1 either way is refused (`BadNumber`), and so is what holds more than a
    /// hundred levels (`TooDeep`). `json!` writes `null` for what is not a number, before this link sees it.
    pub fn publish(&self, topic: &str, data: impl Into<Value>) -> Result<(), Refused> {
        let data = data.into();
        common(&data)?;
        let content = json!({ "data": data }).to_string();
        self.act(|now| self.0.say(now, topic, content, None))
    }

    /// Asks the function subscribed to this topic on the other side, if it answers, and gives its answer, to come.
    pub fn call(&self, topic: &str, data: impl Into<Value>) -> Result<Answer, Refused> {
        let data = data.into();
        common(&data)?;
        let id = hex(&*random::<16>()?);
        let content = json!({ "call": id, "data": data }).to_string();
        let slot = Arc::new(Slot::default());
        self.act(|now| {
            self.0.say(now, topic, content, Some(id.clone()))?;
            now.calls
                .insert(id.clone(), (topic.to_string(), slot.clone()));
            Ok::<(), Refused>(())
        })?;
        Ok(Answer {
            id,
            slot,
            link: Arc::downgrade(&self.0),
        })
    }

    /// What to do with what comes on a topic. [`Subscribed::undo`] undoes it.
    ///
    /// `answers` true: the other side may [`Link::call`] it, and what it returns goes back to them. Without it, nothing does.
    pub fn subscribe<G: Gives>(
        &self,
        topic: &str,
        run: impl Fn(Value) -> G + Send + Sync + 'static,
        answers: bool,
    ) -> Result<Subscribed, Refused> {
        self.0.known(topic)?;
        let facts = &self.0.facts;
        if !facts.speaks(self.0.side.other(), topic) || (answers && !facts.two_way(topic)) {
            return Err(Refused::new("OneWay"));
        }
        let held = Arc::new(Held {
            run: Arc::new(move |data| run(data).given()),
            answers,
        });
        let topic = topic.to_string();
        let mut now = hold(&self.0.state);
        let old = now.topics.insert(topic.clone(), held.clone());
        drop(now);
        drop(old); // with nothing held: what it held may be this link's
        Ok(Subscribed {
            link: Arc::downgrade(&self.0),
            topic,
            held,
        })
    }

    /// For your road: it was cut, and it carries again. What the other side may not have is given again, the same bytes, and the other side is
    /// asked where it is. Put the new connection in place first. Too soon, twice, or once it is over, it breaks nothing.
    pub fn back(&self) {
        self.act(|now| {
            if now.state() == State::Closed {
                return;
            }
            if !matches!(now.stage, Stage::Open(_)) {
                return now.echo(now.last.clone());
            }
            now.echo(now.opener.clone());
            for one in now.kept.iter_mut().filter(|one| !one.gone) {
                one.again = Again::Now;
            }
            now.patient();
            now.owe(Due {
                ask: true,
                ..Due::default()
            });
        });
    }

    /// Leaves. The link is over: what comes is no longer read, what was not given to `send` yet never is, and the keys are erased. At the hour agreed, the link does so by itself.
    pub fn close(&self) {
        let left: Result<(), Refused> = self.act(|now| {
            if now.state() == State::Closed {
                return Ok(());
            }
            now.leave(Ended::Left)
        });
        if let Err(e) = left {
            self.error(&e);
        }
    }

    /// Begins again once it is over, **from either side**: a new [`listen`] with the same terms and the same functions, so a new
    /// invitation, a new agreement, new keys, and six digits compared again. When both signed `reversible` and the link did open, the new
    /// terms cite the old ones. `change` receives both as they were, and gives them back, changed or not.
    pub fn reversible(
        &self,
        change: impl FnOnce(Offer, Given) -> (Offer, Given),
    ) -> Result<Link, Refused> {
        if self.state() != State::Closed {
            return Err(Refused::new("NotClosed"));
        }
        let old = self.0.facts.clone();
        let cites = old.again && self.peer().is_some();
        let (mut host, mut guest, mut keeps) = (old.host, old.guest, old.keeps);
        if self.0.side == Side::Guest {
            // Whoever begins again is the host: what was said of the guest is now said of the host, and the other way round.
            std::mem::swap(&mut host, &mut guest);
            keeps.iter_mut().for_each(|k| k.by = k.by.other());
        }
        let offer = Offer::on(old.both)
            .from_host(host)
            .from_guest(guest)
            .keeps(keeps)
            .people(old.people)
            .purpose(&old.purpose)
            .lasts(old.lasts)
            .reversible(old.again)
            .cites(cites.then_some(self.agreement()));
        let (offer, given) = change(offer, self.0.given.clone());
        let next = listen(offer, given)?;
        let topics = hold(&self.0.state).topics.clone();
        let facts = &next.0.facts;
        let topics = topics
            .into_iter()
            .filter(|(topic, _)| facts.speaks(Side::Guest, topic))
            .map(|(topic, held)| {
                let (run, answers) = (held.run.clone(), held.answers && facts.two_way(&topic));
                (topic, Arc::new(Held { run, answers }))
            });
        hold(&next.0.state).topics.extend(topics);
        Ok(next)
    }
}

/// Waits for one other side. Give it [`Link::invite`]; compare the six digits by voice; then it is open.
pub fn listen(offer: Offer, given: Given) -> Result<Link, Refused> {
    let zone = *random()?;
    let mut door = AtDoor::new(zone)?;
    let now = clock();
    let former = offer
        .cites
        .as_deref()
        .map(Agreement::from_wire)
        .transpose()?;
    let cites = former.as_ref().map(Agreement::fingerprint).transpose()?;
    let ends = now.saturating_add(offer.lasts);
    if offer.people && !given.person {
        return Err(Refused::new("PersonNeeded"));
    }
    let facts = Facts {
        zone,
        key: door.key(),
        exchange: door.exchange(),
        purpose: offer.purpose,
        both: offer.both,
        host: offer.host,
        guest: offer.guest,
        keeps: offer.keeps,
        people: offer.people,
        lasts: offer.lasts,
        ends,
        again: offer.reversible,
        cites,
    }
    .checked()?;
    // As the other side reads it: what it would refuse is refused here.
    let terms = Agreement::from_wire(&facts.agreement().to_wire()?)?;
    if former.is_some_and(|f| !f.is_cited_by(&terms)) {
        return Err(Refused::new("NotCitable"));
    }
    let until = now + waits(offer.enter, offer.lasts)?;
    let invite = invitation(&terms, until, *random()?)?;
    door.open(&invite, given.person, ends)?;
    Link::begin(
        given,
        Stage::Host(Box::new(door)),
        facts,
        Some(invite),
        until,
    )
}

/// Joins who gave this invitation. Calling it is the yes to [`terms`]. An invitation serves once.
///
/// `send` is called at once, before this returns.
pub fn connect(invite: &str, given: Given) -> Result<Link, Refused> {
    let Invited {
        facts, until: ends, ..
    } = read(invite)?;
    if facts.people && !given.person {
        return Err(Refused::new("PersonNeeded"));
    }
    let spent = given.used.read(ends).map_err(kept)?;
    let until = clock().saturating_add(facts.lasts);
    let guest = Arriving::new(invite, &spent, given.person, until)?;
    let first = guest.first();
    let link = Link::begin(given, Stage::Guest(Box::new(guest)), facts, None, ends)?;
    link.act(|now| now.steps.push_back(first.into()));
    Ok(link)
}

#[cfg(test)]
mod trials;

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering::SeqCst};

    type Way = Arc<Mutex<VecDeque<(bool, String)>>>;

    /// Two sides in one thread, open, and the road between them: it keeps each text until `run`.
    fn open() -> (Link, Link, Way) {
        let way = Way::default();
        let to = |b: bool| {
            let way = way.clone();
            move |text: &str| hold(&way).push_back((b, text.to_string()))
        };
        let a = listen(Offer::on(["t"]), Given::new(to(true))).unwrap();
        let b = connect(a.invite().unwrap(), Given::new(to(false))).unwrap();
        run(&a, &b, &way);
        a.confirm(true).unwrap();
        b.confirm(true).unwrap();
        run(&a, &b, &way);
        assert_eq!((a.state(), b.state()), (State::Open, State::Open));
        (a, b, way)
    }

    fn run(a: &Link, b: &Link, way: &Way) {
        loop {
            let Some((to_b, text)) = hold(way).pop_front() else {
                return;
            };
            if to_b { b } else { a }.receive(&text);
        }
    }

    /// The time of this call is over, and the thread that waits for it has not seen it yet.
    fn over(call: &Answer) {
        call.slot.ends.set(Instant::now()).unwrap();
    }

    #[test]
    fn a_call_never_leaves_after_its_time_though_who_waits_is_late() {
        let (a, b, way) = open();
        let ran = Arc::new(AtomicBool::new(false));
        let to = ran.clone();
        a.subscribe("t", move |_| to.store(true, SeqCst), true)
            .unwrap();
        hold(&b.0.state).carrying = true; // the road is busy
        let call = b.call("t", 1).unwrap();
        over(&call);
        hold(&b.0.state).carrying = false;
        b.publish("t", 2).unwrap();
        assert_eq!(hold(&way).len(), 1); // what was published, alone
        let given = call.wait(Duration::ZERO);
        assert_eq!(given.unwrap_err().reason(), "NotSent");
        a.subscribe("t", |_| (), true).unwrap();
        run(&a, &b, &way);
        assert!(!ran.load(SeqCst));
    }

    #[test]
    fn an_answer_after_the_time_is_refused_though_who_waits_is_late() {
        let (a, b, way) = open();
        a.subscribe("t", |n: Value| n, true).unwrap();
        let call = b.call("t", 1).unwrap();
        over(&call);
        run(&a, &b, &way);
        let given = call.wait(Duration::ZERO);
        assert_eq!(given.unwrap_err().reason(), "Timeout");
    }

    #[test]
    fn who_waits_is_told_before_any_function_runs_when_the_hour_comes_while_sending() {
        let way = Way::default();
        let to = |b: bool| {
            let way = way.clone();
            move |text: &str| hold(&way).push_back((b, text.to_string()))
        };
        let a = listen(Offer::on(["t"]).lasts(4), Given::new(to(true))).unwrap();
        let (inner, real) = (Arc::new(OnceLock::<Weak<Inner>>::new()), to(false));
        let hour = inner.clone();
        let send = move |text: &str| {
            real(text);
            if let Some(link) = hour.get().and_then(Weak::upgrade) {
                // The hour comes while the road carries this text.
                let over = || match &mut hold(&link.state).stage {
                    Stage::Open(inside) => inside.closed(),
                    _ => true,
                };
                while !over() {
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
        };
        let b = connect(a.invite().unwrap(), Given::new(send)).unwrap();
        run(&a, &b, &way);
        a.confirm(true).unwrap();
        b.confirm(true).unwrap();
        run(&a, &b, &way);
        let call = b.call("t", 1).unwrap();
        let (slot, told) = (call.slot.clone(), Arc::new(AtomicBool::new(false)));
        let seen = told.clone();
        b.subscribe(
            "t",
            move |_| seen.store(hold(&slot.held).0.is_some(), SeqCst),
            false,
        )
        .unwrap();
        hold(&way).clear();
        a.publish("t", 2).unwrap();
        hold(&b.0.state).carrying = true; // the road is busy: two texts wait
        b.publish("t", 3).unwrap();
        b.publish("t", 4).unwrap();
        hold(&b.0.state).carrying = false;
        let _ = inner.set(Arc::downgrade(&b.0));
        let text = hold(&way).pop_front().unwrap().1;
        b.receive(&text);
        assert_eq!(b.state(), State::Closed);
        assert!(told.load(SeqCst));
    }

    #[test]
    fn whoever_leaves_during_the_meeting_sends_nothing_more_not_even_the_yes() {
        for host in [true, false] {
            let way = Way::default();
            let to = |b: bool| {
                let way = way.clone();
                move |text: &str| hold(&way).push_back((b, text.to_string()))
            };
            let a = listen(Offer::on(["t"]), Given::new(to(true))).unwrap();
            let b = connect(a.invite().unwrap(), Given::new(to(false))).unwrap();
            run(&a, &b, &way);
            let (one, other) = if host { (&a, &b) } else { (&b, &a) };
            other.confirm(true).unwrap();
            run(&a, &b, &way);
            hold(&one.0.state).carrying = true; // the road is busy
            one.confirm(true).unwrap();
            one.close();
            hold(&one.0.state).carrying = false;
            one.carry();
            assert_eq!(hold(&way).len(), 0);
            assert_eq!(
                (one.state(), other.state()),
                (State::Closed, State::Connecting)
            );
        }
    }
}
