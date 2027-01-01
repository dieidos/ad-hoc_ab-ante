//! The envelope — the transport layer of *ab ante* (A192, proposed).
//!
//! An [`Outgoing`] carries four fields, and they stay intact: the envelope does not open them, it **wraps their
//! bytes**. Around them it says what a relay needs and nothing more:
//!
//! - **to whom** — a person or a role ([`Recipient`]), the solicitation's own address;
//! - **until when, and then what** — the [`Expiry`] and its [`Lapse`];
//! - **from which device** — its Ed25519 public key, and its signature over everything else;
//! - **the matter, sealed end to end** — X25519 (an ephemeral key per envelope) → HKDF-SHA256 → XChaCha20-Poly1305,
//!   the address and the expiry bound as associated data. A relay reads the address and the expiry; it never reads
//!   the matter, and it cannot move the matter under another address.
//!
//! The crate seals **bytes, not meanings** — the consumer serialises its `Outgoing` as it already does. It reads no
//! clock (`now` is given), draws no randomness of its own (the ephemeral secret and the nonce are given: the
//! consumer's generator, a test's fixed bytes), and keeps nothing.
//!
//! ## The algorithm, written so that a second implementation can follow it line by line
//!
//! ```text
//! header  = "ab-ante-envelope/1" ‖ 0x0A
//!           ‖ ("person" | "role") ‖ 0x0A ‖ hex(utf8(recipient)) ‖ 0x0A
//!           ‖ decimal(deadline) ‖ 0x0A ‖ ("remind" | "escalate" | "proceed") ‖ 0x0A
//!           ‖ hex(sender_ed25519_public) ‖ 0x0A ‖ hex(ephemeral_x25519_public)
//! shared  = X25519(ephemeral_secret, recipient_x25519_public)
//! key     = HKDF-SHA256(ikm = shared, salt = ephemeral_public ‖ recipient_public, info = "ab-ante envelope v1", 32)
//! ct      = XChaCha20-Poly1305(key, nonce[24]).seal(matter, aad = header)
//! sig     = Ed25519(sender_secret).sign(header ‖ nonce ‖ ct)
//! ```
//!
//! [`Outgoing`]: https://docs.rs/ad-hoc-ab-ante-mcp

#![forbid(unsafe_code)]
#![deny(missing_docs)]

use ad_hoc_ab_ante_core::{Expiry, Lapse, Recipient, Timestamp};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use hkdf::Hkdf;
use sha2::Sha256;
use x25519_dalek::{PublicKey, StaticSecret};
use zeroize::{Zeroize, Zeroizing};

/// The version line every header starts with.
pub const MAGIC: &str = "ab-ante-envelope/1";
/// HKDF's `info`.
pub const INFO: &[u8] = b"ab-ante envelope v1";

/// What the envelope refuses, by name — it refuses closed: nothing is half-opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnvelopeRefusal {
    /// The signature does not hold over this header and this matter: altered, or not from this device.
    Unsigned,
    /// The matter does not open with this key: another recipient, or an altered byte.
    Unopenable,
    /// The expiry has fallen: what it carries is no longer an answer, its instruction is ([`Expiry::on_lapse`]).
    Lapsed(Lapse),
    /// Its sender is not the one expected: anybody can write an envelope signed with their own key (A221).
    Stranger,
    /// It is addressed to somebody else, or to another role (A221).
    Misaddressed,
    /// A field is not shaped as the algorithm says.
    Malformed(&'static str),
}

impl core::fmt::Display for EnvelopeRefusal {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            EnvelopeRefusal::Unsigned => {
                f.write_str("envelope refused: its signature does not hold")
            }
            EnvelopeRefusal::Unopenable => {
                f.write_str("envelope refused: its matter does not open with this key")
            }
            EnvelopeRefusal::Lapsed(l) => write!(
                f,
                "envelope refused: its expiry has fallen ({})",
                lapse_word(*l)
            ),
            EnvelopeRefusal::Stranger => {
                f.write_str("envelope refused: its sender is not the one expected")
            }
            EnvelopeRefusal::Misaddressed => {
                f.write_str("envelope refused: it is addressed to somebody else")
            }
            EnvelopeRefusal::Malformed(what) => write!(f, "envelope refused: malformed {what}"),
        }
    }
}

impl std::error::Error for EnvelopeRefusal {}

/// A sealed envelope — what travels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Envelope {
    /// To whom.
    pub recipient: Recipient,
    /// Until when, and then what.
    pub expiry: Expiry,
    /// The sending device's Ed25519 public key.
    pub sender: [u8; 32],
    /// The ephemeral X25519 public key of this envelope.
    pub ephemeral: [u8; 32],
    /// XChaCha20's nonce.
    pub nonce: [u8; 24],
    /// The sealed matter (ciphertext and tag).
    pub sealed: Vec<u8>,
    /// The device's signature over header ‖ nonce ‖ sealed.
    pub signature: [u8; 64],
}

/// The word of a lapse, as the header and the wire say it.
pub const fn lapse_word(l: Lapse) -> &'static str {
    match l {
        Lapse::Remind => "remind",
        Lapse::Escalate => "escalate",
        Lapse::Proceed => "proceed",
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The header's bytes — the associated data of the seal, and the head of what is signed.
pub fn header(
    recipient: &Recipient,
    expiry: &Expiry,
    sender: &[u8; 32],
    ephemeral: &[u8; 32],
) -> Vec<u8> {
    let (kind, who) = match recipient {
        Recipient::Person(actor) => ("person", actor.0.as_str()),
        Recipient::Role(role) => ("role", role.0.as_str()),
    };
    format!(
        "{MAGIC}\n{kind}\n{}\n{}\n{}\n{}\n{}",
        hex(who.as_bytes()),
        expiry.deadline.raw(),
        lapse_word(expiry.lapse),
        hex(sender),
        hex(ephemeral)
    )
    .into_bytes()
}

fn key(shared: &[u8; 32], ephemeral: &[u8; 32], recipient: &[u8; 32]) -> Zeroizing<[u8; 32]> {
    let mut salt = [0u8; 64];
    salt[..32].copy_from_slice(ephemeral);
    salt[32..].copy_from_slice(recipient);
    let mut out = Zeroizing::new([0u8; 32]);
    Hkdf::<Sha256>::new(Some(&salt), shared)
        .expand(INFO, out.as_mut())
        .expect("32 bytes is a valid HKDF-SHA256 length");
    out
}

/// The shared secret, or nothing when the other key brings none of it (A221): with a key of small order the result is
/// known to everybody, and so would be the matter.
fn shared(mine: &StaticSecret, other: &[u8; 32]) -> Option<Zeroizing<[u8; 32]>> {
    let shared = mine.diffie_hellman(&PublicKey::from(*other));
    shared
        .was_contributory()
        .then(|| Zeroizing::new(shared.to_bytes()))
}

/// A sender's key that a signature can hold to. One of small order holds one fixed signature over any matter: it is
/// refused where it is read, and where it is used (A221).
fn sender_key(bytes: &[u8; 32]) -> Result<VerifyingKey, EnvelopeRefusal> {
    VerifyingKey::from_bytes(bytes)
        .ok()
        .filter(|key| !key.is_weak())
        .ok_or(EnvelopeRefusal::Malformed("sender key"))
}

/// Whether a signature can hold to this Ed25519 public key (A221, A222): on the curve, and not of small order.
pub fn signing_key_holds(key: &[u8; 32]) -> bool {
    sender_key(key).is_ok()
}

/// Whether this X25519 public key brings something to a shared secret (A221, A222). It is asked before anything is
/// sealed for it, with a secret that protects nothing.
pub fn exchange_key_holds(key: &[u8; 32]) -> bool {
    shared(&StaticSecret::from([1u8; 32]), key).is_some()
}

fn signed_bytes(head: &[u8], nonce: &[u8; 24], sealed: &[u8]) -> Vec<u8> {
    [head, nonce.as_slice(), sealed].concat()
}

/// Seals `matter` for `recipient_public` (the recipient device's X25519 key), signed by `sender`.
///
/// `ephemeral_secret` and `nonce` come from the consumer's generator — the crate draws nothing itself. An empty
/// recipient and a deadline beyond 2^53 - 1 are refused, as [`Envelope::from_wire`] refuses them.
pub fn seal(
    matter: &[u8],
    recipient: Recipient,
    expiry: Expiry,
    recipient_public: &[u8; 32],
    sender: &SigningKey,
    mut ephemeral_secret: [u8; 32],
    nonce: [u8; 24],
) -> Result<Envelope, EnvelopeRefusal> {
    let eph = StaticSecret::from(ephemeral_secret);
    // This copy is ours: zeroed once used. The caller's own is the caller's.
    ephemeral_secret.zeroize();
    addressed(&recipient, &expiry)?;
    let ephemeral = PublicKey::from(&eph).to_bytes();
    let shared =
        shared(&eph, recipient_public).ok_or(EnvelopeRefusal::Malformed("recipient key"))?;
    let sender_public = sender.verifying_key().to_bytes();
    let head = header(&recipient, &expiry, &sender_public, &ephemeral);
    let cipher = XChaCha20Poly1305::new((&*key(&shared, &ephemeral, recipient_public)).into());
    let sealed = cipher
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: matter,
                aad: &head,
            },
        )
        .expect("sealing in memory does not fail");
    let signature = sender
        .sign(&signed_bytes(&head, &nonce, &sealed))
        .to_bytes();
    Ok(Envelope {
        recipient,
        expiry,
        sender: sender_public,
        ephemeral,
        nonce,
        sealed,
        signature,
    })
}

/// The last integer every language of the ports holds exactly, 2^53 - 1: beyond it, another reader would compute
/// another header (A221).
const INTEGER_MAX: u64 = (1 << 53) - 1;

/// What the reader refuses, the writer refuses, by the same name (A221).
fn addressed(recipient: &Recipient, expiry: &Expiry) -> Result<(), EnvelopeRefusal> {
    let who = match recipient {
        Recipient::Person(actor) => &actor.0,
        Recipient::Role(role) => &role.0,
    };
    if who.is_empty() {
        return Err(EnvelopeRefusal::Malformed("recipient"));
    }
    if expiry.deadline.raw() > INTEGER_MAX {
        return Err(EnvelopeRefusal::Malformed("deadline"));
    }
    Ok(())
}

impl Envelope {
    /// The header's bytes, recomputed.
    pub fn header(&self) -> Vec<u8> {
        header(&self.recipient, &self.expiry, &self.sender, &self.ephemeral)
    }

    /// Whether the signature holds — what a relay checks, without opening anything.
    pub fn verify(&self) -> Result<(), EnvelopeRefusal> {
        sender_key(&self.sender)?
            .verify_strict(
                &signed_bytes(&self.header(), &self.nonce, &self.sealed),
                &Signature::from_bytes(&self.signature),
            )
            .map_err(|_| EnvelopeRefusal::Unsigned)
    }

    /// Opens the matter **at the instant given**: the sender and the address expected first, then the signature, the
    /// expiry, and the seal last.
    ///
    /// ⛔ `sender` is the key learned at the meeting, `recipient` the address this device answers to. The signature is
    /// checked with the key written in the envelope: without the comparison, anybody passes for the other side (A221).
    ///
    /// A fallen expiry is refused with its instruction ([`EnvelopeRefusal::Lapsed`]) — the matter is not an answer any
    /// more, and the consumer does what the lapse says.
    pub fn open(
        &self,
        recipient_secret: &[u8; 32],
        sender: &[u8; 32],
        recipient: &Recipient,
        now: Timestamp,
    ) -> Result<Vec<u8>, EnvelopeRefusal> {
        let me = StaticSecret::from(*recipient_secret);
        if self.sender != *sender {
            return Err(EnvelopeRefusal::Stranger);
        }
        if self.recipient != *recipient {
            return Err(EnvelopeRefusal::Misaddressed);
        }
        self.verify()?;
        if let Some(lapse) = self.expiry.on_lapse(now) {
            return Err(EnvelopeRefusal::Lapsed(lapse));
        }
        let mine = PublicKey::from(&me).to_bytes();
        let shared = shared(&me, &self.ephemeral).ok_or(EnvelopeRefusal::Malformed("ephemeral"))?;
        let cipher = XChaCha20Poly1305::new((&*key(&shared, &self.ephemeral, &mine)).into());
        cipher
            .decrypt(
                XNonce::from_slice(&self.nonce),
                Payload {
                    msg: &self.sealed,
                    aad: &self.header(),
                },
            )
            .map_err(|_| EnvelopeRefusal::Unopenable)
    }
}

/// The X25519 public key of an exchange secret. The crate draws nothing: the secret is the consumer's.
pub fn exchange_public(mut secret: [u8; 32]) -> [u8; 32] {
    let me = StaticSecret::from(secret);
    secret.zeroize();
    PublicKey::from(&me).to_bytes()
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn b64_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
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

fn hex_array<const N: usize>(text: &str) -> Option<[u8; N]> {
    if text.len() != N * 2 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = [0u8; N];
    for (i, o) in out.iter_mut().enumerate() {
        *o = u8::from_str_radix(&text[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}

fn lapse_of(word: &str) -> Option<Lapse> {
    match word {
        "remind" => Some(Lapse::Remind),
        "escalate" => Some(Lapse::Escalate),
        "proceed" => Some(Lapse::Proceed),
        _ => None,
    }
}

impl Envelope {
    /// The envelope on the wire (A195): one JSON object, its keys in this order —
    /// `{"recipient":{"person"|"role":…},"expiry":{"deadline":<unix s>,"lapse":…},"sender":<hex 32>,
    /// "ephemeral":<hex 32>,"nonce":<hex 24>,"sealed":<base64>,"signature":<hex 64>}`. The same bytes from every
    /// implementation: the cross-implementation vector holds them (`envelope.wire`).
    pub fn to_wire(&self) -> String {
        let (kind, who) = match &self.recipient {
            Recipient::Person(actor) => ("person", actor.0.as_str()),
            Recipient::Role(role) => ("role", role.0.as_str()),
        };
        let who = serde_json::Value::from(who).to_string();
        format!(
            r#"{{"recipient":{{"{kind}":{who}}},"expiry":{{"deadline":{},"lapse":"{}"}},"sender":"{}","ephemeral":"{}","nonce":"{}","sealed":"{}","signature":"{}"}}"#,
            self.expiry.deadline.raw(),
            lapse_word(self.expiry.lapse),
            hex(&self.sender),
            hex(&self.ephemeral),
            hex(&self.nonce),
            b64_encode(&self.sealed),
            hex(&self.signature)
        )
    }

    /// Reads an envelope from the wire — strictly: a field missing, a length wrong, a lapse unknown, a key more, is
    /// [`EnvelopeRefusal::Malformed`] and names what. Reading does not verify: [`Envelope::verify`] and
    /// [`Envelope::open`] do.
    pub fn from_wire(text: &str) -> Result<Envelope, EnvelopeRefusal> {
        use serde_json::Value;
        let m = |what| EnvelopeRefusal::Malformed(what);
        let v: Value = serde_json::from_str(text).map_err(|_| m("wire"))?;
        let o = v.as_object().ok_or(m("wire"))?;
        const KEYS: [&str; 7] = [
            "recipient",
            "expiry",
            "sender",
            "ephemeral",
            "nonce",
            "sealed",
            "signature",
        ];
        if o.len() != KEYS.len() || !KEYS.iter().all(|k| o.contains_key(*k)) {
            return Err(m("wire keys"));
        }
        let r = o["recipient"]
            .as_object()
            .filter(|r| r.len() == 1)
            .ok_or(m("recipient"))?;
        let recipient = match (
            r.get("person").and_then(Value::as_str),
            r.get("role").and_then(Value::as_str),
        ) {
            (Some(p), None) if !p.is_empty() => {
                Recipient::Person(ad_hoc_ab_ante_core::Actor(p.to_string()))
            }
            (None, Some(q)) if !q.is_empty() => {
                Recipient::Role(ad_hoc_ab_ante_core::RoleName(q.to_string()))
            }
            _ => return Err(m("recipient")),
        };
        let e = o["expiry"]
            .as_object()
            .filter(|e| e.len() == 2)
            .ok_or(m("expiry"))?;
        let deadline = e
            .get("deadline")
            .and_then(Value::as_u64)
            .filter(|d| *d <= INTEGER_MAX)
            .ok_or(m("deadline"))?;
        let lapse = e
            .get("lapse")
            .and_then(Value::as_str)
            .and_then(lapse_of)
            .ok_or(m("lapse"))?;
        let s = |k: &str| o[k].as_str();
        let read = Envelope {
            recipient,
            expiry: Expiry {
                deadline: Timestamp::from_raw(deadline),
                lapse,
            },
            sender: s("sender").and_then(hex_array).ok_or(m("sender"))?,
            ephemeral: s("ephemeral").and_then(hex_array).ok_or(m("ephemeral"))?,
            nonce: s("nonce").and_then(hex_array).ok_or(m("nonce"))?,
            sealed: s("sealed").and_then(b64_decode).ok_or(m("sealed"))?,
            signature: s("signature").and_then(hex_array).ok_or(m("signature"))?,
        };
        sender_key(&read.sender)?;
        // One envelope has one text (A221): a key written twice, a number or a hexadecimal spelled otherwise.
        if read.to_wire() == text {
            Ok(read)
        } else {
            Err(m("wire form"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ad_hoc_ab_ante_core::{Actor, RoleName};

    fn expiry(deadline: u64, lapse: Lapse) -> Expiry {
        Expiry {
            deadline: Timestamp::from_raw(deadline),
            lapse,
        }
    }

    fn device(seed: u8) -> SigningKey {
        SigningKey::from_bytes(&[seed; 32])
    }

    fn recipient_keys(seed: u8) -> ([u8; 32], [u8; 32]) {
        let secret = [seed; 32];
        (
            secret,
            PublicKey::from(&StaticSecret::from(secret)).to_bytes(),
        )
    }

    fn sealed(matter: &[u8]) -> (Envelope, [u8; 32]) {
        let (secret, public) = recipient_keys(9);
        let e = seal(
            matter,
            Recipient::Person(Actor("p-1".into())),
            expiry(100, Lapse::Proceed),
            &public,
            &device(7),
            [3; 32],
            [5; 24],
        )
        .unwrap();
        (e, secret)
    }

    #[test]
    fn a221_a_stranger_and_a_wrong_address_are_refused_before_anything_is_opened() {
        let (e, secret) = sealed(b"x");
        let mut other = e.sender;
        other[0] ^= 1;
        let now = Timestamp::from_raw(1);
        assert_eq!(
            e.open(&secret, &other, &e.recipient, now),
            Err(EnvelopeRefusal::Stranger)
        );
        let elsewhere = Recipient::Role(ad_hoc_ab_ante_core::RoleName("elsewhere".into()));
        assert_eq!(
            e.open(&secret, &e.sender, &elsewhere, now),
            Err(EnvelopeRefusal::Misaddressed)
        );
    }

    #[test]
    fn a221_a_key_that_proves_nothing_is_refused_where_it_is_read_and_where_it_is_used() {
        let f = crate::golden::file();
        let weak: Vec<[u8; 32]> = f["envelope.refused_sender"]
            .split(',')
            .map(|k| hex_array(k).unwrap())
            .collect();
        for sender in weak {
            // One fixed signature holds, by the loose check, over any matter: the point itself, then a zero scalar.
            let (mut e, _) = sealed(b"m");
            e.sender = sender;
            e.signature = [0; 64];
            e.signature[0] = 1;
            assert_eq!(e.verify(), Err(EnvelopeRefusal::Malformed("sender key")));
            assert!(Envelope::from_wire(&e.to_wire()).is_err());
        }
        for public in f["envelope.refused_recipient_public"].split(',') {
            let to: [u8; 32] = hex_array(public).unwrap();
            let refused = seal(
                b"m",
                Recipient::Role(RoleName("guest".into())),
                expiry(100, Lapse::Proceed),
                &to,
                &device(7),
                [3; 32],
                [5; 24],
            );
            assert_eq!(refused, Err(EnvelopeRefusal::Malformed("recipient key")));
            let (mut e, secret) = sealed(b"m");
            e.ephemeral = to;
            e.signature = device(7)
                .sign(&signed_bytes(&e.header(), &e.nonce, &e.sealed))
                .to_bytes();
            assert_eq!(
                e.open(&secret, &e.sender, &e.recipient, Timestamp::from_raw(1)),
                Err(EnvelopeRefusal::Malformed("ephemeral"))
            );
        }
    }

    #[test]
    fn a221_the_writer_refuses_what_the_reader_refuses() {
        let (_, public) = recipient_keys(9);
        for (to, until, what) in [
            (Recipient::Person(Actor(String::new())), 1, "recipient"),
            (Recipient::Role(RoleName(String::new())), 1, "recipient"),
            (Recipient::Person(Actor("p".into())), 1 << 53, "deadline"),
        ] {
            let refused = seal(
                b"m",
                to.clone(),
                expiry(until, Lapse::Remind),
                &public,
                &device(7),
                [3; 32],
                [5; 24],
            );
            assert_eq!(refused, Err(EnvelopeRefusal::Malformed(what)));
            let (mut e, _) = sealed(b"m");
            (e.recipient, e.expiry) = (to, expiry(until, Lapse::Remind));
            assert_eq!(
                Envelope::from_wire(&e.to_wire()),
                Err(EnvelopeRefusal::Malformed(what))
            );
        }
    }

    #[test]
    fn a221_one_envelope_has_one_text() {
        let wire = sealed(b"x").0.to_wire();
        assert!(Envelope::from_wire(&wire).is_ok());
        let twice = wire.replacen("{\"recipient\"", "{\"sender\":\"00\",\"recipient\"", 1);
        let spaced = wire.replacen(':', ": ", 1);
        let capital = wire.replacen("\"sender\":\"", "\"sender\":\"A", 1);
        for other in [twice, spaced, capital] {
            assert!(Envelope::from_wire(&other).is_err(), "{other}");
        }
    }

    #[test]
    fn the_recipient_opens_what_was_sealed_for_it_before_the_expiry() {
        let (e, secret) = sealed(b"{\"session_id\":\"s\"}");
        assert_eq!(
            e.open(&secret, &e.sender, &e.recipient, Timestamp::from_raw(99))
                .unwrap(),
            b"{\"session_id\":\"s\"}"
        );
        assert!(
            !e.sealed.windows(7).any(|w| w == b"session"),
            "the relay never reads the matter"
        );
    }

    #[test]
    fn another_key_opens_nothing() {
        let (e, _) = sealed(b"m");
        assert_eq!(
            e.open(&[8; 32], &e.sender, &e.recipient, Timestamp::from_raw(1)),
            Err(EnvelopeRefusal::Unopenable)
        );
    }

    #[test]
    fn a_fallen_expiry_yields_its_instruction_not_the_matter() {
        let (e, secret) = sealed(b"m");
        assert_eq!(
            e.open(&secret, &e.sender, &e.recipient, Timestamp::from_raw(100)),
            Err(EnvelopeRefusal::Lapsed(Lapse::Proceed))
        );
    }

    #[test]
    fn the_address_cannot_be_moved_under_the_matter() {
        let (mut e, secret) = sealed(b"m");
        e.recipient = Recipient::Role(RoleName("r".into()));
        assert_eq!(
            e.verify(),
            Err(EnvelopeRefusal::Unsigned),
            "the relay sees the move"
        );
        let (mut e2, _) = sealed(b"m");
        e2.expiry = expiry(1000, Lapse::Proceed);
        assert_eq!(
            e2.open(&secret, &e2.sender, &e2.recipient, Timestamp::from_raw(1)),
            Err(EnvelopeRefusal::Unsigned)
        );
    }

    #[test]
    fn an_altered_byte_is_refused_before_anything_opens() {
        let (mut e, secret) = sealed(b"m");
        e.sealed[0] ^= 1;
        assert_eq!(
            e.open(&secret, &e.sender, &e.recipient, Timestamp::from_raw(1)),
            Err(EnvelopeRefusal::Unsigned)
        );
    }

    #[test]
    fn the_three_lapses_have_their_wire_word_and_the_kdf_its_info() {
        assert_eq!(
            [Lapse::Remind, Lapse::Escalate, Lapse::Proceed].map(lapse_word),
            ["remind", "escalate", "proceed"]
        );
        assert_eq!(INFO, b"ab-ante envelope v1");
    }

    #[test]
    fn the_header_is_the_algorithm_s() {
        let h = header(
            &Recipient::Role(RoleName("ab".into())),
            &expiry(42, Lapse::Remind),
            &[0; 32],
            &[1; 32],
        );
        let text = String::from_utf8(h).unwrap();
        let lines: Vec<&str> = text.split('\n').collect();
        assert_eq!(&lines[..5], &[MAGIC, "role", "6162", "42", "remind"]);
        assert_eq!(lines.len(), 7);
    }
}

#[cfg(test)]
mod golden {
    //! The cross-implementation vector (`conformity/envelope-vectors.txt`): fixed keys and nonce, so a
    //! second implementation must produce the same bytes.
    use super::*;
    use ad_hoc_ab_ante_core::Actor;

    pub(crate) fn vector() -> Envelope {
        let recipient_public = PublicKey::from(&StaticSecret::from([9u8; 32])).to_bytes();
        seal(
            b"{\"session_id\":\"s\",\"author\":\"witness\",\"content\":\"one\",\"space\":\"test.thing\"}",
            Recipient::Person(Actor("p-1".into())),
            Expiry { deadline: Timestamp::from_raw(100), lapse: Lapse::Proceed },
            &recipient_public,
            &SigningKey::from_bytes(&[7u8; 32]),
            [3u8; 32],
            [5u8; 24],
        ).unwrap()
    }

    pub(crate) fn file() -> std::collections::BTreeMap<String, String> {
        let text = include_str!("../../../conformity/envelope-vectors.txt");
        text.lines()
            .filter_map(|l| l.split_once('='))
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn the_golden_envelope_is_the_file_s() {
        let e = vector();
        let f = file();
        assert_eq!(f["envelope.sender"], hex(&e.sender));
        assert_eq!(f["envelope.ephemeral"], hex(&e.ephemeral));
        assert_eq!(f["envelope.sealed"], hex(&e.sealed));
        assert_eq!(f["envelope.signature"], hex(&e.signature));
        assert_eq!(
            e.open(&[9u8; 32], &e.sender, &e.recipient, Timestamp::from_raw(99))
                .unwrap(),
            f["envelope.matter"].as_bytes()
        );
    }

    #[test]
    fn the_golden_envelope_on_the_wire_is_the_file_s_both_ways() {
        let f = file();
        assert_eq!(vector().to_wire(), f["envelope.wire"]);
        assert_eq!(Envelope::from_wire(&f["envelope.wire"]).unwrap(), vector());
    }

    #[test]
    fn a224_what_a_relay_refuses_from_the_outside_is_refused_here() {
        let f = file();
        let lines = f
            .iter()
            .filter(|(k, _)| k.starts_with("envelope.refused_wire."));
        let mut tried = 0;
        for (k, wire) in lines {
            assert!(Envelope::from_wire(wire).is_err(), "{k}");
            tried += 1;
        }
        assert!(tried > 0, "the file lost its lines");
    }

    #[test]
    fn the_wire_is_read_strictly() {
        let w = vector().to_wire();
        for (bad, what) in [
            (
                w.replace(r#","signature""#, r#","more":1,"signature""#),
                "wire keys",
            ),
            (
                w.replace(r#""lapse":"proceed""#, r#""lapse":"reject""#),
                "lapse",
            ),
            (
                w.replace(r#""person":"p-1""#, r#""person":"""#),
                "recipient",
            ),
            (w.replacen("ea4a", "ea", 1), "sender"),
            (w.replacen(r#""sealed":""#, r#""sealed":"!"#, 1), "sealed"),
            ("[]".to_string(), "wire"),
        ] {
            assert_eq!(
                Envelope::from_wire(&bad),
                Err(EnvelopeRefusal::Malformed(what)),
                "{bad}"
            );
        }
    }
}
