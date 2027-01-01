//! The native app's signing surface (A217): the browser target's [`Signer`], and that surface only — `new`, `sign`,
//! `verify`, `close`. A JavaScript engine without WebCrypto (Hermes, in React Native) signs through it, or does not
//! sign.
//!
//! ⛳ **A secret goes in, signatures and verdicts come out — never the bytes of the secret.** It enters once, as the
//! attachment's text (`whsec_…`, 24 to 64 bytes decoded — A215), lives in this process's memory and nowhere else,
//! and is zeroed on `close` and on release. No getter, no `Debug`, no `Display`: nothing here can write it. A refusal
//! names what stopped, never a byte it stopped on.
//!
//! What the zeroing does not cover is said in A217: the text the app's JavaScript handed over stays in the engine's
//! memory until it is collected; the zeroing holds for this object's copy only. Nor does it cover the copies made
//! inside the libraries the crate calls: the base64 decoder's working memory, and the HMAC state (its padded keys)
//! built for each `sign` and `verify` and released without being zeroed.

use ad_hoc_ab_ante_http::{secret_from_text, HttpRefusal, TOLERANCE_S};
use std::sync::Mutex;
use zeroize::Zeroize;

/// What a [`Signer`] refuses, by name — never with a byte of the secret.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Error)]
pub enum SignerError {
    /// The secret's text, or a signature's header or timestamp, is not of the binding's shape (`what` names which).
    Malformed {
        /// What was malformed: `secret`, `timestamp`, `signature`.
        what: String,
    },
    /// No `v1,` signature of the header matches the body.
    Unsigned,
    /// The timestamp is outside the binding's tolerance of `now`.
    Stale,
    /// The signer was closed with its session: every call after `close` is refused.
    Closed,
}

impl std::fmt::Display for SignerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Malformed { what } => write!(f, "malformed: {what}"),
            Self::Unsigned => f.write_str("no signature matches"),
            Self::Stale => f.write_str("the timestamp is outside the tolerance"),
            Self::Closed => f.write_str("the signer was closed with its session"),
        }
    }
}

impl std::error::Error for SignerError {}

/// The crate's refusal, by its name alone: [`HttpRefusal`] carries static names, never data.
fn refused(r: HttpRefusal) -> SignerError {
    match r {
        HttpRefusal::Malformed(what) => SignerError::Malformed { what: what.into() },
        HttpRefusal::Unsigned => SignerError::Unsigned,
        HttpRefusal::Stale => SignerError::Stale,
        // A refusal this signer cannot meet carries a fixed name, never what a future variant might hold.
        _ => SignerError::Malformed {
            what: "refusal".into(),
        },
    }
}

/// One attachment's secret, for the length of a session (A213, A217). It enters once and never comes out.
///
/// ⚠️ No `Debug`, no `Display`, no getter — on purpose: a trace of this object could only be a trace of its secret.
#[derive(uniffi::Object)]
pub struct Signer {
    /// The secret's bytes; `None` once closed. Behind a lock because a UniFFI object is shared (`Arc`).
    secret: Mutex<Option<Vec<u8>>>,
}

impl Signer {
    /// Runs `f` on the secret, or refuses by name once closed. A poisoned lock still yields its value: a panic
    /// elsewhere must not keep the secret from being zeroed.
    fn with_secret<T>(
        &self,
        f: impl FnOnce(&[u8]) -> Result<T, SignerError>,
    ) -> Result<T, SignerError> {
        let guard = self.secret.lock().unwrap_or_else(|p| p.into_inner());
        match guard.as_deref() {
            Some(secret) => f(secret),
            None => Err(SignerError::Closed),
        }
    }
}

#[uniffi::export]
impl Signer {
    /// Takes the attachment's secret text. The app keeps no reference to the text once it is handed over, and never
    /// logs it (A217).
    #[uniffi::constructor]
    pub fn new(secret_text: String) -> Result<Self, SignerError> {
        let mut text = secret_text;
        let secret = secret_from_text(&text).map_err(refused);
        // This copy of the text is ours: zeroed before it is released. The JavaScript string is not (A217).
        text.zeroize();
        Ok(Self {
            secret: Mutex::new(Some(secret?)),
        })
    }

    /// The `webhook-signature` of a body, as the crate signs it: `v1,<base64>`.
    pub fn sign(&self, id: String, timestamp: u64, body: String) -> Result<String, SignerError> {
        self.with_secret(|s| ad_hoc_ab_ante_http::sign(s, &id, timestamp, &body).map_err(refused))
    }

    /// Verifies a body as received — the timestamp within the binding's tolerance of `now`, one `v1,` signature of
    /// the header matching **in constant time** (the crate's own comparison).
    pub fn verify(
        &self,
        id: String,
        timestamp: String,
        signatures: String,
        body: String,
        now: u64,
    ) -> Result<(), SignerError> {
        self.with_secret(|s| {
            ad_hoc_ab_ante_http::verify(s, &id, &timestamp, &signatures, &body, now, TOLERANCE_S)
                .map_err(refused)
        })
    }

    /// The session ends: the secret is zeroed now, and every later call is refused as [`SignerError::Closed`].
    /// Closing again changes nothing.
    pub fn close(&self) {
        let mut guard = self.secret.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(mut secret) = guard.take() {
            secret.zeroize();
        }
    }
}

impl Drop for Signer {
    fn drop(&mut self) {
        let slot = self.secret.get_mut().unwrap_or_else(|p| p.into_inner());
        if let Some(secret) = slot.as_mut() {
            secret.zeroize();
        }
    }
}
