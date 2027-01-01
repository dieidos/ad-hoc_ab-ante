//! The browser target.
//!
//! It adds nothing to the protocol: it exposes what the core already holds, and serves above all to
//! **replay the golden case** where the language's clock does not exist.
//!
//! *The golden case holds on every target, or it does not hold.*

#![forbid(unsafe_code)]
#![deny(missing_docs)]

// Linked for its allocator alone: every byte given back is zeroed first.
use ad_hoc_ab_ante_wiped as _;

use ad_hoc_ab_ante_core::{Actor, Authority, Journal, Provenance, Resolution, Seed, Space};

/// The demonstration of `examples/browser-demo/`: the whole protocol in two times four clicks (A198).
pub mod demo;
/// The envelope in the browser (A213): `seal`, `open`, `verify`, and keys zeroed with their session.
pub mod envelope;
pub mod zone;
use wasm_bindgen::prelude::*;

/// The golden case author, browser side — **the same value as on the other targets** (A87).
///
/// ⚠️ See `ad-hoc-ab-ante-ffi` for the motive: a divergence would change the digests, and
/// `golden-case.txt` compares them.
pub const GOLDEN_CASE_AUTHOR: &str = "golden";

/// Replays a trajectory and yields its entry identifiers, comma-separated.
///
/// Two calls with the same words and the same seeds must yield exactly the same string — here as on
/// any other target.
#[wasm_bindgen]
pub fn trajectory(space: &str, words: Vec<String>, seed: u64) -> String {
    let mut j: Journal<String> = Journal::new(Space::parse(space));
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
    j.entries()
        .iter()
        .map(|e| e.id.hex())
        .collect::<Vec<_>>()
        .join(",")
}
