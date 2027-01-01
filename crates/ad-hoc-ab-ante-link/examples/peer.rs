//! One side in its own process, a JSON line for each text: the Rust half of `packages/link/python/tests/test_three_languages.py`.

use std::io::{stdin, BufRead};
use std::time::Duration;

use ad_hoc_ab_ante_link::{
    connect, json, listen, long, short, terms, Failure, Given, Link, Offer, Refused, Side, Stays,
    Used, UsedFolder, Value,
};

fn tell(what: Value) {
    println!("{what}");
}

fn refused(e: &Refused) {
    let mut said = json!({ "refused": e.reason() });
    if let Some(over) = e.over() {
        said["over"] = json!(over);
    }
    tell(said);
}

fn double(list: Value) -> Value {
    let numbers = list.as_array().into_iter().flatten();
    numbers.filter_map(Value::as_i64).map(|n| n * 2).collect()
}

/// Asks, and tells the answer from a thread of its own: it comes by the one that reads.
fn ask(link: &Link, topic: &str, data: Value, longest: u64, name: &'static str) {
    match link.call(topic, data) {
        Err(e) => refused(&e),
        Ok(answer) => {
            std::thread::spawn(move || match answer.wait(Duration::from_millis(longest)) {
                Ok(said) => tell(json!({ name: said })),
                Err(e) => refused(&e),
            });
        }
    }
}

fn given() -> Given {
    Given::new(|text| tell(json!({ "text": text })))
        .on_code(|_, code| tell(json!({ "code": code })))
        .on_close(|_, why| tell(json!({ "closed": true, "ended": why.to_string() })))
        .on_error(|_, e| {
            if let Some(e) = e.downcast_ref::<Refused>() {
                tell(json!({ "error": e.reason() }));
            }
        })
        .on_open(|link| {
            tell(json!({ "open": true }));
            if link.topics().iter().any(|t| t == "sum") {
                ask(link, "sum", json!([1, 2, 3]), 20_000, "sum");
            }
        })
}

fn own(link: &Link) {
    for topic in link.topics() {
        let done = match topic.as_str() {
            "sum" => link.subscribe(topic, double, true),
            "echo" => link.subscribe(topic, |data| data, true),
            "fails" => {
                let fails = |_| Err::<Value, Failure>("my own reason".into());
                link.subscribe(topic, fails, true)
            }
            "heard" => link.subscribe(topic, |data| tell(json!({ "heard": data })), false),
            _ => continue,
        };
        if let Err(e) = done {
            refused(&e);
        }
    }
}

fn texts(list: &Value) -> Vec<String> {
    let all = list.as_array().into_iter().flatten();
    all.filter_map(Value::as_str).map(str::to_string).collect()
}

fn offer(topics: &Value, options: &Value) -> Offer {
    let line = |k: &Value| Stays {
        what: k["what"].as_str().unwrap_or_default().to_string(),
        by: if k["by"] == "host" {
            Side::Host
        } else {
            Side::Guest
        },
        usage: k["use"].as_str().unwrap_or_default().to_string(),
        until: k["until"].as_u64(),
    };
    let keeps = options["keeps"].as_array().into_iter().flatten();
    let offer = Offer::on(texts(topics))
        .from_host(texts(&options["from_host"]))
        .from_guest(texts(&options["from_guest"]))
        .keeps(keeps.map(line))
        .people(options["people"] == true)
        .reversible(options["reversible"] == true);
    match options["enter"].as_u64() {
        Some(seconds) => offer.enter(seconds),
        None => offer,
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut link: Option<Link> = None;
    for line in stdin().lock().lines() {
        let order: Value = serde_json::from_str(&line?)?;
        let invited = |side: &Link| -> Result<(), Refused> {
            let invite = side.invite().unwrap_or_default();
            let (short, says) = (short(invite, "the way")?, terms(invite, &[])?.says);
            tell(json!({ "invite": invite, "short": short, "says": says }));
            Ok(())
        };
        let whole = match (order["invite"].as_str(), order["short"].as_str()) {
            (Some(invite), _) => Some(invite.to_string()),
            (_, Some(text)) => Some(long(text)?.0),
            _ => None,
        };
        if order["listen"].is_array() {
            let options = &order["options"];
            let given = given().person(options["person"] == true);
            let side = listen(offer(&order["listen"], options), given)?;
            invited(&side)?;
            own(&side);
            link = Some(side);
        } else if let Some(invite) = whole {
            tell(json!({ "says": terms(&invite, &[])?.says }));
            let side = connect(&invite, given().person(order["person"] == true))?;
            own(&side);
            link = Some(side);
        }
        if let Some([folder, line, until]) = order["used"].as_array().map(Vec::as_slice) {
            let (folder, line) = (folder.as_str().unwrap_or(""), line.as_str().unwrap_or(""));
            let added = UsedFolder::new(folder)?.add(line, until.as_u64().unwrap_or(0));
            tell(json!({ "added": added.map_err(|e| e.to_string())? }));
        }
        let Some(now) = &link else { continue };
        if let Some(text) = order["text"].as_str() {
            now.receive(text);
        }
        if order["yes"] == true {
            now.confirm(true)?;
        }
        if order["back"] == true {
            now.back();
        }
        if order["close"] == true {
            now.close();
        }
        if let Some([topic, data]) = order["publish"].as_array().map(Vec::as_slice) {
            if let Err(e) = now.publish(topic.as_str().unwrap_or_default(), data.clone()) {
                refused(&e);
            }
        }
        if let Some([topic, data, longest]) = order["call"].as_array().map(Vec::as_slice) {
            let longest = longest.as_u64().unwrap_or_default();
            ask(
                now,
                topic.as_str().unwrap_or_default(),
                data.clone(),
                longest,
                "answer",
            );
        }
        if order["again"] == true {
            let next = now.reversible(|offer, given| (offer, given))?;
            invited(&next)?;
            link = Some(next);
        }
    }
    Ok(())
}
