//! The chain of digests.
//!
//! Every entry carries the digest of the previous one. A removal, a reordering or a tampering are
//! detected on replay.
//!
//! **What it is for, and what it is not for.** It proves to nobody that you are honest: the journal
//! does not circulate, nobody else holds a copy. It exists so that *you* notice that a page went
//! missing, or that the machine stopped in the middle of a word. It is a protection against
//! **accidents**, not against liars — and that is what sets it apart from a blockchain, which
//! borrows the same mechanism for the opposite reason.

use crate::error::{Cause, Refusal};
use sha2::{Digest as _, Sha256};

/// An entry's digest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Digest([u8; 32]);

impl Digest {
    /// The root digest, the one the first entry of a journal carries.
    pub const ROOT: Digest = Digest([0u8; 32]);

    /// The bytes of the digest.
    pub const fn bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// Rebuilds a digest from the bytes a consumer **reread**.
    ///
    /// `Journal::restore` receives what the consumer reread — and until now, only a consumer
    /// inside this workspace could hand it back whole: the digest had no public way in. The
    /// mobile application (the ffi crate's named consumer) persists its bag as bytes, and its
    /// reread was inexpressible. **This constructor is for the reread, never for the write**: a
    /// NEW entry's digest is derived, and only the journal derives it.
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// Yields the digest in hexadecimal, for messages and traces.
    pub fn hex(&self) -> String {
        self.0.iter().map(|o| format!("{o:02x}")).collect()
    }
}

/// Computes an entry's digest from its canonicalised fields.
///
/// Canonicalisation is explicit and length-prefixed: two different entries cannot produce the same
/// byte sequence by one field sliding into another.
///
/// **The eight parameters are the property one wants to see.** Grouping them into a struct would
/// hide precisely what is meant to be legible: *everything that enters the digest, and nothing
/// else.* A field added without being absorbed would be an undetectable tampering.
#[allow(clippy::too_many_arguments)]
pub(crate) fn digest_of<P: AsChainBytes>(
    space: &str,
    rank: u64,
    prev: &Digest,
    author: &str,
    confirmed_by: Option<&str>,
    provenance: u8,
    seed: u64,
    payload: &P,
) -> Digest {
    let mut h = Sha256::new();
    h.update(b"ab-ante/v1\n");
    absorb(&mut h, space.as_bytes());
    h.update(rank.to_be_bytes());
    h.update(prev.0);
    absorb(&mut h, author.as_bytes());
    match confirmed_by {
        Some(c) => {
            h.update([1u8]);
            absorb(&mut h, c.as_bytes());
        }
        None => h.update([0u8]),
    }
    h.update([provenance]);
    h.update(seed.to_be_bytes());
    absorb(&mut h, payload.chain_bytes().as_ref());
    Digest(h.finalize().into())
}

/// Absorbs a variable-length field, prefixed by its length.
///
/// Without the prefix, `("ab", "c")` and `("a", "bc")` would have the same digest.
fn absorb(h: &mut Sha256, bytes: &[u8]) {
    h.update((bytes.len() as u64).to_be_bytes());
    h.update(bytes);
}

/// What a payload must be able to give in order to enter the chain.
///
/// The core does not know how to serialise `P` — it is the consumer's job to say which bytes
/// **identify** its payload. Two equal payloads must yield the same bytes, or replay would not be
/// reproducible.
pub trait AsChainBytes {
    /// The bytes that identify this payload.
    fn chain_bytes(&self) -> impl AsRef<[u8]>;
}

impl AsChainBytes for String {
    fn chain_bytes(&self) -> impl AsRef<[u8]> {
        self.as_bytes()
    }
}

impl AsChainBytes for &str {
    fn chain_bytes(&self) -> impl AsRef<[u8]> {
        self.as_bytes()
    }
}

impl AsChainBytes for Vec<u8> {
    fn chain_bytes(&self) -> impl AsRef<[u8]> {
        self.as_slice()
    }
}

/// Checks that a sequence of entries holds together, and **returns the head it leads to**.
///
/// ⚠️ **A chain cannot see its own end** (A221). An entry removed after the last one kept, or a whole journal written
/// again, leaves a chain that holds. The returned head is what settles it: compare it with a head kept elsewhere —
/// beside the store, or given to somebody. With none to compare, the answer is *consistent as far as it goes*, never
/// *intact*.
///
/// Every identifier is derived again, the first and the last included. On a break, the refusal names the rank where
/// it is observed. An `undo` **never triggers** this detection, since
/// it adds a compensation instead of removing an entry.
pub fn verify_chain<P: AsChainBytes>(
    space: &str,
    entries: &[crate::entry::Entry<P>],
) -> Result<Digest, Refusal>
where
    crate::entry::Body<P>: AsChainBytes,
{
    let mut expected = Digest::ROOT;
    for (i, e) in entries.iter().enumerate() {
        if e.prev_digest != expected {
            return Err(Refusal::new(
                "verify_chain",
                Cause::BrokenChain { rank: e.rank.0 },
            ));
        }
        if e.rank.0 != i as u64 {
            return Err(Refusal::new(
                "verify_chain",
                Cause::BrokenChain { rank: e.rank.0 },
            ));
        }
        expected = digest_of(
            space,
            e.rank.0,
            &e.prev_digest,
            &e.author.0,
            e.confirmed_by.as_ref().map(|a| a.0.as_str()),
            e.provenance as u8,
            e.seed.0,
            &e.body,
        );
        if e.id.0 != expected.0[..16] {
            return Err(Refusal::new(
                "verify_chain",
                Cause::BrokenChain { rank: e.rank.0 },
            ));
        }
    }
    Ok(expected)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_length_prefix_prevents_sliding() {
        let a = digest_of("s", 0, &Digest::ROOT, "ab", None, 0, 0, &"c".to_string());
        let b = digest_of("s", 0, &Digest::ROOT, "a", None, 0, 0, &"bc".to_string());
        assert_ne!(a, b, "two different splits must not coincide");
    }

    #[test]
    fn the_same_entry_yields_the_same_digest() {
        let a = digest_of("s", 3, &Digest::ROOT, "moi", None, 1, 7, &"x".to_string());
        let b = digest_of("s", 3, &Digest::ROOT, "moi", None, 1, 7, &"x".to_string());
        assert_eq!(a, b);
    }

    #[test]
    fn a_reread_digest_is_the_digest() {
        // The reread constructor exists for the consumer's `restore`; what it rebuilds, the
        // chain must recognise as itself.
        let d = digest_of("s", 3, &Digest::ROOT, "moi", None, 1, 7, &"x".to_string());
        let reread = Digest::from_bytes(*d.bytes());
        assert_eq!(reread, d);
        assert_eq!(reread.hex(), d.hex());
        assert_eq!(Digest::from_bytes(*Digest::ROOT.bytes()), Digest::ROOT);
    }

    #[test]
    fn changing_one_field_changes_the_digest() {
        let base = digest_of("s", 3, &Digest::ROOT, "moi", None, 1, 7, &"x".to_string());
        assert_ne!(
            base,
            digest_of("t", 3, &Digest::ROOT, "moi", None, 1, 7, &"x".to_string())
        );
        assert_ne!(
            base,
            digest_of("s", 4, &Digest::ROOT, "moi", None, 1, 7, &"x".to_string())
        );
        assert_ne!(
            base,
            digest_of("s", 3, &Digest::ROOT, "toi", None, 1, 7, &"x".to_string())
        );
        assert_ne!(
            base,
            digest_of("s", 3, &Digest::ROOT, "moi", None, 2, 7, &"x".to_string())
        );
        assert_ne!(
            base,
            digest_of("s", 3, &Digest::ROOT, "moi", None, 1, 8, &"x".to_string())
        );
        assert_ne!(
            base,
            digest_of("s", 3, &Digest::ROOT, "moi", None, 1, 7, &"y".to_string())
        );
    }

    #[test]
    fn the_hexadecimal_is_sixty_four_characters() {
        assert_eq!(Digest::ROOT.hex().len(), 64);
    }
}
