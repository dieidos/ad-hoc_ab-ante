//! The module without JavaScript, from outside: what it holds at once, and what a refusal is.

use ad_hoc_ab_ante_abi::{envelope, JsError, Objects, HELD_MAX};

const SIGNER: &str = r#"{"do":"Signer","with":["whsec_QUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFB"]}"#;

#[test]
fn it_holds_so_many_objects_and_a_place_given_back_serves_again() {
    let mut objects = Objects::default();
    for n in 1..=HELD_MAX {
        assert_eq!(objects.call(SIGNER), format!(r#"{{"ok":{n}}}"#));
    }
    assert!(objects.call(SIGNER).contains("too many objects"));
    assert_eq!(
        objects.call(r#"{"do":"drop","on":7,"with":[]}"#),
        r#"{"ok":null}"#
    );
    // A new number: the one given back never names another object.
    let next = format!(r#"{{"ok":{}}}"#, HELD_MAX + 1);
    assert_eq!(objects.call(SIGNER), next);
    assert!(objects
        .call(r#"{"do":"Signer.close","on":7,"with":[]}"#)
        .contains("refused"));
}

#[test]
fn a_refusal_carries_a_name_and_the_same_on_both_roads() {
    let thrown: JsError = envelope::verify("{}").unwrap_err();
    let mut objects = Objects::default();
    let told = objects.call(r#"{"do":"verify","with":["{}"]}"#);
    let read: serde_json::Value = serde_json::from_str(&told).unwrap();
    assert_eq!(thrown, JsError::new(read["refused"].as_str().unwrap()));
}
