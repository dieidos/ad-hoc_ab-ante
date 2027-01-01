//! The meeting (chapter 14): two devices that never exchanged anything recognise each other, in six sealed steps.
//!
//! ```text
//! guest  1 arrive   the invitation's key, a commitment, its acceptance      ▶
//!        ◀  2 welcome   the host's commitment                                  host
//! guest  3 reveal   its value                      — the invitation is spent ▶
//!        ◀  4 reveal    the host's value          — both screens show six digits
//! guest  5 confirm  its person said: the same                               ▶
//!        ◀  6 seat      the host's acceptance and its yes
//! ```
//!
//! The six digits protect only if two people compare them **by another road than the link**.

use std::collections::{BTreeMap, BTreeSet};

use ad_hoc_ab_ante_core::{Expiry, Lapse, Recipient, RoleName, Timestamp};
use ad_hoc_ab_ante_envelope::{exchange_public, seal, Envelope, EnvelopeRefusal};
use serde_json::Value;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use zeroize::{Zeroize, Zeroizing};

use crate::gesture::address_of;
use crate::text::{
    fingerprint, hex, is_name, js, list, malformed, opt, parsed, unhex, Obj, INTEGER_MAX,
};
use crate::{Act, Agreement, Hand, Nature, SignedGesture, ZoneRefusal, AGREEMENT_MAX};

/// The wire identifier of the invitation and of the meeting's steps.
pub const MEETING_SPEC: &str = "ad-hoc-ab-ante-meeting/1";
/// The size of every matter sealed during a meeting and after it, in bytes: no size says which step it is.
pub const MATTER: usize = 2_048;
/// The most arrivals a host answers at once.
pub const WAITING_MAX: usize = 8;
/// The failures — digits refused, a commitment that does not hold — that end an invitation. A silence is none.
pub const FAILURES_MAX: u32 = 3;
/// The longest ticket or secret handed with a seat, in characters.
pub const HANDED_MAX: usize = 128;
/// The most envelopes of one sender, opened and not yet lapsed, that a device remembers.
pub const HEARD_MAX: usize = 4_096;

/// The random bytes of one envelope, drawn by the consumer for it alone, and zeroed once used: whoever held the ephemeral secret
/// and the envelope could open it.
pub struct Draw {
    /// The ephemeral exchange secret.
    pub ephemeral: [u8; 32],
    /// The nonce.
    pub nonce: [u8; 24],
}

impl Drop for Draw {
    fn drop(&mut self) {
        self.ephemeral.zeroize();
        self.nonce.zeroize();
    }
}

/// The terms an invitation proposes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Offer {
    /// The terms, whole: reading them contacts nobody.
    Whole(Box<Agreement>),
    /// Their fingerprint and where to read them, for a code on a screen. The person is told that reading contacts the
    /// host, before it does. The address is fetched without the key and without following a redirection.
    Printed {
        /// The fingerprint the bytes read must have.
        fingerprint: [u8; 32],
        /// Where they are read.
        at: String,
    },
}

/// An invitation: a key that says how many it admits and until when, and what one is invited to. It proves neither who
/// issued it nor who holds it.
#[derive(Clone, PartialEq, Eq)]
pub struct Invitation {
    /// Where the door is served.
    pub host: String,
    /// The terms.
    pub offer: Offer,
    /// What the host speaks, for example `ad-hoc-ab-ante-http/1`, ascending.
    pub bindings: Vec<String>,
    /// When it stops admitting: the whole meeting is over by then.
    pub deadline: Timestamp,
    /// The only secret here: 32 random bytes.
    pub key: [u8; 32],
}

impl core::fmt::Debug for Invitation {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Invitation")
            .field("host", &self.host)
            .field("deadline", &self.deadline)
            .finish_non_exhaustive()
    }
}

impl Invitation {
    fn written(&self) -> Result<String, ZoneRefusal> {
        let (offer, at) = match &self.offer {
            Offer::Whole(terms) => (terms.to_wire()?, None),
            Offer::Printed { fingerprint, at } => (js(&hex(fingerprint)), Some(at.clone())),
        };
        Ok(format!(
            r#"{{"spec":"{MEETING_SPEC}","host":{},"offer":{offer},"offer_at":{},"bindings":{},"deadline":{},"key":"{}"}}"#,
            js(&self.host),
            opt(&at),
            list(&self.bindings, |b| js(b)),
            self.deadline.raw(),
            hex(&self.key)
        ))
    }

    /// The invitation's text. It refuses what its reader refuses.
    pub fn to_wire(&self) -> Result<String, ZoneRefusal> {
        let text = self.written()?;
        Invitation::from_wire(&text)?;
        Ok(text)
    }

    /// Reads an invitation, strictly. Nothing is contacted.
    pub fn from_wire(text: &str) -> Result<Invitation, ZoneRefusal> {
        let v = parsed(text, AGREEMENT_MAX + 4_096)?;
        // An unknown version is told before anything else is looked at.
        if v.get("spec").and_then(Value::as_str) != Some(MEETING_SPEC) {
            return Err(malformed("spec"));
        }
        let o = Obj::of(
            &v,
            &[
                "spec", "host", "offer", "offer_at", "bindings", "deadline", "key",
            ],
            "wire keys",
        )?;
        let address = |k: &'static str| address_of(o.word(k)?).ok_or(malformed(k));
        let offer = match o.get("offer") {
            Value::String(print) => Offer::Printed {
                fingerprint: unhex(print).ok_or(malformed("offer"))?,
                at: address("offer_at")?,
            },
            whole if o.get("offer_at").is_null() => {
                Offer::Whole(Box::new(Agreement::of_value(whole)?))
            }
            _ => return Err(malformed("offer_at")),
        };
        let read = Invitation {
            host: address("host")?,
            offer,
            bindings: o.set("bindings", is_name)?,
            deadline: Timestamp::from_raw(o.number("deadline", INTEGER_MAX)?),
            key: o.hex("key")?,
        };
        if read.bindings.is_empty() {
            return Err(malformed("bindings"));
        }
        if let Offer::Whole(terms) = &read.offer {
            read.within(terms)?;
        }
        if read.written()? == text {
            Ok(read)
        } else {
            Err(malformed("wire form"))
        }
    }

    fn within(&self, terms: &Agreement) -> Result<(), ZoneRefusal> {
        if self.deadline > terms.ends.deadline || terms.revision != 1 {
            return Err(malformed("offer"));
        }
        Ok(())
    }

    /// The same invitation with its terms whole, once their bytes were read at `offer_at`. They must have the
    /// fingerprint announced.
    pub fn with_offer(mut self, text: &str) -> Result<Invitation, ZoneRefusal> {
        let terms = Agreement::from_wire(text)?;
        let announced = match &self.offer {
            Offer::Whole(whole) => whole.fingerprint()?,
            Offer::Printed { fingerprint, .. } => *fingerprint,
        };
        if terms.fingerprint()? != announced {
            return Err(malformed("offer"));
        }
        self.within(&terms)?;
        self.offer = Offer::Whole(Box::new(terms));
        Ok(self)
    }

    /// The terms, when they are whole.
    pub fn terms(&self) -> Result<&Agreement, ZoneRefusal> {
        match &self.offer {
            Offer::Whole(terms) => Ok(terms),
            Offer::Printed { .. } => Err(ZoneRefusal::UnknownTerms),
        }
    }

    /// The bindings both sides speak, or [`ZoneRefusal::NoCommonBinding`].
    pub fn common<'a>(&'a self, spoken: &[&str]) -> Result<Vec<&'a str>, ZoneRefusal> {
        let common: Vec<&str> = self
            .bindings
            .iter()
            .map(String::as_str)
            .filter(|b| spoken.contains(b))
            .collect();
        if common.is_empty() {
            Err(ZoneRefusal::NoCommonBinding)
        } else {
            Ok(common)
        }
    }

    /// What names this invitation in the list of those already spent. It gives nothing of the key.
    pub fn fingerprint(&self) -> [u8; 32] {
        fingerprint("ad-hoc-ab-ante invitation v1", &hex(&self.key))
    }
}

/// Six digits from two values nobody could choose after seeing the other's.
fn digits(k: &str, host: &[u8; 32], guest: &[u8; 32]) -> String {
    let hash = fingerprint(
        "ad-hoc-ab-ante meeting digits v1",
        &format!("{k}\n{}\n{}", hex(host), hex(guest)),
    );
    let mut first = [0u8; 8];
    first.copy_from_slice(&hash[..8]);
    format!("{:06}", u64::from_be_bytes(first) % 1_000_000)
}

fn seed(k: &str, host: &[u8; 32], guest: &[u8; 32]) -> [u8; 32] {
    fingerprint(
        "ad-hoc-ab-ante meeting seed v1",
        &format!("{k}\n{}\n{}", hex(host), hex(guest)),
    )
}

fn commitment(k: &str, side: &str, value: &[u8; 32]) -> [u8; 32] {
    fingerprint(
        "ad-hoc-ab-ante meeting commit v1",
        &format!("{k}\n{side}\n{}", hex(value)),
    )
}

/// The zone, the terms and the four public keys: what the digits vouch for.
fn covered(
    terms: &Agreement,
    guest: &[u8; 32],
    exchange: &[u8; 32],
) -> Result<String, ZoneRefusal> {
    Ok([
        hex(&terms.zone),
        hex(&terms.fingerprint()?),
        hex(&terms.host.key),
        hex(&terms.host.exchange),
        hex(guest),
        hex(exchange),
    ]
    .join("\n"))
}

// One at a time, and never kept: a box would only hide its size.
#[allow(clippy::large_enum_variant)]
enum Step {
    Arrive {
        key: [u8; 32],
        commitment: [u8; 32],
        accept: SignedGesture,
    },
    Welcome {
        commitment: [u8; 32],
    },
    Reveal {
        value: [u8; 32],
    },
    Confirm,
    Seat {
        accept: SignedGesture,
        admit: SignedGesture,
        ticket: Option<String>,
        secret: Option<String>,
    },
}

/// A ticket or a secret as it is handed: visible ASCII that JSON writes as it is.
fn handed(s: &str) -> bool {
    (1..=HANDED_MAX).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_graphic() && b != b'"' && b != b'\\')
}

impl Step {
    fn written(&self) -> String {
        let (word, more) = match self {
            Step::Arrive {
                key,
                commitment,
                accept,
            } => (
                "arrive",
                format!(
                    r#","key":"{}","commitment":"{}","accept":{}"#,
                    hex(key),
                    hex(commitment),
                    accept.to_wire()
                ),
            ),
            Step::Welcome { commitment } => {
                ("welcome", format!(r#","commitment":"{}""#, hex(commitment)))
            }
            Step::Reveal { value } => ("reveal", format!(r#","value":"{}""#, hex(value))),
            Step::Confirm => ("confirm", String::new()),
            Step::Seat {
                accept,
                admit,
                ticket,
                secret,
            } => (
                "seat",
                format!(
                    r#","accept":{},"admit":{},"ticket":{},"secret":{}"#,
                    accept.to_wire(),
                    admit.to_wire(),
                    opt(ticket),
                    opt(secret)
                ),
            ),
        };
        format!(r#"{{"spec":"{MEETING_SPEC}","step":"{word}"{more}}}"#)
    }

    fn read(text: &str) -> Result<Step, ZoneRefusal> {
        let v = parsed(text, MATTER)?;
        let word = v
            .get("step")
            .and_then(Value::as_str)
            .ok_or(malformed("step"))?;
        let wanted: &[&str] = match word {
            "arrive" => &["spec", "step", "key", "commitment", "accept"],
            "welcome" => &["spec", "step", "commitment"],
            "reveal" => &["spec", "step", "value"],
            "confirm" => &["spec", "step"],
            "seat" => &["spec", "step", "accept", "admit", "ticket", "secret"],
            _ => return Err(malformed("step")),
        };
        let o = Obj::of(&v, wanted, "wire keys")?;
        if o.word("spec")? != MEETING_SPEC {
            return Err(malformed("spec"));
        }
        let given = |k: &'static str| {
            o.or_null(k, |o| {
                o.word(k)
                    .ok()
                    .filter(|s| handed(s))
                    .map(str::to_string)
                    .ok_or(malformed(k))
            })
        };
        let read = match word {
            "arrive" => Step::Arrive {
                key: o.hex("key")?,
                commitment: o.hex("commitment")?,
                accept: SignedGesture::of_value(o.get("accept"))?,
            },
            "welcome" => Step::Welcome {
                commitment: o.hex("commitment")?,
            },
            "reveal" => Step::Reveal {
                value: o.hex("value")?,
            },
            "confirm" => Step::Confirm,
            _ => Step::Seat {
                accept: SignedGesture::of_value(o.get("accept"))?,
                admit: SignedGesture::of_value(o.get("admit"))?,
                ticket: given("ticket")?,
                secret: given("secret")?,
            },
        };
        if read.written() == text {
            Ok(read)
        } else {
            Err(malformed("wire form"))
        }
    }
}

/// Which side of a meeting an envelope goes to: all its address says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// Whoever hosts.
    Host,
    /// Whoever was invited.
    Guest,
}

impl Side {
    const fn word(self) -> &'static str {
        match self {
            Side::Host => "host",
            Side::Guest => "guest",
        }
    }

    fn address(self) -> Recipient {
        Recipient::Role(RoleName(self.word().to_string()))
    }
}

/// Seals a text of the meeting, or of what follows it on the same road, in a matter of exactly [`MATTER`] bytes. The
/// filling is this function's business, and [`open_matter`]'s. A text too long, empty, or that ends with a space is
/// refused.
pub fn seal_matter(
    text: &str,
    to: Side,
    exchange: &[u8; 32],
    hand: &Hand,
    deadline: Timestamp,
    draw: Draw,
) -> Result<String, ZoneRefusal> {
    if text.is_empty() || text.len() > MATTER || text.ends_with(' ') {
        return Err(malformed("size"));
    }
    let matter = Zeroizing::new(format!(
        "{text:<width$}",
        width = MATTER - text.len() + text.chars().count()
    ));
    let expiry = Expiry {
        deadline,
        lapse: Lapse::Remind,
    };
    seal(
        matter.as_bytes(),
        to.address(),
        expiry,
        exchange,
        hand.key(),
        draw.ephemeral,
        draw.nonce,
    )
    .map(|e| e.to_wire())
    .map_err(|_| malformed("envelope"))
}

/// Opens what [`seal_matter`] sealed, from the sender expected and nobody else. Whatever is wrong is
/// [`ZoneRefusal::Refused`], without a detail, save a deadline passed.
pub fn open_matter(
    wire: &str,
    to: Side,
    exchange_secret: &[u8; 32],
    sender: &[u8; 32],
    now: Timestamp,
) -> Result<String, ZoneRefusal> {
    let envelope = Envelope::from_wire(wire).map_err(|_| ZoneRefusal::Refused)?;
    opened(&envelope, to, exchange_secret, sender, now)
}

fn opened(
    envelope: &Envelope,
    to: Side,
    exchange_secret: &[u8; 32],
    sender: &[u8; 32],
    now: Timestamp,
) -> Result<String, ZoneRefusal> {
    let matter = envelope
        .open(exchange_secret, sender, &to.address(), now)
        .map_err(|e| match e {
            EnvelopeRefusal::Lapsed(_) => ZoneRefusal::InvitationEnded,
            _ => ZoneRefusal::Refused,
        })?;
    let text = String::from_utf8(matter).map_err(|_| ZoneRefusal::Refused)?;
    let trimmed = text.trim_end_matches(' ');
    if text.len() != MATTER || trimmed.is_empty() {
        return Err(ZoneRefusal::Refused);
    }
    Ok(trimmed.to_string())
}

/// The envelopes this device already opened in one zone, so that **none opens twice**: a relay may send again what it
/// carried. An envelope is held until its deadline, after which it opens no more by itself.
///
/// It lives as long as the keys do: a place kept ([`crate::Kept`]) keeps it too.
#[derive(Debug, Default)]
pub struct Heard {
    held: BTreeMap<([u8; 32], [u8; 32]), Timestamp>,
    latest: u64,
}

impl Heard {
    /// Notes an envelope that has just opened. [`ZoneRefusal::Double`]: it had opened before, and what it holds is not
    /// used. [`ZoneRefusal::Full`]: its sender has [`HEARD_MAX`] of them still alive.
    ///
    /// A clock set back gives nothing more to read: the latest hour seen counts. So one that ran ahead, then was set right,
    /// refuses everything that lapses before that hour. Short deadlines keep the room free.
    pub fn first(&mut self, envelope: &str, now: Timestamp) -> Result<(), ZoneRefusal> {
        let read = Envelope::from_wire(envelope).map_err(|_| ZoneRefusal::Refused)?;
        self.latest = self.latest.max(now.raw());
        let latest = Timestamp::from_raw(self.latest);
        self.held.retain(|_, deadline| *deadline > latest);
        if read.expiry.deadline <= latest {
            return Err(ZoneRefusal::InvitationEnded);
        }
        let name = (read.sender, Sha256::digest(envelope.as_bytes()).into());
        if self.held.contains_key(&name) {
            return Err(ZoneRefusal::Double);
        }
        let same = |(sender, _): &&([u8; 32], [u8; 32])| *sender == read.sender;
        if self.held.keys().filter(same).count() >= HEARD_MAX {
            return Err(ZoneRefusal::Full);
        }
        self.held.insert(name, read.expiry.deadline);
        Ok(())
    }

    /// For envelopes whose text carries **a number that only grows**, which the caller checks: nothing is listed, so nothing fills up.
    /// Only the hour is judged here. ⛔ **Ask it before opening**: the hour then counts even when the envelope is refused, and a
    /// clock set back gives nothing more to read. [`ZoneRefusal::TooOld`] when its deadline is not after the latest hour seen.
    pub fn in_time(&mut self, envelope: &str, now: Timestamp) -> Result<(), ZoneRefusal> {
        let read = Envelope::from_wire(envelope).map_err(|_| ZoneRefusal::Refused)?;
        self.latest = self.latest.max(now.raw());
        if read.expiry.deadline.raw() <= self.latest {
            return Err(ZoneRefusal::TooOld);
        }
        Ok(())
    }

    pub(crate) fn latest(&self) -> Timestamp {
        Timestamp::from_raw(self.latest)
    }

    /// What still lives at `now`, which becomes the latest hour seen.
    pub(crate) fn state(&self, now: Timestamp) -> String {
        let alive: Vec<_> = self.held.iter().filter(|(_, d)| **d > now).collect();
        let held = list(&alive, |((sender, name), deadline)| {
            format!(r#"["{}","{}",{}]"#, hex(sender), hex(name), deadline.raw())
        });
        format!(r#"{{"latest":{},"held":{held}}}"#, now.raw())
    }

    pub(crate) fn restored(v: &Value) -> Result<Heard, ZoneRefusal> {
        let o = Obj::of(v, &["latest", "held"], "heard")?;
        let mut heard = Heard {
            latest: o.number("latest", INTEGER_MAX)?,
            ..Heard::default()
        };
        let key = |v: &Value| v.as_str().and_then(unhex::<32>);
        for (name, deadline) in o.list("held", |v| match v.as_array().map(Vec::as_slice) {
            Some([sender, name, deadline]) => key(sender)
                .zip(key(name))
                .zip(deadline.as_u64())
                .ok_or(malformed("heard")),
            _ => Err(malformed("heard")),
        })? {
            heard.held.insert(name, Timestamp::from_raw(deadline));
        }
        Ok(heard)
    }
}

/// What the invited person says yes to, besides the terms.
#[derive(Debug, Clone)]
pub struct Yes {
    /// The role taken.
    pub role: String,
    /// Who agrees.
    pub nature: Nature,
    /// Whom one acts for, in words the others will read. **Never an age, a child's name, or that somebody is one.**
    pub acts_for: Option<String>,
    /// Until when the rights hold.
    pub until: Timestamp,
}

/// What a guest has to do after a step of the host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuestNext {
    /// ⛔ **Store `spent` first**, then send `envelope`. From here on, this invitation never serves again on this
    /// device, whatever happens, a restart included.
    Spend {
        /// [`Invitation::fingerprint`].
        spent: [u8; 32],
        /// The third step.
        envelope: String,
    },
    /// Show these six digits, and ask the person whether the other screen shows the same.
    Compare(String),
    /// The seat is given.
    Seated(Box<Seated>),
}

/// What both sides hold at the end of a meeting.
#[derive(Clone, PartialEq, Eq)]
pub struct Seated {
    /// The guest's acceptance.
    pub guest: SignedGesture,
    /// The host's acceptance.
    pub host: SignedGesture,
    /// The host's yes to the guest.
    pub admit: SignedGesture,
    /// The ticket of the door, when it has one.
    pub ticket: Option<String>,
    /// The secret of the attachment, when there is one. Zeroed once this is dropped.
    pub secret: Option<Zeroizing<String>>,
    /// 32 bytes both sides have in common, for the application to draw from. ⛔ **Never a key**: it is no secret of
    /// either side.
    pub seed: [u8; 32],
}

impl core::fmt::Debug for Seated {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Seated").finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GuestAt {
    Arrived,
    Spent,
    Compared,
    Confirmed,
    Seated,
    Over,
}

/// The invited side of one meeting.
pub struct Guest {
    terms: Agreement,
    deadline: Timestamp,
    spent: [u8; 32],
    hand: Hand,
    // Each in a box of its own, as the key of `Hand`: a meeting that moves leaves no copy of them behind.
    exchange_secret: Box<Zeroizing<[u8; 32]>>,
    value: Box<Zeroizing<[u8; 32]>>,
    host_value: Box<Zeroizing<[u8; 32]>>,
    commitment: [u8; 32],
    accept: SignedGesture,
    covered: String,
    at: GuestAt,
    answered: Option<(String, GuestNext)>,
}

impl core::fmt::Debug for Guest {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Guest")
            .field("at", &self.at)
            .finish_non_exhaustive()
    }
}

impl Guest {
    /// The first step: the person has read the terms and said yes. `hand`, `exchange_secret` and `value` were drawn
    /// for this meeting alone. An invitation in `spent` is refused ([`ZoneRefusal::Spent`]).
    #[allow(clippy::too_many_arguments)]
    pub fn arrive(
        invitation: &Invitation,
        spent: &BTreeSet<[u8; 32]>,
        mut hand: Hand,
        exchange_secret: [u8; 32],
        value: [u8; 32],
        yes: Yes,
        now: Timestamp,
        draw: Draw,
    ) -> Result<(Guest, String), ZoneRefusal> {
        let print = invitation.fingerprint();
        if spent.contains(&print) {
            return Err(ZoneRefusal::Spent);
        }
        if now >= invitation.deadline {
            return Err(ZoneRefusal::InvitationEnded);
        }
        let terms = invitation.terms()?.clone();
        let exchange_secret = Box::new(Zeroizing::new(exchange_secret));
        let value = Box::new(Zeroizing::new(value));
        let exchange = exchange_public(**exchange_secret);
        let accept = hand.sign(
            &terms,
            Act::Accept {
                exchange,
                role: yes.role,
                nature: yes.nature,
                acts_for: yes.acts_for,
                until: yes.until,
            },
            now,
        )?;
        let covered = covered(&terms, &hand.public(), &exchange)?;
        let step = Step::Arrive {
            key: invitation.key,
            commitment: commitment(&covered, "guest", &value),
            accept: accept.clone(),
        };
        let envelope = seal_matter(
            &step.written(),
            Side::Host,
            &terms.host.exchange,
            &hand,
            invitation.deadline,
            draw,
        )?;
        let guest = Guest {
            deadline: invitation.deadline,
            spent: print,
            terms,
            hand,
            exchange_secret,
            value,
            host_value: Box::new(Zeroizing::new([0; 32])),
            commitment: [0; 32],
            accept,
            covered,
            at: GuestAt::Arrived,
            answered: None,
        };
        Ok((guest, envelope))
    }

    /// Reads a step of the host. The same envelope again gives the same answer. What comes out of turn, or from
    /// anybody else, is refused and changes nothing; a commitment that does not hold ends the meeting.
    ///
    /// `spent` is read again before the value is revealed: two meetings may have begun on one invitation. ⛔ Between this
    /// reading and the storing that [`GuestNext::Spend`] asks for, the application lets no other meeting in.
    pub fn receive(
        &mut self,
        wire: &str,
        spent: &BTreeSet<[u8; 32]>,
        now: Timestamp,
        draw: Draw,
    ) -> Result<GuestNext, ZoneRefusal> {
        if self.at == GuestAt::Over {
            return Err(ZoneRefusal::NotRecognised);
        }
        if let Some((before, next)) = &self.answered {
            if before == wire {
                return Ok(next.clone());
            }
        }
        let text = open_matter(
            wire,
            Side::Guest,
            &self.exchange_secret,
            &self.terms.host.key,
            now,
        )?;
        let next = match (self.at, Step::read(&text)?) {
            (GuestAt::Arrived, Step::Welcome { commitment: theirs }) => {
                if spent.contains(&self.spent) {
                    let _ = self.over::<GuestNext>();
                    return Err(ZoneRefusal::Spent);
                }
                if theirs == commitment(&self.covered, "guest", &self.value) {
                    return self.over();
                }
                let step = Step::Reveal {
                    value: **self.value,
                };
                let envelope = seal_matter(
                    &step.written(),
                    Side::Host,
                    &self.terms.host.exchange,
                    &self.hand,
                    self.deadline,
                    draw,
                )?;
                self.commitment = theirs;
                self.at = GuestAt::Spent;
                GuestNext::Spend {
                    spent: self.spent,
                    envelope,
                }
            }
            (GuestAt::Spent, Step::Reveal { value }) => {
                if commitment(&self.covered, "host", &value) != self.commitment {
                    return self.over();
                }
                **self.host_value = value;
                self.at = GuestAt::Compared;
                GuestNext::Compare(digits(&self.covered, &self.host_value, &self.value))
            }
            (
                GuestAt::Confirmed,
                Step::Seat {
                    accept,
                    admit,
                    ticket,
                    secret,
                },
            ) => {
                self.checked(&accept, &admit)?;
                self.at = GuestAt::Seated;
                GuestNext::Seated(Box::new(Seated {
                    guest: self.accept.clone(),
                    host: accept,
                    admit,
                    ticket,
                    secret: secret.map(Zeroizing::new),
                    seed: seed(&self.covered, &self.host_value, &self.value),
                }))
            }
            _ => return Err(ZoneRefusal::Refused),
        };
        self.answered = Some((wire.to_string(), next.clone()));
        Ok(next)
    }

    /// The host accepted these terms itself, and its yes is to this guest.
    fn checked(&self, accept: &SignedGesture, admit: &SignedGesture) -> Result<(), ZoneRefusal> {
        let host = &self.terms.host;
        let print = self.terms.fingerprint()?;
        let of_host = |g: &SignedGesture| {
            let g = g.gesture();
            g.key == host.key && g.zone == self.terms.zone && g.agreement == print
        };
        let accepted = matches!(&accept.gesture().act,
            Act::Accept { exchange, role, .. } if *exchange == host.exchange && *role == host.role);
        let admitted = matches!(&admit.gesture().act,
            Act::Admit { accept } if *accept == self.accept.gesture().fingerprint());
        if of_host(accept) && of_host(admit) && accepted && admitted {
            Ok(())
        } else {
            Err(ZoneRefusal::Refused)
        }
    }

    /// The person's answer to the six digits. The same: the fifth step, to send. Not the same: the meeting is over,
    /// and nothing is sent.
    ///
    /// An application may answer for the person in one case only: this device read the invitation itself, with its own
    /// camera, on the other's screen.
    pub fn confirm(&mut self, same: bool, draw: Draw) -> Result<String, ZoneRefusal> {
        if self.at != GuestAt::Compared {
            return Err(ZoneRefusal::NotRecognised);
        }
        if !same {
            return self.over();
        }
        let envelope = seal_matter(
            &Step::Confirm.written(),
            Side::Host,
            &self.terms.host.exchange,
            &self.hand,
            self.deadline,
            draw,
        )?;
        self.at = GuestAt::Confirmed;
        Ok(envelope)
    }

    fn over<T>(&mut self) -> Result<T, ZoneRefusal> {
        self.at = GuestAt::Over;
        self.answered = None;
        self.value.zeroize();
        self.host_value.zeroize();
        self.exchange_secret.zeroize();
        Err(ZoneRefusal::NotRecognised)
    }

    /// The hand and the exchange secret, for what follows the meeting; nothing before the seat is given.
    #[allow(clippy::type_complexity)]
    pub fn into_parts(self) -> Result<(Hand, Box<Zeroizing<[u8; 32]>>), ZoneRefusal> {
        if self.at == GuestAt::Seated {
            Ok((self.hand, self.exchange_secret))
        } else {
            Err(ZoneRefusal::NotRecognised)
        }
    }
}

/// What the host has to do after a step of a guest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostNext {
    /// Send this back.
    Answer {
        /// The guest it goes to.
        guest: [u8; 32],
        /// The second step.
        envelope: String,
    },
    /// Send this back, show these six digits, and ask the host's person.
    Compare {
        /// The guest it goes to.
        guest: [u8; 32],
        /// The fourth step.
        envelope: String,
        /// The six digits.
        digits: String,
    },
    /// This guest's person said yes.
    Confirmed {
        /// The guest.
        guest: [u8; 32],
    },
}

struct Arrival {
    accept: SignedGesture,
    role: String,
    exchange: [u8; 32],
    commitment: [u8; 32],
    value: Box<Zeroizing<[u8; 32]>>,
    guest_value: Box<Zeroizing<[u8; 32]>>,
    covered: String,
    first: String,
    welcome: String,
    answered: Option<(String, HostNext)>,
    revealed: bool,
    guest_yes: bool,
    host_yes: bool,
    over: bool,
    seated: Option<(String, Seated)>,
}

/// The host's side of one invitation: every guest that shows its key.
pub struct Door {
    invitation: Invitation,
    terms: Agreement,
    accept: SignedGesture,
    exchange_secret: Box<Zeroizing<[u8; 32]>>,
    arrivals: BTreeMap<[u8; 32], Arrival>,
    failures: u32,
}

impl core::fmt::Debug for Door {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Door")
            .field("arrivals", &self.arrivals.len())
            .field("failures", &self.failures)
            .finish_non_exhaustive()
    }
}

impl Door {
    /// Opens the door of an invitation, **once**. `accept` is the host's own acceptance of the terms.
    ///
    /// `opened` is the list this device keeps of the invitations it opened, by [`Invitation::fingerprint`]: one of them is
    /// refused ([`ZoneRefusal::Spent`]), because a door opened again would forget its failures, its places and who waits.
    /// ⛔ **Store the fingerprint before the invitation is served.** After a restart, issue a new one.
    pub fn open(
        invitation: Invitation,
        opened: &BTreeSet<[u8; 32]>,
        exchange_secret: [u8; 32],
        accept: SignedGesture,
    ) -> Result<Door, ZoneRefusal> {
        let exchange_secret = Box::new(Zeroizing::new(exchange_secret));
        if opened.contains(&invitation.fingerprint()) {
            return Err(ZoneRefusal::Spent);
        }
        let terms = invitation.terms()?.clone();
        let g = accept.gesture();
        let own = matches!(&g.act, Act::Accept { role, .. } if *role == terms.host.role)
            && g.key == terms.host.key
            && g.agreement == terms.fingerprint()?;
        if !own || exchange_public(**exchange_secret) != terms.host.exchange {
            return Err(malformed("host"));
        }
        Ok(Door {
            invitation,
            terms,
            accept,
            exchange_secret,
            arrivals: BTreeMap::new(),
            failures: 0,
        })
    }

    /// Reads the first step. **It opens, checks everything, and gives everything or a refusal**: the invitation's key in
    /// constant time, the signature, that the key accepted is the one that sent, the terms, the role.
    ///
    /// Whoever shows no genuine key gets [`ZoneRefusal::Refused`] and learns nothing more. Whoever shows it is told
    /// [`ZoneRefusal::InvitationEnded`] or [`ZoneRefusal::SessionFull`]. The same envelope again gets the same answer;
    /// other bytes from the same guest are refused. `value` was drawn for this guest alone.
    pub fn arrive(
        &mut self,
        hand: &Hand,
        wire: &str,
        value: [u8; 32],
        now: Timestamp,
        draw: Draw,
    ) -> Result<HostNext, ZoneRefusal> {
        let value = Box::new(Zeroizing::new(value));
        let refused = ZoneRefusal::Refused;
        let envelope = Envelope::from_wire(wire).map_err(|_| refused)?;
        let guest = envelope.sender;
        // A deadline passed is told below, once the key is known to be genuine: the opening is judged before it.
        let text = opened(
            &envelope,
            Side::Host,
            &self.exchange_secret,
            &guest,
            Timestamp::from_raw(0),
        )
        .map_err(|_| refused)?;
        let Ok(Step::Arrive {
            key,
            commitment: theirs,
            accept,
        }) = Step::read(&text)
        else {
            return Err(refused);
        };
        if !bool::from(key.ct_eq(&self.invitation.key)) {
            return Err(refused);
        }
        let g = accept.gesture();
        let Act::Accept {
            exchange,
            role,
            nature,
            ..
        } = &g.act
        else {
            return Err(refused);
        };
        let place = self.terms.place(role).ok_or(refused)?;
        let fits = g.key == guest
            && guest != self.terms.host.key
            && *exchange != self.terms.host.exchange
            && g.zone == self.terms.zone
            && g.revision == self.terms.revision
            && g.agreement == self.terms.fingerprint()?
            && *role != self.terms.host.role
            && (place.nature == Nature::Any || place.nature == *nature)
            && envelope.expiry.deadline == self.invitation.deadline;
        if !fits {
            return Err(refused);
        }
        if now >= self.invitation.deadline || self.failures >= FAILURES_MAX {
            return Err(ZoneRefusal::InvitationEnded);
        }
        if let Some(known) = self.arrivals.get(&guest) {
            return if known.first == wire && !known.over {
                Ok(HostNext::Answer {
                    guest,
                    envelope: known.welcome.clone(),
                })
            } else {
                Err(refused)
            };
        }
        let seated = |a: &&Arrival| a.seated.is_some() && a.role == *role;
        let waiting = |a: &&Arrival| a.seated.is_none() && !a.over;
        if self.arrivals.values().filter(waiting).count() >= WAITING_MAX
            || self.arrivals.values().filter(seated).count() as u64 >= place.places
        {
            return Err(ZoneRefusal::SessionFull);
        }
        let covered = covered(&self.terms, &guest, exchange)?;
        let ours = commitment(&covered, "host", &value);
        let welcome = seal_matter(
            &Step::Welcome { commitment: ours }.written(),
            Side::Guest,
            exchange,
            hand,
            self.invitation.deadline,
            draw,
        )?;
        self.arrivals.insert(
            guest,
            Arrival {
                role: role.clone(),
                exchange: *exchange,
                accept: accept.clone(),
                commitment: theirs,
                value,
                guest_value: Box::new(Zeroizing::new([0; 32])),
                covered,
                first: wire.to_string(),
                welcome: welcome.clone(),
                answered: None,
                revealed: false,
                guest_yes: false,
                host_yes: false,
                over: false,
                seated: None,
            },
        );
        Ok(HostNext::Answer {
            guest,
            envelope: welcome,
        })
    }

    /// Reads the third or the fifth step of a guest that arrived. The same envelope again gives the same answer.
    pub fn receive(
        &mut self,
        hand: &Hand,
        wire: &str,
        now: Timestamp,
        draw: Draw,
    ) -> Result<HostNext, ZoneRefusal> {
        let refused = ZoneRefusal::Refused;
        let envelope = Envelope::from_wire(wire).map_err(|_| refused)?;
        let guest = envelope.sender;
        let arrival = self.arrivals.get_mut(&guest).ok_or(refused)?;
        if arrival.over || self.failures >= FAILURES_MAX {
            return Err(ZoneRefusal::NotRecognised);
        }
        if let Some((before, next)) = &arrival.answered {
            if before == wire {
                return Ok(next.clone());
            }
        }
        let text = opened(&envelope, Side::Host, &self.exchange_secret, &guest, now)?;
        let next = match Step::read(&text)? {
            Step::Reveal { value } if !arrival.revealed => {
                if commitment(&arrival.covered, "guest", &value) != arrival.commitment {
                    arrival.over = true;
                    self.failures += 1;
                    return Err(ZoneRefusal::NotRecognised);
                }
                **arrival.guest_value = value;
                let step = Step::Reveal {
                    value: **arrival.value,
                };
                let envelope = seal_matter(
                    &step.written(),
                    Side::Guest,
                    &arrival.exchange,
                    hand,
                    self.invitation.deadline,
                    draw,
                )?;
                arrival.revealed = true;
                HostNext::Compare {
                    guest,
                    envelope,
                    digits: digits(&arrival.covered, &arrival.value, &arrival.guest_value),
                }
            }
            Step::Confirm if arrival.revealed => {
                arrival.guest_yes = true;
                HostNext::Confirmed { guest }
            }
            _ => return Err(refused),
        };
        arrival.answered = Some((wire.to_string(), next.clone()));
        Ok(next)
    }

    /// The answer of the host's person, for one guest. **It is always asked**: nothing in the bytes says how the
    /// invitation was read, and a photograph of a code is enough to come. The digits are skipped only when the person
    /// declares that they see the other. A no ends this meeting; three failures end the invitation.
    pub fn confirm(&mut self, guest: &[u8; 32], same: bool) -> Result<(), ZoneRefusal> {
        let arrival = self
            .arrivals
            .get_mut(guest)
            .filter(|a| a.revealed && !a.over && a.seated.is_none())
            .ok_or(ZoneRefusal::NotRecognised)?;
        if same {
            arrival.host_yes = true;
            return Ok(());
        }
        arrival.over = true;
        self.failures += 1;
        Err(ZoneRefusal::NotRecognised)
    }

    /// The sixth step, once **both** persons said yes ([`ZoneRefusal::NotConfirmed`] before): the host's yes, signed, and
    /// what opens the door. Asked again, it gives the same bytes.
    pub fn seat(
        &mut self,
        hand: &mut Hand,
        guest: &[u8; 32],
        ticket: Option<String>,
        secret: Option<String>,
        now: Timestamp,
        draw: Draw,
    ) -> Result<(String, Seated), ZoneRefusal> {
        let places = |role: &str| self.terms.place(role).map_or(0, |p| p.places);
        let arrival = self
            .arrivals
            .get(guest)
            .filter(|a| !a.over)
            .ok_or(ZoneRefusal::NotRecognised)?;
        if let Some(done) = &arrival.seated {
            return Ok(done.clone());
        }
        if !(arrival.host_yes && arrival.guest_yes) {
            return Err(ZoneRefusal::NotConfirmed);
        }
        if now >= self.invitation.deadline {
            return Err(ZoneRefusal::InvitationEnded);
        }
        let taken = self
            .arrivals
            .values()
            .filter(|a| a.seated.is_some() && a.role == arrival.role)
            .count() as u64;
        if taken >= places(&arrival.role) {
            return Err(ZoneRefusal::SessionFull);
        }
        for (given, what) in [(&ticket, "ticket"), (&secret, "secret")] {
            if given.as_ref().is_some_and(|s| !handed(s)) {
                return Err(malformed(what));
            }
        }
        let accept = arrival.accept.gesture().fingerprint();
        let admit = hand.sign(&self.terms, Act::Admit { accept }, now)?;
        let step = Step::Seat {
            accept: self.accept.clone(),
            admit: admit.clone(),
            ticket: ticket.clone(),
            secret: secret.clone(),
        };
        let envelope = seal_matter(
            &step.written(),
            Side::Guest,
            &arrival.exchange,
            hand,
            self.invitation.deadline,
            draw,
        )?;
        let seated = Seated {
            guest: arrival.accept.clone(),
            host: self.accept.clone(),
            admit,
            ticket,
            secret: secret.map(Zeroizing::new),
            seed: seed(&arrival.covered, &arrival.value, &arrival.guest_value),
        };
        let done = (envelope, seated);
        if let Some(arrival) = self.arrivals.get_mut(guest) {
            arrival.seated = Some(done.clone());
        }
        Ok(done)
    }
}
