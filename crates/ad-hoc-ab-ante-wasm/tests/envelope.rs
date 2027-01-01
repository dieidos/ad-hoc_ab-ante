//! A213 — the browser target's signing surface, held by the same vectors as every other target
//! (`conformity/http-vectors.txt`, `conformity/envelope-vectors.txt`).
//! Run with: `wasm-pack test --node crates/ad-hoc-ab-ante-wasm`

use ad_hoc_ab_ante_wasm::envelope::{exchange_public, open, seal, signing_public, verify, Signer};
use wasm_bindgen_test::*;

const ENVELOPE: &str = include_str!("../../../conformity/envelope-vectors.txt");
const HTTP: &str = include_str!("../../../conformity/http-vectors.txt");

fn field(file: &'static str, key: &str) -> &'static str {
    file.lines()
        .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
        .unwrap_or_else(|| panic!("`{key}` is missing"))
        .trim_end()
}

fn e(key: &str) -> &'static str {
    field(ENVELOPE, key)
}

fn h(key: &str) -> &'static str {
    field(HTTP, key)
}

fn bytes(key: &str) -> Vec<u8> {
    let x = e(key);
    (0..x.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&x[i..i + 2], 16).unwrap())
        .collect()
}

fn recipient_public() -> Vec<u8> {
    let secret: [u8; 32] = bytes("envelope.recipient_secret").try_into().unwrap();
    x25519_dalek::PublicKey::from(&x25519_dalek::StaticSecret::from(secret))
        .to_bytes()
        .to_vec()
}

#[wasm_bindgen_test]
fn the_signer_signs_the_standard_s_example_byte_for_byte_and_ends_with_its_session() {
    let ts: u64 = h("sig.timestamp").parse().unwrap();
    let mut signer = Signer::new(h("sig.secret")).unwrap();
    let signature = signer.sign(h("sig.id"), ts, h("sig.body")).unwrap();
    assert_eq!(
        signature,
        h("sig.signature"),
        "the sig.* vector, byte for byte"
    );
    assert!(signer
        .verify(
            h("sig.id"),
            h("sig.timestamp"),
            &signature,
            h("sig.body"),
            ts
        )
        .is_ok());
    assert!(signer
        .verify(h("sig.id"), h("sig.timestamp"), &signature, "{}", ts)
        .is_err());
    signer.close();
    assert!(
        signer.sign(h("sig.id"), ts, h("sig.body")).is_err(),
        "closed with its session"
    );
    assert!(signer
        .verify(
            h("sig.id"),
            h("sig.timestamp"),
            &signature,
            h("sig.body"),
            ts
        )
        .is_err());
}

#[wasm_bindgen_test]
fn the_signer_refuses_a_secret_outside_the_standard_s_range() {
    // A215 — 24 to 64 bytes decoded.
    assert!(Signer::new(h("refuse.secret_short")).is_err());
    assert!(Signer::new(h("refuse.secret_long")).is_err());
}

#[wasm_bindgen_test]
fn the_browser_seals_the_vector_byte_for_byte_and_zeroes_the_keys_it_was_given() {
    let mut seed = bytes("envelope.sender_secret");
    let mut ephemeral = bytes("envelope.ephemeral_secret");
    let wire = seal(
        e("envelope.matter").as_bytes(),
        e("envelope.recipient"),
        e("envelope.deadline").parse().unwrap(),
        e("envelope.lapse"),
        &recipient_public(),
        &mut seed,
        &mut ephemeral,
        &bytes("envelope.nonce"),
    )
    .unwrap();
    assert!(seed.iter().all(|b| *b == 0), "the seed is zeroed once used");
    assert!(
        ephemeral.iter().all(|b| *b == 0),
        "the ephemeral secret is zeroed once used"
    );
    assert_eq!(
        wire,
        e("envelope.wire"),
        "the same bytes as every other target"
    );
    assert!(verify(&wire).is_ok());
}

#[wasm_bindgen_test]
fn the_browser_opens_before_the_deadline_refuses_after_and_zeroes_the_key() {
    let deadline: u64 = e("envelope.deadline").parse().unwrap();
    let mut secret = bytes("envelope.recipient_secret");
    let matter = open(
        e("envelope.wire"),
        &mut secret,
        &sender(),
        e("envelope.recipient"),
        deadline - 1,
    )
    .unwrap();
    assert_eq!(matter, e("envelope.matter").as_bytes());
    assert!(
        secret.iter().all(|b| *b == 0),
        "the key is zeroed once used"
    );
    let mut again = bytes("envelope.recipient_secret");
    assert!(
        open(
            e("envelope.wire"),
            &mut again,
            &sender(),
            e("envelope.recipient"),
            deadline + 1
        )
        .is_err(),
        "a fallen expiry"
    );
    let forged = e("envelope.wire").replace("\"signature\":\"8a", "\"signature\":\"8b");
    assert!(verify(&forged).is_err());
}

/// The sender's public key, derived from its seed as a page would learn it at the meeting.
fn sender() -> Vec<u8> {
    signing_public(&mut bytes("envelope.sender_secret")).unwrap()
}

#[wasm_bindgen_test]
fn a221_a_stranger_and_a_wrong_address_are_refused_and_the_key_is_zeroed_all_the_same() {
    let before: u64 = e("envelope.deadline").parse::<u64>().unwrap() - 1;
    let mut other = sender();
    other[0] ^= 1;
    for (from, to) in [
        (other, e("envelope.recipient")),
        (sender(), "role:somebody-else"),
        (vec![0u8; 3], e("envelope.recipient")),
        (sender(), "nobody"),
    ] {
        let mut secret = bytes("envelope.recipient_secret");
        assert!(open(e("envelope.wire"), &mut secret, &from, to, before).is_err());
        assert!(secret.iter().all(|b| *b == 0), "zeroed on a refusal too");
    }
}

#[wasm_bindgen_test]
fn a221_sealing_zeroes_both_arrays_whatever_it_refuses() {
    for (seed_len, to, name) in [
        (31, recipient_public(), "role:guest"),
        (32, vec![0u8; 32], "role:guest"),
        (32, vec![1u8; 3], "role:guest"),
        (32, recipient_public(), "nobody"),
    ] {
        let (mut seed, mut ephemeral) = (vec![7u8; seed_len], vec![3u8; 32]);
        assert!(seal(
            b"m",
            name,
            1,
            "remind",
            &to,
            &mut seed,
            &mut ephemeral,
            &[5u8; 24]
        )
        .is_err());
        assert!(seed.iter().chain(&ephemeral).all(|b| *b == 0));
    }
}

#[wasm_bindgen_test]
fn a221_a_public_key_is_derived_and_its_secret_zeroed() {
    let mut secret = bytes("envelope.recipient_secret");
    assert_eq!(exchange_public(&mut secret).unwrap(), recipient_public());
    assert!(secret.iter().all(|b| *b == 0));
    let mut seed = bytes("envelope.sender_secret");
    signing_public(&mut seed).unwrap();
    assert!(seed.iter().all(|b| *b == 0));
    assert!(exchange_public(&mut [1u8; 31]).is_err());
}
