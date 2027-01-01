//! What the trials of a zone share: one agreement, fixed keys, and a hand for each member.
#![allow(dead_code)]

use ad_hoc_ab_ante_core::Timestamp;
use ad_hoc_ab_ante_envelope::exchange_public;
use ad_hoc_ab_ante_http::Link;
use ad_hoc_ab_ante_zone::{
    Act, Agreement, Clear, ClosedBy, Draw, Ends, Hand, Host, Invitation, Keep, Kind, Nature, Offer,
    Pass, Place, Reads, Right, SignedGesture, Yes, Zone, ZoneRefusal,
};
use ed25519_dalek::SigningKey;

pub const T0: u64 = 1_700_000_000;
pub const PERIOD: u64 = 100;
pub const ZONE: [u8; 16] = [0xa1; 16];

pub fn key(seed: u8) -> SigningKey {
    SigningKey::from_bytes(&[seed; 32])
}

pub fn exchange(seed: u8) -> [u8; 32] {
    exchange_public([seed; 32])
}

pub fn hand(seed: u8) -> Hand {
    Hand::new(key(seed), ZONE)
}

fn place(role: &str, nature: Nature, needed: bool) -> Place {
    Place {
        role: role.into(),
        places: 1,
        nature,
        needed,
    }
}

fn pass(from: &str, to: &[&str], kind: Kind, codes: &[&str], mentions: &[Link]) -> Pass {
    Pass {
        from: from.into(),
        to: to.iter().map(|s| s.to_string()).collect(),
        kind,
        spaces: vec!["board".into()],
        codes: codes.iter().map(|s| s.to_string()).collect(),
        mentions: mentions.to_vec(),
    }
}

pub fn terms() -> Agreement {
    Agreement {
        zone: ZONE,
        revision: 1,
        follows: None,
        purpose: "Check one score together.".into(),
        host: Host {
            key: key(1).verifying_key().to_bytes(),
            exchange: exchange(11),
            role: "host".into(),
            successor: Some("checker".into()),
        },
        members: vec![
            place("checker", Nature::Any, false),
            place("guest", Nature::Person, true),
            place("host", Nature::Person, true),
            place("reader", Nature::Any, false),
        ],
        spaces: vec!["board".into(), "été 🌿".into()],
        passes: vec![
            pass("host", &["checker", "guest"], Kind::Statement, &[], &[]),
            pass(
                "guest",
                &["checker", "host"],
                Kind::Statement,
                &[],
                &[Link::Answers, Link::Contests],
            ),
            pass("host", &["guest"], Kind::Solicitation, &["score"], &[]),
            pass("guest", &["host"], Kind::Reply, &["score"], &[]),
        ],
        onward: vec![],
        reads: Reads::After,
        renewal: PERIOD,
        ends: Ends {
            deadline: Timestamp::from_raw(T0 + 10_000),
            event: Some("The score is agreed.".into()),
            closed_by: ClosedBy::Any,
        },
        ends_without: vec!["host".into()],
        keeps: vec![Keep {
            what: "the agreed score".into(),
            by: "host".into(),
            purpose: "to compare next month".into(),
            until: Some(Timestamp::from_raw(T0 + 20_000)),
        }],
        clear: Clear::Everything,
        again: false,
        cites: None,
    }
}

pub fn accept(hand: &mut Hand, t: &Agreement, role: &str, x: u8, s: u64) -> SignedGesture {
    let act = Act::Accept {
        exchange: exchange(x),
        role: role.into(),
        nature: Nature::Person,
        acts_for: None,
        until: Timestamp::from_raw(T0 + s + t.renewal),
    };
    hand.sign(t, act, Timestamp::from_raw(T0 + s)).unwrap()
}

/// The same yes, to a revision after the first.
pub fn next(
    hand: &mut Hand,
    zone: &Zone,
    t: &Agreement,
    role: &str,
    x: u8,
    s: u64,
) -> Result<SignedGesture, ZoneRefusal> {
    let act = Act::Accept {
        exchange: exchange(x),
        role: role.into(),
        nature: Nature::Person,
        acts_for: None,
        until: Timestamp::from_raw(T0 + s + t.renewal),
    };
    hand.accept_next(zone, t, act, Timestamp::from_raw(T0 + s))
}

pub fn admit(hand: &mut Hand, t: &Agreement, accept: &SignedGesture, s: u64) -> SignedGesture {
    let accept = accept.gesture().fingerprint();
    hand.sign(t, Act::Admit { accept }, Timestamp::from_raw(T0 + s))
        .unwrap()
}

pub fn renew(hand: &mut Hand, t: &Agreement, rights: &[Right], s: u64) -> SignedGesture {
    let act = Act::Renew {
        until: Timestamp::from_raw(T0 + s + t.renewal),
        rights: rights.to_vec(),
    };
    hand.sign(t, act, Timestamp::from_raw(T0 + s)).unwrap()
}

pub fn withdraw(hand: &mut Hand, t: &Agreement, rights: &[Right], s: u64) -> SignedGesture {
    let act = Act::Withdraw {
        rights: rights.to_vec(),
    };
    hand.sign(t, act, Timestamp::from_raw(T0 + s)).unwrap()
}

pub fn draw(seed: u8) -> Draw {
    Draw {
        ephemeral: [seed; 32],
        nonce: [seed; 24],
    }
}

pub fn invitation() -> Invitation {
    Invitation {
        host: "https://door.example/zone".into(),
        offer: Offer::Whole(Box::new(terms())),
        bindings: vec!["ad-hoc-ab-ante-http/1".into()],
        deadline: Timestamp::from_raw(T0 + 300),
        key: [0x5e; 32],
    }
}

pub fn yes() -> Yes {
    Yes {
        role: "guest".into(),
        nature: Nature::Person,
        acts_for: None,
        until: Timestamp::from_raw(T0 + PERIOD),
    }
}
