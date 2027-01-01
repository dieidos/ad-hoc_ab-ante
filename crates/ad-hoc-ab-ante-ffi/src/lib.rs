//! The UniFFI target.
//!
//! Named consumer: a mobile application. It adds nothing to the protocol — it exposes what the core
//! already holds, and serves above all to **replay the golden case** on a third platform.
//!
//! *The golden case holds on every target, or it does not hold.*
//!
//! `BagJournal` exposes a journal of strings to native consumers. Consumers persist the
//! returned entries and fold over uncompensated statements. The journal requests a ticket
//! from its authority at each write. Envelope conversion uses the protocol's wire JSON;
//! the consumer holds the sealing keys.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

use ad_hoc_ab_ante_core::{
    verify_chain, Actor, Authority, Body, Consent, ConsentKind, ConsentState, Digest, Entry,
    EntryId, Expiry, Handling, Lapse, ObservationLevel, Provenance, Rank, Recipient, Resolution,
    RoleName, Seed, Space, Timestamp,
};
use std::sync::Mutex;

mod signer;
pub use signer::{Signer, SignerError};

uniffi::setup_scaffolding!();

/// The golden case author, UniFFI side — **the same value as on the other targets** (A87).
///
/// ⚠️ Nothing here can check it: `golden-case.txt` is what holds it, because the author enters an
/// entry's identifier. *The shared oracle holds what a repeated declaration cannot.*
pub const GOLDEN_CASE_AUTHOR: &str = "golden";

/// Replays a trajectory and yields its entry identifiers.
///
/// Two calls with the same words and the same seed yield exactly the same list — here as on any
/// other target.
#[uniffi::export]
pub fn trajectory(space: String, words: Vec<String>, seed: u64) -> Vec<String> {
    let mut j: ad_hoc_ab_ante_core::Journal<String> =
        ad_hoc_ab_ante_core::Journal::new(Space::parse(&space));
    for (i, word) in words.iter().enumerate() {
        let ticket = Authority::InProcess
            .ticket(&Resolution::fresh())
            .expect("in process, the authority is always at hand");
        j.record(
            ticket,
            Actor(GOLDEN_CASE_AUTHOR.into()),
            None,
            Provenance::ByHand,
            Seed(seed + i as u64),
            word.clone(),
        );
    }
    j.entries().iter().map(|e| e.id.hex()).collect()
}

// ── The refusal, one enum — the boundary refuses by name, never a panic across it ───────────────

/// What a call of this crate refuses, by name.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Error)]
pub enum BagError {
    /// The space belongs to the protocol (`ab-ante.rule:*`): an ordinary journal does not open
    /// there — the only boundary the TS port keeps too.
    ReservedSpace {
        /// The space refused.
        space: String,
    },
    /// A gesture the journal refused (unknown rank, already compensated).
    JournalRefused {
        /// The refusal's own sentence (`gesture` + `cause`).
        what: String,
    },
    /// A reread field is not shaped as the protocol's own (a hex id, a digest, a body).
    Malformed {
        /// What was malformed.
        what: String,
    },
    /// An envelope the wire could not carry.
    EnvelopeRefused {
        /// The refusal's own sentence.
        what: String,
    },
}

impl std::fmt::Display for BagError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ReservedSpace { space } => write!(
                f,
                "journal refused towards `{space}`: this space belongs to the protocol"
            ),
            Self::JournalRefused { what }
            | Self::Malformed { what }
            | Self::EnvelopeRefused { what } => f.write_str(what),
        }
    }
}

impl std::error::Error for BagError {}

fn malformed(what: &str) -> BagError {
    BagError::Malformed {
        what: what.to_string(),
    }
}

// ── Small wire codecs (the envelope crate keeps its own private; the boundary needs the same) ───

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn hex_decode<const N: usize>(text: &str) -> Option<[u8; N]> {
    if text.len() != N * 2 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = [0u8; N];
    for (i, o) in out.iter_mut().enumerate() {
        *o = u8::from_str_radix(&text[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn b64_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | (u32::from(*chunk.get(2).unwrap_or(&0)));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(B64[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn b64_decode(text: &str) -> Option<Vec<u8>> {
    if text.is_empty() || text.len() % 4 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let bytes = text.as_bytes();
    for (q, chunk) in bytes.chunks(4).enumerate() {
        let last = q == bytes.len() / 4 - 1;
        let mut n = 0u32;
        let mut pads = 0;
        for (i, &c) in chunk.iter().enumerate() {
            let v = if c == b'=' && last && i >= 2 {
                pads += 1;
                0
            } else if pads > 0 {
                return None;
            } else {
                B64.iter().position(|&x| x == c)? as u32
            };
            n = (n << 6) | v;
        }
        let three = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
        out.extend_from_slice(&three[..3 - pads]);
    }
    (b64_encode(&out) == text).then_some(out)
}

// ── Shared shapes ─────────────────────────────────────────────────────────────────────────────

/// The journal's write regimes — `Authority`, carried as a choice (an FFI enum cannot hold the
/// ceremony: the ticket is asked inside, at every write, and never stored).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum AuthorityKind {
    /// A remote authority orders; a stale resolution refuses writes.
    RemoteCore,
    /// A sequencer on the local network.
    LocalHost,
    /// No server: the authority is in the process — the phone's own regime.
    InProcess,
}

impl From<AuthorityKind> for Authority {
    fn from(k: AuthorityKind) -> Self {
        match k {
            AuthorityKind::RemoteCore => Authority::RemoteCore,
            AuthorityKind::LocalHost => Authority::LocalHost,
            AuthorityKind::InProcess => Authority::InProcess,
        }
    }
}

impl From<Authority> for AuthorityKind {
    fn from(a: Authority) -> Self {
        match a {
            Authority::RemoteCore => AuthorityKind::RemoteCore,
            Authority::LocalHost => AuthorityKind::LocalHost,
            Authority::InProcess => AuthorityKind::InProcess,
        }
    }
}

/// Where an entry comes from — `repr(u8)`, the same four as the core and the TS port.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ProvenanceKind {
    /// Written by hand, by a person.
    ByHand,
    /// Dictated.
    Dictated,
    /// Put forward as a hypothesis, awaiting confirmation.
    Hypothesis,
    /// Generated by a machine.
    Generated,
}

impl From<ProvenanceKind> for Provenance {
    fn from(k: ProvenanceKind) -> Self {
        match k {
            ProvenanceKind::ByHand => Provenance::ByHand,
            ProvenanceKind::Dictated => Provenance::Dictated,
            ProvenanceKind::Hypothesis => Provenance::Hypothesis,
            ProvenanceKind::Generated => Provenance::Generated,
        }
    }
}

impl From<Provenance> for ProvenanceKind {
    fn from(p: Provenance) -> Self {
        match p {
            Provenance::ByHand => ProvenanceKind::ByHand,
            Provenance::Dictated => ProvenanceKind::Dictated,
            Provenance::Hypothesis => ProvenanceKind::Hypothesis,
            Provenance::Generated => ProvenanceKind::Generated,
        }
    }
}

/// How far a look goes — `ObservationLevel`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ObservationKind {
    /// Observing in order to prepare addressed matter.
    Preparation,
    /// Perceiving without materialising.
    Shadow,
}

impl From<ObservationKind> for ObservationLevel {
    fn from(k: ObservationKind) -> Self {
        match k {
            ObservationKind::Preparation => ObservationLevel::Preparation,
            ObservationKind::Shadow => ObservationLevel::Shadow,
        }
    }
}

/// One entry of the journal — the same fields the TS port carries: `id` and digests in hex,
/// the body as exactly one of `said` / `undone`.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct BagEntry {
    /// The identifier, derived — hex of the digest's first 16 bytes.
    pub id: String,
    /// The position within the space.
    pub rank: u64,
    /// The predecessor's digest, hex — the chain.
    pub prev_digest: String,
    /// Who wrote — never a proof.
    pub author: String,
    /// Who decided, when that is not who produced.
    pub confirmed_by: Option<String>,
    /// Where it comes from.
    pub provenance: ProvenanceKind,
    /// The seed.
    pub seed: u64,
    /// The contribution, when this entry says one.
    pub said: Option<String>,
    /// The rank it undoes, when this entry compensates one.
    pub undone: Option<u64>,
}

fn entry_ffi(e: &Entry<String>) -> BagEntry {
    BagEntry {
        id: e.id.hex(),
        rank: e.rank.0,
        prev_digest: e.prev_digest.hex(),
        author: e.author.0.clone(),
        confirmed_by: e.confirmed_by.as_ref().map(|a| a.0.clone()),
        provenance: e.provenance.into(),
        seed: e.seed.0,
        said: match &e.body {
            Body::Said(p) => Some(p.clone()),
            Body::Undone(_) => None,
        },
        undone: match &e.body {
            Body::Said(_) => None,
            Body::Undone(r) => Some(r.0),
        },
    }
}

fn entry_core(e: &BagEntry) -> Result<Entry<String>, BagError> {
    let id: [u8; 16] = hex_decode(&e.id).ok_or_else(|| malformed("entry id"))?;
    let prev: [u8; 32] = hex_decode(&e.prev_digest).ok_or_else(|| malformed("prev_digest"))?;
    let body = match (&e.said, &e.undone) {
        (Some(p), None) => Body::Said(p.clone()),
        (None, Some(r)) => Body::Undone(Rank(*r)),
        _ => {
            return Err(malformed(
                "an entry says or undoes, never both, never neither",
            ))
        }
    };
    Ok(Entry {
        id: EntryId::from_bytes(id),
        rank: Rank(e.rank),
        prev_digest: Digest::from_bytes(prev),
        author: Actor(e.author.clone()),
        confirmed_by: e.confirmed_by.clone().map(Actor),
        provenance: e.provenance.into(),
        seed: Seed(e.seed),
        body,
    })
}

/// A named point on the trajectory — `Waypoint`.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct BagWaypoint {
    /// The name the consumer gave.
    pub name: String,
    /// The rank reached when it was set.
    pub at: u64,
}

/// What an `ObserveTicket` shows a consumer: how far the look goes, and who granted it (A178 — the
/// granted_by is *read*, never dropped).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct LookTicket {
    /// How far this ticket allows one to look.
    pub level: ObservationKind,
    /// The authority that minted it.
    pub granted_by: AuthorityKind,
}

// ── The bag's journal ─────────────────────────────────────────────────────────────────────────

/// One journal per space — `Journal<String>` behind the boundary. The ticket is asked of the
/// declared authority at every write (the resolution's freshness is what the caller last resolved:
/// `set_resolution`), so a `RemoteCore` journal under a stale resolution refuses to write rather
/// than queue. In memory, pure: `record` yields the entry to persist, `restore` receives the
/// reread ones — the store stays the consumer's, as on the TS port.
#[derive(uniffi::Object)]
pub struct BagJournal {
    inner: Mutex<ad_hoc_ab_ante_core::Journal<String>>,
    authority: Authority,
    fresh: Mutex<bool>,
}

const PROTOCOL_STATUS_SPACE_PREFIX: &str = "ab-ante.rule:";

impl BagJournal {
    fn from_inner(
        j: ad_hoc_ab_ante_core::Journal<String>,
        authority: AuthorityKind,
        fresh: bool,
    ) -> Self {
        Self {
            inner: Mutex::new(j),
            authority: authority.into(),
            fresh: Mutex::new(fresh),
        }
    }

    fn ticket(&self) -> Result<ad_hoc_ab_ante_core::WriteTicket, BagError> {
        let fresh = *self.fresh.lock().expect("journal lock");
        let resolution = if fresh {
            Resolution::fresh()
        } else {
            Resolution::stale()
        };
        // The core's own sentence crosses, word for word — `refusal.remote_stale_authority`
        // in `vectors.txt` holds it on every target.
        self.authority
            .ticket(&resolution)
            .map_err(|r| BagError::JournalRefused {
                what: r.to_string(),
            })
    }
}

#[uniffi::export]
impl BagJournal {
    /// Opens an empty journal for a space — refused when the space belongs to the protocol
    /// (`ab-ante.rule:*`, the refusal `vectors.txt` names `projection.reserved_space_refusal`).
    #[uniffi::constructor]
    pub fn new(
        space: String,
        authority: AuthorityKind,
        resolution_fresh: bool,
    ) -> Result<Self, BagError> {
        if space.starts_with(PROTOCOL_STATUS_SPACE_PREFIX) {
            return Err(BagError::ReservedSpace { space });
        }
        Ok(Self::from_inner(
            ad_hoc_ab_ante_core::Journal::new(Space::parse(&space)),
            authority,
            resolution_fresh,
        ))
    }

    /// Rebuilt from what the consumer reread — replay, never a fresh start.
    #[uniffi::constructor]
    pub fn restore(
        space: String,
        entries: Vec<BagEntry>,
        authority: AuthorityKind,
        resolution_fresh: bool,
    ) -> Result<Self, BagError> {
        if space.starts_with(PROTOCOL_STATUS_SPACE_PREFIX) {
            return Err(BagError::ReservedSpace { space });
        }
        let entries = entries
            .iter()
            .map(entry_core)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self::from_inner(
            ad_hoc_ab_ante_core::Journal::restore(Space::parse(&space), entries),
            authority,
            resolution_fresh,
        ))
    }

    /// Tells the journal what the last resolution answered: fresh writes, stale refuses them
    /// under `RemoteCore` only.
    pub fn set_resolution(&self, fresh: bool) {
        *self.fresh.lock().expect("journal lock") = fresh;
    }

    /// Grants a look — `Authority::observe`: always issued, it only says how far and by whom.
    pub fn observe(&self, level: ObservationKind) -> LookTicket {
        let t = self.authority.observe(level.into());
        LookTicket {
            level,
            granted_by: t.granted_by().into(),
        }
    }

    /// This journal's space, in its textual form.
    pub fn space(&self) -> String {
        self.inner.lock().expect("journal lock").space().as_text()
    }

    /// The ordered sequence of entries.
    pub fn entries(&self) -> Vec<BagEntry> {
        self.inner
            .lock()
            .expect("journal lock")
            .entries()
            .iter()
            .map(entry_ffi)
            .collect()
    }

    /// The entries laid down as hypotheses and not yet confirmed.
    pub fn pending(&self) -> Vec<BagEntry> {
        self.inner
            .lock()
            .expect("journal lock")
            .pending()
            .into_iter()
            .map(entry_ffi)
            .collect()
    }

    /// The uncompensated `Said` entries — what a consumer-side reducer folds over (the `Reducer`
    /// trait does not cross; the fold stays the consumer's, as on other targets).
    pub fn uncompensated(&self) -> Vec<BagEntry> {
        let j = self.inner.lock().expect("journal lock");
        j.entries()
            .iter()
            .filter(|e| matches!(e.body, Body::Said(_)) && !j.is_compensated(e.rank))
            .map(entry_ffi)
            .collect()
    }

    /// The digest of the last entry — the one the next will carry. Hex, or the 64-zero root.
    pub fn head(&self) -> String {
        self.inner.lock().expect("journal lock").head().hex()
    }

    /// The rank where the chain breaks, or none when it holds — `verify_chain`. ⚠️ None is not *intact*: an entry
    /// removed at the end shows only in [`BagJournal::head`], compared with a head kept elsewhere (A221).
    pub fn verify(&self) -> Option<u64> {
        let j = self.inner.lock().expect("journal lock");
        match verify_chain(&j.space().as_text(), j.entries()) {
            Ok(_) => None,
            Err(r) => match r.cause {
                ad_hoc_ab_ante_core::Cause::BrokenChain { rank } => Some(rank),
                // `verify_chain` names no other cause today; should one appear, the chain is not
                // to be trusted from its first line — never a sentinel rank a JS number cannot hold.
                _ => Some(0),
            },
        }
    }

    /// True if the entry at this rank has been compensated.
    pub fn is_compensated(&self, rank: u64) -> bool {
        self.inner
            .lock()
            .expect("journal lock")
            .is_compensated(Rank(rank))
    }

    /// Writes a contribution and returns the entry to persist.
    pub fn record(
        &self,
        author: String,
        confirmed_by: Option<String>,
        provenance: ProvenanceKind,
        seed: u64,
        payload: String,
    ) -> Result<BagEntry, BagError> {
        let ticket = self.ticket()?;
        let e = self.inner.lock().expect("journal lock").record(
            ticket,
            Actor(author),
            confirmed_by.map(Actor),
            provenance.into(),
            Seed(seed),
            payload,
        );
        Ok(entry_ffi(&e))
    }

    /// Undoes the last uncompensated entry — one entry more, never one less.
    pub fn undo(&self, author: String, seed: u64) -> Result<BagEntry, BagError> {
        let ticket = self.ticket()?;
        self.inner
            .lock()
            .expect("journal lock")
            .undo(ticket, Actor(author), Seed(seed))
            .map(|e| entry_ffi(&e))
            .map_err(|r| BagError::JournalRefused {
                what: r.to_string(),
            })
    }

    /// Undoes one named entry — correcting an old line never costs the later ones.
    pub fn undo_one(&self, author: String, seed: u64, rank: u64) -> Result<BagEntry, BagError> {
        let ticket = self.ticket()?;
        self.inner
            .lock()
            .expect("journal lock")
            .undo_one(ticket, Actor(author), Seed(seed), Rank(rank))
            .map(|e| entry_ffi(&e))
            .map_err(|r| BagError::JournalRefused {
                what: r.to_string(),
            })
    }

    /// Sets a named point at the current position.
    pub fn waypoint(&self, name: String) -> BagWaypoint {
        let w = self.inner.lock().expect("journal lock").waypoint(name);
        BagWaypoint {
            name: w.name,
            at: w.at.0,
        }
    }

    /// The named points laid down so far.
    pub fn waypoints(&self) -> Vec<BagWaypoint> {
        self.inner
            .lock()
            .expect("journal lock")
            .waypoints()
            .iter()
            .map(|w| BagWaypoint {
                name: w.name.clone(),
                at: w.at.0,
            })
            .collect()
    }

    /// The entries up to a rank — **a read, never a truncation**.
    pub fn rewind_to(&self, at: u64) -> Vec<BagEntry> {
        let j = self.inner.lock().expect("journal lock");
        let w = ad_hoc_ab_ante_core::Waypoint {
            name: String::new(),
            at: Rank(at),
        };
        j.rewind_to(&w).iter().map(entry_ffi).collect()
    }
}

// ── Consent ───────────────────────────────────────────────────────────────────────────────────

/// What a consent is about — `ConsentKind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ConsentAbout {
    /// Turning a situated contribution into a collective one.
    Publish,
    /// Accepting to be solicited.
    BeSolicited,
    /// Accepting to be observed lastingly.
    Observation,
}

impl From<ConsentAbout> for ConsentKind {
    fn from(k: ConsentAbout) -> Self {
        match k {
            ConsentAbout::Publish => ConsentKind::Publish,
            ConsentAbout::BeSolicited => ConsentKind::BeSolicited,
            ConsentAbout::Observation => ConsentKind::Observation,
        }
    }
}

/// Where a consent stands — `ConsentState`, four states and never a boolean.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ConsentStanding {
    /// Granted.
    Granted,
    /// Explicitly declined.
    Declined,
    /// Granted, then come to term — always computed, never written.
    Expired,
    /// Never asked.
    NeverAsked,
}

impl From<ConsentState> for ConsentStanding {
    fn from(s: ConsentState) -> Self {
        match s {
            ConsentState::Granted => ConsentStanding::Granted,
            ConsentState::Declined => ConsentStanding::Declined,
            ConsentState::Expired => ConsentStanding::Expired,
            ConsentState::NeverAsked => ConsentStanding::NeverAsked,
        }
    }
}

/// A consent — `Consent`: the duration bound and the expiry are the consumer's own time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct BagConsent {
    /// What it is about.
    pub kind: ConsentAbout,
    /// Where it stands.
    pub state: ConsentStanding,
    /// The duration bound it admits, if any.
    pub bound: Option<u64>,
    /// The expiry of the consent itself, if any.
    pub until: Option<u64>,
}

fn consent_core(c: &BagConsent) -> Consent {
    Consent {
        kind: c.kind.into(),
        state: match c.state {
            ConsentStanding::Granted => ConsentState::Granted,
            ConsentStanding::Declined => ConsentState::Declined,
            ConsentStanding::Expired => ConsentState::Expired,
            ConsentStanding::NeverAsked => ConsentState::NeverAsked,
        },
        bound: c.bound,
        until: c.until.map(Timestamp::from_raw),
    }
}

/// A consent never asked — the starting point of everything (`Consent::never_asked`).
#[uniffi::export]
pub fn consent_never_asked(kind: ConsentAbout) -> BagConsent {
    BagConsent {
        kind,
        state: ConsentStanding::NeverAsked,
        bound: None,
        until: None,
    }
}

/// A granted consent, with the bound the consumer admits (`Consent::granted` /
/// `Consent::granted_until` when `until` is given).
#[uniffi::export]
pub fn consent_granted(kind: ConsentAbout, bound: Option<u64>, until: Option<u64>) -> BagConsent {
    BagConsent {
        kind,
        state: ConsentStanding::Granted,
        bound,
        until,
    }
}

/// The state **at an instant** — `Expired` once the date has passed, never written (`state_at`).
#[uniffi::export]
pub fn consent_state_at(consent: BagConsent, now: u64) -> ConsentStanding {
    consent_core(&consent)
        .state_at(Timestamp::from_raw(now))
        .into()
}

/// True if granted **at this instant** — `is_granted_at`.
#[uniffi::export]
pub fn consent_is_granted_at(consent: BagConsent, now: u64) -> bool {
    consent_core(&consent).is_granted_at(Timestamp::from_raw(now))
}

// ── Solicitation and handling — the wire shapes the TS port carries (engine/node.ts) ────────────

/// To whom — `Recipient`: a person or whoever holds a role.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum BagRecipient {
    /// A designated person.
    Person {
        /// Who.
        actor: String,
    },
    /// Whoever holds this role.
    Role {
        /// The role.
        role: String,
    },
}

/// What happens at the deadline — `Lapse`: the crate names it, the consumer does it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BagLapse {
    /// Ask again.
    Remind,
    /// Carry it higher.
    Escalate,
    /// Go on without the answer.
    Proceed,
}

fn lapse_core(l: BagLapse) -> Lapse {
    match l {
        BagLapse::Remind => Lapse::Remind,
        BagLapse::Escalate => Lapse::Escalate,
        BagLapse::Proceed => Lapse::Proceed,
    }
}

fn lapse_of_word(w: &str) -> Option<BagLapse> {
    match w {
        "remind" => Some(BagLapse::Remind),
        "escalate" => Some(BagLapse::Escalate),
        "proceed" => Some(BagLapse::Proceed),
        _ => None,
    }
}

/// A solicitation, as the phone reads one — the same shape the TS `solicitationOf` keeps: its id,
/// its recipient, its reason, its expiry and the finite list of expected replies. The generic
/// `Audience<E>` stays in the core: what crosses this boundary is the wire form.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct BagSolicitation {
    /// The solicitation's own reference.
    pub id: String,
    /// Whom it addresses.
    pub recipient: BagRecipient,
    /// Why you, why now.
    pub reason: String,
    /// When the waiting stops — the consumer's own time, seconds.
    pub deadline: u64,
    /// What happens then.
    pub lapse: BagLapse,
    /// The finite list of expected replies.
    pub expected: Vec<String>,
}

/// Reads a solicitation from its JSON matter (`{"id","reason","expected",…}` — the envelope's own
/// payload, as `solicitationOf` reads it) — `null` when a field is missing or empty: without its
/// recipient, reason, expiry or expected reply, it is not one.
#[uniffi::export]
pub fn solicitation_of(matter: String) -> Option<BagSolicitation> {
    let v: serde_json::Value = serde_json::from_str(&matter).ok()?;
    let o = v.as_object()?;
    let s = |k: &str| {
        o.get(k)
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|t| !t.is_empty())
    };
    let id = s("id")?.to_string();
    let reason = s("reason")?.to_string();
    let expected: Vec<String> = o
        .get("expected")?
        .as_array()?
        .iter()
        .filter_map(serde_json::Value::as_str)
        .map(str::to_string)
        .collect();
    if expected.is_empty() {
        return None;
    }
    let r = o.get("recipient").and_then(serde_json::Value::as_object);
    let recipient = r
        .and_then(|r| r.get("person").and_then(serde_json::Value::as_str))
        .map(|p| BagRecipient::Person {
            actor: p.to_string(),
        })
        .or_else(|| {
            r.and_then(|r| r.get("role").and_then(serde_json::Value::as_str))
                .map(|r| BagRecipient::Role {
                    role: r.to_string(),
                })
        })?;
    let e = o.get("expiry").and_then(serde_json::Value::as_object)?;
    let deadline = e.get("deadline").and_then(serde_json::Value::as_u64)?;
    let lapse = e
        .get("lapse")
        .and_then(serde_json::Value::as_str)
        .and_then(lapse_of_word)?;
    Some(BagSolicitation {
        id,
        recipient,
        reason,
        deadline,
        lapse,
        expected,
    })
}

/// The instruction at the deadline, once fallen — `Expiry::on_lapse`: nothing while it holds.
#[uniffi::export]
pub fn expiry_on_lapse(deadline: u64, lapse: BagLapse, now: u64) -> Option<BagLapse> {
    Expiry {
        deadline: Timestamp::from_raw(deadline),
        lapse: lapse_core(lapse),
    }
    .on_lapse(Timestamp::from_raw(now))
    .map(|l| match l {
        Lapse::Remind => BagLapse::Remind,
        Lapse::Escalate => BagLapse::Escalate,
        Lapse::Proceed => BagLapse::Proceed,
    })
}

/// What the consumer must do — `Handling`: three instructions, and no number (A176). Exposed as a
/// record the consumer fills and reads field by field, as the type intends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, uniffi::Record)]
pub struct BagHandling {
    /// Present both versions, do not arbitrate.
    pub side_by_side: bool,
    /// May be folded with what is already there.
    pub fold: bool,
    /// Invite the author to rejoin the current line.
    pub rejoin: bool,
}

impl From<BagHandling> for Handling {
    fn from(h: BagHandling) -> Self {
        Handling {
            side_by_side: h.side_by_side,
            fold: h.fold,
            rejoin: h.rejoin,
        }
    }
}

// ── The envelope on the wire (A195) ─────────────────────────────────────────────────────────────

/// An envelope as the wire carries it — `Envelope`, field by field (hex and base64 as text, as
/// `envelopeWireOf` writes them on the phone).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct WireEnvelope {
    /// The person it is for, or none when a role names it.
    pub person: Option<String>,
    /// The role it is for, or none when a person does.
    pub role: Option<String>,
    /// When the waiting stops — unix seconds.
    pub deadline: u64,
    /// What happens then — `remind` | `escalate` | `proceed`.
    pub lapse: String,
    /// The sender's Ed25519 public key, hex.
    pub sender: String,
    /// The ephemeral X25519 public key, hex.
    pub ephemeral: String,
    /// The nonce, hex.
    pub nonce: String,
    /// The sealed matter, base64.
    pub sealed: String,
    /// The signature, hex.
    pub signature: String,
}

fn envelope_core(e: &WireEnvelope) -> Result<ad_hoc_ab_ante_envelope::Envelope, BagError> {
    let m = |w: &str| BagError::Malformed {
        what: w.to_string(),
    };
    let recipient = match (&e.person, &e.role) {
        (Some(p), None) if !p.is_empty() => Recipient::Person(Actor(p.clone())),
        (None, Some(r)) if !r.is_empty() => Recipient::Role(RoleName(r.clone())),
        _ => return Err(m("recipient")),
    };
    let lapse = lapse_of_word(&e.lapse).map(lapse_core).ok_or(m("lapse"))?;
    Ok(ad_hoc_ab_ante_envelope::Envelope {
        recipient,
        expiry: Expiry {
            deadline: Timestamp::from_raw(e.deadline),
            lapse,
        },
        sender: hex_decode(&e.sender).ok_or(m("sender"))?,
        ephemeral: hex_decode(&e.ephemeral).ok_or(m("ephemeral"))?,
        nonce: hex_decode(&e.nonce).ok_or(m("nonce"))?,
        sealed: b64_decode(&e.sealed).ok_or(m("sealed"))?,
        signature: hex_decode(&e.signature).ok_or(m("signature"))?,
    })
}

/// The envelope on the wire (A195): one JSON object, its keys in this order — the same bytes from
/// every implementation (`envelope.wire` in the vectors).
#[uniffi::export]
pub fn envelope_to_wire(envelope: WireEnvelope) -> Result<String, BagError> {
    Ok(envelope_core(&envelope)?.to_wire())
}

/// Reads an envelope from the wire — strictly, as `Envelope::from_wire`: a field missing, a length
/// wrong, a lapse unknown, a key more, is refused by name. Reading does not verify.
#[uniffi::export]
pub fn envelope_from_wire(text: String) -> Result<WireEnvelope, BagError> {
    let e = ad_hoc_ab_ante_envelope::Envelope::from_wire(&text).map_err(|r| {
        BagError::EnvelopeRefused {
            what: r.to_string(),
        }
    })?;
    let (person, role) = match &e.recipient {
        Recipient::Person(a) => (Some(a.0.clone()), None),
        Recipient::Role(r) => (None, Some(r.0.clone())),
    };
    Ok(WireEnvelope {
        person,
        role,
        deadline: e.expiry.deadline.raw(),
        lapse: ad_hoc_ab_ante_envelope::lapse_word(e.expiry.lapse).to_string(),
        sender: hex_encode(&e.sender),
        ephemeral: hex_encode(&e.ephemeral),
        nonce: hex_encode(&e.nonce),
        sealed: b64_encode(&e.sealed),
        signature: hex_encode(&e.signature),
    })
}
