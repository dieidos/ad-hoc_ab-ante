//! The browser target's signing surface (A213, spec/12 « The secret in a page »): [`Signer`] for the HTTP binding,
//! and the envelope's [`seal`], [`open`] and [`verify`] — held by the same vectors as every other target
//! (`conformity/http-vectors.txt`, `conformity/envelope-vectors.txt`).
//!
//! ⛳ **A key goes in, signatures and verdicts come out — never the bytes of a key.** The attachment's secret enters
//! [`Signer`] once and stays there until `close` or the release of the object; an envelope key handed to [`seal`] or
//! [`open`] is zeroed in the page's array as soon as it is used. Nothing is persisted; nothing draws randomness: the
//! ephemeral secret and the nonce are the page's (`crypto.getRandomValues`).

use ad_hoc_ab_ante_core::{Actor, Expiry, Lapse, Recipient, RoleName, Timestamp};
use ad_hoc_ab_ante_envelope::Envelope;
use ad_hoc_ab_ante_http::{secret_from_text, TOLERANCE_S};
use ed25519_dalek::SigningKey;
use wasm_bindgen::prelude::*;
use zeroize::{Zeroize, Zeroizing};

fn refused(what: impl core::fmt::Display) -> JsError {
    JsError::new(&what.to_string())
}

/// Takes 32 bytes out of the page's array, and zeroes the array — what the page gave is not left behind. The copy
/// zeroes itself when it is dropped, a refusal included.
fn take32(bytes: &mut [u8], what: &str) -> Result<Zeroizing<[u8; 32]>, JsError> {
    let mut out = Zeroizing::new([0u8; 32]);
    let fits = bytes.len() == out.len();
    if fits {
        out.copy_from_slice(bytes);
    }
    bytes.zeroize();
    fits.then_some(out)
        .ok_or_else(|| refused(format!("{what}: 32 bytes")))
}

/// One attachment's secret, for the length of a session (A213). It enters once, as the attachment's text
/// (`whsec_…`, 24 to 64 bytes — A215), and never comes out: no getter, no `Debug`, no text.
#[wasm_bindgen]
pub struct Signer {
    secret: Vec<u8>,
    closed: bool,
}

#[wasm_bindgen]
impl Signer {
    /// Takes the attachment's secret text. The page keeps the text in no variable once it is handed over.
    #[wasm_bindgen(constructor)]
    pub fn new(secret_text: &str) -> Result<Signer, JsError> {
        Ok(Signer {
            secret: secret_from_text(secret_text).map_err(|e| refused(format!("{e:?}")))?,
            closed: false,
        })
    }

    fn open_secret(&self) -> Result<&[u8], JsError> {
        if self.closed {
            return Err(refused("the signer was closed with its session"));
        }
        Ok(&self.secret)
    }

    /// The `webhook-signature` of a body, as the crate signs it: `v1,<base64>`.
    pub fn sign(&self, id: &str, timestamp: u64, body: &str) -> Result<String, JsError> {
        ad_hoc_ab_ante_http::sign(self.open_secret()?, id, timestamp, body)
            .map_err(|e| refused(format!("{e:?}")))
    }

    /// Verifies a body as received — the timestamp within the binding's tolerance of `now`, one `v1,` signature of
    /// the header matching **in constant time** (the crate's own comparison).
    pub fn verify(
        &self,
        id: &str,
        timestamp: &str,
        signatures: &str,
        body: &str,
        now: u64,
    ) -> Result<(), JsError> {
        ad_hoc_ab_ante_http::verify(
            self.open_secret()?,
            id,
            timestamp,
            signatures,
            body,
            now,
            TOLERANCE_S,
        )
        .map_err(|e| refused(format!("{e:?}")))
    }

    /// The session ends: the secret is zeroed now, and every later call is refused.
    pub fn close(&mut self) {
        self.secret.zeroize();
        self.closed = true;
    }
}

impl Drop for Signer {
    fn drop(&mut self) {
        self.secret.zeroize();
    }
}

fn recipient_of(text: &str) -> Result<Recipient, JsError> {
    match text.split_once(':') {
        Some(("person", p)) if !p.is_empty() => Ok(Recipient::Person(Actor(p.to_string()))),
        Some(("role", r)) if !r.is_empty() => Ok(Recipient::Role(RoleName(r.to_string()))),
        _ => Err(refused("recipient: person:<id> or role:<name>")),
    }
}

fn lapse_of(text: &str) -> Result<Lapse, JsError> {
    match text {
        "remind" => Ok(Lapse::Remind),
        "escalate" => Ok(Lapse::Escalate),
        "proceed" => Ok(Lapse::Proceed),
        _ => Err(refused("lapse: remind, escalate or proceed")),
    }
}

/// Seals `matter` for `recipient_public` (the other device's X25519 key), signed by `sender_seed` (Ed25519), on the
/// wire of A195. `recipient` is `person:<id>` or `role:<name>`. The sender's seed and the ephemeral secret are zeroed
/// in the page's arrays once used; the nonce (24 bytes) is the page's.
#[allow(clippy::too_many_arguments)]
#[wasm_bindgen]
pub fn seal(
    matter: &[u8],
    recipient: &str,
    deadline: u64,
    lapse: &str,
    recipient_public: &[u8],
    sender_seed: &mut [u8],
    ephemeral_secret: &mut [u8],
    nonce: &[u8],
) -> Result<String, JsError> {
    // Both arrays are taken before anything is refused: neither is left behind.
    let seed = take32(sender_seed, "sender seed");
    let ephemeral = take32(ephemeral_secret, "ephemeral secret");
    let sender = SigningKey::from_bytes(&*seed?);
    let ephemeral = ephemeral?;
    let public: [u8; 32] = recipient_public
        .try_into()
        .map_err(|_| refused("recipient public: 32 bytes"))?;
    let nonce: [u8; 24] = nonce.try_into().map_err(|_| refused("nonce: 24 bytes"))?;
    let expiry = Expiry {
        deadline: Timestamp::from_raw(deadline),
        lapse: lapse_of(lapse)?,
    };
    Ok(ad_hoc_ab_ante_envelope::seal(
        matter,
        recipient_of(recipient)?,
        expiry,
        &public,
        &sender,
        *ephemeral,
        nonce,
    )
    .map_err(refused)?
    .to_wire())
}

/// Opens an envelope **at the instant given** with this device's X25519 secret, zeroed in the page's array whatever
/// happens. `sender` is the Ed25519 key expected and `recipient` the address expected (`person:<id>` or
/// `role:<name>`): both are compared before anything is opened (A221).
///
/// ⛔ `sender` comes from the meeting or the agreement, never from the envelope itself: read there, it proves nothing.
#[wasm_bindgen]
pub fn open(
    wire: &str,
    recipient_secret: &mut [u8],
    sender: &[u8],
    recipient: &str,
    now: u64,
) -> Result<Vec<u8>, JsError> {
    let secret = take32(recipient_secret, "recipient secret")?;
    let sender: [u8; 32] = sender.try_into().map_err(|_| refused("sender: 32 bytes"))?;
    Envelope::from_wire(wire)
        .map_err(refused)?
        .open(
            &secret,
            &sender,
            &recipient_of(recipient)?,
            Timestamp::from_raw(now),
        )
        .map_err(refused)
}

/// The Ed25519 public key of a signing seed, zeroed in the page's array once used: the page gives a copy (A221).
#[wasm_bindgen]
pub fn signing_public(seed: &mut [u8]) -> Result<Vec<u8>, JsError> {
    let seed = take32(seed, "signing seed")?;
    Ok(SigningKey::from_bytes(&seed)
        .verifying_key()
        .to_bytes()
        .to_vec())
}

/// The X25519 public key of an exchange secret, zeroed in the page's array once used: the page gives a copy (A221).
#[wasm_bindgen]
pub fn exchange_public(secret: &mut [u8]) -> Result<Vec<u8>, JsError> {
    let secret = take32(secret, "exchange secret")?;
    Ok(ad_hoc_ab_ante_envelope::exchange_public(*secret).to_vec())
}

/// Whether an envelope's signature holds — what a relay checks, without opening anything.
#[wasm_bindgen]
pub fn verify(wire: &str) -> Result<(), JsError> {
    Envelope::from_wire(wire)
        .map_err(refused)?
        .verify()
        .map_err(refused)
}
