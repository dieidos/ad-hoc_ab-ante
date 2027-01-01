//! The demonstration's eight clicks, played end to end by the crate (A198): what the page shows is what the protocol
//! did — every crossing signed and verified, the expiry's suite without a click, the decision never addressed, both
//! versions side by side, the withdrawal one entry more.

use ad_hoc_ab_ante_wasm::demo::Demo;
use serde_json::Value;

fn read(s: String) -> Value {
    serde_json::from_str(&s).expect("a click answers JSON")
}

fn kinds(v: &Value) -> Vec<String> {
    v["wire"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w["kind"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn the_eight_clicks_play_the_whole_protocol() {
    let mut d = Demo::new(7);
    let t = 1_700_000_000;

    let c1 = read(d.write("The deadline is Friday"));
    assert_eq!(
        (c1["half"].as_str(), kinds(&c1).len()),
        (Some("ad_hoc"), 0),
        "writing sends nothing"
    );

    let c2 = read(d.publish(t));
    assert_eq!(kinds(&c2), ["statement"]);
    assert_eq!(c2["wire"][0]["verified"], true);

    let c3 = read(d.look(t));
    assert_eq!(kinds(&c3), ["notice"]);

    let c4 = read(d.ask(t));
    assert_eq!(kinds(&c4), ["solicitation"]);
    assert!(c4["wire"][0]["body"]
        .as_str()
        .unwrap()
        .contains(r#""expected":["yes","no"]"#));

    let early = read(d.lapse(t + 30));
    assert_eq!(early["lapsed"], false);
    let suite = read(d.lapse(t + 61));
    assert_eq!(
        suite["lapsed"], true,
        "without an answer, a new solicitation follows"
    );
    assert!(suite["wire"][0]["body"]
        .as_str()
        .unwrap()
        .contains(r#""follows":"s-1""#));

    let c5 = read(d.reply(t + 62));
    assert_eq!(
        (kinds(&c5), c5["expected_checked"].clone()),
        (vec!["reply".to_string()], Value::Bool(true))
    );

    let c6 = read(d.decide("The deadline is Monday", t + 63));
    assert_eq!(kinds(&c6), ["statement", "notice"]);
    assert!(c6["refused"].as_str().unwrap().contains("A54"));

    let c7 = read(d.see_both());
    let pairs = c7["side_by_side"].as_array().unwrap();
    assert!(pairs
        .iter()
        .any(|p| p["mine"] == "The deadline is Friday" && p["theirs"] == "The deadline is Monday"));

    let c8 = read(d.withdraw(t + 64));
    assert_eq!(c8["entries"], 2, "undoing adds an entry");
}

#[test]
fn the_demonstration_s_question_has_a_closed_list_of_answers() {
    use ad_hoc_ab_ante_core::Enumerable;
    use ad_hoc_ab_ante_wasm::demo::YesNo;

    assert_eq!(YesNo::all(), &[YesNo::Yes, YesNo::No]);
}

#[test]
fn one_cannot_ask_without_having_looked() {
    let mut d = Demo::new(7);
    let refused = read(d.ask(1));
    assert!(refused["refused"].as_str().unwrap().contains("A54"));
}
