//! The device's side of the protocol as **one WebAssembly file that needs no JavaScript**, for the Node and Python packages.
//!
//! It adds nothing: the code is the browser module's ([`zone`], [`envelope`]), reached by one function that takes a text and
//! gives a text. `{"do":"Member.seal","on":3,"with":[…]}` gives `{"ok":…}` or `{"refused":"Closed"}`.
//!
//! - **Keys stay inside.** An object is a number; no call gives a key out, but a kept place, which is sealed.
//! - **Nothing is imported**: no clock, no disk, no network, no randomness. The caller gives the hour and the random bytes.
//! - Bytes travel in hexadecimal.

#![deny(missing_docs)]

// Linked for its allocator alone: every byte given back is zeroed first.
use ad_hoc_ab_ante_wiped as _;
use std::collections::BTreeMap;

use serde_json::{json, Value};
use zeroize::{Zeroize, Zeroizing};

/// What the browser module throws: here, a name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsError(String);

impl JsError {
    /// The refusal of this name.
    pub fn new(name: &str) -> JsError {
        JsError(name.to_string())
    }
}

/// The meeting and the agreement, from the browser module's source.
#[allow(clippy::all)]
pub mod zone {
    include!(concat!(env!("OUT_DIR"), "/zone.rs"));
}

/// The envelope and the signature of a call, from the browser module's source.
#[allow(clippy::all)]
pub mod envelope {
    include!(concat!(env!("OUT_DIR"), "/envelope.rs"));
}

use envelope::Signer;
use zone::{MeetingGuest, MeetingHost, Member, Resumed, ZoneView};

/// The most objects held at once.
pub const HELD_MAX: usize = 4_096;

enum Held {
    Host(Box<MeetingHost>),
    Guest(Box<MeetingGuest>),
    Member(Box<Member>),
    View(Box<ZoneView>),
    Resumed(Box<Resumed>),
    Signer(Box<Signer>),
}

/// The arguments of one call, each read once, in order, and none left over.
struct Args(std::vec::IntoIter<Value>);

type Said<T> = Result<T, JsError>;

fn wrong(what: &str) -> JsError {
    JsError(format!("Call({what:?})"))
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    let digit = |b: u8| (b as char).to_digit(16).filter(|_| !b.is_ascii_uppercase());
    if text.len() % 2 != 0 {
        return None;
    }
    let two = |p: &[u8]| Some((digit(p[0])? << 4 | digit(p[1])?) as u8);
    text.as_bytes().chunks(2).map(two).collect()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

impl Args {
    fn s(&mut self) -> Said<String> {
        match self.0.next() {
            Some(Value::String(s)) => Ok(s),
            _ => Err(wrong("text")),
        }
    }
    fn maybe(&mut self) -> Said<Option<String>> {
        match self.0.next() {
            Some(Value::String(s)) => Ok(Some(s)),
            Some(Value::Null) => Ok(None),
            _ => Err(wrong("text or null")),
        }
    }
    fn n(&mut self) -> Said<u64> {
        let n = self.0.next().and_then(|v| v.as_u64());
        n.ok_or(wrong("number"))
    }
    fn yes(&mut self) -> Said<bool> {
        let b = self.0.next().and_then(|v| v.as_bool());
        b.ok_or(wrong("true or false"))
    }
    /// Bytes, zeroed when they are dropped; their text is zeroed here.
    fn b(&mut self) -> Said<Zeroizing<Vec<u8>>> {
        let mut text = self.s()?;
        let bytes = unhex(&text).map(Zeroizing::new);
        text.zeroize();
        bytes.ok_or(wrong("hexadecimal"))
    }
}

/// Every object one program holds.
#[derive(Default)]
pub struct Objects {
    held: BTreeMap<u64, Held>,
    last: u64,
}

/// How many arguments each call takes. A call not written here does not exist.
const CALLS: &[(&str, usize)] = &[
    ("invitation_terms", 1),
    ("agreement_fingerprint", 1),
    ("agreement_cites", 2),
    ("connection_of", 1),
    ("seal", 8),
    ("open", 5),
    ("verify", 1),
    ("signing_public", 1),
    ("exchange_public", 1),
    ("drop", 0),
    ("MeetingGuest", 8),
    ("MeetingGuest.first", 0),
    ("MeetingGuest.receive", 4),
    ("MeetingGuest.confirm", 2),
    ("MeetingGuest.member", 0),
    ("MeetingHost", 2),
    ("MeetingHost.key", 0),
    ("MeetingHost.exchange", 0),
    ("MeetingHost.open", 4),
    ("MeetingHost.arrive", 3),
    ("MeetingHost.receive", 3),
    ("MeetingHost.confirm", 2),
    ("MeetingHost.seat", 5),
    ("MeetingHost.member", 1),
    ("Member.key", 0),
    ("Member.seal", 3),
    ("Member.open", 2),
    ("Member.hear", 2),
    ("Member.keep", 6),
    ("Member.come_back", 4),
    ("seal_to", 7),
    ("open_from", 4),
    ("renew", 4),
    ("withdraw", 3),
    ("close", 2),
    ("ask_return", 3),
    ("came_back", 3),
    ("Resumed", 4),
    ("Resumed.member", 0),
    ("Resumed.view", 0),
    ("Resumed.beside", 0),
    ("Resumed.count", 0),
    ("ZoneView", 2),
    ("ZoneView.restored", 1),
    ("ZoneView.state", 0),
    ("ZoneView.learn", 2),
    ("ZoneView.receive", 2),
    ("ZoneView.widens", 1),
    ("ZoneView.regained", 2),
    ("ZoneView.holds", 1),
    ("ZoneView.allowed", 5),
    ("Signer", 1),
    ("Signer.sign", 3),
    ("Signer.verify", 5),
    ("Signer.close", 0),
];

/// What a host still at its door, and a member, both do.
macro_rules! either {
    ($held:expr, $x:ident => $said:expr) => {
        match $held {
            Held::Host($x) => $said,
            Held::Member($x) => $said,
            _ => return Err(wrong("object")),
        }
    };
}

impl Objects {
    /// One call, one answer, both as JSON. It never panics on what it is given.
    pub fn call(&mut self, asked: &str) -> String {
        match self.said(asked) {
            Ok(v) => json!({ "ok": v }),
            Err(JsError(name)) => json!({ "refused": name }),
        }
        .to_string()
    }

    fn put(&mut self, held: Held) -> Said<Value> {
        if self.held.len() >= HELD_MAX {
            return Err(wrong("too many objects"));
        }
        self.last += 1;
        self.held.insert(self.last, held);
        Ok(json!(self.last))
    }

    fn view(&mut self, at: u64) -> Said<&mut ZoneView> {
        match self.held.get_mut(&at) {
            Some(Held::View(v)) => Ok(v),
            _ => Err(wrong("view")),
        }
    }

    fn said(&mut self, asked: &str) -> Said<Value> {
        let read: Value = serde_json::from_str(asked).map_err(|_| wrong("JSON"))?;
        let Value::Object(mut read) = read else {
            return Err(wrong("JSON"));
        };
        let (Some(Value::String(what)), Some(Value::Array(with))) =
            (read.remove("do"), read.remove("with"))
        else {
            return Err(wrong("do, with"));
        };
        let on = read.remove("on").and_then(|v| v.as_u64());
        if !read.is_empty() {
            return Err(wrong("a key too many"));
        }
        let Some((_, count)) = CALLS.iter().find(|(name, _)| *name == what) else {
            return Err(wrong("unknown"));
        };
        if with.len() != *count {
            return Err(wrong("how many arguments"));
        }
        let mut a = Args(with.into_iter());
        match on {
            None => self.free(&what, &mut a),
            Some(at) => {
                // Out of the table while it acts, so that it may act with a view that stays there.
                let mut held = self.held.remove(&at).ok_or(wrong("object"))?;
                // These three consume it. When they refuse, it is gone too, as in the browser.
                match (what.as_str(), held) {
                    ("drop", _) => return Ok(Value::Null),
                    ("MeetingGuest.member", Held::Guest(x)) => {
                        let m = x.member()?;
                        return self.put(Held::Member(Box::new(m)));
                    }
                    ("MeetingHost.member", Held::Host(x)) => {
                        let m = x.member(&a.s()?)?;
                        return self.put(Held::Member(Box::new(m)));
                    }
                    (_, back) => held = back,
                }
                let said = self.of(&what, &mut held, &mut a);
                self.held.insert(at, held);
                said
            }
        }
    }

    fn free(&mut self, what: &str, a: &mut Args) -> Said<Value> {
        Ok(match what {
            "invitation_terms" => json!(zone::invitation_terms(&a.s()?)?),
            "agreement_fingerprint" => json!(zone::agreement_fingerprint(&a.s()?)?),
            "agreement_cites" => json!(zone::agreement_cites(&a.s()?, &a.s()?)?),
            "connection_of" => json!(zone::connection_of(&a.s()?)?),
            "seal" => json!(envelope::seal(
                &a.b()?,
                &a.s()?,
                a.n()?,
                &a.s()?,
                &a.b()?,
                &mut a.b()?,
                &mut a.b()?,
                &a.b()?,
            )?),
            "open" => json!(hex(&envelope::open(
                &a.s()?,
                &mut a.b()?,
                &a.b()?,
                &a.s()?,
                a.n()?
            )?)),
            "verify" => json!(envelope::verify(&a.s()?)?),
            "signing_public" => json!(hex(&envelope::signing_public(&mut a.b()?)?)),
            "exchange_public" => json!(hex(&envelope::exchange_public(&mut a.b()?)?)),
            "MeetingGuest" => {
                let made = MeetingGuest::new(
                    &a.s()?,
                    &a.s()?,
                    &a.s()?,
                    &a.s()?,
                    a.maybe()?,
                    a.n()?,
                    a.n()?,
                    &mut a.b()?,
                )?;
                self.put(Held::Guest(Box::new(made)))?
            }
            "MeetingHost" => {
                let made = MeetingHost::new(&a.s()?, &mut a.b()?)?;
                self.put(Held::Host(Box::new(made)))?
            }
            "Resumed" => {
                let made = Resumed::new(&a.s()?, &mut a.b()?, a.n()?, a.n()?)?;
                self.put(Held::Resumed(Box::new(made)))?
            }
            "ZoneView" => {
                let made = ZoneView::new(&a.s()?, &a.s()?)?;
                self.put(Held::View(Box::new(made)))?
            }
            "ZoneView.restored" => {
                let made = ZoneView::restored(&a.s()?)?;
                self.put(Held::View(Box::new(made)))?
            }
            "Signer" => {
                let mut secret = a.s()?;
                let made = Signer::new(&secret);
                secret.zeroize();
                self.put(Held::Signer(Box::new(made?)))?
            }
            _ => return Err(wrong("on which object")),
        })
    }

    fn of(&mut self, what: &str, held: &mut Held, a: &mut Args) -> Said<Value> {
        if let Some((kind, _)) = what.split_once('.') {
            let own = match held {
                Held::Host(_) => "MeetingHost",
                Held::Guest(_) => "MeetingGuest",
                Held::Member(_) => "Member",
                Held::View(_) => "ZoneView",
                Held::Resumed(_) => "Resumed",
                Held::Signer(_) => "Signer",
            };
            if kind != own {
                return Err(wrong("object"));
            }
        }
        Ok(match (what, held) {
            ("MeetingGuest.first", Held::Guest(x)) => json!(x.first()),
            ("MeetingGuest.receive", Held::Guest(x)) => {
                json!(x.receive(&a.s()?, &a.s()?, a.n()?, &mut a.b()?)?)
            }
            ("MeetingGuest.confirm", Held::Guest(x)) => json!(x.confirm(a.yes()?, &mut a.b()?)?),
            ("MeetingHost.key", Held::Host(x)) => json!(x.key()),
            ("MeetingHost.exchange", Held::Host(x)) => json!(x.exchange()),
            ("MeetingHost.open", Held::Host(x)) => {
                json!(x.open(&a.s()?, &a.s()?, a.n()?, a.n()?)?)
            }
            ("MeetingHost.arrive", Held::Host(x)) => {
                json!(x.arrive(&a.s()?, a.n()?, &mut a.b()?)?)
            }
            ("MeetingHost.receive", Held::Host(x)) => {
                json!(x.receive(&a.s()?, a.n()?, &mut a.b()?)?)
            }
            ("MeetingHost.confirm", Held::Host(x)) => json!(x.confirm(&a.s()?, a.yes()?)?),
            ("MeetingHost.seat", Held::Host(x)) => {
                json!(x.seat(&a.s()?, a.maybe()?, a.maybe()?, a.n()?, &mut a.b()?)?)
            }
            ("Member.key", Held::Member(x)) => json!(x.key()),
            ("Member.seal", Held::Member(x)) => json!(x.seal(&a.s()?, a.n()?, &mut a.b()?)?),
            ("Member.open", Held::Member(x)) => json!(x.open(&a.s()?, a.n()?)?),
            ("Member.hear", Held::Member(x)) => json!(x.hear(&a.s()?, a.n()?)?),
            ("Member.keep", Held::Member(x)) => {
                let view = self.view(a.n()?)?;
                json!(x.keep(view, &mut a.b()?, a.n()?, &a.s()?, a.n()?, &mut a.b()?)?)
            }
            ("Member.come_back", Held::Member(x)) => {
                let view = self.view(a.n()?)?;
                json!(x.come_back(view, &a.s()?, &a.s()?, a.n()?)?)
            }
            ("seal_to", held) => {
                let view = self.view(a.n()?)?;
                let (to, text, answered) = (a.s()?, a.s()?, a.maybe()?);
                let (deadline, now, mut random) = (a.n()?, a.n()?, a.b()?);
                json!(
                    either!(held, x => x.seal_to(view, &to, &text, answered, deadline, now, &mut random)?)
                )
            }
            ("open_from", held) => {
                let view = self.view(a.n()?)?;
                let (sender, envelope, now) = (a.s()?, a.s()?, a.n()?);
                json!(either!(held, x => x.open_from(view, &sender, &envelope, now)?))
            }
            ("renew", held) => {
                let (agreement, rights, until, now) = (a.s()?, a.s()?, a.n()?, a.n()?);
                json!(either!(held, x => x.renew(&agreement, &rights, until, now)?))
            }
            ("withdraw", held) => {
                let (agreement, rights, now) = (a.s()?, a.s()?, a.n()?);
                json!(either!(held, x => x.withdraw(&agreement, &rights, now)?))
            }
            ("close", held) => {
                let (agreement, now) = (a.s()?, a.n()?);
                json!(either!(held, x => x.close(&agreement, now)?))
            }
            ("ask_return", held) => {
                let (connection, now, mut random) = (a.s()?, a.n()?, a.b()?);
                json!(either!(held, x => x.ask_return(&connection, now, &mut random)?))
            }
            ("came_back", held) => {
                let view = self.view(a.n()?)?;
                let (answer, now) = (a.s()?, a.n()?);
                json!(either!(held, x => x.came_back(view, &answer, now)?))
            }
            ("Resumed.member", Held::Resumed(x)) => match x.member() {
                Some(m) => self.put(Held::Member(Box::new(m)))?,
                None => Value::Null,
            },
            ("Resumed.view", Held::Resumed(x)) => match x.view() {
                Some(v) => self.put(Held::View(Box::new(v)))?,
                None => Value::Null,
            },
            ("Resumed.beside", Held::Resumed(x)) => json!(x.beside()),
            ("Resumed.count", Held::Resumed(x)) => json!(x.count()),
            ("ZoneView.state", Held::View(x)) => json!(x.state()?),
            ("ZoneView.learn", Held::View(x)) => json!(x.learn(&a.s()?, a.n()?)?),
            ("ZoneView.receive", Held::View(x)) => json!(x.receive(&a.s()?, a.n()?)?),
            ("ZoneView.widens", Held::View(x)) => json!(x.widens(&a.s()?)?),
            ("ZoneView.regained", Held::View(x)) => json!(x.regained(&a.s()?, &a.s()?)?),
            ("ZoneView.holds", Held::View(x)) => json!(x.holds(a.n()?)?),
            ("ZoneView.allowed", Held::View(x)) => {
                json!(x.allowed(&a.s()?, &a.s()?, a.maybe()?, &a.s()?, a.n()?)?)
            }
            ("Signer.sign", Held::Signer(x)) => json!(x.sign(&a.s()?, a.n()?, &a.s()?)?),
            ("Signer.verify", Held::Signer(x)) => {
                json!(x.verify(&a.s()?, &a.s()?, &a.s()?, &a.s()?, a.n()?)?)
            }
            ("Signer.close", Held::Signer(x)) => {
                x.close();
                Value::Null
            }
            _ => return Err(wrong("object")),
        })
    }
}

#[cfg(target_arch = "wasm32")]
mod door;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_not_a_call_is_refused_and_never_stops_the_module() {
        let mut o = Objects::default();
        for asked in [
            "",
            "null",
            "[]",
            "{}",
            r#"{"do":"seal"}"#,
            r#"{"do":"nothing","with":[]}"#,
            r#"{"do":"verify","with":[]}"#,
            r#"{"do":"verify","with":[1]}"#,
            r#"{"do":"verify","with":["é"]}"#,
            r#"{"do":"drop","with":[]}"#,
            r#"{"do":"drop","on":7,"with":[]}"#,
            r#"{"do":"signing_public","with":["é0"]}"#,
            r#"{"do":"signing_public","with":["AB"]}"#,
            r#"{"do":"verify","with":["x"],"more":1}"#,
        ] {
            assert!(o.call(asked).starts_with(r#"{"refused":"#), "{asked}");
        }
    }

    #[test]
    fn an_object_answers_its_own_calls_only_and_is_gone_once_dropped() {
        let mut o = Objects::default();
        let random: String = (0u8..64).map(|b| format!("{b:02x}")).collect();
        let made = format!(
            r#"{{"do":"MeetingHost","with":["{}","{random}"]}}"#,
            "a1".repeat(16)
        );
        assert_eq!(o.call(&made), r#"{"ok":1}"#);
        assert!(o
            .call(r#"{"do":"MeetingHost.key","on":1,"with":[]}"#)
            .contains("ok"));
        for other in [
            "Member.key",
            "MeetingGuest.first",
            "ZoneView.state",
            "Signer.close",
            "verify",
        ] {
            let count = CALLS.iter().find(|c| c.0 == other).unwrap().1;
            let with = vec!["\"x\""; count].join(",");
            let said = o.call(&format!(r#"{{"do":"{other}","on":1,"with":[{with}]}}"#));
            assert!(said.contains("refused"), "{other}");
        }
        assert!(o
            .call(r#"{"do":"MeetingHost.key","on":1,"with":[]}"#)
            .contains("ok"));
        assert_eq!(
            o.call(r#"{"do":"drop","on":1,"with":[]}"#),
            r#"{"ok":null}"#
        );
        assert!(o
            .call(r#"{"do":"MeetingHost.key","on":1,"with":[]}"#)
            .contains("refused"));
    }

    #[test]
    fn every_call_written_in_the_table_is_answered_by_an_arm() {
        let source = include_str!("lib.rs");
        for (name, _) in CALLS {
            let arm = format!("\"{name}\"");
            assert!(source.matches(&arm).count() >= 2, "{name}");
        }
    }
}
