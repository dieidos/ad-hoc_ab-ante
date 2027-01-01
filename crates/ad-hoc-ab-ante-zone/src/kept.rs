//! A place kept on a device, and the proof of whoever comes back to it (A225, `spec/16-leaving-and-closing.md`).
//!
//! Nothing is kept unless the person asked. What is kept is one sealed text, whole or nothing: a key without its number
//! would sign two texts under one, and be stopped for good.

use ad_hoc_ab_ante_core::Timestamp;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde_json::Value;
use zeroize::Zeroizing;

use crate::text::{fingerprint, hex, js, malformed, parsed, unhex, Obj, INTEGER_MAX};
use crate::{Hand, Heard, Zone, ZoneRefusal};

/// The wire identifier of a kept place.
pub const KEPT_SPEC: &str = "ad-hoc-ab-ante-kept/1";
/// The longest a place is kept, in seconds **from the yes that gave it**: a day. Storing again moves nothing.
pub const KEPT_FOR: u64 = 86_400;
/// The longest text an application keeps beside its place, in UTF-8 bytes.
pub const BESIDE_MAX: usize = 1 << 20;
/// The longest a challenge to come back may live, in seconds.
pub const RETURN_MAX: u64 = 120;
/// The longest kept text. A zone near its own limits may pass it: it is then not kept, and that is said.
const KEPT_MAX: usize = 300 << 20;
const RETURN_TEXT_MAX: usize = 1_024;

/// Everything a device needs to take its place again: a guest's, or a host's **once its door is closed**, in a zone of two.
///
/// ⛔ The door is never kept, and a hand taken again never opens one. Rust can lend a hand whose door is still open: whoever
/// keeps a host's hand by itself closes the door first ([`crate::Door`] dropped), and stores the invitation's fingerprint
/// before showing it.
pub struct Kept {
    /// Its hand: the key, the last number used, the terms accepted.
    pub hand: Hand,
    /// The secret half of its exchange key.
    pub exchange_secret: Box<Zeroizing<[u8; 32]>>,
    /// The zone as it judged it.
    pub zone: Zone,
    /// The envelopes it had opened.
    pub heard: Heard,
    /// When the person said yes; for a host, when its door opened. The day is counted from there.
    pub entered: Timestamp,
    /// How many times it was stored. An older text than the last one seen is refused.
    pub count: u64,
    /// What the application keeps in the same writing: the signed texts that did not leave yet, the questions that wait,
    /// the tokens used, its own numbers.
    pub beside: String,
}

impl core::fmt::Debug for Kept {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Kept")
            .field("count", &self.count)
            .finish_non_exhaustive()
    }
}

/// Until when a place may be kept: the end of the zone, of one's own right, or of the day, whichever comes first.
fn until(hand: &Hand, zone: &Zone, entered: Timestamp, now: Timestamp) -> Result<u64, ZoneRefusal> {
    zone.held_by(hand)?;
    let own = hand.public();
    let first = zone.revisions().next().ok_or(malformed("terms"))?;
    if zone.closed(now).is_some() {
        return Err(ZoneRefusal::Closed);
    }
    let terms = zone.in_force().ok_or(ZoneRefusal::NotStanding)?;
    // A door opens once. A host that comes back has none to open when the zone is of two and both are there: any other would.
    let two = |a: &crate::Agreement| a.members.iter().map(|p| p.places).sum::<u64>() == 2;
    let present = zone.members().iter().filter(|s| s.present(now)).count();
    let settled = two(first) && two(terms) && present == 2 && first.host.key == zone.host().0;
    if (first.host.key == own || zone.host().0 == own) && !settled {
        return Err(ZoneRefusal::NotAllowed("host"));
    }
    let seat = zone
        .members()
        .into_iter()
        .find(|s| s.key == own && s.present(now))
        .ok_or(ZoneRefusal::Lapsed("sender"))?;
    let day = entered.raw().saturating_add(KEPT_FOR);
    let until = day.min(seat.until.raw()).min(terms.ends.deadline.raw());
    if now.raw() >= until {
        return Err(ZoneRefusal::Lapsed("sender"));
    }
    Ok(until)
}

fn covered(zone: &[u8; 16], key: &[u8; 32], until: u64, count: u64) -> String {
    format!(
        r#"{{"spec":"{KEPT_SPEC}","zone":"{}","key":"{}","until":{until},"count":{count}"#,
        hex(zone),
        hex(key)
    )
}

/// What [`Kept::sealed`] stores.
#[derive(Clone, Copy)]
pub struct ToKeep<'a> {
    /// The hand.
    pub hand: &'a Hand,
    /// The secret half of its exchange key.
    pub exchange_secret: &'a [u8; 32],
    /// The zone as it judges it.
    pub zone: &'a Zone,
    /// The envelopes it opened.
    pub heard: &'a Heard,
    /// When the person said yes; for a host, when its door opened.
    pub entered: Timestamp,
    /// One more than the last time.
    pub count: u64,
    /// What the application keeps beside.
    pub beside: &'a str,
}

impl Kept {
    /// One text to store, sealed under `wrap`: 32 bytes the device derives anew each time, from a key that cannot be read
    /// out of it and a new salt. `nonce` is drawn for this text.
    ///
    /// ⛔ **Stored first, and the storing finished**; only then does a signature leave, or an opened message count. A storing
    /// that fails: nothing leaves. ⛔ This protects a disk, **not a page**: a script in it can open everything.
    ///
    /// Refused to a host but in a zone of two, both present ([`ZoneRefusal::NotAllowed`]), and once the place, the zone or the day has ended.
    pub fn sealed(
        keep: ToKeep<'_>,
        wrap: [u8; 32],
        nonce: [u8; 24],
        now: Timestamp,
    ) -> Result<String, ZoneRefusal> {
        let wrap = Zeroizing::new(wrap);
        let ToKeep {
            hand,
            zone,
            count,
            beside,
            ..
        } = keep;
        let now = now.max(keep.heard.latest());
        if beside.len() > BESIDE_MAX || count == 0 || count > INTEGER_MAX {
            return Err(malformed(if beside.len() > BESIDE_MAX {
                "beside"
            } else {
                "count"
            }));
        }
        let until = until(hand, zone, keep.entered, now)?;
        let head = covered(&hand.zone(), &hand.public(), until, count);
        let text = format!(
            r#"{{"hand":{},"zone":{},"heard":{},"entered":{},"beside":{}}}"#,
            js(&hand.state()),
            js(&zone.state()?),
            keep.heard.state(now),
            keep.entered.raw(),
            js(beside)
        );
        // The two secrets go as bytes, before the text: no reader of JSON makes a copy of them that nobody zeroes.
        let mut inside = Zeroizing::new(Vec::with_capacity(64 + text.len()));
        inside.extend_from_slice(Zeroizing::new(hand.key().to_bytes()).as_slice());
        inside.extend_from_slice(keep.exchange_secret);
        inside.extend_from_slice(text.as_bytes());
        let payload = Payload {
            msg: inside.as_slice(),
            aad: head.as_bytes(),
        };
        let sealed = XChaCha20Poly1305::new((&*wrap).into())
            .encrypt(XNonce::from_slice(&nonce), payload)
            .map_err(|_| ZoneRefusal::Refused)?;
        let text = format!(
            r#"{head},"nonce":"{}","sealed":"{}"}}"#,
            hex(&nonce),
            hex(&sealed)
        );
        if text.len() > KEPT_MAX {
            return Err(ZoneRefusal::Full);
        }
        Ok(text)
    }

    /// The place, taken again. `seen` is the last count this device remembers, 0 if none: an older text is
    /// `Malformed("count")`. **A whole store put back as it was cannot be seen**: it may have forgotten that the other left, and
    /// would open old envelopes again. Read what the relay holds before sending anything; what it would sign stops its key.
    ///
    /// Anything changed, or another `wrap`: [`ZoneRefusal::Refused`]. Its time over: [`ZoneRefusal::Lapsed`]. The application then
    /// erases what it had stored, except on `count`: an older text may be a new yes, given in another tab.
    pub fn opened(
        text: &str,
        wrap: [u8; 32],
        seen: u64,
        now: Timestamp,
    ) -> Result<Kept, ZoneRefusal> {
        let wrap = Zeroizing::new(wrap);
        let v = parsed(text, KEPT_MAX)?;
        let keys = ["spec", "zone", "key", "until", "count", "nonce", "sealed"];
        let o = Obj::of(&v, &keys, "wire keys")?;
        if o.word("spec")? != KEPT_SPEC {
            return Err(malformed("spec"));
        }
        let (id, key) = (o.hex::<16>("zone")?, o.hex::<32>("key")?);
        let (until, count) = (
            o.number("until", INTEGER_MAX)?,
            o.number("count", INTEGER_MAX)?,
        );
        let nonce = o.hex::<24>("nonce")?;
        let sealed = bytes(o.word("sealed")?).ok_or(malformed("sealed"))?;
        let head = covered(&id, &key, until, count);
        let payload = Payload {
            msg: &sealed,
            aad: head.as_bytes(),
        };
        let inside = XChaCha20Poly1305::new((&*wrap).into())
            .decrypt(XNonce::from_slice(&nonce), payload)
            .map(Zeroizing::new)
            .map_err(|_| ZoneRefusal::Refused)?;
        if count < seen {
            return Err(malformed("count"));
        }
        if inside.len() < 64 {
            return Err(ZoneRefusal::Refused);
        }
        let (keys, text) = inside.split_at(64);
        let half = |from: usize| {
            let mut out = Box::new(Zeroizing::new([0u8; 32]));
            out.copy_from_slice(&keys[from..from + 32]);
            out
        };
        let text = std::str::from_utf8(text).map_err(|_| ZoneRefusal::Refused)?;
        let v = parsed(text, KEPT_MAX)?;
        let o = Obj::of(
            &v,
            &["hand", "zone", "heard", "entered", "beside"],
            "wire keys",
        )?;
        let kept = Kept {
            hand: Hand::restored(SigningKey::from_bytes(&half(0)), o.word("hand")?)?,
            exchange_secret: half(32),
            zone: Zone::restored(o.word("zone")?)?,
            heard: Heard::restored(o.get("heard"))?,
            entered: Timestamp::from_raw(o.number("entered", INTEGER_MAX)?),
            count,
            beside: o.word("beside")?.to_string(),
        };
        let now = now.max(kept.heard.latest());
        if kept.hand.public() != key || kept.hand.zone() != id {
            return Err(ZoneRefusal::Refused);
        }
        if now.raw() >= until {
            return Err(ZoneRefusal::Lapsed("sender"));
        }
        self::until(&kept.hand, &kept.zone, kept.entered, now)?;
        Ok(kept)
    }
}

fn bytes(text: &str) -> Option<Vec<u8>> {
    let lower = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
    if text.len() % 2 != 0 || !text.bytes().all(lower) {
        return None;
    }
    text.as_bytes()
        .chunks(2)
        .map(|two| u8::from_str_radix(std::str::from_utf8(two).ok()?, 16).ok())
        .collect()
}

/// The fingerprint of a connection: SHA-256 of `ad-hoc-ab-ante connection v1`, a line feed, and **the ticket drawn for it**, whole.
/// A page does not see its own TLS connection; it knows the ticket it uses. The member computes this from that ticket. Whoever
/// carries the connections shows the host the fingerprint, and never the ticket.
///
/// `Malformed("ticket")` under 22 characters (128 bits in base64url), over 512, or with anything but visible ASCII.
pub fn connection_of(ticket: &str) -> Result<[u8; 32], ZoneRefusal> {
    if !(22..=512).contains(&ticket.len()) || !ticket.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(malformed("ticket"));
    }
    Ok(fingerprint("ad-hoc-ab-ante connection v1", ticket))
}

/// What a host asks of a key that says it comes back: new bytes, for a short time, on **one connection**.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Return {
    /// 32 random bytes, drawn for this once.
    pub challenge: [u8; 32],
    /// Until when, [`RETURN_MAX`] seconds away at most.
    pub until: Timestamp,
    /// The fingerprint of the new connection ([`connection_of`]), as each side has it by itself. Whoever stands in between and shows the
    /// challenge to the true member gets an answer that holds on that member's connection only.
    pub connection: [u8; 32],
}

impl Return {
    fn written(&self, zone: &[u8; 16], host: &[u8; 32], key: &[u8; 32]) -> String {
        format!(
            r#"{{"zone":"{}","host":"{}","key":"{}","challenge":"{}","until":{},"connection":"{}"}}"#,
            hex(zone),
            hex(host),
            hex(key),
            hex(&self.challenge),
            self.until.raw(),
            hex(&self.connection)
        )
    }

    fn alive(&self, now: Timestamp) -> bool {
        now < self.until && self.until.raw() <= now.raw().saturating_add(RETURN_MAX)
    }
}

fn signed(text: &str) -> Vec<u8> {
    format!("ad-hoc-ab-ante return v1\n{text}").into_bytes()
}

impl Hand {
    /// Answers a host's challenge: `{"return":{…},"signature":"…"}`. ⛔ `asked.connection` is [`connection_of`]
    /// **the ticket this device uses itself**, never a value that came with the question.
    pub fn come_back(
        &self,
        zone: &Zone,
        asked: &Return,
        now: Timestamp,
    ) -> Result<String, ZoneRefusal> {
        zone.held_by(self)?;
        if !asked.alive(now) {
            return Err(malformed("until"));
        }
        let text = asked.written(&self.zone(), &zone.host().0, &self.public());
        let signature = self.key().sign(&signed(&text)).to_bytes();
        Ok(format!(
            r#"{{"return":{text},"signature":"{}"}}"#,
            hex(&signature)
        ))
    }
}

impl Zone {
    /// The key that comes back, when the answer holds: signed by a member still present, for this very question. Asked by
    /// the host's own device, with the `asked` it drew and the connection **it** sees.
    ///
    /// ⛔ In this order: this check; the former connection cut; the gestures missed; and only then content. A question
    /// answered serves no more. **An answer that fails cuts nothing**: the place in use goes on.
    pub fn came_back(
        &self,
        answer: &str,
        asked: &Return,
        now: Timestamp,
    ) -> Result<[u8; 32], ZoneRefusal> {
        let refused = ZoneRefusal::Refused;
        let v = parsed(answer, RETURN_TEXT_MAX).map_err(|_| refused)?;
        let o = Obj::of(&v, &["return", "signature"], "wire keys").map_err(|_| refused)?;
        let key = o
            .get("return")
            .get("key")
            .and_then(Value::as_str)
            .and_then(unhex::<32>)
            .ok_or(refused)?;
        let signature = o.hex::<64>("signature").map_err(|_| refused)?;
        let (host, own) = (self.host().0, self.own());
        let zone = self.revisions().next().ok_or(refused)?.zone;
        let text = asked.written(&zone, &host, &key);
        let whole = format!(r#"{{"return":{text},"signature":"{}"}}"#, hex(&signature));
        if host != own || key == own || whole != answer || !asked.alive(now) {
            return Err(refused);
        }
        let seated = |s: &crate::Seat| s.key == key && s.present(now);
        if self.closed(now).is_some() || !self.members().iter().any(seated) {
            return Err(refused);
        }
        VerifyingKey::from_bytes(&key)
            .ok()
            .and_then(|k| {
                k.verify_strict(&signed(&text), &Signature::from_bytes(&signature))
                    .ok()
            })
            .map(|()| key)
            .ok_or(refused)
    }
}
