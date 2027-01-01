//! Projection — **lossy, and that is correct**.
//!
//! What crosses towards the collective fits in four fields. The rest — seed, rank, predecessor's
//! digest, provenance, waypoints — stays in the local journal.
//!
//! **A consequence to state unsoftened**: what has crossed is not undone by a local undo. Undoing a
//! collective contribution is **one entry more, not one entry less**.

use crate::session::Session;
use crate::transport::Tool;
use ad_hoc_ab_ante_core::{Body, Crystallization, Entry, Utterance};

use ad_hoc_ab_ante_core::Space;

/// The outgoing payload — **four fields, not one more**.
///
/// No functional key is added to the contract. Solicitations, replies, objections, relays and
/// validations are expressed in `content` and steered by `space`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export, export_to = "../../../packages/types/"))]
pub struct Outgoing {
    /// The session.
    pub session_id: String,
    /// The author, kept for legibility — **never a proof**.
    pub author: String,
    /// The sentence, exactly as it will be read aloud.
    pub content: String,
    /// Where it is filed.
    pub space: String,
}

impl Outgoing {
    /// The names of the fields that cross, in order.
    ///
    /// **The TypeScript bindings cover this type only**, and that is deliberate: a TypeScript
    /// consumer touches the protocol **at the frontier**, not at the journal. Exporting the
    /// internals would give away what projection exists precisely to keep from crossing.
    ///
    /// Serves the conformity trial: *no new key*.
    pub const FIELDS: [&'static str; 4] = ["session_id", "author", "content", "space"];

    /// The four fields on the wire (A195): one JSON object, **its keys in this order and no other** — the order is part
    /// of the shape, so a reader that checks the shape reads the raw text, never a sorted map. The same bytes from
    /// every implementation: `projection.wire` in the vectors.
    pub fn to_wire(&self) -> String {
        format!(
            r#"{{"session_id":{},"author":{},"content":{},"space":{}}}"#,
            json_string(&self.session_id),
            json_string(&self.author),
            json_string(&self.content),
            json_string(&self.space)
        )
    }
}

/// A JSON string literal — RFC 8259's escapes, the short ones where they exist, as the HTTP binding writes them (the binding carries no serialiser).
fn json_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str(r#"\""#),
            '\\' => out.push_str(r"\\"),
            '\n' => out.push_str(r"\n"),
            '\r' => out.push_str(r"\r"),
            '\t' => out.push_str(r"\t"),
            '\u{8}' => out.push_str(r"\b"),
            '\u{c}' => out.push_str(r"\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!(r"\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Projects a local entry towards what will cross.
///
/// Two outcomes that are not conflated, and that is deliberate:
///
/// - `Ok(None)` for a **compensation**: *a local undo does not cross.* What was said to the
///   collective is undone at the collective, by one contribution more.
/// - `Err(..)` for a **protocol space**: this route does not lead there. Only
///   [`crate::StatusEmission`] does, and its route has no place for what established the status.
///
/// *A refusal and an absence would return the same silence if they shared one outcome.*
pub fn project<P, U>(
    session: &Session,
    crystallization: &Crystallization,
    entry: &Entry<P>,
    utter: &U,
) -> Result<Option<Outgoing>, ProjectionRefusal>
where
    U: Utterance<P>,
{
    // ⛔ Three doors, in this order, each held by the type or named by the refusal (A178):
    //    ① the SESSION has the right to write — without elicitation, nothing crosses;
    //    ② the CRYSTALLIZATION covers this entry — or its compensation;
    //    ③ the space comes from the consented crystallization, never from a free string — and the
    //      protocol
    //       still refuses to route its own spaces there.
    session
        .allows(Tool::Write)
        .map_err(ProjectionRefusal::NotAllowed)?;
    let covered = entry.id == *crystallization.entry()
        || matches!(&entry.body, Body::Undone(r) if *r == crystallization.rank());
    if !covered {
        return Err(ProjectionRefusal::WrongEntry {
            crystallized: *crystallization.entry(),
            given: entry.id,
        });
    }
    let space = crystallization.space().as_text();
    let session_id = session.id().0.as_str();
    if is_reserved(&space) {
        return Err(ProjectionRefusal::ReservedSpace {
            space: space.to_string(),
        });
    }
    Ok(match &entry.body {
        Body::Said(p) => {
            // ⛔ ④ Uttered ONCE: the sentence compared is the very one that leaves (A221).
            let content = utter.say(p);
            if !crystallization.covers(&entry.author.0, &content) {
                return Err(ProjectionRefusal::NotWhatWasShown { given: entry.id });
            }
            Some(Outgoing {
                session_id: session_id.to_string(),
                author: entry.author.0.clone(),
                content,
                space: space.to_string(),
            })
        }
        Body::Undone(_) => None,
    })
}

/// What ordinary projection refuses.
///
/// The binding refuses **closed** and **names the cause**: it does not write elsewhere, does not
/// degrade.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ProjectionRefusal {
    /// The space aimed at belongs to the protocol: only [`crate::StatusEmission`] leads there.
    ReservedSpace {
        /// The space aimed at.
        space: String,
    },
    /// The entry presented is neither the one that crystallized nor its compensation (A178).
    WrongEntry {
        /// What the crystallization covers.
        crystallized: ad_hoc_ab_ante_core::EntryId,
        /// What was presented.
        given: ad_hoc_ab_ante_core::EntryId,
    },
    /// What is about to leave is not what the person was shown: another sentence or another author (A221).
    NotWhatWasShown {
        /// The entry presented.
        given: ad_hoc_ab_ante_core::EntryId,
    },
    /// The session has no right to write — without elicitation, nothing crosses (A178).
    NotAllowed(crate::session::SessionRefusal),
}

impl core::fmt::Display for ProjectionRefusal {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            ProjectionRefusal::WrongEntry {
                crystallized,
                given,
            } => write!(
                f,
                "projection refused: the crystallization covers entry {} and {} is presented. Only what \
                 crystallized crosses - or its withdrawal.",
                crystallized.hex(),
                given.hex()
            ),
            ProjectionRefusal::NotWhatWasShown { given } => write!(
                f,
                "projection refused: what entry {} is about to say is not what the person was shown when they \
                 said yes. Show it again, and ask again.",
                given.hex()
            ),
            ProjectionRefusal::NotAllowed(r) => write!(f, "projection refused: {r}"),
            ProjectionRefusal::ReservedSpace { space } => write!(
                f,
                "projection refused towards `{space}`: this space belongs to the protocol. An ordinary \
                 entry does not lead there - a rule status is emitted by `StatusEmission`, \
                 whose route has no place for what established the status.",
            ),
        }
    }
}

impl std::error::Error for ProjectionRefusal {}

/// True if this space belongs to the protocol and therefore accepts no ordinary projection.
pub(crate) fn is_reserved(space: &str) -> bool {
    Space::parse(space).is_protocol()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::{Attachment, Capabilities, SessionId};
    use ad_hoc_ab_ante_core::{
        Actor, Authority, Body, Consent, ConsentKind, Crystallization, Entry, Journal, Provenance,
        Resolution, Seed, Space, Timestamp, WriteTicket,
    };

    struct InFrench;
    impl Utterance<String> for InFrench {
        fn say(&self, p: &String) -> String {
            format!("Je propose : {p}.")
        }
    }

    fn ticket() -> WriteTicket {
        Authority::InProcess.ticket(&Resolution::fresh()).unwrap()
    }

    fn session() -> Session {
        Session::open(
            SessionId("s-1".into()),
            Capabilities { elicitation: true },
            Attachment::Attached,
        )
        .expect("an attached session with elicitation opens")
    }

    fn crystallization(e: &Entry<String>, space: &str) -> Crystallization {
        let yes = Consent::granted(ConsentKind::Publish, None);
        Crystallization::from(
            &yes,
            e,
            &match &e.body {
                Body::Said(p) => InFrench.say(p),
                Body::Undone(_) => String::new(),
            },
            Space::parse(space),
            Timestamp::from_raw(0),
        )
        .expect("the consent to publish is given")
    }

    fn journal() -> Journal<String> {
        Journal::new(Space::parse("lms.tient:barrage"))
    }

    #[test]
    fn four_fields_not_one_more() {
        assert_eq!(Outgoing::FIELDS.len(), 4);
        assert_eq!(
            Outgoing::FIELDS,
            ["session_id", "author", "content", "space"]
        );
    }

    #[test]
    fn the_sentence_comes_from_the_consumer_not_the_crate() {
        let mut j = journal();
        let e = j.record(
            ticket(),
            Actor("moi".into()),
            None,
            Provenance::ByHand,
            Seed(1),
            "relever la vanne".into(),
        );
        let o = project(
            &session(),
            &crystallization(&e, &j.space().as_text()),
            &e,
            &InFrench,
        )
        .expect("a product space is not refused")
        .expect("a statement crosses");
        assert_eq!(o.content, "Je propose : relever la vanne.");
        assert_eq!(o.space, "lms.tient:barrage");
        assert_eq!(o.author, "moi");
    }

    #[test]
    fn the_rest_of_the_journal_does_not_cross() {
        let mut j = journal();
        let e = j.record(
            ticket(),
            Actor("moi".into()),
            None,
            Provenance::Hypothesis,
            Seed(4242),
            "an idea".into(),
        );
        let o = project(
            &session(),
            &crystallization(&e, &j.space().as_text()),
            &e,
            &InFrench,
        )
        .expect("a product space is not refused")
        .expect("a statement crosses");
        let whole = format!("{o:?}");
        assert!(!whole.contains("4242"), "the seed does not cross: {whole}");
        assert!(
            !whole.contains("Hypothesis"),
            "the provenance does not cross: {whole}"
        );
        assert!(
            !whole.contains(&e.id.hex()),
            "the identifier does not cross"
        );
    }

    #[test]
    fn a_local_undo_does_not_cross() {
        // Undoing a collective contribution is one entry more, not one less.
        let mut j = journal();
        j.record(
            ticket(),
            Actor("moi".into()),
            None,
            Provenance::ByHand,
            Seed(1),
            "a".into(),
        );
        let compensation = j.undo(ticket(), Actor("moi".into()), Seed(2)).unwrap();
        assert!(project(
            &session(),
            &crystallization(&compensation, &j.space().as_text()),
            &compensation,
            &InFrench
        )
        .expect("not a refusal")
        .is_none());
    }
    #[test]
    fn without_elicitation_nothing_crosses() {
        // ⛳ The session exists, the crystallization is consented, the entry is the right one: only
        //    the session door refuses — and it says so under its own name.
        let without = Session::open(
            SessionId("s-0".into()),
            Capabilities { elicitation: false },
            Attachment::Attached,
        )
        .unwrap();
        let mut j = journal();
        let e = j.record(
            ticket(),
            Actor("moi".into()),
            None,
            Provenance::ByHand,
            Seed(1),
            "x".into(),
        );
        let r = project(
            &without,
            &crystallization(&e, "lms.tient:barrage"),
            &e,
            &InFrench,
        )
        .unwrap_err();
        assert!(matches!(r, ProjectionRefusal::NotAllowed(_)), "{r}");
        // ⛳ The refusal names the GESTURE and the CAUSE — not the word "elicitation": "this client
        //    cannot solicit the human". That is the sentence a port will read; that is what we try.
        assert!(r.to_string().contains("solicit"), "{r}");
    }

    #[test]
    fn the_crystallization_covers_only_its_entry_or_its_undo() {
        let mut j = journal();
        let a = j.record(
            ticket(),
            Actor("moi".into()),
            None,
            Provenance::ByHand,
            Seed(1),
            "a".into(),
        );
        let b = j.record(
            ticket(),
            Actor("moi".into()),
            None,
            Provenance::ByHand,
            Seed(2),
            "b".into(),
        );
        let ch = crystallization(&a, "lms.tient:barrage");
        // ⛔ ANOTHER entry under `a`'s crystallization: refused, both identifiers named
        let r = project(&session(), &ch, &b, &InFrench).unwrap_err();
        assert!(matches!(r, ProjectionRefusal::WrongEntry { .. }), "{r}");
        let said = r.to_string();
        assert!(
            said.contains(&a.id.hex()) && said.contains(&b.id.hex()),
            "{said}"
        );
        // ⛳ `undo` undoes the LAST entry: the compensation aims at `b`. Under `b`'s
        //    crystallization it passes — and does not cross; under `a`'s it is refused. Both
        //    directions (A164).
        let comp = j.undo(ticket(), Actor("moi".into()), Seed(3)).unwrap();
        assert!(matches!(&comp.body, Body::Undone(r) if *r == b.rank));
        let ch_b = crystallization(&b, "lms.tient:barrage");
        assert!(project(&session(), &ch_b, &comp, &InFrench)
            .unwrap()
            .is_none());
        let r = project(&session(), &ch, &comp, &InFrench).unwrap_err();
        assert!(matches!(r, ProjectionRefusal::WrongEntry { .. }), "{r}");
    }

    #[test]
    fn the_ordinary_route_does_not_lead_to_protocol_spaces() {
        // The writing discipline becomes a route: one does not mistake it, one hits it.
        let mut j = Journal::new(Space::parse("ab-ante.rule:reinforced"));
        let e = j.record(
            ticket(),
            Actor("moi".into()),
            None,
            Provenance::ByHand,
            Seed(1),
            "une règle que je n'ai pas établie".into(),
        );
        let r = project(
            &session(),
            &crystallization(&e, "ab-ante.rule:reinforced"),
            &e,
            &InFrench,
        )
        .unwrap_err();
        assert!(r.to_string().contains("StatusEmission"), "{r}");
    }

    #[test]
    fn a221_what_was_not_shown_does_not_cross() {
        let mut j = journal();
        let e = j.record(
            ticket(),
            Actor("moi".into()),
            None,
            Provenance::ByHand,
            Seed(1),
            "relever la vanne".into(),
        );
        let yes = crystallization(&e, "lms.tient:barrage");
        assert!(project(&session(), &yes, &e, &InFrench).unwrap().is_some());

        // The same identifier, another payload — then another author, then another way of saying it.
        let mut other = e.clone();
        other.body = Body::Said("ouvrir la vanne".into());
        let mut signed_otherwise = e.clone();
        signed_otherwise.author = Actor("toi".into());
        for doctored in [other, signed_otherwise] {
            assert_eq!(
                project(&session(), &yes, &doctored, &InFrench),
                Err(ProjectionRefusal::NotWhatWasShown { given: e.id })
            );
        }
        struct Otherwise;
        impl Utterance<String> for Otherwise {
            fn say(&self, p: &String) -> String {
                format!("Je propose : {p} !")
            }
        }
        let refused = project(&session(), &yes, &e, &Otherwise).unwrap_err();
        assert!(refused.to_string().contains("was shown"), "{refused}");
    }

    #[test]
    fn a221_the_sentence_is_uttered_once() {
        // An utterance that changes at each call: what is compared must be what leaves.
        struct Shifting(std::cell::Cell<u32>);
        impl Utterance<String> for Shifting {
            fn say(&self, p: &String) -> String {
                self.0.set(self.0.get() + 1);
                format!("{p} {}", self.0.get())
            }
        }
        let mut j = journal();
        let e = j.record(
            ticket(),
            Actor("moi".into()),
            None,
            Provenance::ByHand,
            Seed(1),
            "a".into(),
        );
        let yes = Crystallization::from(
            &Consent::granted(ConsentKind::Publish, None),
            &e,
            "a 1",
            Space::parse("lms.tient:barrage"),
            Timestamp::from_raw(0),
        )
        .unwrap();
        let out = project(&session(), &yes, &e, &Shifting(std::cell::Cell::new(0)))
            .unwrap()
            .unwrap();
        assert_eq!(out.content, "a 1");
    }
}
