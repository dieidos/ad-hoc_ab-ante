# 05 — Conformity

> **State.** The two tables of requirements are held by this repository. The obligations are promised by
> whoever consumes the protocol. The gaps named at the end are closed.

What this repository proves, what an implementation must prove, and what nobody proves yet.

> An obligation without a check is a wish.

---

## Which part is yours

| You are | What you must hold |
|---|---|
| **importing a crate** | the obligations `D` below, and the trials the crate hands you, `control_arm_trial` first |
| **writing a port**, in any language | the obligations `D`, and the vectors of [`08`](08-conformity-bench.md), replayed by your own code |
| **receiving**: a page, a workflow tool, another server | D18 to D20, D21 for what you send in clear, D24 if you hold a read open, and chapters [`12`](12-http-binding.md) and [`13`](13-held-read.md) |
| **hosting**: you admit others and keep their queues | all of the above, D22 to D24, and chapter [`18`](18-hosting.md) |
| **writing a link** that the packages understand | chapters [`14`](14-meeting.md), [`15`](15-agreement.md) and [`19`](19-link.md), and their vectors |
| **contributing to this repository** | the same, and [`tools/GUARDS.md`](../tools/GUARDS.md), which says how the repository watches itself |

The requirement numbers run across two files. This one carries what a consumer relies on. `tools/GUARDS.md`
carries what only a contributor meets. A number is never reused.

## What the crate tries

| # | Property | Trial |
|---|---|---|
| **C1** | **Deterministic replay** | same seed ⇒ same trajectory, **and the SAME on every target**. One single value, `golden-case.txt`, against which all three compare themselves — *three independent claims do not make one shared claim* (A87) |
| **C2** | **Verifiable chain** | an entry removed from the middle, reordered or altered is **detected on replay**, **and an `undo` never triggers detection**, since it adds instead of removing (A39). An altered end is seen too; ⚠️ a removed last entry shows only in the head `verify_chain` returns, against a head kept elsewhere (A221) |
| **C3** | **Detectable tearing** | a partial write is a nameable state, never a silent error (A28) |
| **C4** | **SideBySide not resolvable** | same key, incomparable orders ⟹ **exactly one** `SideBySide` setting a **local entry** against a **collective statement** (A50, A51) — and **no interface** resolves it |
| **C5** | **Inert journal** | no clock, no background task, **no network call** from the core (A23) |
| **C6** | **Authority** | `record` **requires a ticket**; under `RemoteCore` with a stale resolution the ticket is refused with a reason naming the failure and the gesture, under `InProcess` it is issued |
| **C7** | **Handling not displayable** | `format!("{}", handling)` **does not compile** — neither `Display` nor `ToString` (A24). ⚠️ `Debug` is kept: the guarantee covers ordinary interpolation, **not** debug formatting |
| **C8** | **Handling not orderable** | no comparison, no sorting, no rank (A9) |
| **C9** | **Bounded retention** | `Retention::For` has a private field: it **cannot be written by hand**, and `bounded` refuses without a standing `Observation` consent or beyond its bound (A25, A37) |
| **C10** | **Evidence mandatory** | a `Contribution` without a place for evidence does not build; an empty place reads "no evidence supplied" |
| **C11** | **Expiry mandatory** | `Audience::Addressed` carries its expiry **inline**: addressed matter without an expiry **does not build** (A13, A37) |
| **C12** | **No new key** | the binding emits only the contract's four fields — an assertion on the outgoing payload |
| **C13** | **Grammar of spaces** | every emitted space matches the grammar; **every unknown space is filed, never rejected** (A21). ⚠️ This is the grammar of a **shared board**: a space that means something inside one zone only ([`15`](15-agreement.md)) is read as foreign, and filed |
| **C14** | **Purge tried** | after `purge(&PurgeKey)`, the journal returns nothing more for that key — **and a second control arm stays intact** (A32, A44) |
| **C15** | 🔑 **The decision reaches nobody** | `Audience::Addressed` requires a token that **only observation produces**: a decision has **no path** to a recipient, and the program that tries **does not compile** (A54, A57) — and the look is now **granted** by a ticket from the authority, which sets its level (A178) |
| **C16** | **Motivated solicitation** | reason and expected reply are **inline, without `Option`**: a solicitation without its why and its expected reply **does not build** (A55). `Expected` is **enumerable** (A59) |
| **C17** | ⛔ **Withdrawn in A176** — *Bound 0-4* | `Agreement` and `Measure` no longer exist: *a numeric field is a promise to measure*, and nothing here knew how to quantify an agreement. **The number stays** — a withdrawn requirement is a choice, and a choice is reread. What replaced it carries no number: see **C7** (A182) |
| **C18** | **Finite criterion** | `Criterion::all()` **proves** the list closed: a free string cannot implement it (A47) |
| **C19** | **Single route to the protocol's spaces** | `StatusEmission` has **no place** for what established a status, and **no second route** builds it. Both are proven by **not compiling** (A71) |
| **C20** | **A refusal is not an absence** | projecting an ordinary entry towards a protocol space returns a **named refusal**, never the silence of a `None` (A71) |
| **C21** | **Emptiness is not snapped to anything** | `RuleReading` tells *"a status was emitted"* from *"nobody emits"*, and **a `match` that forgets the second does not compile** — it is deliberately not extensible (A75) |
| **C22** | **Rule status does not converge** | two contrary statuses for the same rule return a **disagreement**, never a choice. No clock, no server order: *the protocol shows the disagreement, it does not arbitrate it* (A77) |
| **C23** | **A trial without material is refused** | `control_arm_trial` with zero writes returns a named refusal. *An empty set satisfies every universal claim* — without this refusal, the store that erases everything used to pass (A79) |
| **C24** | **The specification names everything the code exposes** | one step of the chain compares the two surfaces — **types and functions**, no scope narrowed to what already passes. *The specification is authoritative; it cannot be authoritative over what it does not name* (A81, A83) |
| **C33** | **The canonical inputs generate the canonical outputs** | the bench rereads `vectors.txt`, takes **only** the `input.*` lines and rebuilds the journal from them. *A canonical input that is canonical only for whoever has the generator in front of them is not a canonical input* (A123) |
| **C34** | **The public surface suffices for a third party** | a crate **outside the workspace** imports both crates, implements `Store`, `Transport`, `Reducer`, `Utterance`, and replays the bench. *A surface one measures from within says what sticks out, never what is missing* (A125) |
| **C35** | **No vector holds by absence** | `compensation.crosses=no` requires the **neighbouring** entry to cross in the same chain. *An empty set satisfies every universal claim* (A126) |
| **C41** | **What `Store` requires of the consumer is written** | the `append`/`entries` asymmetry is **named**, not left to be discovered. *A trait that requires on one side what it does not supply on the other leaves the consumer to invent the missing half* (A134) |
| **C45** | **The golden case declares its inputs** | `golden-case.txt` carried three digests and **no input**, copied in **four** places. *What one has solved once does not travel by itself* (A140) |
| **C73** | **Observing requires a ticket from the authority, which sets the level** | *every ticket is a witness of provenance; who holds the `Authority` is 🤝* — and *looking is a read: never refused, corrected by the next one* (A178) |
| **C74** | **Crossing requires the session AND the crystallization, and the same entry or its undo** | *a 🔒 the type does not hold is a 🤝 that lies* — the space comes from the consented crystallization, never from a free string (A178) |
| **C76** | **A consent is asked about at an instant** | *an expiry one writes without ever reading is a promise made in time's name* — `Expired` is computed, never written (A179) |
| **C77** | **An expiry yields its instruction** | `on_lapse(now)`: nothing while it holds, `Remind`, `Escalate` or `Proceed` once it has fallen — *carried, never read* is over (A178) |

**C14 deserves its detail.** Without a control, a purge that erases everything and a purge that erases the
right thing return the same silence. The case sets up **three keys**, purges one, and checks all three. The
third is derived from the target and extends it, because a consumer naturally picks two keys that look
nothing alike, and a purge written as *"everything starting with the key"* would pass.

> A control differing from the target by more than one thing does not say which one saved it.

**C15 is the drawing's central invariant**: a decision never reaches a person on its own.

---

## Two kinds of consumer, and a single conformity

| | What "prove" means |
|---|---|
| **Whoever imports the crate** | implement the named trait, and pass the delivered trial |
| **Whoever carries the shape** | hold the **property**, and try it at home with the vectors |

📌 **The trait names below name an obligation, not a dependency.** `Purgeable` means *"knowing how to erase
everything belonging to a key, and proving it with its control arms"*. A port with no Rust trait must hold
that, and show it.

⛔ **What the compiler holds does not transpose.** The ten programs that do not compile protect whoever
imports. A port that cannot reproduce a refusal in its own types **downgrades that row from 🔒 to 🤝**, and
says so.

> Carrying a protocol's shape without carrying its refusals is keeping its grammar and losing its locks.

## What a consumer must prove

| # | Obligation |
|---|---|
| **D1** | Implement `Purgeable` and **pass C14** on its own store. The protocol obliges and checks; it does not execute |
| **D2** | Declare its **space prefix** in [`04-spaces.md`](04-spaces.md) before writing **on a shared board**. Inside a zone, the agreement names its spaces |
| **D3** | **File** every unknown space, never reject it |
| **D4** | **Never** resolve a `SideBySide` automatically |
| **D5** | **Never** rank, sort or compare handlings |
| **D6** | Carry the elicitation capability in order to **mutate**; never close reading of its own accord (A16) |
| **D7** | Declare its `Authority`, and not write offline under `RemoteCore` |
| **D8** | **Never** present prepared matter with the authority of a decision taken |
| **D9** | If the rule status is not emitted, **say so on screen** — never replace it with the nearest measure. ⟹ **Half held by the type since A75**: one can no longer *forget* the case, it does not compile. What remains 🤝: what is displayed |
| **D10** | Never let critical information be carried by rendering: the content must survive being read aloud |
| **D11** | Supply `Reducer` (the fold **and** the key), `Utterance` (the sentence) and `Purgeable` — the protocol guesses neither the payload's semantics, nor its phrasing, nor the purge mesh |
| **D12** | Supply **time** by argument: the core never reads the clock (A34) |
| **D13** | Aim at `ab-ante.rule:*` **only** through `StatusEmission` — the crate refuses the other routes it controls, but it does not own the transport, and a hand-assembled payload escapes it |
| **D14** | Keep **one store per space**. ⚠️ `Store::append` receives **no space** and `Entry` carries none — only `entries` takes one. A store wishing to file *by* space therefore has **no way of knowing which**: the key comes from the consumer, never from the entry. This was an **unwritten** obligation until A134 |
| **D15** | **Read the handling, and conform to it.** `Handling` says what there is to do — side by side, fold, rejoin — and the crate does not execute it: *the protocol obliges and checks; beyond its frontier, it does not execute.* A consumer ignoring `side_by_side` arbitrates without saying so. Tried by the external bench (A178) |
| **D16** | **Deliver the solicitation to its recipient.** `Audience::Addressed` carries to whom, why, by when and what is expected; `project` routes nothing to a person — it is the consumer's transport that carries. Tried by the external bench (A178) |
| **D17** | **Over HTTP, one gate** ([`12`](12-http-binding.md), A201): attaching, reading, pushing and bringing in go through one `Control access`; a receiver's admission opens only the receiver's operations, never a member's (A17) |
| **D18** | **Deduplicate**: on `webhook-id` for what goes out, on the receiver's own id for what comes in — kept where what was seen is kept, never at a gate that keeps nothing (A200) — and what is kept is **the id's fingerprint**, never the id, for no longer than the scope it guards (A210) |
| **D19** | **Infer no order**, not even from a cursor; refuse a lapsed cursor by its name, `ReadLapsed` (`READ_LAPSED` on the wire), never skip in silence (A177, A201) |
| **D20** | **Read a reply against what was expected** before anything else; record what comes in with a provenance that is never `ByHand`, and let it become collective only through a crystallization (A200, A178) |
| **D21** | **Declare the rule of the clear**, the same both ways, and **guard the address at every hop** — attachment, delivery, every redirection followed (A197, A201) |
| **D22** | **Serve an observant by an admission list**: what its screen shows, named field by field, one list for every door; never by removal from the full record. A read lent the host's identity is never the host's proof (A208) |
| **D23** | **Bound an observant's read**: its cost does not grow with the journal, and the door limits reads per attachment and per session. To an observant without a valid proof, **one refusal** for every failure, saying nothing of what exists (A209, A211) |
| **D24** | **A held read never outlives what admitted it, and is bounded**: the ticket checked again at every event and keep-alive line, the stream closed when the ticket ends or the attachment's secret changes and after at most `TOLERANCE_S`; its cursor bound to its ticket; one stream per ticket, the second closing the first, and a declared cap per address; every reconnection counted in the read's bound; admission by headers only, never a cookie or the URL (A212, A209) |

D8 is the central invariant on the consumer's side: what surfaces comes from observation, and observation
does not decide.

**Whoever lives in a zone holds four more** (A222). They bind nobody who only exchanges by [`12`](12-http-binding.md).

| # | Requirement |
|---|---|
| **D25** | **An invitation serves once on each side**: its name is stored before the guest reveals its value, and before the host serves it ([`14`](14-meeting.md)) |
| **D26** | **The number of a gesture is stored before its signature leaves**, and the zone after each gesture received, a refusal `TwoTexts` included. A device restored from a backup draws a new key ([`15`](15-agreement.md)) |
| **D27** | **Before a yes, the person sees the terms, what widens from the terms in force on their own device, and the rights they would take back** ([`15`](15-agreement.md)) |
| **D28** | **The agreement is asked just before sending, and again on receipt**, with the present time. Its answer replaces neither the person's yes nor the judgement of the address ([`15`](15-agreement.md)) |

**Whoever puts the protocol before a person holds four more** (A223), learnt in a product's use:

| # | Requirement |
|---|---|
| **D29** | **Whoever entrusts can take back at any moment**, and the other has nothing to do or to answer ([`15`](15-agreement.md)) |
| **D30** | **Before the yes to a departure, say what it will not erase.** The yes to an erasure covers the list shown, and no other ([`16`](16-leaving-and-closing.md)) |
| **D31** | **Never show a refusal as a silence, nor a silence as a refusal**: nothing there, not open to you, no answer are three things. A stranger still learns only `Refused` ([`18`](18-hosting.md)) |
| **D32** | **Read the rights again before each write of a long work**, and say when they end on the way ([`18`](18-hosting.md)) |

---

## What the code does not hold yet

**Nothing on this list today.** Twelve rules, G1 to G12, were written while the code broke them.
Each left when a trial held it (A221). The table stays, because the numbers are cited and because a rule
that was once broken says where to look first.

| # | The rule | Held by | Chapter |
|---|---|---|---|
| **G1** | an altered end is seen; a removed one shows in the head returned, compared with a head kept elsewhere | `chain.broken_if_last_entry_altered` · `chain.broken_if_first_id_altered` · `chain.head_if_last_entry_removed` | [`02`](02-core.md) |
| **G2** | a consent covers the exact bytes the person saw | `a221_what_was_not_shown_does_not_cross` · `a221_the_sentence_is_uttered_once` | [`03`](03-mcp-binding.md) |
| **G3** · **G4** | one message has one text | the `form.` lines, in three languages | [`12`](12-http-binding.md) |
| **G5** | an address is refused unless it is known to be public | the `dest.` lines, in three languages | [`12`](12-http-binding.md) |
| **G6** | a writer refuses what its own reader refuses, in every field | `a221_a_writer_refuses_what_its_reader_refuses_in_every_field`, and its like in each port | [`12`](12-http-binding.md) |
| **G7** | a reader refuses by name, and never crashes | 10,000 brackets, a kind named like a method, a 5,000-digit time | [`12`](12-http-binding.md) |
| **G8** | what a `pull` can serve, a held read can serve | the longest message, all quotes, inside an event | [`13`](13-held-read.md) |
| **G9** | a quiet stream closed cleanly reopens at once | one trial per client | [`13`](13-held-read.md) |
| **G10** | every body of the door has its vectors | the `door.` lines, replayed by both clients | [`12`](12-http-binding.md) |
| **G11** | whoever opens an envelope says whom they expect | `a221_a_stranger_and_a_wrong_address_are_refused_before_anything_is_opened` | [`10`](10-envelope.md) |
| **G12** | the reference host shows a host that conforms | `packages/http/python/tests/test_reference_host.py`, one trial per rule | [`18`](18-hosting.md) |

⚠️ **What stays the application's word**: a head kept elsewhere, the sentence really shown, every resolved address
judged. The trials above do not reach there.

---

## The carried targets, and their surface

Three targets beyond the native one, and the same requirement of deterministic replay on each: *the
golden case holds on every target, or it does not hold.*

| Target | Public surface |
|---|---|
| `ad-hoc-ab-ante-wasm` | `trajectory` · `GOLDEN_CASE_AUTHOR` — the journey replayed, returned to the browser |
| `ad-hoc-ab-ante-ffi` | `trajectory` · `GOLDEN_CASE_AUTHOR` replay the golden case through UniFFI. `Signer` signs and verifies one attachment's pushes, the browser target's surface, held by the same signature vectors and the same refusals of a secret (A217); `SignerError` names its refusal — `Malformed`, `Unsigned`, `Stale`, `Closed` — never with a byte of the secret. |
| `ad-hoc-ab-ante-abi` | the browser module's own source, without JavaScript, for the Node and Python packages: one text in, one text out. `Objects` holds what a program made, `HELD_MAX` 4,096 at once, and each is a number outside; `call` runs one step and gives `{"ok":…}` or `{"refused":…}`, the name of a `JsError`; `take` and `give` lend and give back the memory of a text, zeroed. It imports nothing, neither clock nor randomness. After each call the stack it used is zeroed. The `unsafe` code of these crates that is written by hand is there and in `ad-hoc-ab-ante-wiped`, nowhere else |
| `ad-hoc-ab-ante-wiped` | no surface: the allocator of the two WebAssembly modules, which zeroes every block before it is given back. What a message said does not stay in the module once handed over. Out of its reach: the browser module's stack, the copies JavaScript or Python hold, and what a system writes to its disk |
| Native journal | `BagJournal` records and restores `BagEntry` values in a space. `AuthorityKind` and `set_resolution` determine write admission. Each entry carries its `ProvenanceKind` and either a statement or an `undone` rank. `uncompensated` returns the statements still standing. `BagWaypoint` identifies a saved rank. `BagError` carries a refusal. |
| Native consent and observation | `consent_never_asked` and `consent_granted` construct a `BagConsent` for a `ConsentAbout`. At a caller-supplied instant, `consent_state_at` returns its `ConsentStanding` and `consent_is_granted_at` tests the grant. A journal observation returns a `LookTicket` with its `ObservationKind` and granting authority. |
| Native solicitation and envelope | `solicitation_of` reads a `BagSolicitation` with its `BagRecipient`, expected replies and expiry. `expiry_on_lapse` returns the applicable `BagLapse`. `BagHandling` carries the handling instructions. `envelope_to_wire` and `envelope_from_wire` convert a `WireEnvelope` using the envelope vectors. |
| `packages/types/` | **`Outgoing` and nothing else**, **generated and versioned** — the chain regenerates **then checks that the versioned file has not moved** (A89): a TypeScript consumer touches the protocol **at the frontier**, not at the journal |

⛔ **The ffi row listed a third name until A184** — an item removed in A176, which no guard
could see: the ones comparing names read the code's public items, never the literal strings of a
prose table. It is fixed, and **A185 closes the class**: the sections that declare themselves
surface are now read in both directions (C78).

📌 **And the correction lives HERE, under the table, not inside it.** *The table is the claim;
the prose around it is the account.* A row saying what it no longer carries would be read by the
guard as a row that carries it — and the guard would refuse the very sentence that fixes the fault.

🔴 **These three functions were the entire public surface of the two compiled targets, and the corpus
named none of them.** It is the worst case found by the surface guard: not a detail omitted, but **a
whole target whose specification did not say what one can call on it** — while carrying a golden case
claiming to try it.

> A target one tries without saying what it exposes is a target one tries from memory.

⚠️ **`GOLDEN_CASE_AUTHOR` is public, and it must be**: it is the author used by the golden case, and it
is worth **the same thing on both targets**. It was `navigateur` on one side and `mobile` on the other
— yet the author enters an entry's identifier, so the two targets **could not** return the same
trajectory (A87). Making it public makes it checkable that they start from the same point.

📌 **And the TypeScript boundary is deliberate, not a gap**: exporting the internals would have given
away what projection exists precisely to keep from crossing.

## What the protocol does not guarantee

- **No atomicity across stores.** It gives detection, not the transaction.
- **No undoing of what has crossed.** `undo` works on the local journal. Undoing a collective contribution
  is a collective gesture.
- **No global order.** The rank is monotonic within a space, and only there.
- **No purge executed.** Beyond the frontier, it obliges and checks.
- **No recall of a copy.** Closing a link stops what has not left yet. What was read may have been copied.
- **No proof of a person.** A signature proves that a key signed. It proves neither who held it nor that
  they agreed.
- **No proof of truth.** A receipt shows that a content is the one that was sealed, not that it is right.

These limits are the places where promising more would have required lying.

---

## Where each requirement is proven

| # | Proven by |
|---|---|
| **C1** | `chain_and_undo.rs` (internal coherence) **and above all** the three comparisons with `golden-case.txt`: `ad-hoc-ab-ante-ffi/tests/native_golden_case.rs` (native), `ad-hoc-ab-ante-wasm/tests/golden_case.rs` (`wasm32`), `ad-hoc-ab-ante-ffi/tests/golden_case.py` (UniFFI). Plus `the_golden_case_carries_three_sixteen_byte_ids`, which guards **the expectation itself** |
| **C2** | `c2_an_intact_chain_is_accepted`, `c2_a_removal_is_detected`, `c2_a_reordering_is_detected`, `c2_an_alteration_is_detected`, `c2_the_space_enters_the_digest`, **and `c2_an_undo_never_triggers_detection`** |
| **C3** | `c2_a_removal_is_detected` — a torn write leaves the chain broken at the exact rank |
| **C4** | `reconcile::tests` — six cases, including `no_method_resolves_a_disagreement` |
| **C5** | `tools/verify.sh`, the "inert core" step: the core **compiles to a target with no clock**. And the acyclicity step: one single normal dependency |
| **C6** | `authority::tests` (three cases) **and** `tests/refusals/write_without_ticket.rs` |
| **C7** | `tests/refusals/handling_not_displayable.rs` — `error[E0277]: Handling doesn't implement Display` |
| **C8** | `tests/refusals/handling_not_orderable.rs` |
| **C9** | `observation::tests` (four cases) **and** `tests/refusals/retention_without_consent.rs` |
| **C10** | `contribution::tests::the_place_for_evidence_exists_even_when_empty` |
| **C11** | held by the shape: `Audience::Addressed` carries its expiry inline — see `tests/refusals/recipient_without_notice.rs`, which fails before one can even omit it |
| **C12** | `projection::tests::four_fields_not_one_more` **and** `the_rest_of_the_journal_does_not_cross` |
| **C13** | `space::tests` — including `an_unknown_space_is_filed_never_rejected` |
| **C14** | `store::tests` — **four** trial stores: the one that erases nothing, **the one that erases everything** (caught by the first arm), **the one that erases by key prefix** (caught by the second arm alone), and the honest one. Plus `the_plain_control_arm_would_not_have_seen_it`, which **proves the second arm is not decorative** |
| **C15** | `tests/refusals/recipient_without_notice.rs` — `error[E0639]: cannot create non-exhaustive variant` |
| **C16** | held by the shape, tried by `solicitation::tests::a_solicitation_requires_a_notice` and `a_role_can_be_recipient_without_naming_anyone` |
| **C17** | ⛔ **Withdrawn in A176** — there is no bound left to prove, for want of a number to bound. Its proof pointed at a trial in a module **removed six days earlier** — the exact path is in the register, the only place where a dead name stays legible: it is that dead citation that showed the guard read in one direction only (A182) |
| **C18** | `contribution::tests::the_expected_is_enumerable` |
| **C19** | `tests/refusals/emission_with_its_readings.rs` — `error[E0061]`: *no place* for what established the status; **and** `tests/refusals/emission_by_another_route.rs` — `error[E0423]`: *no second route* to `ab-ante.rule:*` |
| **C20** | `projection::tests::the_ordinary_route_does_not_lead_to_protocol_spaces` — the refusal **names** the space and the remaining route, instead of returning the silence of an absence |
| **C21** | `tests/refusals/reading_without_the_empty_case.rs` — `error[E0004]: non-exhaustive patterns: RuleReading::NoEmitter not covered`; **and** `rule_status::tests::no_emitter_is_confused_with_no_status` |
| **C22** | `rule_status::tests::two_opposing_statuses_are_not_arbitrated`, `repeating_the_same_status_is_not_a_disagreement`, `an_unknown_qualifier_is_not_snapped_to_the_nearest` |
| **C23** | `store::tests::a_trial_without_matter_is_refused` — **all three trial stores** including the honest one; **and** `a_single_write_is_enough_to_make_it_bite`, which sets the bound at zero and no higher |
| **C24** | `tools/check-spec-surface.py` — **every public item, types AND functions, named by the corpus** — the guard **returns the count**, this file does not copy it: *a figure written by hand stops being true at the first addition, and nobody rereads it* (A73). **Three** extractors, **seven witnesses of which two adversarial**: `notice` is reachable only if the pattern goes through `const fn`, `is_compensated` only if the extractor reads lower case. *A witness that would also survive the fault one is looking for is not a witness: it is scenery* |
| **C33** | `crates/ad-hoc-ab-ante-mcp/tests/vectors.rs` — the only trial of the bench **that has no right to know the generator**. Played: seeds flattened to `1000,1000,1000` ⟹ named refusal; restored ⟹ green. The fault was found by a replay **in another language**, not by this repository |
| **C34** | `conformity/consumer/tests/bench.rs` — eight trials, clean `[workspace]` table hence **detached**, a store that writes to disk and rereads. Seventeenth step of the chain |
| **C35** | `vectors.rs` and `consumer/tests/bench.rs` — `compensation.neighbour_crosses`. Found by a **port that refused to count its own success**: *it is not the bench that found the bench's weakness* |
| **C41** | `store.rs`, `Store`'s doc — and **D14**. 🔴 Found by two consumers independently: one wrote `entry.space_hint()`, which does not exist; **the other — mine — returned an empty vector while explaining why** |
| **C45** | `golden-case.txt` in `key=value`, read by the **three** targets **that read it** — browser, native, UniFFI — and not by the **four** of the golden case, which also count TypeScript. ⚠️ *Two counts under the word "targets", and one must say which* (A127, A153). No hard-coded input remains. The golden case is **replayable by a port**, like the vectors since A123 |
| **C73** | `tests/refusals/observe_without_ticket.rs` — `Observant { .. }` by hand does not compile; and `observation::tests::the_observant_level_is_the_ticket_level` (**both** levels), `the_observant_keeps_who_allowed_it` (**all three** authorities) |
| **C74** | `tests/refusals/cross_without_crystallization.rs` — the old form no longer compiles; `projection::tests::without_elicitation_nothing_crosses` (`NotAllowed`, named), `the_crystallization_covers_only_its_entry_or_its_undo` (`WrongEntry` one way, `None` the other); the external bench replays both doors from the vectors `projection.consent` and `projection.session_elicitation` |
| **C76** | `observation::tests::a_dated_consent_holds_before_and_not_after` — granted at 99, refused at 100, `Expired` at 100, and a consent without a date never expires |
| **C77** | `solicitation::tests::the_expiry_yields_its_lapse_only_once_fallen` — `None` at 99, `Some(Remind | Escalate | Proceed)` at 100, on **all three** instructions |

### Every refusal carries its positive

⚠️ **A compile refusal that passes does not say why it passes.** It passes if the illegitimate path is
closed — which is what we want — **but also if the legitimate one is**, through a rename, a lost
visibility, a removed trait. The ten programs would stay green, and the guarantee would be held
**vacuously**.

> **A compile refusal without its positive does not tell the forbidden from the impossible.**

This is `A79` applied to the suite of refusals: *an empty set satisfies every universal claim.* Each
refusal is therefore paired:

| Does not compile | What proves the legitimate path does work |
|---|---|
| `handling_not_displayable` · `handling_not_orderable` | `handling::tests::two_handlings_compare_for_equality_only` — the handling **stays usable**, for equality and nothing else |
| `recipient_without_notice` | `solicitation::tests::a_solicitation_requires_a_notice` **and** `a_role_can_be_recipient_without_naming_anyone` |
| `retention_without_consent` | `observation::tests::lasting_retention_requires_granted_consent` |
| `write_without_ticket` | `authority::tests::remote_and_fresh_passes` **and** `local_authorities_pass_even_when_stale` |
| `emission_with_its_readings` · `emission_by_another_route` | `rule_status::tests::the_rule_crosses_in_clear_and_the_status_is_a_qualifier` |
| `reading_without_the_empty_case` | `rule_status::tests::an_emitted_status_is_read` **and** `nothing_in_the_reserved_spaces_reads_as_no_emitter` |

📌 **And the link is guarded**: one step of the chain requires that **every refusal program be cited by
this corpus**. A refusal added without its positive cannot appear here without somebody writing it —
and it cannot fail to appear (A93).

### What remains to be tried, and by whom

- **Two machines.** Every meeting tried here ran on one. [`11`](11-rhizome.md) gives the order of the proofs.
- **Two languages talking to each other.** The ports replay the same vectors. No trial yet connects a Python
  participant to a TypeScript one.
- **A stranger.** No implementation written from this specification alone, by a team outside this house.
- **Swift and Kotlin.** The UniFFI surface is proven by Python, from the same generator.
- **The emission of a rule's status on a real board.** One emitter exists, at a consumer. Its bench plays
  against a stand-in board.
