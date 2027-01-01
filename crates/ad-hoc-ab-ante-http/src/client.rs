//! The two sides a receiver needs, over the conventional door of `spec/12`: what the TypeScript and Python participants do, in Rust.
//!
//! - calling a consumer: subscribe and unsubscribe with the authority's key ([`attach_by_key`], [`detach_by_key`]), then [`read`],
//!   [`reply`] and [`ask`] with a ticket, every call signed in the Standard Webhooks shape;
//! - observing at the path the attachment named ([`observe`], A204), signed the same way;
//! - receiving a push ([`receive`]): verified as received, then read strictly;
//! - holding a read open ([`HeldRead`], A212): each event verified, in the order the stream wrote it.
//!
//! The network and the clock are given, so that nothing here depends on a library: `post(url, headers, body)` gives the status and the
//! text of the answer.
//!
//! An address in plain HTTP is refused before anything is sent, except this same computer (`localhost`, or its own address): the key and
//! the secret would cross in clear, and the pages read are not signed.
//!
//! ⛔ **Two things your `post` must do**, and nothing here checks: never follow a redirection, since what is signed goes to the
//! address named and nowhere else (a 3xx it gives back is refused here); and stop reading an answer after [`ANSWER_MAX`] bytes.

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;
use std::net::Ipv4Addr;

use crate::{
    check_expected, secret_from_text, sign, verify, Ask, Half, HttpRefusal, Message, Observation,
    Origin, Outcome, Page, Reply, SolicitationMsg, Thread, PAGE_MAX, TOLERANCE_S,
};
use serde_json::{json, Map, Value};
use zeroize::Zeroizing;

mod held;
pub use held::{
    Held, HeldMessage, HeldRead, HeldReader, HELD_PAUSES_S, HELD_PENDING_MAX, HELD_QUIET_S,
};

/// The longest answer read, in bytes: a page of `PAGE_MAX`, written inside a JSON text. Longer, it is refused.
pub const ANSWER_MAX: usize = 2 * PAGE_MAX + 4_096;

/// What the network you give may fail with.
pub type Failure = Box<dyn Error + Send + Sync>;

/// Why a call did not succeed.
#[derive(Debug)]
pub enum ClientError {
    /// Refused here, by the protocol: nothing was sent, or what came was not used.
    Refused(HttpRefusal),
    /// The consumer refused: its status and the refusal's name, never the data.
    Answered {
        /// The status of the answer; 0 when nothing was called.
        status: u16,
        /// The refusal's name.
        code: String,
    },
    /// The network you gave failed.
    Road(Failure),
    /// The system gave no random bytes: no id, so no call.
    NoRandom,
}

impl fmt::Display for ClientError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ClientError::Refused(why) => why.fmt(f),
            ClientError::Answered { status, code } => write!(f, "{status} {code}"),
            ClientError::Road(why) => why.fmt(f),
            ClientError::NoRandom => f.write_str("the system gave no random bytes"),
        }
    }
}

impl Error for ClientError {}

impl From<HttpRefusal> for ClientError {
    fn from(why: HttpRefusal) -> ClientError {
        ClientError::Refused(why)
    }
}

/// What a consumer gave to this receiver.
#[derive(Clone, PartialEq, Eq)]
pub struct Attachment {
    /// The consumer's base address, for example `https://api.example/base`.
    pub base: String,
    /// `<consumer>/<ticket>`, as the consumer gave it.
    pub attachment: String,
    /// Where the consumer takes observations, relative to the base (A204). None: it takes none.
    pub observe: Option<String>,
    secret: Zeroizing<String>,
}

impl fmt::Debug for Attachment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Attachment")
            .field("base", &self.base)
            .field("attachment", &self.attachment)
            .finish_non_exhaustive()
    }
}

impl Attachment {
    /// `secret` is `whsec_<base64>`, said once at attachment.
    pub fn new(base: &str, attachment: &str, secret: &str) -> Attachment {
        Attachment {
            base: base.to_string(),
            attachment: attachment.to_string(),
            observe: None,
            secret: Zeroizing::new(secret.to_string()),
        }
    }

    /// The secret, to keep where secrets are kept: the consumer says it once.
    pub fn secret(&self) -> &str {
        &self.secret
    }
}

/// What [`attach_by_key`] asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wanted {
    /// The platform that receives.
    pub platform: Platform,
    /// Where pushes go; none when everything is read.
    pub endpoint: Option<String>,
    /// The spaces wanted.
    pub spaces: Vec<String>,
    /// How the prepared half comes.
    pub ab_ante: Movement,
    /// How the situated half comes.
    pub ad_hoc: Movement,
}

/// The platform that receives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    /// `n8n`
    N8n,
    /// `zapier`
    Zapier,
    /// `make`
    Make,
    /// `webhook`: any other.
    Webhook,
}

/// How a half comes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Movement {
    /// The consumer sends it.
    Push,
    /// The receiver reads it.
    Pull,
}

impl Platform {
    fn word(self) -> &'static str {
        match self {
            Platform::N8n => "n8n",
            Platform::Zapier => "zapier",
            Platform::Make => "make",
            Platform::Webhook => "webhook",
        }
    }
}

impl Movement {
    fn word(self) -> &'static str {
        match self {
            Movement::Push => "push",
            Movement::Pull => "pull",
        }
    }
}

/// What a person chose, for [`reply`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    /// The id of this reply, kept when it is sent again.
    pub id: String,
    /// The id of the solicitation.
    pub solicitation: String,
    /// The token the solicitation carried.
    pub answer: String,
    /// Accept, decline or cancel.
    pub outcome: Outcome,
    /// One value of the solicitation's list, when it is accepted.
    pub expected: Option<String>,
    /// The codes (A214), only under the keys and bounds the solicitation named; empty, they are absent on the wire.
    pub codes: BTreeMap<String, String>,
}

fn door(base: &str, path: &str) -> Result<String, HttpRefusal> {
    allowed(format!("{}/{path}", base.trim_end_matches('/')))
}

/// Where a call may go: HTTPS, or this same computer. Elsewhere in clear, whoever is on the way reads the key and the secret, and changes
/// a page read. The text itself is judged, the same in the three languages (`conformity/addresses.txt`).
fn allowed(url: String) -> Result<String, HttpRefusal> {
    let clean = !url.contains(|c: char| c <= ' ' || c == '\x7f' || c == '\\');
    let (scheme, rest) = url.split_once("://").unwrap_or_default();
    let whole = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let goes = if scheme.eq_ignore_ascii_case("https") {
        !whole.is_empty() && !whole.contains('@')
    } else {
        // What follows the last colon is a port only when it is all digits: `[::1]` ends with a bracket.
        let host = match whole.rsplit_once(':') {
            Some((host, port)) if port.bytes().all(|b| b.is_ascii_digit()) => host,
            _ => whole,
        };
        scheme.eq_ignore_ascii_case("http")
            && (host.eq_ignore_ascii_case("localhost")
                || host == Ipv4Addr::LOCALHOST.to_string()
                || host == "[::1]")
    };
    if clean && goes {
        Ok(url)
    } else {
        Err(HttpRefusal::Malformed("address"))
    }
}

fn text(body: &Map<String, Value>, key: &str) -> Option<String> {
    let said = body.get(key)?.as_str()?;
    (!said.is_empty()).then(|| said.to_string())
}

fn body_of(said: &str) -> Map<String, Value> {
    match serde_json::from_str(said) {
        Ok(Value::Object(body)) => body,
        _ => Map::new(),
    }
}

fn refused(status: u16, body: &Map<String, Value>) -> ClientError {
    let code = text(body, "code").or_else(|| text(body, "error"));
    ClientError::Answered {
        status,
        code: code.unwrap_or_else(|| "refused".to_string()),
    }
}

/// The body of an answer, or the name of its refusal.
fn answer(status: u16, said: &str) -> Result<Map<String, Value>, ClientError> {
    if said.len() > ANSWER_MAX {
        return Err(HttpRefusal::Malformed("size").into());
    }
    let body = body_of(said);
    if (200..300).contains(&status) {
        Ok(body)
    } else {
        Err(refused(status, &body))
    }
}

fn message_id() -> Result<String, ClientError> {
    let mut bytes = [0u8; 12];
    getrandom::getrandom(&mut bytes).map_err(|_| ClientError::NoRandom)?;
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    Ok(format!("msg_{hex}"))
}

/// The headers of a signed call: a new id each time.
fn signed_headers(
    a: &Attachment,
    body: &str,
    now: u64,
) -> Result<Vec<(&'static str, String)>, ClientError> {
    let id = message_id()?;
    let secret = Zeroizing::new(secret_from_text(&a.secret)?);
    let signature = sign(&secret, &id, now, body)?;
    Ok(vec![
        ("content-type", "application/json".to_string()),
        ("x-ab-ante-attachment", a.attachment.clone()),
        ("webhook-id", id),
        ("webhook-timestamp", now.to_string()),
        ("webhook-signature", signature),
    ])
}

fn lent<'a>(headers: &'a [(&'static str, String)]) -> Vec<(&'a str, &'a str)> {
    headers.iter().map(|(k, v)| (*k, v.as_str())).collect()
}

fn signed<P>(
    post: &mut P,
    a: &Attachment,
    url: &str,
    body: &str,
    now: u64,
) -> Result<Map<String, Value>, ClientError>
where
    P: FnMut(&str, &[(&str, &str)], &str) -> Result<(u16, String), Failure>,
{
    let headers = signed_headers(a, body, now)?;
    let (status, text) = post(url, &lent(&headers), body).map_err(ClientError::Road)?;
    answer(status, &text)
}

fn by_key<P>(
    post: &mut P,
    url: &str,
    credential: &str,
    body: &str,
) -> Result<Map<String, Value>, ClientError>
where
    P: FnMut(&str, &[(&str, &str)], &str) -> Result<(u16, String), Failure>,
{
    let headers = [
        ("content-type", "application/json"),
        ("x-ab-ante-key", credential),
    ];
    let (status, text) = post(url, &headers, body).map_err(ClientError::Road)?;
    answer(status, &text)
}

/// Subscribes with the authority's key (`<consumer>/<dk_…>`): the attachment, and its secret said once.
pub fn attach_by_key<P>(
    mut post: P,
    base: &str,
    credential: &str,
    wanted: &Wanted,
) -> Result<Attachment, ClientError>
where
    P: FnMut(&str, &[(&str, &str)], &str) -> Result<(u16, String), Failure>,
{
    let body = json!({
        "platform": wanted.platform.word(),
        "endpoint": wanted.endpoint,
        "spaces": wanted.spaces,
        "ab_ante": wanted.ab_ante.word(),
        "ad_hoc": wanted.ad_hoc.word(),
    });
    let url = door(base, "key/attach")?;
    let said = by_key(&mut post, &url, credential, &body.to_string())?;
    let field = |name| text(&said, name).ok_or(HttpRefusal::Malformed(name));
    let secret = Zeroizing::new(field("secret")?);
    let mut given = Attachment::new(base, &field("attachment")?, &secret);
    given.observe = text(&said, "observe");
    Ok(given)
}

/// Unsubscribes what the key attached.
pub fn detach_by_key<P>(
    mut post: P,
    base: &str,
    credential: &str,
    attachment: &str,
) -> Result<bool, ClientError>
where
    P: FnMut(&str, &[(&str, &str)], &str) -> Result<(u16, String), Failure>,
{
    let ticket = attachment.split_once('/').map_or("", |(_, ticket)| ticket);
    let body = json!({ "ticket": ticket }).to_string();
    let said = by_key(&mut post, &door(base, "key/detach")?, credential, &body)?;
    Ok(said.get("detached") == Some(&Value::Bool(true)))
}

/// Reads what the ticket keeps of one half since `cursor`. A cursor no longer kept answers 410 `READ_LAPSED`: start again from none.
pub fn read<P>(
    mut post: P,
    a: &Attachment,
    half: Half,
    cursor: Option<&str>,
    now: u64,
) -> Result<Page, ClientError>
where
    P: FnMut(&str, &[(&str, &str)], &str) -> Result<(u16, String), Failure>,
{
    // The ticket is in the header alone, and both fields are always there.
    let body = format!(r#"{{"half":"{}","cursor":{}}}"#, half.word(), json!(cursor));
    let said = signed(&mut post, a, &door(&a.base, "read")?, &body, now)?;
    let page = text(&said, "page").ok_or(HttpRefusal::Malformed("page"))?;
    Ok(Page::from_wire(&page)?)
}

/// Replies to a solicitation for the person who chose, with the token it carried. A program that answers by itself uses
/// [`checked_reply`].
pub fn reply<P>(
    mut post: P,
    a: &Attachment,
    choice: Choice,
    now: u64,
) -> Result<Map<String, Value>, ClientError>
where
    P: FnMut(&str, &[(&str, &str)], &str) -> Result<(u16, String), Failure>,
{
    let body = Message::Reply(Reply {
        id: choice.id,
        solicitation: choice.solicitation,
        answer: choice.answer,
        outcome: choice.outcome,
        expected: choice.expected,
        codes: choice.codes,
        sentence: None,
        provenance: Origin::Dictated,
        thread: Thread::default(),
    })
    .to_wire()?;
    signed(&mut post, a, &door(&a.base, "reply")?, &body, now)
}

/// Sends a reply only after a local yes. `authorize` receives the final address, the attachment and the exact body, which carries the
/// answer token: bind them to the peer the solicitation came from. The deadline is looked at before the question and after it.
pub fn checked_reply<P>(
    mut post: P,
    a: &Attachment,
    asked: &SolicitationMsg,
    proposed: &Reply,
    authorize: impl FnOnce(&str, &str, &str) -> bool,
    mut clock: impl FnMut() -> u64,
) -> Result<Map<String, Value>, ClientError>
where
    P: FnMut(&str, &[(&str, &str)], &str) -> Result<(u16, String), Failure>,
{
    let unexpected = || ClientError::Refused(HttpRefusal::Unexpected);
    let token = asked.answer.as_ref().filter(|token| !token.is_empty());
    if token != Some(&proposed.answer) || proposed.solicitation != asked.id {
        return Err(unexpected());
    }
    let body = Message::Reply(proposed.clone()).to_wire()?;
    if !matches!(Message::from_wire(&body)?, Message::Reply(same) if same == *proposed) {
        return Err(unexpected());
    }
    check_expected(proposed, asked)?;
    let url = door(&a.base, "reply")?;
    let deadline = asked.expiry.deadline.raw();
    if clock() >= deadline || !authorize(&url, &a.attachment, &body) {
        return Err(unexpected());
    }
    let now = clock();
    if now >= deadline {
        return Err(unexpected());
    }
    signed(&mut post, a, &url, &body, now)
}

/// A person asks from their tool (`raised_hand`): nothing opens until they confirm it in the consumer. The codes name whose hand it is
/// (A205), by the token or handle the consumer gave, never a name.
pub fn ask<P>(
    mut post: P,
    a: &Attachment,
    id: &str,
    space: &str,
    request: &str,
    codes: BTreeMap<String, String>,
    now: u64,
) -> Result<Map<String, Value>, ClientError>
where
    P: FnMut(&str, &[(&str, &str)], &str) -> Result<(u16, String), Failure>,
{
    let body = Message::Ask(Ask {
        id: id.to_string(),
        space: space.to_string(),
        request: request.to_string(),
        codes,
        sentence: None,
        thread: Thread::default(),
    })
    .to_wire()?;
    signed(&mut post, a, &door(&a.base, "ask")?, &body, now)
}

/// Observes (A204), at the path the attachment named: codes only.
pub fn observe<P>(
    mut post: P,
    a: &Attachment,
    id: &str,
    space: &str,
    codes: BTreeMap<String, String>,
    provenance: Origin,
    now: u64,
) -> Result<Map<String, Value>, ClientError>
where
    P: FnMut(&str, &[(&str, &str)], &str) -> Result<(u16, String), Failure>,
{
    let Some(path) = a.observe.as_deref().filter(|path| !path.is_empty()) else {
        return Err(ClientError::Answered {
            status: 0,
            code: "NO_OBSERVATION_DOOR".to_string(),
        });
    };
    let url = allowed(resolved(&a.base, path).ok_or(HttpRefusal::Malformed("observe"))?)?;
    let body = Message::Observation(Observation {
        id: id.to_string(),
        space: space.to_string(),
        codes,
        provenance,
        thread: Thread::default(),
    })
    .to_wire()?;
    signed(&mut post, a, &url, &body, now)
}

/// A reference read against the base, as a browser reads a link (RFC 3986, 5.2). None: the base is no address.
fn resolved(base: &str, reference: &str) -> Option<String> {
    let base = base.split(['?', '#']).next()?.trim_end_matches('/');
    let (scheme, rest) = base.split_once("://")?;
    let (host, folder) = rest.split_once('/').unwrap_or((rest, ""));
    if host.is_empty() {
        return None;
    }
    let first = reference.split(['/', '?', '#']).next()?;
    if first.contains(':') {
        return Some(reference.to_string());
    }
    if reference.starts_with("//") {
        return Some(format!("{scheme}:{reference}"));
    }
    let end = reference.find(['?', '#']).unwrap_or(reference.len());
    let (path, after) = reference.split_at(end);
    let whole = match path.strip_prefix('/') {
        Some(path) => path.to_string(),
        None if folder.is_empty() => path.to_string(),
        None => format!("{folder}/{path}"),
    };
    let mut kept = Vec::new();
    for part in whole.split('/') {
        match part {
            "." => {}
            ".." => {
                kept.pop();
            }
            part => kept.push(part),
        }
    }
    if whole.ends_with("/.") || whole.ends_with("/..") || whole == "." || whole == ".." {
        kept.push("");
    }
    Some(format!("{scheme}://{host}/{}{after}", kept.join("/")))
}

/// Receives a push: verified as received, then read strictly. Its `webhook-id` comes first: the caller deduplicates on it.
pub fn receive<'a>(
    headers: impl IntoIterator<Item = (&'a str, &'a str)>,
    raw_body: &str,
    secret: &str,
    now: u64,
) -> Result<(String, Message), ClientError> {
    let (mut id, mut timestamp, mut signature) = ("", "", "");
    for (name, value) in headers {
        for (wanted, held) in [
            ("webhook-id", &mut id),
            ("webhook-timestamp", &mut timestamp),
            ("webhook-signature", &mut signature),
        ] {
            if name.eq_ignore_ascii_case(wanted) {
                *held = value;
            }
        }
    }
    let secret = Zeroizing::new(secret_from_text(secret)?);
    verify(
        &secret,
        id,
        timestamp,
        signature,
        raw_body,
        now,
        TOLERANCE_S,
    )?;
    Ok((id.to_string(), Message::from_wire(raw_body)?))
}

#[cfg(test)]
mod tests {
    use super::resolved;

    #[test]
    fn a_path_is_read_as_a_browser_reads_a_link() {
        let base = "https://c.example/api/zdr/sortie";
        for (reference, whole) in [
            ("../shadow", "https://c.example/api/zdr/shadow"),
            ("shadow", "https://c.example/api/zdr/sortie/shadow"),
            (
                "./a/./b?x=../y",
                "https://c.example/api/zdr/sortie/a/b?x=../y",
            ),
            ("/shadow", "https://c.example/shadow"),
            ("../../../../../x", "https://c.example/x"),
            ("..", "https://c.example/api/zdr/"),
            ("//d.example/x", "https://d.example/x"),
            ("https://d.example/x", "https://d.example/x"),
        ] {
            assert_eq!(resolved(base, reference).unwrap(), whole);
            assert_eq!(resolved(&format!("{base}/"), reference).unwrap(), whole);
        }
        assert_eq!(
            resolved("https://c.example", "x").unwrap(),
            "https://c.example/x"
        );
        assert_eq!(resolved("nothing", "x"), None);
    }
}
