//! The demonstration (A198, `examples/browser-demo/`): the whole protocol in two times four clicks, played by the crate itself.
//!
//! User 1 is ad hoc — what one brings; User 2 is ab ante — what one prepares for someone. Each click calls the core
//! as a consumer would, and says what happened and what crossed the gate, written as the HTTP binding writes it
//! (`ad-hoc-ab-ante-http`). Nothing leaves the page: the gate is simulated here, the signature is computed and
//! verified here, with a key derived in the page.

use ad_hoc_ab_ante_core::{
    reconcile, Actor, Audience, Authority, Consent, ConsentKind, Crystallization, Entry,
    Enumerable, Expected, Expiry, Journal, Lapse, Noticed, Observant, ObservationLevel, Provenance,
    Reason, Recipient, Reducer, Resolution, Seed, Space, Statement, Timestamp,
};
use ad_hoc_ab_ante_http::{
    check_expected, sign, verify, Message, Notice, Origin, Outcome, Reply, SolicitationMsg,
    StatementMsg, TOLERANCE_S,
};
use serde_json::{json, Value};
use wasm_bindgen::prelude::*;

/// What a person answers in the demonstration — a closed list (A59).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum YesNo {
    /// Yes.
    Yes,
    /// No.
    No,
}

impl Enumerable for YesNo {
    fn all() -> &'static [Self] {
        &[YesNo::Yes, YesNo::No]
    }
}

impl Expected for YesNo {}

/// One question, one key: the demonstration's two people speak of the same thing.
struct OneQuestion;

impl Reducer<String> for OneQuestion {
    type State = Vec<String>;
    type Key = &'static str;

    fn initial(&self) -> Self::State {
        Vec::new()
    }

    fn fold(&self, state: &mut Self::State, _entry: &Entry<String>, payload: &String) {
        state.push(payload.clone());
    }

    fn key(&self, _payload: &String) -> Self::Key {
        "the-question"
    }

    fn key_said(&self, _said: &str) -> Option<Self::Key> {
        Some("the-question")
    }
}

const SPACE: &str = "board.effect:demo";
const ASK_SPACE: &str = "board.solicitation:demo";
const ANSWER_TOKEN: &str = "answer-demo";
const DEADLINE_S: u64 = 60;

/// The two people, the collective and the gate — the whole demonstration's state.
#[wasm_bindgen]
pub struct Demo {
    user1: Journal<String>,
    user2: Journal<String>,
    collective: Vec<Statement>,
    noticed: Option<Noticed>,
    asked: Option<SolicitationMsg>,
    asked_at: u64,
    answered: bool,
    seed: u64,
    sequence: u64,
    key: [u8; 32],
}

fn ticket() -> ad_hoc_ab_ante_core::WriteTicket {
    Authority::InProcess
        .ticket(&Resolution::fresh())
        .expect("in process, the authority is always at hand")
}

fn space() -> Space {
    Space::parse(SPACE)
}

#[wasm_bindgen]
impl Demo {
    /// A fresh demonstration. `key_seed` derives the gate's signing key in the page; nothing is written in clear.
    #[wasm_bindgen(constructor)]
    pub fn new(key_seed: u32) -> Demo {
        let mut key = [0u8; 32];
        for (i, b) in key.iter_mut().enumerate() {
            *b = (key_seed.rotate_left(i as u32) as u8) ^ (i as u8).wrapping_mul(31);
        }
        Demo {
            user1: Journal::new(space()),
            user2: Journal::new(space()),
            collective: Vec::new(),
            noticed: None,
            asked: None,
            asked_at: 0,
            answered: false,
            seed: 1,
            sequence: 0,
            key,
        }
    }

    fn crossing(&mut self, message: Message, direction: &str, now: u64) -> Value {
        self.sequence += 1;
        let id = format!("w-{}", self.sequence);
        // A219 — a message the writer refuses does not cross: the demonstration shows the refusal by its name.
        let body = match message.to_wire() {
            Ok(body) => body,
            Err(refusal) => {
                return json!({"direction": direction, "kind": message.kind(),
                              "refused": refusal.to_string()})
            }
        };
        let signature = match sign(&self.key, &id, now, &body) {
            Ok(signature) => signature,
            Err(refusal) => {
                return json!({"direction": direction, "kind": message.kind(),
                              "refused": refusal.to_string()})
            }
        };
        let verified = verify(
            &self.key,
            &id,
            &now.to_string(),
            &signature,
            &body,
            now,
            TOLERANCE_S,
        )
        .is_ok();
        json!({"direction": direction, "half": message.half().word(), "kind": message.kind(),
               "webhook_id": id, "signature": signature, "verified": verified, "body": body})
    }

    fn next_seed(&mut self) -> Seed {
        self.seed += 1;
        Seed(self.seed)
    }

    fn statement_of(&self, author: &str, said: &str) -> Message {
        Message::Statement(StatementMsg {
            receipt: None,
            id: format!("st-{}", self.sequence + 1),
            session_id: "demo".into(),
            author: author.into(),
            content: said.into(),
            space: SPACE.into(),
            thread: Default::default(),
        })
    }

    /// Click 1 — User 1 writes: a ticket, an entry chained in their own journal, by hand. Nothing leaves.
    pub fn write(&mut self, text: &str) -> String {
        let seed = self.next_seed();
        let e = self.user1.record(
            ticket(),
            Actor("user-1".into()),
            None,
            Provenance::ByHand,
            seed,
            text.to_string(),
        );
        json!({"click": 1, "who": "user-1", "half": "ad_hoc", "did": "wrote in their own journal",
               "entry": e.id.hex(), "rank": e.rank.0, "wire": []})
        .to_string()
    }

    /// Click 2 — User 1 says yes to publishing: a consent, a crystallization, a statement the collective reads.
    pub fn publish(&mut self, now: u64) -> String {
        let Some(entry) = self.user1.entries().last().cloned() else {
            return json!({"click": 2, "refused": "nothing written yet"}).to_string();
        };
        let consent = Consent::granted(ConsentKind::Publish, None);
        let said = match &entry.body {
            ad_hoc_ab_ante_core::Body::Said(s) => s.clone(),
            _ => String::new(),
        };
        // The yes covers the sentence on the page, and nothing else (A221).
        let c =
            match Crystallization::from(&consent, &entry, &said, space(), Timestamp::from_raw(now))
            {
                Ok(c) => c,
                Err(r) => return json!({"click": 2, "refused": r.to_string()}).to_string(),
            };
        self.collective.push(Statement {
            author: Actor("user-1".into()),
            said: said.clone(),
            space: space(),
        });
        let m = self.statement_of("user-1", &said);
        let wire = self.crossing(m, "read by a receiver (pull)", now);
        json!({"click": 2, "who": "user-1", "half": "ad_hoc", "did": "consented, crystallized, published",
               "crystallized": c.entry().hex(), "wire": [wire]})
        .to_string()
    }

    /// Click 3 — User 2 looks: an observation ticket, a notice that knocks and carries nothing.
    pub fn look(&mut self, now: u64) -> String {
        let observant =
            Observant::ephemeral(Authority::InProcess.observe(ObservationLevel::Preparation));
        self.noticed = Some(observant.notice());
        let m = Message::Notice(Notice {
            id: "n-1".into(),
            space: ASK_SPACE.into(),
            fingerprint: "0001".into(),
        });
        let wire = self.crossing(m, "pushed", now);
        json!({"click": 3, "who": "user-2", "half": "ab_ante", "did": "looked: a notice that carries nothing",
               "wire": [wire]})
        .to_string()
    }

    /// Click 4 — User 2 asks User 1: an addressed solicitation, built only from the notice, with its reason, its
    /// expected reply and its expiry (60 s, then remind).
    pub fn ask(&mut self, now: u64) -> String {
        let Some(noticed) = self.noticed.take() else {
            return json!({"click": 4, "refused": "to address someone, one must have looked (A54)"}).to_string();
        };
        let expiry = Expiry {
            deadline: Timestamp::from_raw(now + DEADLINE_S),
            lapse: Lapse::Remind,
        };
        let _audience: Audience<YesNo> = Audience::addressed(
            noticed,
            Recipient::Person(Actor("user-1".into())),
            expiry,
            Reason("your_turn".into()),
            YesNo::Yes,
        );
        let s = SolicitationMsg {
            id: "s-1".into(),
            space: ASK_SPACE.into(),
            recipient: Recipient::Person(Actor("user-1".into())),
            reason: "your_turn".into(),
            expected: vec!["yes".into(), "no".into()],
            codes: Default::default(),
            expiry,
            sentence: None,
            answer: Some(ANSWER_TOKEN.into()),
            follows: None,
            thread: Default::default(),
        };
        self.asked = Some(s.clone());
        self.asked_at = now;
        let wire = self.crossing(Message::Solicitation(s), "pushed", now);
        json!({"click": 4, "who": "user-2", "half": "ab_ante", "did": "asked User 1, until the expiry",
               "deadline": now + DEADLINE_S, "wire": [wire]})
        .to_string()
    }

    /// No click — the expiry, read at `now`: without an answer, a NEW solicitation follows the old one (A191).
    pub fn lapse(&mut self, now: u64) -> String {
        let Some(asked) = self.asked.clone() else {
            return json!({"lapsed": false}).to_string();
        };
        if self.answered || asked.expiry.on_lapse(Timestamp::from_raw(now)).is_none() {
            return json!({"lapsed": false}).to_string();
        }
        let next = SolicitationMsg {
            id: format!("{}-again", asked.id),
            follows: Some(asked.id.clone()),
            expiry: Expiry {
                deadline: Timestamp::from_raw(now + DEADLINE_S),
                lapse: Lapse::Proceed,
            },
            ..asked
        };
        self.asked = Some(next.clone());
        let wire = self.crossing(
            Message::Solicitation(next),
            "pushed (a suite, no click)",
            now,
        );
        json!({"lapsed": true, "did": "reminded: a new solicitation that follows the old one", "wire": [wire]})
            .to_string()
    }

    /// Click 5 — User 1 replies, through the ad hoc door, with their own id; read against what was expected.
    pub fn reply(&mut self, now: u64) -> String {
        let Some(asked) = self.asked.clone() else {
            return json!({"click": 5, "refused": "nothing was asked"}).to_string();
        };
        let r = Reply {
            id: "r-1".into(),
            solicitation: asked.id.clone(),
            answer: ANSWER_TOKEN.into(),
            outcome: Outcome::Accept,
            expected: Some("yes".into()),
            codes: Default::default(),
            sentence: None,
            provenance: Origin::Dictated,
            thread: Default::default(),
        };
        let checked = check_expected(&r, &asked).is_ok();
        self.answered = true;
        let seed = self.next_seed();
        self.user1.record(
            ticket(),
            Actor("user-1".into()),
            None,
            Provenance::ByHand,
            seed,
            "yes".into(),
        );
        let wire = self.crossing(Message::Reply(r), "came in", now);
        json!({"click": 5, "who": "user-1", "half": "ad_hoc", "did": "replied yes, with their own id",
               "expected_checked": checked, "wire": [wire]})
        .to_string()
    }

    /// Click 6 — User 2 decides otherwise. The decision goes to the collective and to the observant, NEVER to User 1:
    /// an addressed audience is built only from a notice, and a decision has none (A54).
    pub fn decide(&mut self, text: &str, now: u64) -> String {
        let seed = self.next_seed();
        let e = self.user2.record(
            ticket(),
            Actor("user-2".into()),
            None,
            Provenance::ByHand,
            seed,
            text.to_string(),
        );
        let consent = Consent::granted(ConsentKind::Publish, None);
        let published =
            Crystallization::from(&consent, &e, text, space(), Timestamp::from_raw(now)).is_ok();
        self.collective.push(Statement {
            author: Actor("user-2".into()),
            said: text.into(),
            space: space(),
        });
        let m = self.statement_of("user-2", text);
        let statement = self.crossing(m, "read by a receiver (pull)", now);
        let notice = self.crossing(
            Message::Notice(Notice {
                id: "n-2".into(),
                space: SPACE.into(),
                fingerprint: "0002".into(),
            }),
            "pushed by the observant",
            now,
        );
        json!({"click": 6, "who": "user-2", "half": "ab_ante", "did": "decided otherwise, published",
               "published": published,
               "refused": "decision → User 1: inexpressible, an addressed audience needs a notice (A54)",
               "wire": [statement, notice]})
        .to_string()
    }

    /// Click 7 — User 1 sees both: their entry beside User 2's statement, the same size, no button to merge (A50).
    pub fn see_both(&self) -> String {
        let pairs: Vec<Value> = reconcile(&self.user1, &self.collective, &OneQuestion)
            .into_iter()
            .map(|s| {
                let mine = match &s.mine.body {
                    ad_hoc_ab_ante_core::Body::Said(p) => p.clone(),
                    _ => String::new(),
                };
                json!({"mine": mine, "theirs": s.theirs.said, "theirs_author": s.theirs.author.0})
            })
            .collect();
        json!({"click": 7, "who": "user-1", "half": "ad_hoc", "did": "saw both, side by side — nothing merges",
               "side_by_side": pairs, "wire": []})
        .to_string()
    }

    /// Click 8 — User 2 withdraws: undoing is ADDING a compensation, one entry more (A39).
    pub fn withdraw(&mut self, now: u64) -> String {
        let seed = self.next_seed();
        match self.user2.undo(ticket(), Actor("user-2".into()), seed) {
            Ok(e) => {
                let m = self.statement_of("user-2", "withdrawn");
                let wire = self.crossing(m, "read by a receiver (pull)", now);
                json!({"click": 8, "who": "user-2", "half": "ab_ante", "did": "withdrew by adding an entry",
                       "entries": self.user2.entries().len(), "compensation": e.id.hex(), "wire": [wire]})
                .to_string()
            }
            Err(r) => json!({"click": 8, "refused": r.to_string()}).to_string(),
        }
    }
}
