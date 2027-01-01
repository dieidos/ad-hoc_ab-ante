//! A217 — the native app's `Signer`, held by the same vectors as the browser target's
//! (`conformity/http-vectors.txt`: `sig.*`, `refuse.secret_*`).

use ad_hoc_ab_ante_ffi::{Signer, SignerError};

const HTTP: &str = include_str!("../../../conformity/http-vectors.txt");

fn h(key: &str) -> String {
    HTTP.lines()
        .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
        .unwrap_or_else(|| panic!("`{key}` is missing"))
        .trim_end()
        .to_string()
}

#[test]
fn the_signer_signs_the_standard_s_example_byte_for_byte_and_ends_with_its_session() {
    let ts: u64 = h("sig.timestamp").parse().unwrap();
    let signer = Signer::new(h("sig.secret")).unwrap();
    let signature = signer.sign(h("sig.id"), ts, h("sig.body")).unwrap();
    assert_eq!(
        signature,
        h("sig.signature"),
        "the sig.* vector, byte for byte"
    );
    assert_eq!(
        signer.verify(
            h("sig.id"),
            h("sig.timestamp"),
            signature.clone(),
            h("sig.body"),
            ts
        ),
        Ok(())
    );
    assert_eq!(
        signer.verify(
            h("sig.id"),
            h("sig.timestamp"),
            signature.clone(),
            "{}".into(),
            ts
        ),
        Err(SignerError::Unsigned)
    );
    assert_eq!(
        signer.verify(
            h("sig.id"),
            h("sig.timestamp"),
            signature.clone(),
            h("sig.body"),
            ts + 301
        ),
        Err(SignerError::Stale)
    );
    signer.close();
    assert_eq!(
        signer.sign(h("sig.id"), ts, h("sig.body")),
        Err(SignerError::Closed),
        "closed with its session, refused by name"
    );
    assert_eq!(
        signer.verify(
            h("sig.id"),
            h("sig.timestamp"),
            signature,
            h("sig.body"),
            ts
        ),
        Err(SignerError::Closed)
    );
    // Closing again changes nothing.
    signer.close();
    assert_eq!(
        signer.sign(h("sig.id"), ts, h("sig.body")),
        Err(SignerError::Closed)
    );
}

#[test]
fn the_signer_refuses_a_secret_outside_the_standard_s_range_without_a_byte_of_it() {
    // A215 — 24 to 64 bytes decoded.
    for key in ["refuse.secret_short", "refuse.secret_long"] {
        let text = h(key);
        let refusal = Signer::new(text.clone()).err().expect(key);
        assert_eq!(
            refusal,
            SignerError::Malformed {
                what: "secret".into()
            },
            "{key}"
        );
        // The refusal names what stopped, never the text it stopped on.
        let said = format!("{refusal} {refusal:?}");
        assert!(!said.contains(text.trim_start_matches("whsec_")), "{key}");
    }
    assert_eq!(
        Signer::new("not a secret".into()).err(),
        Some(SignerError::Malformed {
            what: "secret".into()
        })
    );
}
