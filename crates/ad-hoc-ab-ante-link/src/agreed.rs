//! What both sides sign, and the invitation that carries it: written from a few facts, read back into them, and no other text is accepted.

use std::collections::BTreeSet;

use ad_hoc_ab_ante_zone::{
    Agreement, Clear, ClosedBy, Ends, Host, Invitation, Keep, Kind, Nature, Offer as Offered, Pass,
    Place, Reads,
};
use serde_json::json;

use crate::{at, clock, hex, unhex, Refused};

/// How long an invitation waits, at most.
pub(crate) const INVITE: u64 = 900;
/// And at least, when you say how long.
const SOONEST: u64 = 60;
/// How far apart the clocks of the two sides may be, in seconds.
pub(crate) const CLOCKS: u64 = 120;
/// The most lines about what stays.
const KEEPS: usize = 8;
/// The last second of the year 9999: a later one has no date to show.
const LATEST: u64 = 253_402_300_799;
/// What a short invitation begins with.
const MARK: &str = "ABANTE1:";
/// Its longest text.
const SHORT: usize = 2_000;
/// The longest way, in bytes.
const WAY: usize = 200;
/// The letters that a QR code packs tightly.
const BASE32: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
/// Without this binding, the other side numbers nothing.
const NUMBERED: &str = "ad-hoc-ab-ante-link/1";

/// One of the two sides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// Who invites.
    Host,
    /// Who joins.
    Guest,
}

impl Side {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Side::Host => "host",
            Side::Guest => "guest",
        }
    }

    pub(crate) fn other(self) -> Side {
        match self {
            Side::Host => Side::Guest,
            Side::Guest => Side::Host,
        }
    }
}

/// Something that stays after the end, signed by both. It is a promise, not a proof.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stays {
    /// What stays.
    pub what: String,
    /// Who keeps it.
    pub by: Side,
    /// For what use.
    pub usage: String,
    /// Until when, in seconds since 1970, and not before the end of the link. `None`: with no end date, and the other person reads it so.
    pub until: Option<u64>,
}

/// The facts of an agreement.
#[derive(Clone)]
pub(crate) struct Facts {
    pub(crate) zone: [u8; 16],
    pub(crate) key: [u8; 32],
    pub(crate) exchange: [u8; 32],
    pub(crate) purpose: String,
    /// The topics of both sides, then those of one side only.
    pub(crate) both: Vec<String>,
    pub(crate) host: Vec<String>,
    pub(crate) guest: Vec<String>,
    pub(crate) lasts: u64,
    pub(crate) ends: u64,
    pub(crate) keeps: Vec<Stays>,
    pub(crate) people: bool,
    pub(crate) again: bool,
    pub(crate) cites: Option<[u8; 32]>,
}

/// Once each, byte by byte: the order of the protocol.
fn ordered(topics: impl IntoIterator<Item = String>) -> Vec<String> {
    topics
        .into_iter()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

impl Facts {
    /// Each topic in one list only, each line about what stays with its hour, or a refusal.
    pub(crate) fn checked(mut self) -> Result<Facts, Refused> {
        for list in [&mut self.both, &mut self.host, &mut self.guest] {
            *list = ordered(std::mem::take(list));
        }
        let all = self.topics().len();
        let hours = |k: &Stays| {
            k.until
                .map_or(true, |until| (self.ends..=LATEST).contains(&until))
        };
        if all == 0
            || all != self.both.len() + self.host.len() + self.guest.len()
            || self.keeps.len() > KEEPS
            || !self.keeps.iter().all(hours)
        {
            return Err(Refused::new("Malformed"));
        }
        Ok(self)
    }

    fn own(&self, side: Side) -> &[String] {
        match side {
            Side::Host => &self.host,
            Side::Guest => &self.guest,
        }
    }

    pub(crate) fn topics(&self) -> Vec<String> {
        ordered(
            [&self.both, &self.host, &self.guest]
                .into_iter()
                .flatten()
                .cloned(),
        )
    }

    pub(crate) fn two_way(&self, topic: &str) -> bool {
        self.both.iter().any(|t| t == topic)
    }

    /// Whether a side speaks on a topic.
    pub(crate) fn speaks(&self, side: Side, topic: &str) -> bool {
        self.two_way(topic) || self.own(side).iter().any(|t| t == topic)
    }

    /// What both sides sign: two places, what each may say, an end, what stays, nobody else.
    pub(crate) fn agreement(&self) -> Agreement {
        let place = |side: Side| Place {
            role: side.name().to_string(),
            places: 1,
            nature: if self.people {
                Nature::Person
            } else {
                Nature::Any
            },
            needed: true,
        };
        let pass = |from: Side| Pass {
            from: from.name().to_string(),
            to: vec![from.other().name().to_string()],
            kind: Kind::Statement,
            spaces: ordered(self.both.iter().chain(self.own(from)).cloned()),
            codes: Vec::new(),
            mentions: Vec::new(),
        };
        let keep = |k: &Stays| Keep {
            what: k.what.clone(),
            by: k.by.name().to_string(),
            purpose: k.usage.clone(),
            until: k.until.map(at),
        };
        let sides = [Side::Host, Side::Guest];
        Agreement {
            zone: self.zone,
            revision: 1,
            follows: None,
            purpose: self.purpose.clone(),
            host: Host {
                key: self.key,
                exchange: self.exchange,
                role: Side::Host.name().to_string(),
                successor: None,
            },
            members: vec![place(Side::Guest), place(Side::Host)],
            spaces: self.topics(),
            passes: sides
                .map(pass)
                .into_iter()
                .filter(|p| !p.spaces.is_empty())
                .collect(),
            onward: Vec::new(),
            reads: Reads::After,
            renewal: self.lasts,
            ends: Ends {
                deadline: at(self.ends),
                event: None,
                closed_by: ClosedBy::Any,
            },
            ends_without: vec!["guest".to_string(), "host".to_string()],
            keeps: self.keeps.iter().map(keep).collect(),
            clear: Clear::Everything,
            again: self.again,
            cites: self.cites,
        }
    }

    /// The facts an agreement is made of. They say nothing until the agreement they give is the same.
    fn of(t: &Agreement) -> Result<Facts, Refused> {
        let says = |side: Side| {
            let mine = t.passes.iter().find(|p| p.from == side.name());
            mine.map(|p| p.spaces.clone()).unwrap_or_default()
        };
        let (host, guest) = (says(Side::Host), says(Side::Guest));
        let keep = |k: &Keep| Stays {
            what: k.what.clone(),
            by: if k.by == "guest" {
                Side::Guest
            } else {
                Side::Host
            },
            usage: k.purpose.clone(),
            until: k.until.map(|until| until.raw()),
        };
        let without = |one: &[String], two: &[String]| -> Vec<String> {
            one.iter().filter(|t| !two.contains(t)).cloned().collect()
        };
        Facts {
            zone: t.zone,
            key: t.host.key,
            exchange: t.host.exchange,
            purpose: t.purpose.clone(),
            both: host.iter().filter(|t| guest.contains(t)).cloned().collect(),
            host: without(&host, &guest),
            guest: without(&guest, &host),
            lasts: t.renewal,
            ends: t.ends.deadline.raw(),
            keeps: t.keeps.iter().map(keep).collect(),
            people: t
                .members
                .first()
                .is_some_and(|m| m.nature == Nature::Person),
            again: t.again,
            cites: t.cites,
        }
        .checked()
    }
}

/// An invitation, whole.
pub(crate) fn invitation(
    terms: &Agreement,
    until: u64,
    secret: [u8; 32],
) -> Result<String, Refused> {
    Ok(Invitation {
        host: "http://localhost/".to_string(),
        offer: Offered::Whole(Box::new(terms.clone())),
        bindings: vec![ad_hoc_ab_ante_http::SPEC.to_string(), NUMBERED.to_string()],
        deadline: at(until),
        key: secret,
    }
    .to_wire()?)
}

/// An invitation that was read.
pub(crate) struct Invited {
    pub(crate) facts: Facts,
    pub(crate) terms: Agreement,
    pub(crate) until: u64,
    secret: [u8; 32],
}

/// An invitation, or a refusal: what is shown must be all there is, so the whole text must be the one written from these few facts.
pub(crate) fn read(invite: &str) -> Result<Invited, Refused> {
    let given = Invitation::from_wire(invite)?;
    if !given.bindings.iter().any(|b| b == NUMBERED) {
        return Err(Refused::new("OtherVersion"));
    }
    let other = || Refused::new("OtherTerms");
    let t = given.terms().map_err(|_| other())?;
    let facts = Facts::of(t).map_err(|_| other())?;
    let (terms, until) = (facts.agreement(), given.deadline.raw());
    if *t != terms || invitation(&terms, until, given.key)? != invite {
        return Err(other());
    }
    let now = clock();
    if facts.ends > facts.lasts.saturating_add(now + CLOCKS)
        || until > facts.ends.min(now + INVITE + CLOCKS)
    {
        return Err(other());
    }
    Ok(Invited {
        facts,
        terms,
        until,
        secret: given.key,
    })
}

/// `2026-12-24T12:00:00Z`.
fn hour(seconds: u64) -> String {
    // The days are counted from 1 March of the year 0, so that a leap day ends its year.
    let days = seconds / 86_400 + 719_468;
    let (era, day) = (days / 146_097, days % 146_097);
    let year = (day - day / 1_460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let date = day - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    let year = era * 400 + year + u64::from(month <= 2);
    let (h, m, s) = (seconds / 3_600 % 24, seconds / 60 % 60, seconds % 60);
    format!("{year:04}-{month:02}-{date:02}T{h:02}:{m:02}:{s:02}Z")
}

/// What an invitation allows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Terms {
    /// What it is for, in a sentence.
    pub purpose: String,
    /// The topics on which something may pass, and nothing else.
    pub topics: Vec<String>,
    /// Those on which only the host speaks.
    pub from_host: Vec<String>,
    /// Those on which only the guest speaks.
    pub from_guest: Vec<String>,
    /// Whether a person is asked for on both sides.
    pub people: bool,
    /// When it ends at the latest, in seconds since 1970.
    pub ends: u64,
    /// What stays after the end: nothing, unless a line says so.
    pub keeps: Vec<Stays>,
    /// Whether a later invitation may cite this one.
    pub reversible: bool,
    /// The fingerprint of the agreement it cites, if it cites one.
    pub cites: Option<String>,
    /// The whole of it in sentences, to show.
    pub says: Vec<String>,
}

/// What an invitation allows. Show it before [`connect`](crate::connect), which is the yes: `says` is the whole of it in sentences, and the other fields
/// are the same, to say it your own way.
///
/// `kept`: the texts of agreements that are over ([`Link::agreement`](crate::Link::agreement)), if some were kept: `cites` is then looked for among them.
pub fn terms(invite: &str, kept: &[&str]) -> Result<Terms, Refused> {
    let Invited {
        facts: f, terms: t, ..
    } = read(invite)?;
    let mut says = vec![
        format!("Purpose: {}", f.purpose),
        "Two sides, and nobody else.".to_string(),
    ];
    if !f.both.is_empty() {
        let each = format!(" Each may send to the other on: {}.", json!(f.both));
        says[1].push_str(&each);
        says.push("On these topics, each may also run a function that the other has opened there, and get its answer.".to_string());
    }
    if !f.host.is_empty() {
        let on = json!(f.host);
        says.push(format!("Only the host, who invites, speaks on: {on}."));
    }
    if !f.guest.is_empty() {
        let on = json!(f.guest);
        says.push(format!("Only the guest, who joins, speaks on: {on}."));
    }
    if f.people {
        says.push(
            "A person says yes on each side. Each program declares it: nothing proves it."
                .to_string(),
        );
    }
    says.push(format!(
        "It ends at {} at the latest. Either side may leave before.",
        hour(f.ends)
    ));
    for k in &f.keeps {
        let until = k.until.map_or("with no end date".to_string(), |until| {
            format!("until {}", hour(until))
        });
        let (by, what, usage) = (k.by.name(), json!(k.what), json!(k.usage));
        says.push(format!(
            "After the end, the {by} keeps {what}, for {usage}, {until}."
        ));
    }
    let more = if f.keeps.is_empty() { "" } else { "else " };
    says.push(format!("Both agree to keep nothing {more}of what passes, once it ends. That is a promise: nobody can make the other side erase."));
    if f.again {
        says.push("Reversible: once it is over, a later invitation may cite it. Whoever saw this one can then tell that the two go together.".to_string());
    }
    if f.cites.is_some() {
        let mut old = None;
        for text in kept {
            let one = Agreement::from_wire(text)?;
            if one.is_cited_by(&t) {
                old = Some(one);
                break;
            }
        }
        says.push(match old {
            Some(old) => format!(
                "It cites an agreement kept here, \"{}\", that ended at {} at the latest.",
                old.purpose,
                hour(old.ends.deadline.raw())
            ),
            None => "It cites an agreement that is not known here.".to_string(),
        });
        says.push("That does not prove who invites: compare the six digits.".to_string());
    }
    Ok(Terms {
        topics: f.topics(),
        purpose: f.purpose,
        from_host: f.host,
        from_guest: f.guest,
        people: f.people,
        ends: f.ends,
        keeps: f.keeps,
        reversible: f.again,
        cites: f.cites.map(|c| hex(&c)),
        says,
    })
}

/// How long the invitation waits, from what you asked.
pub(crate) fn waits(enter: Option<u64>, lasts: u64) -> Result<u64, Refused> {
    match enter {
        Some(enter) if !(SOONEST..=INVITE).contains(&enter) => Err(Refused::new("Malformed")),
        enter => Ok(enter.unwrap_or(INVITE).min(lasts)),
    }
}

// ── Bytes as letters

/// Bytes as letters, each worth `bits`, the last filled with zeros.
pub(crate) fn lettered(bytes: &[u8], bits: u32, letters: &[u8]) -> String {
    let (mut out, mut held, mut have) = (String::new(), 0u32, 0);
    for byte in bytes {
        held = held << 8 | u32::from(*byte);
        have += 8;
        while have >= bits {
            have -= bits;
            out.push(char::from(letters[(held >> have) as usize]));
            held &= (1 << have) - 1;
        }
    }
    if have > 0 {
        out.push(char::from(letters[(held << (bits - have)) as usize]));
    }
    out
}

/// And back. One way to write each: a letter too many, or bits that say nothing, and it is none.
pub(crate) fn unlettered(text: &str, bits: u32, letters: &[u8]) -> Option<Vec<u8>> {
    let (mut out, mut held, mut have) = (Vec::new(), 0u32, 0);
    for letter in text.bytes() {
        let worth = letters.iter().position(|l| *l == letter)?;
        held = held << bits | u32::try_from(worth).ok()?;
        have += bits;
        if have >= 8 {
            have -= 8;
            out.push(u8::try_from(held >> have).ok()?);
            held &= (1 << have) - 1;
        }
    }
    (held == 0 && have < bits).then_some(out)
}

// ── The short form, for a QR code: what changes from one invitation to another, and nothing that the protocol always writes alike

/// A character that shows nothing, or turns around what is shown.
fn hides(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{61c}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{e0000}'..='\u{e007f}')
}

/// The last `n` bytes of a number, the greatest first.
fn number(value: u64, n: usize) -> Vec<u8> {
    value.to_be_bytes()[8 - n..].to_vec()
}

fn one_byte(n: usize) -> Result<u8, Refused> {
    u8::try_from(n).map_err(|_| Refused::new("TooLong"))
}

/// A text of 1 to 256 bytes: its length less one, then itself.
fn word(out: &mut Vec<u8>, text: &str) -> Result<(), Refused> {
    out.push(one_byte(text.len().wrapping_sub(1))?);
    out.extend(text.as_bytes());
    Ok(())
}

/// An invitation as a short text, for a QR code. **Whoever sees it has the whole invitation.**
///
/// `way`: what your program needs to reach you, 200 bytes at most, or nothing: the link neither reads it nor signs it.
pub fn short(invite: &str, way: &str) -> Result<String, Refused> {
    let Invited {
        facts: f,
        until,
        secret,
        ..
    } = read(invite)?;
    if way.chars().any(hides) {
        return Err(Refused::new("Malformed"));
    }
    if way.len() > WAY {
        return Err(Refused::new("TooLong"));
    }
    let flags = u8::from(f.again) + 2 * u8::from(f.cites.is_some()) + 4 * u8::from(f.people);
    let mut out = vec![1, flags];
    out.extend(f.zone);
    for key in [f.key, f.exchange, secret].iter().chain(&f.cites) {
        out.extend(key);
    }
    for (value, n) in [(until, 6), (f.ends, 6), (f.lasts, 4)] {
        out.extend(number(value, n));
    }
    word(&mut out, &f.purpose)?;
    for topics in [&f.both, &f.host, &f.guest] {
        out.push(one_byte(topics.len())?);
        for topic in topics {
            word(&mut out, topic)?;
        }
    }
    out.push(one_byte(f.keeps.len())?);
    for k in &f.keeps {
        out.push(u8::from(k.by == Side::Guest));
        out.extend(number(k.until.unwrap_or(0), 6));
        word(&mut out, &k.what)?;
        word(&mut out, &k.usage)?;
    }
    out.push(one_byte(way.len())?);
    out.extend(way.as_bytes());
    let text = format!("{MARK}{}", lettered(&out, 5, BASE32));
    if text.len() > SHORT {
        return Err(Refused::new("TooLong"));
    }
    Ok(text)
}

/// What is left to read of a short invitation.
struct Left<'a>(&'a [u8]);

impl Left<'_> {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        if n > self.0.len() {
            return None;
        }
        let (now, then) = self.0.split_at(n);
        self.0 = then;
        Some(now)
    }

    fn count(&mut self, n: usize) -> Option<u64> {
        let bytes = self.take(n)?;
        Some(bytes.iter().fold(0, |sum, b| sum << 8 | u64::from(*b)))
    }

    fn size(&mut self) -> Option<usize> {
        self.count(1).and_then(|n| usize::try_from(n).ok())
    }

    fn key(&mut self) -> Option<[u8; 32]> {
        self.take(32)?.try_into().ok()
    }

    fn text(&mut self, n: usize) -> Option<String> {
        String::from_utf8(self.take(n)?.to_vec()).ok()
    }

    fn word(&mut self) -> Option<String> {
        let n = self.size()? + 1;
        self.text(n)
    }

    fn words(&mut self) -> Option<Vec<String>> {
        (0..self.size()?).map(|_| self.word()).collect()
    }

    fn stays(&mut self) -> Option<Stays> {
        Some(Stays {
            by: match self.count(1)? {
                0 => Side::Host,
                1 => Side::Guest,
                _ => return None,
            },
            until: self.count(6).map(|until| (until > 0).then_some(until))?,
            what: self.word()?,
            usage: self.word()?,
        })
    }

    /// The facts, the hour of the invitation, its secret, and the way.
    fn all(&mut self) -> Option<(Facts, u64, [u8; 32], String)> {
        let (version, flags) = (self.count(1)?, self.count(1)?);
        if version != 1 || flags > 7 {
            return None;
        }
        let zone = self.take(16)?.try_into().ok()?;
        let (key, exchange, secret) = (self.key()?, self.key()?, self.key()?);
        let cites = match flags & 2 {
            0 => None,
            _ => Some(self.key()?),
        };
        let until = self.count(6)?;
        let facts = Facts {
            zone,
            key,
            exchange,
            ends: self.count(6)?,
            lasts: self.count(4)?,
            purpose: self.word()?,
            both: self.words()?,
            host: self.words()?,
            guest: self.words()?,
            keeps: (0..self.size()?)
                .map(|_| self.stays())
                .collect::<Option<_>>()?,
            people: flags & 4 != 0,
            again: flags & 1 != 0,
            cites,
        };
        let n = self.size()?;
        let way = self.text(n)?;
        (self.0.is_empty() && !way.chars().any(hides)).then_some((facts, until, secret, way))
    }
}

/// What [`short`] wrote: the invitation, and the way. Anything else is refused, `NotAnInvitation`. **The way comes from a stranger**: follow it only when it is
/// one your program already knows, never an address as it stands.
pub fn long(text: &str) -> Result<(String, String), Refused> {
    let no = || Refused::new("NotAnInvitation");
    let inside = text
        .strip_prefix(MARK)
        .filter(|_| text.len() <= SHORT)
        .ok_or_else(no)?;
    let bytes = unlettered(inside, 5, BASE32).ok_or_else(no)?;
    let (facts, until, secret, way) = Left(&bytes).all().ok_or_else(no)?;
    let written = || {
        let terms = facts.checked()?.agreement();
        let invite = invitation(&terms, until, secret)?;
        Ok((short(&invite, &way)?, invite))
    };
    match written() {
        Ok((same, invite)) if same == text => Ok((invite, way)),
        // An hour that does not hold: that, and not its shape.
        Err(e) if ["OtherTerms", "InvitationEnded"].contains(&Refused::reason(&e)) => Err(e),
        _ => Err(no()),
    }
}

/// The fingerprint of a used invitation, as it is written.
pub(crate) fn is_line(line: &str) -> bool {
    unhex(line).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_hour_is_written_as_the_other_languages_write_it() {
        for (seconds, said) in [
            (0, "1970-01-01T00:00:00Z"),
            (951_782_399, "2000-02-28T23:59:59Z"),
            (951_782_400, "2000-02-29T00:00:00Z"),
            (1_798_113_600, "2026-12-24T12:00:00Z"),
            (4_107_542_400, "2100-03-01T00:00:00Z"),
            (LATEST, "9999-12-31T23:59:59Z"),
        ] {
            assert_eq!(hour(seconds), said);
        }
    }
}
