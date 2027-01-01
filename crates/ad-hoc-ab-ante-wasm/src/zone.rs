//! The meeting and the agreement in the browser (A222, spec/14 and spec/15), held by `conformity/zone-vectors.txt`.
//!
//! ⛳ **Every key stays in the module**: signing, exchange, the value committed to. The page hands random bytes
//! (`crypto.getRandomValues`), which are zeroed in its array, and gets back texts to send, six digits to show, and a
//! seed. WebCrypto is not needed: a page served on a home network works too.
//!
//! **A page closed ends its membership**, unless its person asked to keep the place ([`Member::keep`], A225): the keys then leave the
//! module sealed, never readable by the page. A host may, once its door is closed ([`MeetingHost::member`]), in a zone of two.

use std::collections::BTreeSet;

use ad_hoc_ab_ante_core::Timestamp;
use ad_hoc_ab_ante_envelope::exchange_public;
use ad_hoc_ab_ante_http::{Message, SolicitationMsg};
use ad_hoc_ab_ante_zone::{
    open_matter, seal_matter, Act, Agreement, Closed, Door, Draw, Guest, GuestNext, Hand, Heard,
    HostNext, Invitation, Kept, Nature, Return, Right, Seated, Side, SignedGesture, ToKeep, Yes,
    Zone, ZoneRefusal, RETURN_MAX,
};
use ed25519_dalek::SigningKey;
use serde_json::{json, Value};
use wasm_bindgen::prelude::*;
use zeroize::{Zeroize, Zeroizing};

/// The random bytes one sealed step takes.
const STEP: usize = 56;
/// The questions to come back that may live at once.
const RETURNS_MAX: usize = 8;

fn refused(e: ZoneRefusal) -> JsError {
    JsError::new(&format!("{e:?}"))
}

fn named(what: &str) -> JsError {
    JsError::new(what)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex<const N: usize>(text: &str, what: &'static str) -> Result<[u8; N], JsError> {
    let wrong = || refused(ZoneRefusal::Malformed(what));
    if text.len() != 2 * N || !text.is_ascii() {
        return Err(wrong());
    }
    let mut out = [0u8; N];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&text[2 * i..2 * i + 2], 16).map_err(|_| wrong())?;
    }
    Ok(out)
}

/// The page's random bytes, taken whole and zeroed in its array, whatever happens next. All alike, they were never
/// drawn: refused.
struct Random(Zeroizing<Vec<u8>>);

impl Random {
    fn of(bytes: &mut [u8], wanted: usize) -> Result<Random, JsError> {
        let taken = Zeroizing::new(bytes.to_vec());
        bytes.zeroize();
        if taken.len() != wanted || taken.iter().all(|b| *b == taken[0]) {
            return Err(named(&format!("random: {wanted} bytes, freshly drawn")));
        }
        Ok(Random(taken))
    }

    fn take<const N: usize>(&mut self) -> [u8; N] {
        let mut out = [0u8; N];
        let at = self.0.len() - N;
        out.copy_from_slice(&self.0[at..]);
        self.0[at..].zeroize();
        self.0.truncate(at);
        out
    }

    fn draw(&mut self) -> Draw {
        Draw {
            ephemeral: self.take(),
            nonce: self.take(),
        }
    }
}

fn nature_of(word: &str) -> Result<Nature, JsError> {
    Nature::of_word(word).ok_or_else(|| refused(ZoneRefusal::Malformed("nature")))
}

fn prints(list: &str) -> Result<BTreeSet<[u8; 32]>, JsError> {
    list.split_ascii_whitespace()
        .map(|s| unhex::<32>(s, "spent"))
        .collect()
}

fn seated_json(s: &Seated) -> Value {
    json!({
        "next": "seated",
        "guest": s.guest.to_wire(),
        "host": s.host.to_wire(),
        "admit": s.admit.to_wire(),
        "ticket": s.ticket,
        "secret": s.secret.as_ref().map(|s| s.as_str()),
        "seed": hex(&s.seed),
    })
}

/// Reads an invitation without contacting anybody, and gives what a person must see before their yes: the terms, as
/// they are written, or nothing when they are read elsewhere. Throws the refusal's name.
#[wasm_bindgen]
pub fn invitation_terms(invitation: &str) -> Result<Option<String>, JsError> {
    let read = Invitation::from_wire(invitation).map_err(refused)?;
    match read.terms() {
        Ok(terms) => terms.to_wire().map(Some).map_err(refused),
        Err(_) => Ok(None),
    }
}

/// The fingerprint of an agreement, strictly read.
#[wasm_bindgen]
pub fn agreement_fingerprint(agreement: &str) -> Result<String, JsError> {
    Agreement::from_wire(agreement)
        .and_then(|a| a.fingerprint())
        .map(|f| hex(&f))
        .map_err(refused)
}

/// Whether the agreement `next` cites `former`, and `former` allowed it. ⛔ It proves nothing about who invites: the six digits
/// are compared again.
#[wasm_bindgen]
pub fn agreement_cites(next: &str, former: &str) -> Result<bool, JsError> {
    let next = Agreement::from_wire(next).map_err(refused)?;
    let former = Agreement::from_wire(former).map_err(refused)?;
    Ok(former.is_cited_by(&next))
}

/// The invited side of one meeting.
#[wasm_bindgen]
pub struct MeetingGuest {
    guest: Guest,
    first: String,
    terms: Agreement,
    entered: Timestamp,
}

#[wasm_bindgen]
impl MeetingGuest {
    /// The person read the terms and said yes. `spent` is the list this device keeps of invitations that already served
    /// (one fingerprint a line). `random`: 152 bytes. The first step to send is [`MeetingGuest::first`].
    ///
    /// `acts_for` is read by the others: never an age, a child's name, or that somebody is one.
    #[allow(clippy::too_many_arguments)]
    #[wasm_bindgen(constructor)]
    pub fn new(
        invitation: &str,
        spent: &str,
        role: &str,
        nature: &str,
        acts_for: Option<String>,
        until: u64,
        now: u64,
        random: &mut [u8],
    ) -> Result<MeetingGuest, JsError> {
        let mut random = Random::of(random, 96 + STEP)?;
        let invitation = Invitation::from_wire(invitation).map_err(refused)?;
        let terms = invitation.terms().map_err(refused)?.clone();
        let spent = prints(spent)?;
        let hand = Hand::new(SigningKey::from_bytes(&random.take()), terms.zone);
        let yes = Yes {
            role: role.to_string(),
            nature: nature_of(nature)?,
            acts_for,
            until: Timestamp::from_raw(until),
        };
        let (exchange, value) = (random.take(), random.take());
        let (guest, first) = Guest::arrive(
            &invitation,
            &spent,
            hand,
            exchange,
            value,
            yes,
            Timestamp::from_raw(now),
            random.draw(),
        )
        .map_err(refused)?;
        Ok(MeetingGuest {
            guest,
            first,
            terms,
            entered: Timestamp::from_raw(now),
        })
    }

    /// The first step, to send. The same bytes each time.
    pub fn first(&self) -> String {
        self.first.clone()
    }

    /// Reads a step of the host; `random`: 56 bytes. Gives, in JSON, one of
    /// `{"next":"spend","spent":…,"envelope":…}` — ⛔ **store `spent` before sending `envelope`** —
    /// `{"next":"compare","digits":"……"}`, or `{"next":"seated",…,"seed":…}`.
    ///
    /// `spent` is the same list as before, **read again now**: another page may have used the invitation.
    pub fn receive(
        &mut self,
        envelope: &str,
        spent: &str,
        now: u64,
        random: &mut [u8],
    ) -> Result<String, JsError> {
        let draw = Random::of(random, STEP)?.draw();
        let next = self
            .guest
            .receive(envelope, &prints(spent)?, Timestamp::from_raw(now), draw)
            .map_err(refused)?;
        Ok(match next {
            GuestNext::Spend { spent, envelope } => {
                json!({"next": "spend", "spent": hex(&spent), "envelope": envelope})
            }
            GuestNext::Compare(digits) => json!({"next": "compare", "digits": digits}),
            GuestNext::Seated(s) => seated_json(&s),
        }
        .to_string())
    }

    /// The person's answer to the six digits; `random`: 56 bytes. The same: the step to send. Not the same: it throws
    /// `NotRecognised`, and the meeting is over.
    pub fn confirm(&mut self, same: bool, random: &mut [u8]) -> Result<String, JsError> {
        let draw = Random::of(random, STEP)?.draw();
        self.guest.confirm(same, draw).map_err(refused)
    }

    /// The member this guest became. The meeting ends here, and its object with it.
    pub fn member(self) -> Result<Member, JsError> {
        let other = self.terms.host.key;
        let exchange = self.terms.host.exchange;
        let (hand, secret) = self.guest.into_parts().map_err(refused)?;
        Ok(Member {
            hand: Box::new(hand),
            secret,
            side: Side::Guest,
            other,
            exchange,
            heard: Heard::default(),
            entered: self.entered,
            asked: Vec::new(),
        })
    }
}

/// The host's side: its keys first, for the terms name them; then the door, once the invitation is written.
#[wasm_bindgen]
pub struct MeetingHost {
    /// ⛔ Boxed, both: an object given up is moved, and what moves leaves a copy on the stack. A box leaves its address.
    hand: Box<Hand>,
    secret: Box<Zeroizing<[u8; 32]>>,
    door: Option<Door>,
    /// The acceptances this door gave a seat to.
    seated: Vec<SignedGesture>,
    heard: Heard,
    /// When the door opened: a place kept is counted from there.
    entered: Timestamp,
    asked: Vec<Return>,
}

#[wasm_bindgen]
impl MeetingHost {
    /// Draws nothing itself: `random` is 64 bytes, `zone` the 32 hexadecimal digits of a new zone.
    #[wasm_bindgen(constructor)]
    pub fn new(zone: &str, random: &mut [u8]) -> Result<MeetingHost, JsError> {
        let mut random = Random::of(random, 64)?;
        let zone = unhex::<16>(zone, "zone")?;
        Ok(MeetingHost {
            hand: Box::new(Hand::new(SigningKey::from_bytes(&random.take()), zone)),
            secret: Box::new(Zeroizing::new(random.take())),
            door: None,
            seated: Vec::new(),
            heard: Heard::default(),
            entered: Timestamp::from_raw(0),
            asked: Vec::new(),
        })
    }

    /// The signing key to write in the terms.
    pub fn key(&self) -> String {
        hex(&self.hand.public())
    }

    /// The exchange key to write in the terms.
    pub fn exchange(&self) -> String {
        hex(&exchange_public(**self.secret))
    }

    /// Accepts its own terms and opens the door. Gives the host's acceptance.
    pub fn open(
        &mut self,
        invitation: &str,
        nature: &str,
        until: u64,
        now: u64,
    ) -> Result<String, JsError> {
        if self.door.is_some() {
            return Err(named("the door is already open"));
        }
        let invitation = Invitation::from_wire(invitation).map_err(refused)?;
        let terms = invitation.terms().map_err(refused)?.clone();
        let act = Act::Accept {
            exchange: exchange_public(**self.secret),
            role: terms.host.role.clone(),
            nature: nature_of(nature)?,
            acts_for: None,
            until: Timestamp::from_raw(until),
        };
        let accept = self
            .hand
            .sign(&terms, act, Timestamp::from_raw(now))
            .map_err(refused)?;
        // The host's keys live in this object alone, and it opens one door: no list is needed to open none twice.
        let opened = BTreeSet::new();
        let door = Door::open(invitation, &opened, **self.secret, accept.clone());
        self.door = Some(door.map_err(refused)?);
        self.entered = Timestamp::from_raw(now);
        Ok(accept.to_wire())
    }

    fn door(&mut self) -> Result<(&Hand, &mut Door), JsError> {
        match &mut self.door {
            Some(door) => Ok((&self.hand, door)),
            None => Err(named("the door is not open")),
        }
    }

    fn told(next: HostNext) -> String {
        match next {
            HostNext::Answer { guest, envelope } => {
                json!({"next": "answer", "guest": hex(&guest), "envelope": envelope})
            }
            HostNext::Compare {
                guest,
                envelope,
                digits,
            } => json!({
                "next": "compare", "guest": hex(&guest), "envelope": envelope, "digits": digits,
            }),
            HostNext::Confirmed { guest } => json!({"next": "confirmed", "guest": hex(&guest)}),
        }
        .to_string()
    }

    /// Reads the first step of a guest; `random`: 88 bytes. `{"next":"answer","guest":…,"envelope":…}`.
    pub fn arrive(
        &mut self,
        envelope: &str,
        now: u64,
        random: &mut [u8],
    ) -> Result<String, JsError> {
        let mut random = Random::of(random, 32 + STEP)?;
        let (hand, door) = self.door()?;
        door.arrive(
            hand,
            envelope,
            random.take(),
            Timestamp::from_raw(now),
            random.draw(),
        )
        .map(MeetingHost::told)
        .map_err(refused)
    }

    /// Reads a later step; `random`: 56 bytes. `{"next":"compare",…,"digits":"……"}`: send `envelope`, show the digits,
    /// ask. `{"next":"confirmed",…}`: the guest's person said yes.
    pub fn receive(
        &mut self,
        envelope: &str,
        now: u64,
        random: &mut [u8],
    ) -> Result<String, JsError> {
        let draw = Random::of(random, STEP)?.draw();
        let (hand, door) = self.door()?;
        door.receive(hand, envelope, Timestamp::from_raw(now), draw)
            .map(MeetingHost::told)
            .map_err(refused)
    }

    /// The host's person answers for this guest: always asked.
    pub fn confirm(&mut self, guest: &str, same: bool) -> Result<(), JsError> {
        let guest = unhex::<32>(guest, "guest")?;
        self.door()?.1.confirm(&guest, same).map_err(refused)
    }

    /// Gives the seat, once both said yes; `random`: 56 bytes. The same JSON as the guest gets, with `envelope` to send.
    pub fn seat(
        &mut self,
        guest: &str,
        ticket: Option<String>,
        secret: Option<String>,
        now: u64,
        random: &mut [u8],
    ) -> Result<String, JsError> {
        let draw = Random::of(random, STEP)?.draw();
        let guest = unhex::<32>(guest, "guest")?;
        let door = self
            .door
            .as_mut()
            .ok_or_else(|| named("the door is not open"))?;
        let (envelope, seated) = door
            .seat(
                &mut self.hand,
                &guest,
                ticket,
                secret,
                Timestamp::from_raw(now),
                draw,
            )
            .map_err(refused)?;
        let mut told = seated_json(&seated);
        told["envelope"] = Value::from(envelope);
        self.seated.push(seated.guest);
        Ok(told.to_string())
    }

    /// Seals a gesture, terms or a message for **one** member of the zone, and no other text, with the keys `view` judged; `random`: 56 bytes, new for each
    /// recipient. A message of the protocol is judged as [`ZoneView::allowed`] does, `answered` being the question a reply
    /// answers. ⛔ Whose key it is, one believes the host.
    #[allow(clippy::too_many_arguments)]
    pub fn seal_to(
        &self,
        view: &mut ZoneView,
        to: &str,
        text: &str,
        answered: Option<String>,
        deadline: u64,
        now: u64,
        random: &mut [u8],
    ) -> Result<String, JsError> {
        view.seal_to(&self.hand, to, text, answered, deadline, now, random)
    }

    /// Opens what one member sealed with `seal_to`, **once**: again, it throws `Double`. ⛔ Ask [`ZoneView::allowed`] before
    /// using a message.
    pub fn open_from(
        &mut self,
        view: &ZoneView,
        sender: &str,
        envelope: &str,
        now: u64,
    ) -> Result<String, JsError> {
        let sender = unhex::<32>(sender, "sender")?;
        let now = Timestamp::from_raw(now);
        view.zone
            .open_from(&self.hand, &self.secret, &sender, envelope, now)
            .and_then(|text| self.heard.first(envelope, now).map(|()| text))
            .map_err(refused)
    }

    /// Renews what `rights` lists, one a line (`send:0`, `receive:1`), or nothing but its presence.
    pub fn renew(
        &mut self,
        agreement: &str,
        rights: &str,
        until: u64,
        now: u64,
    ) -> Result<String, JsError> {
        let act = Act::Renew {
            until: Timestamp::from_raw(until),
            rights: rights_of(rights)?,
        };
        self.sign(agreement, act, now)
    }

    /// Gives up every right but those listed; an empty list leaves the zone.
    pub fn withdraw(&mut self, agreement: &str, rights: &str, now: u64) -> Result<String, JsError> {
        let act = Act::Withdraw {
            rights: rights_of(rights)?,
        };
        self.sign(agreement, act, now)
    }

    /// Says that the zone may close.
    pub fn close(&mut self, agreement: &str, now: u64) -> Result<String, JsError> {
        self.sign(agreement, Act::Close, now)
    }

    /// Asks a key that says it comes back to prove it, on `connection`: the fingerprint of the new connection ([`connection_of`]
    /// its ticket), as the relay shows it to **this** device. `random`: 32 bytes. Gives `{"challenge":…,"until":…}` to send.
    /// One question for a connection while it lives (`Double`), and 8 in all (`Full`).
    pub fn ask_return(
        &mut self,
        connection: &str,
        now: u64,
        random: &mut [u8],
    ) -> Result<String, JsError> {
        ask_return(&mut self.asked, connection, now, random)
    }

    /// Who came back, once, as `{"key":…,"connection":…}`: that question then serves no more. ⛔ Cut its former connection, hand it the gestures it
    /// missed, then only content. An answer that fails throws, and cuts nothing.
    pub fn came_back(
        &mut self,
        view: &ZoneView,
        answer: &str,
        now: u64,
    ) -> Result<String, JsError> {
        came_back(&mut self.asked, view, answer, now)
    }

    fn sign(&mut self, agreement: &str, act: Act, now: u64) -> Result<String, JsError> {
        signed(&mut self.hand, agreement, act, now)
    }

    /// The member this host is towards one guest **this door has seated**, by the acceptance `seat` gave; any other throws
    /// `NotConfirmed`. The door closes with it: for a meeting of two. With several, keep
    /// this object, and use `seal_to` and `open_from`.
    pub fn member(self, accept: &str) -> Result<Member, JsError> {
        let accept = SignedGesture::from_wire(accept).map_err(refused)?;
        let Act::Accept { exchange, .. } = accept.gesture().act else {
            return Err(refused(ZoneRefusal::Malformed("do")));
        };
        if !self.seated.contains(&accept) {
            return Err(refused(ZoneRefusal::NotConfirmed));
        }
        Ok(Member {
            hand: self.hand,
            secret: self.secret,
            side: Side::Host,
            other: accept.gesture().key,
            exchange,
            heard: self.heard,
            entered: self.entered,
            asked: self.asked,
        })
    }
}

/// One member after the meeting: it seals for the other, opens what the other sealed, and signs its own gestures.
#[wasm_bindgen]
pub struct Member {
    /// ⛔ Boxed, both: an object given up is moved, and what moves leaves a copy on the stack. A box leaves its address.
    hand: Box<Hand>,
    secret: Box<Zeroizing<[u8; 32]>>,
    side: Side,
    other: [u8; 32],
    exchange: [u8; 32],
    heard: Heard,
    /// When this member's person said yes: a place kept is counted from there.
    entered: Timestamp,
    asked: Vec<Return>,
}

#[wasm_bindgen]
impl Member {
    /// Its public signing key.
    pub fn key(&self) -> String {
        hex(&self.hand.public())
    }

    /// Seals a text for the other, always in the same size; `random`: 56 bytes.
    pub fn seal(&self, text: &str, deadline: u64, random: &mut [u8]) -> Result<String, JsError> {
        let draw = Random::of(random, STEP)?.draw();
        let to = match self.side {
            Side::Host => Side::Guest,
            Side::Guest => Side::Host,
        };
        let deadline = Timestamp::from_raw(deadline);
        seal_matter(text, to, &self.exchange, &self.hand, deadline, draw).map_err(refused)
    }

    /// Opens what the other sealed, when its text carries a number that only grows. ⛔ **Whoever calls checks that number**: the same
    /// envelope opens again here. Nothing is listed, so nothing fills up. Too late throws `TooOld`.
    pub fn hear(&mut self, envelope: &str, now: u64) -> Result<String, JsError> {
        let now = Timestamp::from_raw(now);
        // The hour first: seen once, it counts, even when the envelope is then refused.
        self.heard.in_time(envelope, now).map_err(refused)?;
        open_matter(envelope, self.side, &self.secret, &self.other, now).map_err(refused)
    }

    /// Opens what the other sealed, and nobody else, **once**: the same envelope again throws `Double`.
    pub fn open(&mut self, envelope: &str, now: u64) -> Result<String, JsError> {
        let now = Timestamp::from_raw(now);
        open_matter(envelope, self.side, &self.secret, &self.other, now)
            .and_then(|text| self.heard.first(envelope, now).map(|()| text))
            .map_err(refused)
    }

    /// Seals a gesture, terms or a message for **one** member of the zone, and no other text, with the keys `view` judged; `random`: 56 bytes, new for each
    /// recipient. A message of the protocol is judged as [`ZoneView::allowed`] does, `answered` being the question a reply
    /// answers. ⛔ Whose key it is, one believes the host.
    #[allow(clippy::too_many_arguments)]
    pub fn seal_to(
        &self,
        view: &mut ZoneView,
        to: &str,
        text: &str,
        answered: Option<String>,
        deadline: u64,
        now: u64,
        random: &mut [u8],
    ) -> Result<String, JsError> {
        view.seal_to(&self.hand, to, text, answered, deadline, now, random)
    }

    /// Opens what one member sealed with `seal_to`, **once**: again, it throws `Double`. ⛔ Ask [`ZoneView::allowed`] before
    /// using a message.
    pub fn open_from(
        &mut self,
        view: &ZoneView,
        sender: &str,
        envelope: &str,
        now: u64,
    ) -> Result<String, JsError> {
        let sender = unhex::<32>(sender, "sender")?;
        let now = Timestamp::from_raw(now);
        view.zone
            .open_from(&self.hand, &self.secret, &sender, envelope, now)
            .and_then(|text| self.heard.first(envelope, now).map(|()| text))
            .map_err(refused)
    }

    /// Renews what `rights` lists, one a line (`send:0`, `receive:1`), or nothing but its presence.
    pub fn renew(
        &mut self,
        agreement: &str,
        rights: &str,
        until: u64,
        now: u64,
    ) -> Result<String, JsError> {
        let act = Act::Renew {
            until: Timestamp::from_raw(until),
            rights: rights_of(rights)?,
        };
        self.sign(agreement, act, now)
    }

    /// Gives up every right but those listed; an empty list leaves the zone.
    pub fn withdraw(&mut self, agreement: &str, rights: &str, now: u64) -> Result<String, JsError> {
        let act = Act::Withdraw {
            rights: rights_of(rights)?,
        };
        self.sign(agreement, act, now)
    }

    /// Says that the zone may close.
    pub fn close(&mut self, agreement: &str, now: u64) -> Result<String, JsError> {
        self.sign(agreement, Act::Close, now)
    }

    /// Asks a key that says it comes back to prove it, on `connection`: the fingerprint of the new connection ([`connection_of`]
    /// its ticket), as the relay shows it to **this** device. `random`: 32 bytes. Gives `{"challenge":…,"until":…}` to send.
    /// One question for a connection while it lives (`Double`), and 8 in all (`Full`).
    pub fn ask_return(
        &mut self,
        connection: &str,
        now: u64,
        random: &mut [u8],
    ) -> Result<String, JsError> {
        ask_return(&mut self.asked, connection, now, random)
    }

    /// Who came back, once, as `{"key":…,"connection":…}`: that question then serves no more. ⛔ Cut its former connection, hand it the gestures it
    /// missed, then only content. An answer that fails throws, and cuts nothing.
    pub fn came_back(
        &mut self,
        view: &ZoneView,
        answer: &str,
        now: u64,
    ) -> Result<String, JsError> {
        came_back(&mut self.asked, view, answer, now)
    }

    /// The text to store so that this place can be taken again after the page is loaded anew, **only if the person asked**.
    /// `wrap`: 32 bytes the page derives from a key it cannot read and a new salt, zeroed here; `random`: 24 bytes; `count`: one
    /// more than the last time; `beside`: what the application keeps in the same writing. For a host, in a zone of two and with both present only: throws `NotAllowed("host")` otherwise.
    ///
    /// ⛔ **Wait for the end of the storing** before sending what was signed, or using what was opened.
    #[allow(clippy::too_many_arguments)]
    pub fn keep(
        &self,
        view: &ZoneView,
        wrap: &mut [u8],
        count: u64,
        beside: &str,
        now: u64,
        random: &mut [u8],
    ) -> Result<String, JsError> {
        let wrap = Random::of(wrap, 32)?.take();
        let nonce = Random::of(random, 24)?.take();
        let keep = ToKeep {
            hand: &self.hand,
            exchange_secret: &self.secret,
            zone: &view.zone,
            heard: &self.heard,
            entered: self.entered,
            count,
            beside,
        };
        Kept::sealed(keep, wrap, nonce, Timestamp::from_raw(now)).map_err(refused)
    }

    /// Answers a host that asks this key to prove that it comes back. ⛔ `connection` is [`connection_of`] the
    /// ticket **this** page uses, never a value that came with the question.
    pub fn come_back(
        &self,
        view: &ZoneView,
        question: &str,
        connection: &str,
        now: u64,
    ) -> Result<String, JsError> {
        let wrong = || refused(ZoneRefusal::Malformed("question"));
        let read: Value = serde_json::from_str(question).map_err(|_| wrong())?;
        let asked = Return {
            challenge: unhex(read["challenge"].as_str().ok_or_else(wrong)?, "question")?,
            until: Timestamp::from_raw(read["until"].as_u64().ok_or_else(wrong)?),
            connection: unhex(connection, "connection")?,
        };
        self.hand
            .come_back(&view.zone, &asked, Timestamp::from_raw(now))
            .map_err(refused)
    }

    fn sign(&mut self, agreement: &str, act: Act, now: u64) -> Result<String, JsError> {
        signed(&mut self.hand, agreement, act, now)
    }
}

fn signed(hand: &mut Hand, agreement: &str, act: Act, now: u64) -> Result<String, JsError> {
    let terms = Agreement::from_wire(agreement).map_err(refused)?;
    hand.sign(&terms, act, Timestamp::from_raw(now))
        .map(|s| s.to_wire())
        .map_err(refused)
}

fn rights_of(text: &str) -> Result<Vec<Right>, JsError> {
    text.split_ascii_whitespace()
        .map(|w| {
            let (verb, rank) = w.split_once(':').unwrap_or((w, ""));
            match (verb, rank.parse()) {
                ("send", Ok(n)) => Ok(Right::Send(n)),
                ("receive", Ok(n)) => Ok(Right::Receive(n)),
                _ => Err(refused(ZoneRefusal::Malformed("rights"))),
            }
        })
        .collect()
}

/// The questions that live, one for each connection: a stranger that asks to come back does not undo the question of the true
/// member.
fn ask_return(
    asked: &mut Vec<Return>,
    connection: &str,
    now: u64,
    random: &mut [u8],
) -> Result<String, JsError> {
    let question = Return {
        challenge: Random::of(random, 32)?.take(),
        until: Timestamp::from_raw(now.saturating_add(RETURN_MAX)),
        connection: unhex(connection, "connection")?,
    };
    asked.retain(|q| q.until.raw() > now);
    if asked.iter().any(|q| q.connection == question.connection) {
        return Err(refused(ZoneRefusal::Double));
    }
    if asked.len() == RETURNS_MAX {
        return Err(refused(ZoneRefusal::Full));
    }
    let told = json!({"challenge": hex(&question.challenge), "until": question.until.raw()});
    asked.push(question);
    Ok(told.to_string())
}

fn came_back(
    asked: &mut Vec<Return>,
    view: &ZoneView,
    answer: &str,
    now: u64,
) -> Result<String, JsError> {
    let now = Timestamp::from_raw(now);
    for n in 0..asked.len() {
        if let Ok(key) = view.zone.came_back(answer, &asked[n], now) {
            let connection = hex(&asked.remove(n).connection);
            return Ok(json!({"key": hex(&key), "connection": connection}).to_string());
        }
    }
    Err(refused(ZoneRefusal::Refused))
}

/// The fingerprint of a connection, from the ticket drawn for it (spec/16).
#[wasm_bindgen]
pub fn connection_of(ticket: &str) -> Result<String, JsError> {
    ad_hoc_ab_ante_zone::connection_of(ticket)
        .map(|c| hex(&c))
        .map_err(refused)
}

/// A place taken again: its member, its zone, and what the application had stored beside.
#[wasm_bindgen]
pub struct Resumed {
    member: Option<Member>,
    view: Option<ZoneView>,
    beside: String,
    count: u64,
}

#[wasm_bindgen]
impl Resumed {
    /// Reads what [`Member::keep`] gave. `seen`: the last count this page remembers, 0 if none. **When it throws, erase
    /// what was stored**, except on `count`: it may be a new yes, given in another tab.
    #[wasm_bindgen(constructor)]
    pub fn new(kept: &str, wrap: &mut [u8], seen: u64, now: u64) -> Result<Resumed, JsError> {
        let wrap = Random::of(wrap, 32)?.take();
        let kept = Kept::opened(kept, wrap, seen, Timestamp::from_raw(now)).map_err(refused)?;
        let unknown = || refused(ZoneRefusal::UnknownTerms);
        let host = &kept.zone.revisions().next().ok_or_else(unknown)?.host;
        // The side and the other come from what was signed, never from what the application kept beside.
        let own = kept.hand.public();
        let (side, other, exchange) = if own == host.key {
            let now = Timestamp::from_raw(now);
            let seats = kept.zone.members();
            let guest = seats.iter().find(|s| s.key != own && s.present(now));
            let guest = guest.ok_or_else(unknown)?;
            (Side::Host, guest.key, guest.exchange)
        } else {
            (Side::Guest, host.key, host.exchange)
        };
        Ok(Resumed {
            member: Some(Member {
                hand: Box::new(kept.hand),
                secret: kept.exchange_secret,
                side,
                other,
                exchange,
                heard: kept.heard,
                entered: kept.entered,
                asked: Vec::new(),
            }),
            view: Some(ZoneView { zone: kept.zone }),
            beside: kept.beside,
            count: kept.count,
        })
    }

    /// The member, once.
    pub fn member(&mut self) -> Option<Member> {
        self.member.take()
    }

    /// Its view of the zone, once.
    pub fn view(&mut self) -> Option<ZoneView> {
        self.view.take()
    }

    /// What the application had stored beside.
    pub fn beside(&self) -> String {
        self.beside.clone()
    }

    /// The count of this text.
    pub fn count(&self) -> u64 {
        self.count
    }
}

fn message_of(text: &str) -> Result<Message, JsError> {
    Message::from_wire(text).map_err(|e| named(&format!("{e:?}")))
}

fn question(text: Option<String>) -> Result<Option<SolicitationMsg>, JsError> {
    match text.as_deref().map(message_of).transpose()? {
        None => Ok(None),
        Some(Message::Solicitation(m)) => Ok(Some(m)),
        Some(_) => Err(refused(ZoneRefusal::NotAllowed("solicitation"))),
    }
}

/// The zone as this device judges it: from the signatures it received, never from the host's word.
#[wasm_bindgen]
pub struct ZoneView {
    zone: Zone,
}

#[wasm_bindgen]
impl ZoneView {
    /// The zone of a first agreement, as judged by the device whose public signing key is `own` ([`Member::key`]).
    #[wasm_bindgen(constructor)]
    pub fn new(first: &str, own: &str) -> Result<ZoneView, JsError> {
        let own = unhex::<32>(own, "own")?;
        Agreement::from_wire(first)
            .and_then(|a| Zone::new(a, own))
            .map(|zone| ZoneView { zone })
            .map_err(refused)
    }

    /// The zone as [`ZoneView::state`] gave it. It holds no key.
    pub fn restored(state: &str) -> Result<ZoneView, JsError> {
        Zone::restored(state)
            .map(|zone| ZoneView { zone })
            .map_err(refused)
    }

    /// What to store after each change.
    pub fn state(&self) -> Result<String, JsError> {
        self.zone.state().map_err(refused)
    }

    /// Learns a revision, and applies the gestures that came before it.
    pub fn learn(&mut self, agreement: &str, now: u64) -> Result<(), JsError> {
        let read = Agreement::from_wire(agreement).map_err(refused)?;
        self.zone.learn(read).map_err(refused)?;
        self.zone.settle(Timestamp::from_raw(now));
        Ok(())
    }

    /// Takes a signed gesture, verified here. False: it was already there.
    pub fn receive(&mut self, signed: &str, now: u64) -> Result<bool, JsError> {
        let read = SignedGesture::from_wire(signed).map_err(refused)?;
        self.zone
            .receive(read, Timestamp::from_raw(now))
            .map_err(refused)
    }

    /// The fields in which a revision allows more than the terms in force **here**, one a line: what a person is shown.
    pub fn widens(&self, agreement: &str) -> Result<String, JsError> {
        let read = Agreement::from_wire(agreement).map_err(refused)?;
        Ok(self.zone.widens(&read).join("\n"))
    }

    /// The rights a yes to this revision, in this role, would give back after they were given up, one a line: shown
    /// beside [`ZoneView::widens`].
    pub fn regained(&self, agreement: &str, role: &str) -> Result<String, JsError> {
        let read = Agreement::from_wire(agreement).map_err(refused)?;
        let words: Vec<String> = self
            .zone
            .regained(&read, role)
            .iter()
            .map(|r| r.word())
            .collect();
        Ok(words.join("\n"))
    }

    /// What holds at this instant, in JSON: the terms in force, the members, who was left out, who hosts, whether it is
    /// closed.
    pub fn holds(&mut self, now: u64) -> Result<String, JsError> {
        let now = Timestamp::from_raw(now);
        self.zone.settle(now);
        let members: Vec<Value> = self
            .zone
            .members()
            .iter()
            .map(|s| {
                let rights: Vec<String> = s.rights.iter().map(|r| r.word()).collect();
                json!({
                    "key": hex(&s.key), "role": s.role, "nature": s.nature.word(), "for": s.acts_for,
                    "until": s.until.raw(), "rights": rights, "present": s.present(now), "left": s.left,
                })
            })
            .collect();
        let (host, address) = self.zone.host();
        let left_out: Vec<String> = self.zone.left_out().iter().map(|k| hex(k)).collect();
        let closed = self.zone.closed(now).map(|c| match c {
            Closed::Deadline => "deadline",
            Closed::Members => "members",
            Closed::Role => "role",
        });
        Ok(json!({
            "revision": self.zone.in_force().map(|a| a.revision),
            "members": members, "left_out": left_out,
            "host": hex(&host), "address": address, "closed": closed,
        })
        .to_string())
    }

    /// Throws unless **the agreement allows** this exact message, now, from `sender` to each of `recipients` (one key a
    /// line). The person's yes and the address stay the application's. `answered` is the question a reply answers.
    pub fn allowed(
        &self,
        sender: &str,
        message: &str,
        answered: Option<String>,
        recipients: &str,
        now: u64,
    ) -> Result<(), JsError> {
        let asked = question(answered)?;
        let recipients = recipients
            .split_ascii_whitespace()
            .map(|k| unhex::<32>(k, "recipient"))
            .collect::<Result<Vec<_>, _>>()?;
        self.zone
            .allowed(
                &unhex::<32>(sender, "sender")?,
                &message_of(message)?,
                asked.as_ref(),
                &recipients,
                Timestamp::from_raw(now),
            )
            .map_err(refused)
    }
}

impl ZoneView {
    #[allow(clippy::too_many_arguments)]
    fn seal_to(
        &mut self,
        hand: &Hand,
        to: &str,
        text: &str,
        answered: Option<String>,
        deadline: u64,
        now: u64,
        random: &mut [u8],
    ) -> Result<String, JsError> {
        let draw = Random::of(random, STEP)?.draw();
        let to = unhex::<32>(to, "recipient")?;
        let asked = question(answered)?;
        let (deadline, now) = (Timestamp::from_raw(deadline), Timestamp::from_raw(now));
        self.zone
            .seal_to(hand, &to, text, asked.as_ref(), deadline, draw, now)
            .map_err(refused)
    }
}
