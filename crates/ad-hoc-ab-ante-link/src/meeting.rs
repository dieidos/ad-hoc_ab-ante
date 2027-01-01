//! The two sides of one meeting, and what each becomes once it is open. Every key lives here, in a box, and is zeroed when it goes.

use std::collections::BTreeSet;

use ad_hoc_ab_ante_envelope::exchange_public;
use ad_hoc_ab_ante_http::Message;
use ad_hoc_ab_ante_zone::{
    open_matter, seal_matter, Act, Agreement, Door, Draw, Guest, GuestNext, Hand, Heard, HostNext,
    Invitation, Nature, Seated, Side, SignedGesture, Yes, Zone, ZoneRefusal,
};
use ed25519_dalek::SigningKey;
use zeroize::Zeroizing;

use crate::{at, random, Refused};

fn draw() -> Result<Draw, Refused> {
    let mut draw = Draw {
        ephemeral: [0; 32],
        nonce: [0; 24],
    };
    crate::fill(&mut draw.ephemeral)?;
    crate::fill(&mut draw.nonce)?;
    Ok(draw)
}

fn nature(person: bool) -> Nature {
    if person {
        Nature::Person
    } else {
        Nature::Program
    }
}

/// Who gave the invitation, still at its door.
pub(crate) struct AtDoor {
    hand: Box<Hand>,
    secret: Box<Zeroizing<[u8; 32]>>,
    door: Option<Door>,
}

impl AtDoor {
    pub(crate) fn new(zone: [u8; 16]) -> Result<AtDoor, Refused> {
        let key = SigningKey::from_bytes(&*random()?);
        Ok(AtDoor {
            hand: Box::new(Hand::new(key, zone)),
            secret: Box::new(random()?),
            door: None,
        })
    }

    pub(crate) fn key(&self) -> [u8; 32] {
        self.hand.public()
    }

    pub(crate) fn exchange(&self) -> [u8; 32] {
        exchange_public(**self.secret)
    }

    /// Accepts its own terms and opens the door.
    pub(crate) fn open(&mut self, invite: &str, person: bool, until: u64) -> Result<(), Refused> {
        let invitation = Invitation::from_wire(invite)?;
        let terms = invitation.terms()?.clone();
        let act = Act::Accept {
            exchange: self.exchange(),
            role: terms.host.role.clone(),
            nature: nature(person),
            acts_for: None,
            until: at(until),
        };
        let accept = self.hand.sign(&terms, act, crate::now())?;
        // These keys live here alone, and open one door: no list is needed to open none twice.
        let door = Door::open(invitation, &BTreeSet::new(), **self.secret, accept)?;
        self.door = Some(door);
        Ok(())
    }

    fn door(&mut self) -> Result<(&Hand, &mut Door), Refused> {
        match &mut self.door {
            Some(door) => Ok((&self.hand, door)),
            None => Err(Refused::new("Closed")),
        }
    }

    /// The first step of a guest: what to send back.
    pub(crate) fn arrive(&mut self, letter: &str) -> Result<String, Refused> {
        let (hand, door) = self.door()?;
        match door.arrive(hand, letter, *random()?, crate::now(), draw()?)? {
            HostNext::Answer { envelope, .. } => Ok(envelope),
            _ => Err(Refused::new("Refused")),
        }
    }

    pub(crate) fn receive(&mut self, letter: &str) -> Result<HostNext, Refused> {
        let (hand, door) = self.door()?;
        Ok(door.receive(hand, letter, crate::now(), draw()?)?)
    }

    pub(crate) fn confirm(&mut self, guest: &[u8; 32]) -> Result<(), Refused> {
        Ok(self.door()?.1.confirm(guest, true)?)
    }

    /// Gives the seat, once both said yes. The letter to send, and what both now hold.
    pub(crate) fn seat(&mut self, guest: &[u8; 32]) -> Result<(String, Seated), Refused> {
        let door = self.door.as_mut().ok_or(Refused::new("Closed"))?;
        Ok(door.seat(&mut self.hand, guest, None, None, crate::now(), draw()?)?)
    }

    /// The door closes, and its host is a member.
    pub(crate) fn member(self, terms: Agreement, seated: Seated) -> Result<Inside, Refused> {
        let Act::Accept { exchange, .. } = seated.guest.gesture().act else {
            return Err(Refused::new("Refused"));
        };
        let other = seated.guest.gesture().key;
        Inside::new(
            self.hand,
            self.secret,
            Side::Guest,
            other,
            exchange,
            terms,
            seated,
        )
    }
}

/// Who was invited, until it has its seat.
pub(crate) struct Arriving {
    guest: Guest,
    first: String,
}

impl Arriving {
    pub(crate) fn new(
        invite: &str,
        spent: &str,
        person: bool,
        until: u64,
    ) -> Result<Arriving, Refused> {
        let invitation = Invitation::from_wire(invite)?;
        let zone = invitation.terms()?.zone;
        let hand = Hand::new(SigningKey::from_bytes(&*random()?), zone);
        let yes = Yes {
            role: "guest".to_string(),
            nature: nature(person),
            acts_for: None,
            until: at(until),
        };
        let (guest, first) = Guest::arrive(
            &invitation,
            &prints(spent)?,
            hand,
            *random()?,
            *random()?,
            yes,
            crate::now(),
            draw()?,
        )?;
        Ok(Arriving { guest, first })
    }

    pub(crate) fn first(&self) -> String {
        self.first.clone()
    }

    pub(crate) fn receive(&mut self, letter: &str, spent: &str) -> Result<GuestNext, Refused> {
        let spent = prints(spent)?;
        Ok(self.guest.receive(letter, &spent, crate::now(), draw()?)?)
    }

    pub(crate) fn confirm(&mut self) -> Result<String, Refused> {
        Ok(self.guest.confirm(true, draw()?)?)
    }

    pub(crate) fn member(self, terms: Agreement, seated: Seated) -> Result<Inside, Refused> {
        let (other, exchange) = (terms.host.key, terms.host.exchange);
        let (hand, secret) = self.guest.into_parts()?;
        Inside::new(
            Box::new(hand),
            secret,
            Side::Host,
            other,
            exchange,
            terms,
            seated,
        )
    }
}

/// The invitations already used, one fingerprint a line.
fn prints(list: &str) -> Result<BTreeSet<[u8; 32]>, Refused> {
    list.split_ascii_whitespace()
        .map(|line| crate::unhex(line).ok_or(Refused::new("Malformed(\"spent\")")))
        .collect()
}

/// One side of an open link: it seals for the other, opens what the other sealed, once, and judges by the signatures it received.
pub(crate) struct Inside {
    hand: Box<Hand>,
    secret: Box<Zeroizing<[u8; 32]>>,
    /// The side of the other.
    to: Side,
    other: [u8; 32],
    exchange: [u8; 32],
    heard: Heard,
    zone: Zone,
    terms: Agreement,
    /// Whether a person speaks on the other side.
    pub(crate) person: bool,
}

impl Inside {
    fn new(
        hand: Box<Hand>,
        secret: Box<Zeroizing<[u8; 32]>>,
        to: Side,
        other: [u8; 32],
        exchange: [u8; 32],
        terms: Agreement,
        seated: Seated,
    ) -> Result<Inside, Refused> {
        let mut zone = Zone::new(terms.clone(), hand.public())?;
        for gesture in [seated.admit, seated.guest, seated.host] {
            zone.receive(gesture, crate::now())?;
        }
        let seat = zone.members().into_iter().find(|m| m.key == other);
        let person = seat.ok_or(Refused::new("UnknownTerms"))?.nature == Nature::Person;
        Ok(Inside {
            hand,
            secret,
            to,
            other,
            exchange,
            heard: Heard::default(),
            zone,
            terms,
            person,
        })
    }

    pub(crate) fn other(&self) -> [u8; 32] {
        self.other
    }

    pub(crate) fn closed(&mut self) -> bool {
        let now = crate::now();
        self.zone.settle(now);
        self.zone.closed(now).is_some()
    }

    pub(crate) fn seal(&self, text: &str, until: u64) -> Result<String, Refused> {
        let exchange = &self.exchange;
        Ok(seal_matter(
            text,
            self.to,
            exchange,
            &self.hand,
            at(until),
            draw()?,
        )?)
    }

    /// What the other side sealed. Its number is for who reads it to check; its hour counts here, even when it is then refused.
    pub(crate) fn hear(&mut self, letter: &str) -> Result<String, Refused> {
        let me = match self.to {
            Side::Host => Side::Guest,
            Side::Guest => Side::Host,
        };
        let now = crate::now();
        self.heard.in_time(letter, now)?;
        Ok(open_matter(letter, me, &self.secret, &self.other, now)?)
    }

    /// Whether the agreement lets this message pass, from here or from the other side.
    pub(crate) fn allowed(&self, message: &Message, mine: bool) -> Result<(), Refused> {
        let me = self.hand.public();
        let (from, to) = if mine {
            (me, self.other)
        } else {
            (self.other, me)
        };
        Ok(self
            .zone
            .allowed(&from, message, None, &[to], crate::now())?)
    }

    /// Takes a signed gesture of the other side, verified here.
    pub(crate) fn learn(&mut self, gesture: &str) -> Result<(), Refused> {
        let read = SignedGesture::from_wire(gesture)?;
        self.zone.receive(read, crate::now())?;
        Ok(())
    }

    /// Gives up every right: the signed gesture, to send.
    pub(crate) fn leave(&mut self) -> Result<String, Refused> {
        let act = Act::Withdraw { rights: Vec::new() };
        Ok(self.hand.sign(&self.terms, act, crate::now())?.to_wire())
    }
}

impl From<ZoneRefusal> for Refused {
    fn from(e: ZoneRefusal) -> Refused {
        Refused::new(&format!("{e:?}"))
    }
}
