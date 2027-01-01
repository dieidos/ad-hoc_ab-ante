//! **A whole session, played and narrated** — to see the protocol working without a product.
//!
//! ```sh
//! cargo run -p ad-hoc-ab-ante-mcp --example a-session
//! ```
//!
//! ⚠️ **What this example shows, and what it does not.** It plays all the protocol's logic: the
//! journal, the authority, the solicitation, the observation, the crystallization, the projection,
//! the disagreement, the undo, the purge. There is **no server at the end** — the crate has no
//! transport, by design. *What is missing here is missing because it belongs to the consumer.*

use ad_hoc_ab_ante_core::{
    control_arm_trial, reconcile, Actor, Audience, Authority, Body, Consent, ConsentKind,
    Contribution, Crystallization, Entry, Enumerable, Evidence, Expected, Expiry, Handling,
    Journal, Lapse, Observant, ObservationLevel, Provenance, PurgeKey, PurgeSubject, Reason,
    Recipient, Reducer, Resolution, RoleName, Seed, Space, Statement, Timestamp, Utterance,
};
use ad_hoc_ab_ante_mcp::{
    project, read_rule_status, Attachment, Capabilities, RuleReading, RuleStatus, Session,
    SessionId, StatusEmission,
};

// ─── what the consumer always supplies ──────────────────────────────────────

struct ByFirstWord;
impl Reducer<String> for ByFirstWord {
    type State = Vec<String>;
    type Key = String;
    fn initial(&self) -> Vec<String> {
        Vec::new()
    }
    fn fold(&self, s: &mut Vec<String>, _e: &Entry<String>, p: &String) {
        s.push(p.clone());
    }
    fn key(&self, p: &String) -> String {
        p.split_whitespace().next().unwrap_or("").to_string()
    }
    fn key_said(&self, said: &str) -> Option<String> {
        said.split_whitespace().next().map(str::to_string)
    }
}

struct InClear;
impl Utterance<String> for InClear {
    fn say(&self, p: &String) -> String {
        p.clone()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Awaited {
    Validation,
    Opinion,
}
impl Enumerable for Awaited {
    fn all() -> &'static [Self] {
        &[Awaited::Validation, Awaited::Opinion]
    }
}
impl Expected for Awaited {}

// ─── a trial store, for the purge ───────────────────────────────────────────

#[derive(Default)]
struct TallyStore(std::collections::BTreeMap<PurgeKey, usize>);
impl PurgeSubject for TallyStore {
    type Error = ();
    fn write_under(&mut self, k: &PurgeKey) -> Result<(), ()> {
        *self.0.entry(k.clone()).or_insert(0) += 1;
        Ok(())
    }
    fn count_under(&self, k: &PurgeKey) -> Result<usize, ()> {
        Ok(self.0.get(k).copied().unwrap_or(0))
    }
    fn purge(&mut self, k: &PurgeKey) -> Result<(), ()> {
        self.0.remove(k);
        Ok(())
    }
}

// ─── the session ────────────────────────────────────────────────────────────

fn act(n: u8, title: &str) {
    println!("\n\x1b[1m── {n}. {title}\x1b[0m");
}

fn said(what: &str) {
    println!("   {what}");
}

fn lesson(what: &str) {
    println!("   \x1b[2m» {what}\x1b[0m");
}

fn main() {
    println!("\n\x1b[1mA SESSION — the ad hoc & ab ante protocol, played end to end\x1b[0m");
    println!("\x1b[2m   No server, no durable store: nothing but the logic.\x1b[0m");

    let space = Space::parse("bpm.vision:une-vanne");
    let mut journal: Journal<String> = Journal::new(space.clone());

    // ── 1 ───────────────────────────────────────────────────────────────────
    act(1, "Authority — one does not write without a ticket");

    match Authority::RemoteCore.ticket(&Resolution::stale()) {
        Ok(_) => said("… this path should not exist"),
        Err(r) => said(&format!(
            "remote authority, stale resolution → REFUSED: {r}"
        )),
    }
    let ticket = Authority::InProcess
        .ticket(&Resolution::fresh())
        .expect("in process, the authority is at hand");
    said("in-process authority → ticket issued");
    lesson("one ticket, one entry: it is consumed at the write, and is not reused");

    // ── 2 ───────────────────────────────────────────────────────────────────
    act(2, "Ad hoc — a situated contribution");

    let e1 = journal.record(
        ticket,
        Actor("ana".into()),
        None,
        Provenance::ByHand,
        Seed(1),
        "relever la vanne avant la crue".into(),
    );
    said(&format!(
        "ana writes  → rank {} · id {}",
        e1.rank.0,
        &e1.id.hex()[..12]
    ));

    let billet2 = Authority::InProcess.ticket(&Resolution::fresh()).unwrap();
    let e2 = journal.record(
        billet2,
        Actor("ana".into()),
        None,
        Provenance::Hypothesis,
        Seed(2),
        "relever de vingt centimètres".into(),
    );
    said(&format!(
        "ana refines → rank {} · id {} · provenance: hypothesis",
        e2.rank.0,
        &e2.id.hex()[..12]
    ));
    lesson("provenance says where a sentence comes from — and it DOES NOT CROSS");

    // ── 3 ───────────────────────────────────────────────────────────────────
    act(
        3,
        "The chain — every entry carries its predecessor's digest",
    );

    said(&format!("chain head: {}", &journal.head().hex()[..16]));
    match ad_hoc_ab_ante_core::verify_chain(&space.as_text(), journal.entries()) {
        Ok(_) => said("chain intact"),
        Err(r) => said(&format!("break: {r}")),
    }
    let mut tampered: Vec<Entry<String>> = journal.entries().to_vec();
    tampered.remove(0);
    match ad_hoc_ab_ante_core::verify_chain(&space.as_text(), &tampered) {
        Ok(_) => said("… a removed entry should have been seen"),
        Err(r) => said(&format!("an entry removed → DETECTED: {r}")),
    }

    // ── 4 ───────────────────────────────────────────────────────────────────
    act(
        4,
        "The central invariant — a decision reaches nobody directly",
    );

    // ⛳ The look COSTS a ticket, and the authority that strikes it says how far (A178). It never
    //    refuses to issue it — looking is a read — but the ticket keeps who granted it, and the
    //    level it chose.
    let ticket = Authority::RemoteCore.observe(ObservationLevel::Preparation);
    said(&format!(
        "remote authority, stale resolution → look ticket ISSUED all the same: level {:?}, granted by {:?}",
        ticket.level(),
        ticket.granted_by()
    ));
    lesson("looking is a read: a stale read is corrected by the next one — a look is never refused, its level is set");
    let observant = Observant::ephemeral(ticket);
    let token = observant.notice();
    said("an observant looks → it produces an OBSERVATION TOKEN");
    // ⛳ And the other path, never shown until now: an observant that RETAINS, under consent.
    let observation_consent = Consent::granted(ConsentKind::Observation, Some(30));
    let lasting = Observant::retaining(
        Authority::InProcess.observe(ObservationLevel::Shadow),
        &observation_consent,
        10,
        Timestamp::from_raw(0),
    )
    .expect("ten holds under a bound of thirty");
    said(&format!(
        "an observant that RETAINS → under a bounded consent: it keeps {:?}",
        lasting.retention()
    ));
    lesson("the ticket says how far one looks; the consent says what one keeps — two guards, two motives");
    lesson("it is the ONLY source of this token: a decision produces none");
    lesson(
        "without it, `Audience::addressed` does not compile — the invariant is held by the type",
    );

    // ── 5 ───────────────────────────────────────────────────────────────────
    act(5, "Ab ante — a prepared solicitation");

    let audience: Audience<Awaited> = Audience::addressed(
        token,
        Recipient::Role(RoleName("qui-tient-les-vannes".into())),
        Expiry {
            deadline: Timestamp::from_raw(500),
            lapse: Lapse::Escalate,
        },
        Reason("le groupe ne sait pas trancher, et tu tiens les vannes".into()),
        Awaited::Opinion,
    );
    let contribution = Contribution::new(
        audience,
        Evidence::none(),
        Handling {
            side_by_side: true,
            ..Default::default()
        },
    );
    if let Audience::Addressed {
        recipient,
        expiry,
        reason,
        expected,
        ..
    } = &contribution.audience
    {
        said(&format!("recipient : {recipient:?}"));
        said(&format!("reason    : \u{201c}{}\u{201d}", reason.0));
        said(&format!("expected  : {expected:?}"));
        said(&format!(
            "expiry    : fallen at 500? at 499 → {} · at 500 → {}",
            expiry.lapsed(Timestamp::from_raw(499)),
            expiry.lapsed(Timestamp::from_raw(500))
        ));
        // ⛳ And WHAT to do: nothing while it holds, the instruction once it has fallen (A178).
        said(&format!(
            "instruction: at 499 → {:?} · at 500 → {:?}",
            expiry.on_lapse(Timestamp::from_raw(499)),
            expiry.on_lapse(Timestamp::from_raw(500))
        ));
    }

    // ⛳ The regime is extracted FIELD BY FIELD, and that is deliberate: `Handling` does not
    //    implement `Display`, so one cannot throw it onto a surface by interpolation. One must name
    //    each instruction one shows.
    let h = &contribution.handling;
    let lapses: Vec<&str> = [
        ("side by side, do not arbitrate", h.side_by_side),
        ("foldable with what is already there", h.fold),
        ("invite the author to rejoin the line", h.rejoin),
    ]
    .into_iter()
    .filter_map(|(nom, actif)| actif.then_some(nom))
    .collect();
    said(&format!(
        "regime    : {}",
        if lapses.is_empty() {
            "no instruction".to_string()
        } else {
            lapses.join(" · ")
        }
    ));

    lesson("reason, expiry and expected reply are MANDATORY: omitting them does not compile");
    lesson("the recipient may be a ROLE — soliciting without naming anybody");
    lesson("the regime says WHAT THERE IS TO DO — and it carries no number");

    // ── 6 ───────────────────────────────────────────────────────────────────
    act(
        6,
        "The crystallization — the situated becomes collective, and only if it said yes",
    );

    let without_consent = Consent::never_asked(ConsentKind::Publish);
    let now = Timestamp::from_raw(600);
    // ⛳ The yes covers THIS sentence, the one on the screen: another one would be refused at the door (A221).
    let shown = match &e2.body {
        Body::Said(p) => InClear.say(p),
        Body::Undone(_) => String::new(),
    };
    match Crystallization::from(&without_consent, &e2, &shown, space.clone(), now) {
        Ok(_) => said("… this path should not exist"),
        Err(r) => said(&format!("consent never asked → REFUSED: {r}")),
    }
    let consent = Consent::granted(ConsentKind::Publish, None);
    let crystallization = Crystallization::from(&consent, &e2, &shown, space.clone(), now)
        .expect("the consent to publish is given");
    said(&format!(
        "`Publish` consent granted → crystallized: entry {} in {}",
        &crystallization.entry().hex()[..12],
        crystallization.space().as_text()
    ));
    // ⛳ A yes may carry a DATE, and one never asks whether it holds without saying when (A179).
    let date = Consent::granted_until(ConsentKind::Publish, None, Timestamp::from_raw(700));
    said(&format!(
        "a dated consent (until 700): at 699 → {} · at 700 → {} ({:?})",
        if date.is_granted_at(Timestamp::from_raw(699)) {
            "granted"
        } else {
            "refused"
        },
        if date.is_granted_at(Timestamp::from_raw(700)) {
            "granted"
        } else {
            "refused"
        },
        date.state_at(Timestamp::from_raw(700))
    ));
    lesson("it is the only point where a situated contribution becomes collective — and the agreement is asked about at an instant");

    // ── 7 ───────────────────────────────────────────────────────────────────
    act(7, "What crosses — four fields, and not one more");

    // ⛳ Two doors held by the type (A178): a SESSION entitled to write, and the consented
    //    CRYSTALLIZATION of this entry — the space comes from it, never from a free string.
    let session = Session::open(
        SessionId("seance-1".into()),
        Capabilities { elicitation: true },
        Attachment::Attached,
    )
    .expect("an attached session with elicitation opens");
    let outgoing = project(&session, &crystallization, &e2, &InClear)
        .expect("a product's space is not refused")
        .expect("a statement crosses");
    said(&format!("session : {}", outgoing.session_id));
    // ⛔ and without elicitation, the same session makes NOTHING cross — the refusal says so by name
    let silent = Session::open(
        SessionId("seance-1".into()),
        Capabilities { elicitation: false },
        Attachment::Attached,
    )
    .unwrap();
    match project(&silent, &crystallization, &e2, &InClear) {
        Err(r) => said(&format!(
            "the same session WITHOUT elicitation → REFUSED: {r}"
        )),
        Ok(_) => said("… this path should not exist"),
    }
    said(&format!("author  : {}   (never a proof)", outgoing.author));
    said(&format!("content : \u{201c}{}\u{201d}", outgoing.content));
    said(&format!("space   : {}", outgoing.space));
    let whole = format!("{outgoing:?}");
    said(&format!(
        "does the seed cross? {} · the provenance? {} · the identifier? {}",
        whole.contains('2') && whole.contains("Seed"),
        whole.contains("Hypothesis"),
        whole.contains(&e2.id.hex())
    ));
    lesson("the rest — seed, rank, digest, provenance — STAYS IN THE LOCAL JOURNAL");
    lesson(
        "that is what allows not converging: one keeps the means to set its own version against it",
    );

    // ── 8 ───────────────────────────────────────────────────────────────────
    act(8, "The disagreement — it is shown, it is not resolved");

    let returned = vec![Statement {
        author: Actor("bruno".into()),
        said: "relever de cinq centimètres seulement".into(),
        space: space.clone(),
    }];
    let sides = reconcile(&journal, &returned, &ByFirstWord);
    said(&format!("{} disagreement(s) found", sides.len()));
    for s in &sides {
        said(&format!("   mine  : \u{201c}{:?}\u{201d}", s.mine.body));
        said(&format!(
            "   theirs: \u{201c}{}\u{201d} (by {})",
            s.theirs.said, s.theirs.author.0
        ));
    }
    lesson("`SideBySide` has NO resolution method — no sorting, no `the most recent`");
    lesson("`the server order wins` would be an arbitration; the protocol does not arbitrate");

    // ── 9 ───────────────────────────────────────────────────────────────────
    act(9, "Undoing — by adding, never by removing");

    let billet3 = Authority::InProcess.ticket(&Resolution::fresh()).unwrap();
    let compensation = journal
        .undo(billet3, Actor("ana".into()), Seed(3))
        .expect("there is something to undo");
    said(&format!(
        "compensation written at rank {} — the journal now has {} entries",
        compensation.rank.0,
        journal.entries().len()
    ));
    match ad_hoc_ab_ante_core::verify_chain(&space.as_text(), journal.entries()) {
        Ok(_) => said("and the chain stays intact: an `undo` never breaks it"),
        Err(r) => said(&format!("… the chain should have held: {r}")),
    }
    // ⛳ Undoing is not a publication: the ORIGINAL's crystallization covers its withdrawal (A178).
    let target_rank = match &compensation.body {
        Body::Undone(r) => *r,
        Body::Said(_) => unreachable!("a compensation always undoes a rank"),
    };
    let target = journal
        .entries()
        .iter()
        .find(|e| e.rank == target_rank)
        .expect("the undone entry is in the journal");
    let crystallization_of_the_original =
        Crystallization::from(&consent, target, "", space.clone(), now)
            .expect("the consent to publish is given");
    let crosses = project(
        &session,
        &crystallization_of_the_original,
        &compensation,
        &InClear,
    )
    .unwrap();
    said(&format!(
        "does this compensation cross? {}",
        if crosses.is_none() { "NO" } else { "yes" }
    ));
    lesson("undoing a collective contribution is ONE ENTRY MORE, not one fewer");

    // ── 10 ──────────────────────────────────────────────────────────────────
    act(10, "Rule status — and the emptiness that says itself");

    match read_rule_status("une vanne se relève à deux", &returned) {
        Ok(RuleReading::Emitted(s)) => said(&format!("status emitted: {s:?}")),
        Ok(RuleReading::NoEmitter) => {
            said("read → NoEmitter");
            said(&format!(
                "on screen: \u{201c}{}\u{201d}",
                RuleReading::NO_EMITTER_NOTICE
            ));
        }
        Err(d) => said(&format!("disagreement: {d}")),
    }
    lesson("`nobody emits` is NOT `pending` — and a `match` that forgets it does not compile");

    let emission = StatusEmission::new(
        "seance-1",
        "le-systeme",
        "une vanne se relève à deux",
        RuleStatus::Reinforced,
    );
    said(&format!(
        "if there were an emitter, it would write: \u{201c}{}\u{201d} in {}",
        emission.outgoing().content,
        emission.outgoing().space
    ));
    lesson("the rule crosses in clear; what ESTABLISHED it has no parameter here");

    // ── 11 ──────────────────────────────────────────────────────────────────
    act(
        11,
        "The purge — one obliges and checks, one does not execute",
    );

    let mut store = TallyStore::default();
    match control_arm_trial(
        &mut store,
        &PurgeKey("the-one-that-goes".into()),
        &PurgeKey("the-one-that-stays".into()),
        3,
    ) {
        Ok(_) => said("purge tried: target emptied, witness intact, neighbour intact"),
        Err(e) => said(&format!("purge in default: {e}")),
    }
    match control_arm_trial(
        &mut TallyStore::default(),
        &PurgeKey("a".into()),
        &PurgeKey("b".into()),
        0,
    ) {
        Ok(_) => said("… a trial without material should have been refused"),
        Err(e) => said(&format!("trial with zero writes → REFUSED: {e}")),
    }
    lesson(
        "three arms: the target goes, the witness stays, and a NEIGHBOUR whose key extends the target's",
    );
    lesson(
        "the neighbour is derived, never asked for — one does not ask whom one tries to trap themselves",
    );

    // ── end ─────────────────────────────────────────────────────────────────
    println!("\n\x1b[1m── What this session did not show\x1b[0m");
    said("no server, no durable store, no transport: the crate has none.");
    said("a consumer wires its own — that is the frontier, and it is intended.");
    lesson("the protocol obliges and checks; beyond its frontier, it does not execute");
    println!();
}
