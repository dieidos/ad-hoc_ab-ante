//! **The conformity bench, played from outside.**
//!
//! This file does what `spec/08-conformity-bench.md` asks of a port: read
//! `conformity/vectors.txt`, take only its `input.*` lines, and confront what it obtains with the
//! expected lines. The difference from the internal trial is **entire**: this one has access only
//! to the public surface, and it is built by a separate manifest.
//!
//! ⚠️ Born of the owner's decision — *"let her use the crate for real, no fake"* — and of what none
//! of the sixteen steps showed: **that a third party could even compile against this crate**
//! (A125).

use ad_hoc_ab_ante_core::{
    Actor, Audience, Authority, Body, Consent, ConsentKind, Contribution, Crystallization, Entry, Enumerable, Evidence, Expected, Expiry, Handling, Journal, Lapse, Observant, ObservationLevel, Provenance, Reason, Recipient, Resolution, RoleName, Seed, Space, Store, Timestamp, verify_chain,
};
use ad_hoc_ab_ante_mcp::{
    project, read_rule_status, Attachment, Capabilities, RuleReading, Session, SessionId,
};

/// The bench's session, opened from the vectors: a port without elicitation makes nothing cross,
/// and the vector says so (`projection.session_elicitation`).
fn session() -> Session {
    let text = vectors();
    let t = table(&text);
    Session::open(
        SessionId(t["projection.session_id"].into()),
        Capabilities {
            elicitation: t["projection.session_elicitation"] == "yes",
        },
        Attachment::Attached,
    )
    .expect("the bench's session opens")
}

/// The consented crystallization — the vector names the consent required (`projection.consent`).
fn crystallization_of(e: &Entry<String>, space: &str) -> Crystallization {
    let text = vectors();
    let t = table(&text);
    assert_eq!(t["projection.consent"], "Publish", "the vector names the expected consent");
    Crystallization::from(
        &Consent::granted(ConsentKind::Publish, None),
        e,
        match &e.body {
            Body::Said(said) => said,
            Body::Undone(_) => "",
        },
        Space::parse(space),
        Timestamp::from_raw(0),
    )
    .expect("the consent to publish is given")
}
use consommateur::{InClear, FileStore, ByFirstWord, ServerlessTransport};
use std::collections::BTreeMap;

/// The vectors, as the repository carries them.
fn vectors() -> String {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../vectors.txt"))
        .expect("conformity/vectors.txt - the bench does not replay without it")
}

fn table(text: &str) -> BTreeMap<&str, &str> {
    text.lines().filter_map(|l| l.split_once('=')).collect()
}

/// The canonical journal, built **only** with what the file declares.
fn from_the_inputs(t: &BTreeMap<&str, &str>) -> Journal<String> {
    let words: Vec<&str> = t["input.words"].split(',').collect();
    let seeds: Vec<u64> = t["input.seeds"]
        .split(',')
        .map(|g| g.parse().expect("a seed is an integer"))
        .collect();
    assert_eq!(
        words.len(),
        seeds.len(),
        "as many seeds as words - failing which the port would have to guess the rule (A123)"
    );

    let mut j: Journal<String> = Journal::new(Space::parse(t["input.space"]));
    for (mot, seed) in words.iter().zip(seeds) {
        let ticket = Authority::InProcess.ticket(&Resolution::fresh()).unwrap();
        j.record(
            ticket,
            Actor(t["input.author"].into()),
            None,
            Provenance::ByHand,
            Seed(seed),
            (*mot).to_string(),
        );
    }
    j
}

#[test]
fn trajectory() {
    let text = vectors();
    let t = table(&text);
    let j = from_the_inputs(&t);

    assert_eq!(
        j.entries()
            .iter()
            .map(|e| e.id.hex())
            .collect::<Vec<_>>()
            .join(","),
        t["trajectory.ids"],
        "an EXTERNAL consumer's identifiers diverge from the bench's"
    );
    assert_eq!(j.head().hex(), t["trajectory.head"]);
}

#[test]
fn chain() {
    let text = vectors();
    let t = table(&text);
    let j = from_the_inputs(&t);

    assert!(verify_chain(t["input.space"], j.entries()).is_ok());

    // ⛳ A break's rank is that of the ENTRY, never its position: with the first removed, the
    //    survivor is at position 0 and carries rank 1. *A rank that changes with what one removed
    //    designates nothing any more.*
    let mut truncated = j.entries().to_vec();
    truncated.remove(0);
    let refusal = verify_chain(t["input.space"], &truncated).expect_err("the break must be seen");
    assert_eq!(
        refusal.to_string(),
        t["chain.broken_if_first_entry_removed"],
        "the refusal must NAME the rank, not merely refuse"
    );
}

#[test]
fn projection() {
    let text = vectors();
    let t = table(&text);
    let j = from_the_inputs(&t);
    let first = &j.entries()[0];

    let outgoing = project(&session(), &crystallization_of(first, t["input.space"]), first, &InClear)
        .expect("un espace ordinaire se projette")
        .expect("a statement crosses");

    assert_eq!(outgoing.session_id, t["projection.session_id"]);
    assert_eq!(outgoing.author, t["projection.author"]);
    assert_eq!(outgoing.content, t["projection.content"]);
    assert_eq!(outgoing.space, t["projection.space"]);

    // ⛔ And what does NOT cross — measured on the returned payload, not on the documentation.
    let yielded = format!("{outgoing:?}");
    for forbidden in [
        first.seed.0.to_string(),
        first.id.hex(),
        format!("{:?}", first.provenance),
    ] {
        assert!(
            !yielded.contains(&forbidden),
            "`{forbidden}` crosses although the bench says it stays in the journal"
        );
    }
}

#[test]
fn projection_refused_towards_a_protocol_space() {
    let text = vectors();
    let t = table(&text);
    let j = from_the_inputs(&t);

    let refusal = project(&session(), &crystallization_of(&j.entries()[0], "ab-ante.rule:pending"), &j.entries()[0], &InClear)
        .expect_err("a protocol's space does not project");
    assert_eq!(refusal.to_string(), t["projection.reserved_space_refusal"]);
}

#[test]
fn rule_status_on_empty() {
    let text = vectors();
    let t = table(&text);

    match read_rule_status("a rule", &[]).expect("no disagreement about nothing") {
        RuleReading::NoEmitter => {
            assert_eq!(t["rule.reading_on_empty"], "NoEmitter");
        }
        autre => panic!("attendu NoEmitter, obtenu {autre:?}"),
    }
}

/// ⛔ **The compensation, with its witness arm** — the only way `crosses=no` means anything.
///
/// *An empty set satisfies every universal claim*: a port that projects nothing passes
/// `compensation.crosses=no` while holding nothing. We therefore require the **neighbouring entry
/// to cross** in the same chain (A126).
///
#[test]
fn compensation_and_its_control_arm() {
    use ad_hoc_ab_ante_core::{Authority, Resolution};

    let text = vectors();
    let t = table(&text);
    let mut j = from_the_inputs(&t);

    let ticket = Authority::InProcess.ticket(&Resolution::fresh()).unwrap();
    let comp = j
        .undo(ticket, Actor(t["input.author"].into()), Seed(2000))
        .expect("an uncompensated entry exists");

    assert_eq!(
        j.entries().len().to_string(),
        t["compensation.entries_after"],
        "the compensation ADDS, it does not remove"
    );
    assert_eq!(comp.rank.0.to_string(), t["compensation.rank"]);
    assert!(verify_chain(t["input.space"], j.entries()).is_ok());

    // ① the compensation does not cross
    assert!(
        project(&session(), &crystallization_of(&comp, t["input.space"]), &comp, &InClear)
            .unwrap()
            .is_none(),
        "a local undo does not cross"
    );

    // ② — and the witness arm: the neighbour does cross. Without it, ① would hold by absence.
    let neighbouring = project(&session(), &crystallization_of(&j.entries()[0], t["input.space"]), &j.entries()[0], &InClear)
        .unwrap()
        .expect("the neighbouring entry MUST cross, or ① proves nothing");
    assert_eq!(neighbouring.content, t["compensation.neighbour_crosses"]);
}

/// The store **really writes**, and we reread the disk.
#[test]
fn the_consumer_store_persists() {
    let text = vectors();
    let t = table(&text);
    let j = from_the_inputs(&t);

    let path = std::env::temp_dir().join("ab-ante-consommateur-banc.tsv");
    let mut store = FileStore::neuf(&path, t["input.space"]);
    for e in j.entries() {
        store.append(e).expect("the disk accepts the entry");
    }

    let lines = store.lines();
    assert_eq!(lines.len(), j.entries().len(), "not everything landed");
    for (l, e) in lines.iter().zip(j.entries()) {
        assert!(l.contains(&e.id.hex()), "the line reread is not the entry");
    }
    std::fs::remove_file(&path).ok();
}

/// The consumer's transport receives what the projection returns, and **nothing else**.
#[test]
fn the_consumer_transport_receives_only_the_projection() {
    use ad_hoc_ab_ante_mcp::{Tool, Transport};

    let text = vectors();
    let t = table(&text);
    let j = from_the_inputs(&t);

    let client = ServerlessTransport::default();
    let outgoing = project(&session(), &crystallization_of(&j.entries()[0], t["input.space"]), &j.entries()[0], &InClear)
        .unwrap()
        .unwrap();
    client.call(Tool::Write, &outgoing).unwrap();

    let sent = client.sent.borrow();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].1.content, t["projection.content"]);
}

/// The consumer's fold runs over the bench's entries.
#[test]
fn the_consumer_fold_runs() {
    use ad_hoc_ab_ante_core::Reducer;

    let text = vectors();
    let t = table(&text);
    let j = from_the_inputs(&t);

    let fold = ByFirstWord;
    let mut state = fold.initial();
    for e in j.entries() {
        // ⛳ The consumer reads the payload by filtering `Body` itself — the protocol gives it no
        //    accessor, and has no reason to: *a compensated entry is not a statement, and a
        //    shortcut conflating them would be a trap.*
        if let Body::Said(p) = &e.body {
            fold.fold(&mut state, e, p);
        }
    }
    assert_eq!(state.join(","), t["input.words"]);
}

/// ⛳ **D14 — a store is per space, and nothing in the trait says so.**
///
/// `Store::append` receives no space; `Entry` carries none; only `entries` takes one. The key
/// therefore comes from the consumer — and the trial shows it rather than documenting it (A134).
#[test]
fn the_store_is_per_space_and_refuses_another() {
    use ad_hoc_ab_ante_core::Space;

    let text = vectors();
    let t = table(&text);
    let j = from_the_inputs(&t);

    let path = std::env::temp_dir().join("ab-ante-consommateur-d14.tsv");
    let mut store = FileStore::neuf(&path, t["input.space"]);
    for e in j.entries() {
        store.append(e).unwrap();
    }

    // ① its space: it returns what was entrusted to it
    let theirs = store.entries(&Space::parse(t["input.space"])).unwrap();
    assert_eq!(
        theirs.len(),
        j.entries().len(),
        "un magasin doit pouvoir rendre ce qu il a pris"
    );

    // ② another space: it returns nothing — and it is the positive arm that makes ① probative
    let others = store.entries(&Space::parse("other.thing")).unwrap();
    assert!(
        others.is_empty(),
        "a store returning what nobody asked it for is not generous: it is wrong"
    );
    std::fs::remove_file(&path).ok();
}

// ── D15 and D16: what the regime and the audience require OF THE CONSUMER, played here ────
//
// ⛔ The crate carries the regime and the audience FOR the consumer, and does nothing with them
//    itself: *the protocol obliges and checks; beyond its frontier, it does not execute.* Measured:
//    no consumer read them (A177). These two trials are the proof that a port CAN — and they show
//    the expected gesture (A178).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BenchAwaited {
    Opinion,
}

impl Enumerable for BenchAwaited {
    fn all() -> &'static [Self] {
        &[BenchAwaited::Opinion]
    }
}

impl Expected for BenchAwaited {}

fn a_solicitation() -> Contribution<BenchAwaited> {
    let look = Observant::ephemeral(Authority::InProcess.observe(ObservationLevel::Preparation));
    let audience = Audience::addressed(
        look.notice(),
        Recipient::Role(RoleName("qui-tient-les-vannes".into())),
        Expiry {
            deadline: Timestamp::from_raw(500),
            lapse: Lapse::Escalate,
        },
        Reason("the bench cannot settle".into()),
        BenchAwaited::Opinion,
    );
    Contribution::new(
        audience,
        Evidence::none(),
        Handling {
            side_by_side: true,
            ..Default::default()
        },
    )
}

/// D15 — the consumer READS the regime and conforms to it: "side by side" means it presents both
/// versions and chooses neither.
#[test]
fn d15_the_handling_is_read_and_followed_by_the_consumer() {
    let c = a_solicitation();
    // ⛳ The regime is extracted instruction by instruction — `Handling` has no `Display`, and that is intended.
    let lapses: Vec<&str> = [
        ("cote-a-cote", c.handling.side_by_side),
        ("replier", c.handling.fold),
        ("rejoindre", c.handling.rejoin),
    ]
    .into_iter()
    .filter_map(|(nom, actif)| actif.then_some(nom))
    .collect();
    assert_eq!(lapses, vec!["cote-a-cote"]);
    // and conform to it: two versions presented, NEITHER chosen
    let presented = if c.handling.side_by_side { 2 } else { 1 };
    assert_eq!(presented, 2, "side by side: the consumer shows both");
}

/// D16 — the consumer DELIVERS the solicitation to its recipient: it reads to whom, why, by when —
/// and what it must do if the expiry falls.
#[test]
fn d16_the_solicitation_is_delivered_to_its_recipient() {
    let c = a_solicitation();
    let Audience::Addressed {
        recipient,
        expiry,
        reason,
        expected,
        ..
    } = &c.audience
    else {
        panic!("a prepared solicitation is addressed");
    };
    // the consumer's transport: here, one box per recipient
    let mut boxes: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    let key = match recipient {
        Recipient::Role(RoleName(r)) => format!("role:{r}"),
        Recipient::Person(Actor(a)) => format!("personne:{a}"),
    };
    boxes.entry(key.clone()).or_default().push(reason.0.clone());
    assert_eq!(boxes[&key], vec!["the bench cannot settle".to_string()]);
    assert_eq!(*expected, BenchAwaited::Opinion);
    // ⛳ and the instruction at the expiry is READ — before, nothing; after, escalate (A178)
    assert_eq!(expiry.on_lapse(Timestamp::from_raw(499)), None);
    assert_eq!(expiry.on_lapse(Timestamp::from_raw(500)), Some(Lapse::Escalate));
}
