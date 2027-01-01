//! The gestures (chapter 15): what a member signs. The host carries them; it cannot write one for somebody else.

use std::collections::BTreeMap;

use ad_hoc_ab_ante_core::Timestamp;
use ad_hoc_ab_ante_envelope::{exchange_key_holds, signing_key_holds};
use ed25519_dalek::{Signature, Signer as _, SigningKey, VerifyingKey};
use serde_json::Value;

use crate::text::{fingerprint, hex, is_free, js, list, malformed, opt, parsed, Obj, INTEGER_MAX};
use crate::{Agreement, Nature, Zone, ZoneRefusal, ZONE_SPEC};

/// The longest gesture with its signature, in UTF-8 bytes.
pub const GESTURE_MAX: usize = 8_192;
/// The longest words saying whom a member acts for, in UTF-8 bytes.
pub const ACTS_FOR_MAX: usize = 128;
/// The longest address a gesture or an invitation carries, in bytes.
pub const ADDRESS_MAX: usize = 512;

/// One right: a side of one entry of `passes`, named by its rank **in one revision**.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Right {
    /// To send under this entry.
    Send(u64),
    /// To receive under this entry.
    Receive(u64),
}

impl Right {
    /// The word on the wire: `send:0`, `receive:0`.
    pub fn word(self) -> String {
        match self {
            Right::Send(n) => format!("send:{n}"),
            Right::Receive(n) => format!("receive:{n}"),
        }
    }

    fn of_word(word: &str) -> Option<Right> {
        let (verb, rank) = word.split_once(':')?;
        let rank = rank.parse::<u64>().ok()?;
        let right = match verb {
            "send" => Right::Send(rank),
            "receive" => Right::Receive(rank),
            _ => return None,
        };
        (right.word() == word).then_some(right)
    }

    /// The rights a role holds under these terms.
    pub fn of_role(terms: &Agreement, role: &str) -> Vec<Right> {
        let ranked = || terms.passes.iter().zip(0u64..);
        sorted(
            ranked()
                .filter(|(p, _)| p.from == role)
                .map(|(_, n)| Right::Send(n))
                .chain(
                    ranked()
                        .filter(|(p, _)| p.to.iter().any(|to| to == role))
                        .map(|(_, n)| Right::Receive(n)),
                )
                .collect(),
        )
    }
}

/// A set of rights, in the order of its words, without a double.
fn sorted(mut rights: Vec<Right>) -> Vec<Right> {
    rights.sort_by_key(|r| r.word());
    rights.dedup();
    rights
}

/// What a gesture does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act {
    /// The terms named are proposed. The agreement travels beside it.
    Propose,
    /// The terms named are accepted.
    Accept {
        /// The member's X25519 public key for this zone.
        exchange: [u8; 32],
        /// The role taken.
        role: String,
        /// Who agrees: a person, or a program. Never [`Nature::Any`].
        nature: Nature,
        /// Whom one acts for, in words the others will read, or none. **Never an age nor a child's name.**
        acts_for: Option<String>,
        /// Until when its rights hold without being renewed.
        until: Timestamp,
    },
    /// The host's yes to one acceptance.
    Admit {
        /// The [`Gesture::fingerprint`] of the acceptance.
        accept: [u8; 32],
    },
    /// The terms named are declined. No reason is owed.
    Decline,
    /// One's rights go on.
    Renew {
        /// Until when.
        until: Timestamp,
        /// Which ones: **the whole list**, so that a withdrawal the host kept back is applied by the first renewal
        /// that gets through.
        rights: Vec<Right>,
    },
    /// Some of one's rights are given up.
    Withdraw {
        /// What **remains**. Empty, the member leaves the zone.
        rights: Vec<Right>,
    },
    /// The zone may close, as far as this member is concerned.
    Close,
    /// The successor hosts from now on.
    TakeOver {
        /// Where the door is served.
        address: String,
    },
}

impl Act {
    /// The word on the wire, and in the label of the signature.
    pub const fn word(&self) -> &'static str {
        match self {
            Act::Propose => "propose",
            Act::Accept { .. } => "accept",
            Act::Admit { .. } => "admit",
            Act::Decline => "decline",
            Act::Renew { .. } => "renew",
            Act::Withdraw { .. } => "withdraw",
            Act::Close => "close",
            Act::TakeOver { .. } => "takeover",
        }
    }
}

/// A gesture, before its signature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gesture {
    /// The zone.
    pub zone: [u8; 16],
    /// The revision it bears on.
    pub revision: u64,
    /// The fingerprint of that revision: nothing signed for one text serves another.
    pub agreement: [u8; 32],
    /// The signer's Ed25519 public key.
    pub key: [u8; 32],
    /// It grows with each gesture of this key.
    pub number: u64,
    /// What it does.
    pub act: Act,
}

fn quoted(rights: &[Right]) -> String {
    list(&sorted(rights.to_vec()), |r| js(&r.word()))
}

impl Gesture {
    /// What names this gesture elsewhere: SHA-256 of `ad-hoc-ab-ante gesture v1`, a line feed, and its text.
    pub fn fingerprint(&self) -> [u8; 32] {
        fingerprint("ad-hoc-ab-ante gesture v1", &self.written())
    }

    fn written(&self) -> String {
        let more = match &self.act {
            Act::Propose | Act::Decline | Act::Close => String::new(),
            Act::Accept {
                exchange,
                role,
                nature,
                acts_for,
                until,
            } => format!(
                r#","exchange":"{}","role":{},"nature":"{}","for":{},"until":{}"#,
                hex(exchange),
                js(role),
                nature.word(),
                opt(acts_for),
                until.raw()
            ),
            Act::Admit { accept } => format!(r#","accept":"{}""#, hex(accept)),
            Act::Renew { until, rights } => {
                format!(r#","until":{},"rights":{}"#, until.raw(), quoted(rights))
            }
            Act::Withdraw { rights } => format!(r#","rights":{}"#, quoted(rights)),
            Act::TakeOver { address } => format!(r#","address":{}"#, js(address)),
        };
        format!(
            r#"{{"spec":"{ZONE_SPEC}","do":"{}","zone":"{}","revision":{},"agreement":"{}","key":"{}","number":{}{more}}}"#,
            self.act.word(),
            hex(&self.zone),
            self.revision,
            hex(&self.agreement),
            hex(&self.key),
            self.number
        )
    }

    fn signed_bytes(&self) -> Vec<u8> {
        format!(
            "ad-hoc-ab-ante gesture {} v1\n{}",
            self.act.word(),
            self.written()
        )
        .into_bytes()
    }

    fn of_value(v: &Value) -> Result<Gesture, ZoneRefusal> {
        let word = v.get("do").and_then(Value::as_str).ok_or(malformed("do"))?;
        let more: &[&str] = match word {
            "propose" | "decline" | "close" => &[],
            "accept" => &["exchange", "role", "nature", "for", "until"],
            "admit" => &["accept"],
            "renew" => &["until", "rights"],
            "withdraw" => &["rights"],
            "takeover" => &["address"],
            _ => return Err(malformed("do")),
        };
        let wanted: Vec<&str> = [
            "spec",
            "do",
            "zone",
            "revision",
            "agreement",
            "key",
            "number",
        ]
        .into_iter()
        .chain(more.iter().copied())
        .collect();
        let o = Obj::of(v, &wanted, "wire keys")?;
        if o.word("spec")? != ZONE_SPEC {
            return Err(malformed("spec"));
        }
        let until = || o.number("until", INTEGER_MAX).map(Timestamp::from_raw);
        let rights = || {
            o.list("rights", |v| {
                v.as_str()
                    .and_then(Right::of_word)
                    .ok_or(malformed("rights"))
            })
        };
        let act = match word {
            "propose" => Act::Propose,
            "decline" => Act::Decline,
            "close" => Act::Close,
            "accept" => Act::Accept {
                exchange: o
                    .hex("exchange")
                    .ok()
                    .filter(exchange_key_holds)
                    .ok_or(malformed("exchange"))?,
                role: o.name("role")?,
                nature: Nature::of_word(o.word("nature")?)
                    .filter(|n| *n != Nature::Any)
                    .ok_or(malformed("nature"))?,
                acts_for: o.or_null("for", |o| o.free("for", ACTS_FOR_MAX))?,
                until: until()?,
            },
            "admit" => Act::Admit {
                accept: o.hex("accept")?,
            },
            "renew" => Act::Renew {
                until: until()?,
                rights: rights()?,
            },
            "withdraw" => Act::Withdraw { rights: rights()? },
            _ => Act::TakeOver {
                address: address_of(o.word("address")?).ok_or(malformed("address"))?,
            },
        };
        Ok(Gesture {
            zone: o.hex("zone")?,
            revision: o
                .number("revision", INTEGER_MAX)
                .ok()
                .filter(|r| *r >= 1)
                .ok_or(malformed("revision"))?,
            agreement: o.hex("agreement")?,
            key: o.hex("key")?,
            number: o
                .number("number", INTEGER_MAX)
                .ok()
                .filter(|n| *n >= 1)
                .ok_or(malformed("number"))?,
            act,
        })
    }
}

/// An address a device may go to: `https`, visible ASCII without a backslash, which a browser reads as `/`. `http` only towards the machine itself, for trials.
pub(crate) fn address_of(text: &str) -> Option<String> {
    let host = |rest: &str| {
        rest.split(['/', '?', '#'])
            .next()
            .unwrap_or_default()
            .to_string()
    };
    let shaped =
        is_free(text, ADDRESS_MAX) && text.bytes().all(|b| b.is_ascii_graphic() && b != b'\\');
    let reached = if let Some(rest) = text.strip_prefix("https://") {
        !host(rest).is_empty() && !host(rest).contains('@')
    } else if let Some(rest) = text.strip_prefix("http://") {
        let host = host(rest);
        let (name, port) = host.split_once(':').unwrap_or((&host, "80"));
        name == "localhost" && port.parse::<u16>().is_ok()
    } else {
        false
    };
    (shaped && reached).then(|| text.to_string())
}

/// A gesture whose signature **holds**: there is no way to have one that was not verified.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedGesture {
    gesture: Gesture,
    signature: [u8; 64],
}

impl SignedGesture {
    /// The gesture.
    pub fn gesture(&self) -> &Gesture {
        &self.gesture
    }

    /// `{"gesture":{…},"signature":"<128 hexadecimal digits>"}`.
    pub fn to_wire(&self) -> String {
        format!(
            r#"{{"gesture":{},"signature":"{}"}}"#,
            self.gesture.written(),
            hex(&self.signature)
        )
    }

    /// Reads a gesture, strictly, **and verifies its signature**: [`ZoneRefusal::Unsigned`] when it does not hold.
    pub fn from_wire(text: &str) -> Result<SignedGesture, ZoneRefusal> {
        let read = SignedGesture::of_value(&parsed(text, GESTURE_MAX)?)?;
        if read.to_wire() == text {
            Ok(read)
        } else {
            Err(malformed("wire form"))
        }
    }

    pub(crate) fn of_value(v: &Value) -> Result<SignedGesture, ZoneRefusal> {
        let o = Obj::of(v, &["gesture", "signature"], "wire keys")?;
        let gesture = Gesture::of_value(o.get("gesture"))?;
        let signature = o.hex("signature")?;
        if !signing_key_holds(&gesture.key) {
            return Err(malformed("key"));
        }
        VerifyingKey::from_bytes(&gesture.key)
            .ok()
            .and_then(|key| {
                key.verify_strict(&gesture.signed_bytes(), &Signature::from_bytes(&signature))
                    .ok()
            })
            .ok_or(ZoneRefusal::Unsigned)?;
        Ok(SignedGesture { gesture, signature })
    }
}

/// One's own hand in one zone: the key, the last number used, and the text accepted under each revision number.
///
/// ⛔ **Store [`Hand::state`] before a signature leaves the device.** Two texts under one number stop the key for good.
/// A device restored from a backup does not know which numbers it used: it draws a new key.
pub struct Hand {
    /// In a box of its own: what moves is where it lies, and no copy of it is left behind.
    key: Box<SigningKey>,
    zone: [u8; 16],
    last: u64,
    accepted: BTreeMap<u64, [u8; 32]>,
}

impl core::fmt::Debug for Hand {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Hand")
            .field("last", &self.last)
            .finish_non_exhaustive()
    }
}

impl Hand {
    /// A new hand, with a key drawn for this zone and for nothing else.
    pub fn new(key: SigningKey, zone: [u8; 16]) -> Hand {
        Hand {
            key: Box::new(key),
            zone,
            last: 0,
            accepted: BTreeMap::new(),
        }
    }

    /// The hand as it was stored. `state` is what [`Hand::state`] gave.
    pub fn restored(key: SigningKey, state: &str) -> Result<Hand, ZoneRefusal> {
        let v = parsed(state, crate::AGREEMENT_MAX)?;
        let o = Obj::of(&v, &["zone", "last", "accepted"], "wire keys")?;
        let mut accepted = BTreeMap::new();
        for (revision, text) in o.list("accepted", |v| {
            let a = Obj::of(v, &["revision", "agreement"], "accepted")?;
            Ok((a.number("revision", INTEGER_MAX)?, a.hex("agreement")?))
        })? {
            accepted.insert(revision, text);
        }
        let hand = Hand {
            key: Box::new(key),
            zone: o.hex("zone")?,
            last: o.number("last", INTEGER_MAX)?,
            accepted,
        };
        if hand.state() == state {
            Ok(hand)
        } else {
            Err(malformed("wire form"))
        }
    }

    /// What to store, without the key.
    pub fn state(&self) -> String {
        let accepted: Vec<(&u64, &[u8; 32])> = self.accepted.iter().collect();
        format!(
            r#"{{"zone":"{}","last":{},"accepted":{}}}"#,
            hex(&self.zone),
            self.last,
            list(&accepted, |(revision, text)| format!(
                r#"{{"revision":{revision},"agreement":"{}"}}"#,
                hex(*text)
            ))
        )
    }

    /// The public key.
    pub fn public(&self) -> [u8; 32] {
        self.key.verifying_key().to_bytes()
    }

    /// The secret key, for the envelope of the same meeting.
    pub(crate) fn key(&self) -> &SigningKey {
        &self.key
    }

    pub(crate) fn zone(&self) -> [u8; 16] {
        self.zone
    }

    /// Whether this hand is one of `zone`, and accepted one of `known`. A revision names by its fingerprint the one it
    /// follows: having accepted any of them is having accepted what it comes from.
    pub(crate) fn accepted_one_of(&self, zone: &[u8; 16], known: &[[u8; 32]]) -> bool {
        self.zone == *zone && self.accepted.values().any(|text| known.contains(text))
    }

    /// Signs one gesture on these terms, under the next number.
    ///
    /// It refuses what would harm its own holder: another zone, a right held beyond one period from `now`
    /// (`Malformed("until")`), and **a second text under one revision number**, or a revision older than one
    /// already accepted ([`ZoneRefusal::AlreadyAccepted`]): two halves of a group could each hold theirs.
    ///
    /// Accepting a revision after the first takes what this device knows of the zone: [`Hand::accept_next`].
    pub fn sign(
        &mut self,
        terms: &Agreement,
        act: Act,
        now: Timestamp,
    ) -> Result<SignedGesture, ZoneRefusal> {
        if matches!(act, Act::Accept { .. }) && terms.revision != 1 {
            return Err(ZoneRefusal::UnknownTerms);
        }
        self.signed(terms, act, now)
    }

    /// Accepts a later revision, known by `zone`. It refuses one this device could not put in force
    /// ([`ZoneRefusal::UnknownTerms`]), and one that would **leave out somebody present**, who entered since the terms
    /// it follows and has not accepted it ([`ZoneRefusal::LeavesOut`]).
    ///
    /// ⛔ What the person is shown before saying yes is [`Zone::widens`], measured from the terms in force **here**.
    pub fn accept_next(
        &mut self,
        zone: &Zone,
        terms: &Agreement,
        accept: Act,
        now: Timestamp,
    ) -> Result<SignedGesture, ZoneRefusal> {
        if !matches!(accept, Act::Accept { .. }) {
            return Err(malformed("do"));
        }
        zone.may_accept(terms, &self.public(), now)?;
        self.signed(terms, accept, now)
    }

    fn signed(
        &mut self,
        terms: &Agreement,
        act: Act,
        now: Timestamp,
    ) -> Result<SignedGesture, ZoneRefusal> {
        let agreement = terms.fingerprint()?;
        if terms.zone != self.zone {
            return Err(ZoneRefusal::OtherZone);
        }
        if let Act::Accept { until, .. } | Act::Renew { until, .. } = &act {
            if until.raw() > now.raw().saturating_add(terms.renewal) {
                return Err(malformed("until"));
            }
        }
        let accepting = matches!(act, Act::Accept { .. });
        let later = self.accepted.range(terms.revision + 1..).next().is_some();
        let other = self
            .accepted
            .get(&terms.revision)
            .is_some_and(|text| *text != agreement);
        if accepting && (later || other) {
            return Err(ZoneRefusal::AlreadyAccepted);
        }
        let gesture = Gesture {
            zone: self.zone,
            revision: terms.revision,
            agreement,
            key: self.public(),
            number: self.last + 1,
            act,
        };
        let signature = self.key.sign(&gesture.signed_bytes()).to_bytes();
        let signed = SignedGesture { gesture, signature };
        // What its reader refuses is not written.
        let signed = SignedGesture::from_wire(&signed.to_wire())?;
        self.last += 1;
        if accepting {
            self.accepted.insert(terms.revision, agreement);
        }
        Ok(signed)
    }
}
