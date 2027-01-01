//! Both sides of a link in one program: `cargo run -p ad-hoc-ab-ante-link --example link`.
//!
//! The road here is two queues. Yours is a WebSocket, a file, a chat: anything that carries text, in order.

use std::error::Error;
use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;

use ad_hoc_ab_ante_link::{connect, json, listen, terms, Given, Offer, Value};

/// Here nobody is asked. In your application, a person compares the six digits by voice, and says whether they are the same.
fn compare(digits: &str) -> bool {
    println!("   do they read {digits}?");
    true
}

fn sum(numbers: Value) -> Value {
    let numbers = numbers.as_array().into_iter().flatten();
    json!(numbers.filter_map(Value::as_i64).sum::<i64>())
}

fn main() -> Result<(), Box<dyn Error>> {
    let (to_guest, at_guest) = channel::<String>();
    let (to_host, at_host) = channel::<String>();

    // One side. It opens one function to the other.
    let send = move |text: &str| drop(to_guest.send(text.to_string()));
    let a = listen(
        Offer::on(["chat", "sum"]),
        Given::new(send).confirm(compare),
    )?;
    a.subscribe("sum", sum, true)?;
    a.subscribe("chat", |said| println!("   a hears {said}"), false)?;
    let invite = a.invite().ok_or("no invitation")?;

    // The other side, elsewhere. It reads the whole of what it is about to say yes to.
    for sentence in terms(invite, &[])?.says {
        println!("   {sentence}");
    }
    let send = move |text: &str| drop(to_host.send(text.to_string()));
    let b = connect(invite, Given::new(send).confirm(compare))?;

    // Each side receives what comes from the road, in its own thread.
    let (host, guest) = (a.clone(), b.clone());
    thread::spawn(move || at_host.iter().for_each(|text| host.receive(&text)));
    thread::spawn(move || at_guest.iter().for_each(|text| guest.receive(&text)));

    b.publish("chat", "hello")?;
    let answer = b
        .call("sum", json!([1, 2, 3]))?
        .wait(Duration::from_secs(30))?;
    println!("   1 + 2 + 3 = {answer}");
    assert_eq!(answer, 6);
    b.close();
    Ok(())
}
