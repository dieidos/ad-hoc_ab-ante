# Technical overview

The journey in twelve steps, the diagram and the way it is checked. The rules are in the [chapters](README.md).

Give a person or an agent a specific task and agree in advance on what they may share.
A reviewer can publish a decision while keeping the working notes private.
The host can invite another reviewer later without giving them access to earlier decisions.

**Ad hoc** ties a contribution to its author and context. **Ab ante** makes the request explicit
before a reply leaves the participant’s application. The request names the recipient, reason,
permitted answers and deadline. The application decides whether the exact reply may leave.

The protocol preserves conflicting contributions. A shared Blackboard can use them to ask
for a decision. The application chooses who to involve, how to learn from prior decisions
and when a person must review or take over. Each relationship has its own permissions.

## Start with the library

Run `python quickstart/run.py` from this checkout for a signed local exchange.
The [quickstart](../quickstart/README.md) includes five scenarios, an installable Python example
and a [distributed exercise](../examples/shared-blackboard/mesh.py) with independent local hosts.
The [reference host](../examples/reference-server/meeting_host.py) and [peer](../examples/reference-peer/meeting_peer.py)
are replaceable examples. No central service is required by the core.

What the protocol is for, and what has been proven, is in [From the drawing to the rhizome](11-rhizome.md).
The [HTTP binding](12-http-binding.md) and [held read](13-held-read.md) describe what is implemented.

## What you can run today

| Goal | Entry point | Scope |
|---|---|---|
| Integrate a client | [Python](../packages/http/python/), [TypeScript source](../packages/http/node/src/client.ts) or [Rust](../crates/ad-hoc-ab-ante-http/), with its option `client` | Signed HTTP, webhook delivery, pull and held reads over SSE. The Node package is private. |
| Approve a reply locally | [Checked replies](../quickstart/README.md#use-the-library-in-your-application) | Optional application policy on the destination, attachment and exact outgoing content. |
| Meet, from two devices | [`examples/two-devices`](../examples/two-devices/README.md) | One page, six digits, sealed messages, and a place that either side may keep across a reload. Tried in simulated phones on one computer, and once between a real phone and a real tablet, on one Wi-Fi. For a network you trust. |
| Cooperate, four at a time | [`examples/four-participants`](../examples/four-participants/README.md) | Two zones, four processes, a network that reads nothing. Scripted roles, on one machine. |
| Keep a place across a reload | [`examples/keep-a-place`](../examples/keep-a-place/README.md) | A page takes its place again, if its person asked, and proves it. The browser's store is played by the test. |
| Host others | [Python](../packages/host/python/), [TypeScript](../packages/host/node/src/index.ts) or [Rust](../crates/ad-hoc-ab-ante-host/), rules in [chapter 18](18-hosting.md) | No framework. Seats, queues, questions, held reads, over memory or one SQLite file. No product uses it yet. |
| Connect participants | [Five scenarios](../examples/) | People and deterministic programs in a local exercise. No model or account needed. |
| Leave, rejoin or close a session | [Shared Blackboard](../examples/shared-blackboard/) | Independent local hosts in one process. Access to history depends on the invitation. |
| Evaluate workflow integrations | [n8n](../integrations/n8n/), [Make](../integrations/make/), [Zapier](../integrations/zapier/) | Local adapter tests. Verify delivery and credentials in your own deployment before production use. |

The examples bind to loopback and use in-memory state. Keep them local: `two-devices` alone opens to your network, when
you ask with `--lan`. An Internet deployment
needs authenticated peers, secure transport, explicit limits on retention and a policy for
withdrawal. Closing a link stops future access through that link. It cannot erase copies
already received. Autonomous discovery and cooperation between independently deployed AI
systems remain validation goals.

## The journey, in twelve steps

The protocol told as a shared notebook, with the business words and **the names from the code**.
Every `🔒` is held by the type: a program that breaks it **does not compile**. Every `🤝` is a
consumer obligation, written in [`spec/05`](05-conformity.md) and tried by the external
bench.

### 1. You cannot write without a ticket

Before writing, you take a **ticket**. If the boss is far away and their last answer is old, you are
not given one: they may have changed their mind.

*Business:* the **authority**, its **resolution** · *Code:* `Authority` · `Resolution` · `WriteTicket`

### 2. You write, and the ticket is torn up

One sentence, one ticket. For the next one, you need another.

*Business:* a **situated contribution** (*ad hoc*) · *Code:* `Journal::record` · `Entry` · `Actor` · `Rank` · `Seed`

### 3. You say where you got it from

Did you see it? was it dictated to you? do you suppose it? did a machine produce it? These are not
the same, and it stays **in your own notebook**.

*Business:* the **provenance** · *Code:* `Provenance` = `ByHand` · `Dictated` · `Hypothesis` · `Generated`

### 4. Every page holds the one before

A paper chain: if somebody tears a page out or swaps two, it shows at once. And you can stick in
**bookmarks** to come back to a moment.

*Business:* the **chain**, the **waypoints** · *Code:* `Digest` · `verify_chain` · `Waypoint` · `rewind_to`

### 5. Somebody looks — with a ticket saying how far, and who gave it

A person observes without taking part. **They are never refused the look**: looking is corrected by
the next look. But the boss handed them a **ticket** saying **how far** they look, and the ticket
keeps **who** gave it. If they want to *keep* what they see, that needs a consent.

*Business:* the **observant**, the **level**, the **notice** · *Code:* `Authority::observe(level)` · `ObserveTicket { level, granted_by }` · `Observant` · `notice()` → `Noticed` · `Consent` for `retaining`

### 6. 🔒 To speak to somebody, you must have looked

To address one particular person, you must hand over the "I have looked" token — and you only have
one. So **a decision never reaches anyone on its own**.

*Business:* nothing reaches anyone directly · *Code:* `Audience::addressed(_notice: Noticed, …)`

### 7. If you ask, you say everything — including what to do if nobody answers

**Whom** (a person, or just a *role*), **why**, **by when**, **what you expect**. And when the expiry
falls, the request **answers for itself**: *remind*, *escalate*, or *proceed* without the answer.

*Business:* a **prepared solicitation** (*ab ante*), the **expiry** and its **instruction** · *Code:* `Recipient` = `Person` | `Role` · `Reason` · `Expiry` · `on_lapse(now)` → `Remind` | `Escalate` | `Proceed`

### 8. What there is to do — without a number

No score. Three instructions only: put them **side by side** without arbitrating, **fold**, or
**rejoin**. And whoever receives it **promises to read them** — the notebook cannot force it, but we
check.

*Business:* the **handling**, a consumer obligation 🤝 · *Code:* `Handling { side_by_side, fold, rejoin }` · `Evidence`

### 9. 🔒 Your sentence stays yours until you say yes — and a yes may carry a date

What you wrote in your own corner becomes "everybody's" only if you said **yes to publish**. And if
your yes carries a **date**, after that date it no longer holds — one never asks for it without
saying *when*.

*Business:* the **crystallization**, the **dated consent** · *Code:* `Consent::granted_until` · `is_granted_at(now)` · `Crystallization::from(consent, &entry, shown, space, now)`

### 10. 🔒 To go out you need a session allowed to write, AND the crystallization — and only four things go out

One crosses only with **two keys**: a session allowed to write, and the crystallization of **that**
sentence (or of its withdrawal). Then out go **who**, **what**, **which session**, **which space**.
Nothing else.

*Business:* **what crosses** · *Code:* `Session` · `allows(Tool::Write)` · `project(&Session, &Crystallization, &entry, utter)` · `Outgoing` · `WrongEntry` · `NotAllowed`

### 11. What comes back is read — without knowing who arrived first

Other people's sentences come back: **who**, **what**, **which space**. **No order of arrival**: we
do not even carry what it would take to decide. And a rule's status is read; if two statuses
contradict each other, both are shown.

*Business:* the **collective statement**, the **rule status** · *Code:* `Statement { author, said, space }` · `read_rule_status` · `StatusDisagreement`

### 12. If you disagree, **both** are kept

That is the new idea: **the notebook does not converge.** Your version and theirs, **side by side**.
Nobody decides in your place — not the boss, not the ordering, not the notebook.

*Business:* the **reconciliation** · *Code:* `reconcile` yields `SideBySide { mine, theirs }`

### Three things that come back everywhere

**Filing.** The notebook knows **no drawer**. What you file, **you** replay, and what you send,
**you** carry — the notebook tells you how, and checks it.
*Code:* `Store::entries` → `Journal::restore` · `Transport::call` — 🤝

**Erasing.** You can ask that what concerns you be erased. The notebook **obliges and checks** — with
three arms, to be sure everything really went — but it is whoever files that erases.
*Code:* `Purgeable` · `PurgeKey` · `control_arm_trial`

**Refusing properly.** Never just "no": **which gesture**, and **why** — to whoever has proven who they are; to an observant without proof, one refusal that says nothing of what exists (A211).
*Code:* `Refusal { gesture, cause }`

> **In one sentence:** one does not write without a ticket, one says where things come from, one
> looks as far as one was allowed, one speaks to somebody only if somebody has looked, one publishes
> nothing without a yes that may carry a date, one crosses only with a session and a crystallization
> — and when we disagree, both are kept.

## The specification, which is authoritative

[`spec/`](README.md) opens with a reading order. Every chapter says its state: **held**, **promised**,
**due** or **proposed**.

| | |
|---|---|
| **Why** | [`11`](11-rhizome.md) from the drawing to the rhizome · [`07`](07-three-cousins.md) three cousins · [`00`](00-sketch.md) the sketch |
| **One side** | [`02`](02-core.md) the core · [`04`](04-spaces.md) the spaces · [`17`](17-the-loop.md) the loop |
| **Meeting** | [`14`](14-meeting.md) the meeting · [`15`](15-agreement.md) the agreement · [`19`](19-link.md) the link · [`16`](16-leaving-and-closing.md) leaving and closing |
| **Carrying** | [`12`](12-http-binding.md) HTTP · [`13`](13-held-read.md) the held read · [`10`](10-envelope.md) the envelope · [`03`](03-mcp-binding.md) MCP · [`18`](18-hosting.md) hosting |
| **Proving** | [`05`](05-conformity.md) conformity · [`08`](08-conformity-bench.md) the bench · [`09`](09-access.md) access · [`06`](06-amendments.md) amendments |

⚠️ **What the code does not hold yet is listed** in [`05`](05-conformity.md). The meeting, the agreement and the
loop run here, in two or three languages, on the same vectors. **No application has lived under them yet.**

## The crates

| | |
|---|---|
| `ad-hoc-ab-ante-zone` | the meeting, the agreement, leaving |
| `ad-hoc-ab-ante-core` | the core — no input-output, no store, no transport, **no clock** |
| `ad-hoc-ab-ante-mcp` | the binding — projection, elicitation; transport **supplied by the consumer**, synchronous or awaited |
| `ad-hoc-ab-ante-envelope` | the envelope — matter sealed end to end between two devices, through a relay that must not read it (A192) |
| `ad-hoc-ab-ante-http` | the HTTP binding — messages, signature, held events; with its option `client`, the ready participant: `attach_by_key`, `read`, `HeldRead`, `reply`, `checked_reply`, `ask`, `observe`, `receive`, network and clock given |
| `ad-hoc-ab-ante-link` | the twelve words: `listen`, `connect`, and what a link does |
| `ad-hoc-ab-ante-host` | hosting others — seats, queues, open questions, over any store (chapter 18) |
| `ad-hoc-ab-ante-host-sqlite` | a store in one file for it; apart, because it compiles SQLite and asks for Rust 1.97 |
| `ad-hoc-ab-ante-wasm` | the browser target |
| `ad-hoc-ab-ante-ffi` | the UniFFI target |
| `ad-hoc-ab-ante-abi` | the same module without JavaScript, carried by the Node and Python packages (`packages/`) |
| `ad-hoc-ab-ante-wiped` | the memory of these two modules: every block given back is zeroed first |

## The protocol, end to end

The whole journey, with **the names from the code**. Every `🔒` is held by the type: this is not a
run-time check, it is a program that **does not compile**.

```mermaid
flowchart TD

subgraph S1["① AUTHORITY — one does not write without a ticket, nor look without one"]
  Auth["Authority<br>RemoteCore · LocalHost · InProcess"]
  Reso["Resolution<br>fresh() · stale() · is_fresh()"]
  Auth -->|".ticket(&amp;Resolution)"| Tick(["WriteTicket"])
  Reso --> Tick
  Tick -.->|"RemoteCore + stale"| Ref["Refusal { gesture, cause: Cause }"]
  Auth -->|".observe(level)"| OTick(["ObserveTicket { level, granted_by }<br>always issued: looking is a read"])
end

subgraph S2["② AD HOC — the situated"]
  Tick ==>|"🔒 taken BY VALUE"| Rec["Journal⟨P⟩::record(_ticket, author, confirmed_by, provenance, seed, payload)"]
  Rec --> Ent["Entry⟨P⟩<br>id: EntryId · rank: Rank · prev_digest: Digest<br>author: Actor · confirmed_by · provenance · body"]
  Ent --> Bod["Body⟨P⟩ = Said(P) | Undone(Rank)"]
  Ent --> Prv["Provenance<br>ByHand · Dictated · Hypothesis · Generated"]
end

subgraph S3["③ THE CHAIN — every entry carries the digest of the one before"]
  Ent --> Ver["verify_chain⟨P: AsChainBytes⟩"]
  Ver -.->|"removal · reordering · tampering"| Ref
  Ent --> Way["Waypoint { name, at: Rank }<br>waypoint() · waypoints() · rewind_to()"]
end

subgraph S4["④ THE OBSERVANT — a GRANTED capacity, not a reader"]
  OTick ==>|"🔒 taken BY VALUE — the authority sets the level, the ticket keeps who granted it"| Obs["Observant<br>ephemeral(ticket) — keeps nothing, requires no consent<br>retaining(ticket, consent, duration, now) — keeps, under a bounded and dated consent<br>level() · granted_by()"]
  Cns2["Consent — ConsentKind::Observation"] -->|"Retention::bounded(consent, duration, now)"| Obs
  Obs -->|".notice()"| Not(["Noticed — attests that a look TOOK PLACE,<br>never WHAT it fell upon"])
  Rien["⛔ it consults NOTHING<br>neither Journal, nor Entry, nor Statement — zero occurrences<br>what it looks at lives outside the crate"] -.- Obs
end

subgraph S5["⑤ AB ANTE — the prepared solicitation"]
  Not ==>|"🔒 taken BY VALUE"| Add["Audience::addressed(_notice, recipient, expiry, reason, expected)"]
  Add --> Aud["Audience⟨E: Expected⟩<br>Broadcast | Addressed"]
  Add --> Rcp["Recipient = Person(Actor) | Role(RoleName)"]
  Add --> Exp["Expiry { deadline: Timestamp, lapse: Lapse }<br>lapsed(now) · on_lapse(now) → Option⟨Lapse⟩ — nothing while it holds, Remind, Escalate or Proceed once it has fallen"]
  Add --> Rea["Reason"]
end

subgraph S6["⑥ THE CONTRIBUTION — a PAYLOAD, not a sibling of Entry"]
  Aud --> Con["Contribution⟨E⟩::new(audience, evidence, handling)"]
  Con --> Evi["Evidence(Vec⟨Proof⟩)"]
  Con --> Han["Handling — the INSTRUCTION SET<br>side_by_side: show both, do not arbitrate<br>fold: foldable with what is there<br>rejoin: invite the author to rejoin<br>🤝 the consumer READS it and conforms"]
  Han ==>|"🔒 neither Display nor Ord"| Int["a handling can neither be SHOWN nor RANKED<br>handling_not_displayable.rs · handling_not_orderable.rs"]
  Con ==>|"this is the P of Journal⟨P⟩"| Rec
end

subgraph S7["⑦ THE CRYSTALLIZATION — the only passage from situated to collective"]
  Cns["Consent { kind: ConsentKind, state, bound, until }<br>Publish · BeSolicited · Observation<br>granted_until(kind, bound, until) · is_granted_at(now) · state_at(now) — Expired is COMPUTED, never written"]
  Cns ==>|"🔒 Publish AND is_granted_at(now)"| Cry["Crystallization::from(consent, &amp;Entry, shown, space, now)<br>entry() · rank() · space()"]
  Ent --> Cry
  Cry -.->|"otherwise"| Ref
end

subgraph S8["⑧ WHAT CROSSES — four fields, not one more"]
  Ses["Session { id, caps: Capabilities, attachment }<br>open(id, caps, attachment) · allows(Tool)"]
  Ses ==>|"🔒 .allows(Tool::Write), otherwise NotAllowed — elicitation, connected"| Prj["project(session: &amp;Session, crystallization: &amp;Crystallization, entry: &amp;Entry⟨P⟩, utter: &amp;U as Utterance⟨P⟩)"]
  Cry ==>|"🔒 the space comes from here, never from a string"| Prj
  Ent -->|"the same entry — or its undo, Undone(rank) — otherwise WrongEntry"| Prj
  Prj --> Out["Outgoing { session_id, author, content, space }"]
  Prj -.->|"reserved space · NotAllowed · WrongEntry"| Ref2["ProjectionRefusal"]
  Out -.->|"🤝 Transport::call(Tool, &amp;Outgoing) — the consumer carries"| Tra["Transport · Tool<br>Read · Write · Decide · Deliberate"]
end

subgraph S9["⑨ THE RETURN — shown, never arbitrated"]
  Out -.->|"round trip through the transport, OUTSIDE the crate"| Sta["Statement { author, said, space }<br>no server order — we do not carry what it would take to decide"]
  Sta --> Rcl["reconcile(local, returned: &amp;[Statement], r: &amp;Reducer)"]
  Rcl --> Sbs["SideBySide { mine, theirs }"]
  Sta --> Rst["read_rule_status → RuleReading<br>RuleStatus: Reinforced · Pending · Pruned"]
  Rst -.-> Dis["StatusDisagreement { one, other }<br>no clock, no right to decide"]
end

subgraph S10["⑩ THE SUBSTRATE — 🤝 what a consumer implements"]
  Sto["Store⟨P⟩ — append · entries<br>Purgeable::purge"]
  Sto -.->|"🤝 Store::entries(&amp;Space) → Journal::restore(space, entries) — the consumer replays"| Rec
  Psb["PurgeSubject<br>write_under · count_under · purge"]
  Psb --> Cat["control_arm_trial(subject, target, control, how_many) — the three-arm trial"]
  Cat -.-> Pf["PurgeFailure"]
end
```

### What the diagram does not connect, and why

Three absences, which are decisions and not oversights.

| **the authority and the observant never meet** | `Authority` guards **writing**, the observant guards **addressing**. `observation.rs` mentions neither `Authority`, nor `Journal`, nor `Entry`, nor `Statement` — zero occurrences. No authority decides "what observants see": the protocol has no directory, no subscription, no permissions |
|---|---|
| **the observant consults nothing** | it is a **capacity**, not a reader. `Noticed` attests *that a look took place*, never **what** it fell upon. What an observant looks at lives **outside the crate**, at the consumer's |
| **what bounds an observant is the consent — and only if it keeps** | `ephemeral(ticket)` requires **no** consent: *looking without keeping asks for nothing*. It is **keeping** that creates the object of the consent, not looking |

⛳ And a relation one misreads unless it is said: **`Contribution` is not `Entry`'s sibling, it is its
content.** The type's doc says so — *"the reference implementation of the payload"* — hence one
writes `Journal⟨Contribution⟨E⟩⟩`: the entry is the record, the contribution is what it carries.

### Three passage locks, and two prohibitions

| 🔒 `WriteTicket` **taken by value** | `record(_ticket: WriteTicket, …)` consumes it. One ticket, one entry. Reusing it does not compile |
|---|---|
| 🔒 `Noticed` **taken by value** | `Audience::addressed(_notice: Noticed, …)`, and `Observant::notice()` is its **only** source ⟹ **a decision never reaches anyone directly** |
| 🔒 **the crystallization** | `Crystallization::from` refuses if the consent is not `Publish` **and** granted — the **only** point where a situated contribution becomes collective |

The three above **bar a passage**: without them, one does not move. The two below **forbid a use** of
what one already has — and they are two of the ten compile refusals.

| 🔒 a handling cannot be **shown** | `Handling` implements neither `Display` nor `ToString`: it must be extracted instruction by instruction, deliberately |
|---|---|
| 🔒 a handling cannot be **ranked** | neither `PartialOrd` nor `Ord`. ⛳ *Nothing here is ranked, because nothing here is counted* — the numeric degree was removed, for want of knowing how to produce it |

### The vocabulary, grouped

| **what authorises** | `Authority` · `Resolution` · `WriteTicket` |
|---|---|
| **what is written** | `Journal` · `Entry` · `EntryId` · `Rank` · `Digest` · `Actor` · `Seed` *(one per entry)* · `Provenance` *(it does not cross)* · `Body` · `Waypoint` |
| **what looks** | `Observant` · `ObservationLevel` · `Retention` · `Noticed` · `Consent` · `ConsentKind` · `ConsentState` · `BoundedDuration` |
| **what solicits** | `Audience` · `Recipient` *(a person **or a role**)* · `Expiry` · `Lapse` · `Reason` · `Expected` · `Criterion` · `Enumerable` |
| **what there is to do** | `Handling` *(side by side · fold · rejoin)* · `Evidence` · `Proof`<br>⛔ **no number**: the protocol does not know how to measure agreement, so it does not pretend to carry it |
| **what crosses** | `Crystallization` · `project` · `Utterance` · `Outgoing` · `Space` |
| **what comes back** | `Statement` · `reconcile` · `Reducer` · `SideBySide` · `RuleStatus` · `RuleReading` · `StatusDisagreement` |
| 🤝 **what you implement** | `Store` · `Purgeable` · `PurgeSubject` · `PurgeKey`, tried by `control_arm_trial` |
| **what refuses** | `Refusal { gesture, cause }` — the **gesture** refused, never only the object |

## Seeing the protocol work, with no product at all

```sh
cargo run -p ad-hoc-ab-ante-mcp --example a-session
```

A whole session, played and narrated in eleven acts: the authority ticket, the situated
contribution, the chain and its break, **the observation token**, the prepared solicitation, the
crystallization guarded by consent, what crosses and what stays, **the disagreement nobody
resolves**, the undo by compensation, the rule status with no emitter, and the three-arm purge.

⚠️ **What it does not show**: there is **no server at the end**. The crate has neither transport nor
store, by design — *what is missing there is missing because it belongs to the consumer.*

## Proving a port's conformity, without importing the crate

[`conformity/vectors.txt`](../conformity/vectors.txt) — canonical inputs, expected outputs, one per
line. **Seven families**: trajectory, chain break, compensation, projection, **named refusals**,
rule status, **purge**. Any language can replay them.

> A conformity one can only declare is a conformity nobody measures.

⛔ They are **generated by the crate and confronted with the versioned file** at every `verify` —
and the chain never regenerates them: *a chain that regenerates what it compares no longer compares
anything.*

⚠️ What they do **not** cover: the ten compile refusals, which do not transpose. See
[`spec/08`](08-conformity-bench.md).

## Verifying

```sh
sh tools/verify.sh
```

**Twenty-seven steps**: **formatting**, **CI contract**, repository forbidden list, **the tree**, **witness arms of
the guards**, **void probe**, **guard names**, **tree intact**, **EXTERNAL consumer**, native trials, **the HTTP participant behind its option**,
compile refusals, **minimum manifest version**, **cleanliness borrowed from no local exclusion**,
**comparison of the two surfaces**, **clippy on all flags**, **faults known in the dependencies**, documentation, inert core, acyclicity,
golden case on `wasm32`, on UniFFI, and on the TypeScript bindings, and the **HTTP binding's two ports** replaying
the crate's vector, then the **npm packages** built and installed.

A **skipped** step — the tool is missing — is not a green step. The chain **names** it and then
refuses the word "clean":

> A step that tried nothing and a step that tried everything do not yield the same word.

The second one earns its name. `tools/check-guards.sh` **plants real faults** and checks **three**
things: that the guard **bites**, that it **releases** once the fault is removed, and that it
**refuses to call clean what it has not read**.

> A guard tried only on healthy code proves nothing. And a guard that never releases is as broken as
> a guard that never bites — only harder to see, because it looks strict.

The third came last, and it was the biggest: the guard was **green while excluding `spec/`,
`crates/` and `tools/`**, all the while announcing *"no file exempted"*. The witness arm therefore
blinds it **one territory at a time** and requires it to refuse.

> A guard that proves its patterns without proving its coverage shows that it would know how to
> search, not that it has searched.

Separately:

```sh
cargo test --workspace
cargo test -p ad-hoc-ab-ante-core --test compile_refusals
cargo test -p ad-hoc-ab-ante-core --test situations
wasm-pack test --node crates/ad-hoc-ab-ante-wasm
cargo test -p ad-hoc-ab-ante-mcp --features ts   # generates packages/types/
```

For the UniFFI target, the bindings are produced before the trial:

```sh
cargo build -p ad-hoc-ab-ante-ffi
# `sh tools/verify.sh` does this by itself. By hand, the name depends on the system:
# `ad_hoc_ab_ante_ffi.dll` · `libad_hoc_ab_ante_ffi.so` · `libad_hoc_ab_ante_ffi.dylib`
cargo run --bin uniffi-bindgen --features tool -- generate --library target/debug/<library> --language python --out-dir target/bindings
python crates/ad-hoc-ab-ante-ffi/tests/golden_case.py
```

## The golden case, and why it fits in **a single file**

[`golden-case.txt`](../conformity/golden-case.txt) carries three identifiers. The **three targets** — native,
`wasm32`, UniFFI — compare themselves against it.

Before, each compared **two runs of itself**: three proofs of internal coherence, read as one proof
of agreement. And they **could not** agree — the author enters an entry's identifier, and it was
`navigateur` on one side, `mobile` on the other.

> Three independent claims do not make one shared claim.

## What is proven by **not compiling**

**Ten programs**, across two crates, must fail — and the day one of them passes, **a guarantee has
fallen.**

Six in the core, in `crates/ad-hoc-ab-ante-core/tests/refusals/`:

- showing a handling through interpolation;
- ranking it;
- **reaching a recipient without an observation token** — the central invariant;
- setting a lasting retention by hand;
- writing without an authority ticket;
- **looking without a ticket from the authority** — an observant is not built by hand.

Four in the binding, in `crates/ad-hoc-ab-ante-mcp/tests/refusals/` — they hold guarantees prose could not
hold on its own:

- **attaching to a status emission what established that status** — there is no parameter;
- **building an emission by another route** — the field is private;
- **crossing without the crystallization or the session** — the old form, a space as a string, no
  longer compiles;
- **reading a status without writing the case where nobody emits** — `RuleReading` is not
  extensible, and it is the one place in the crate where the absence of `#[non_exhaustive]` **is**
  the guarantee.

> A guarantee held by the absence of a field is not circumvented by distraction. A guarantee held by
> a sentence is.

## Two rules of writing

**Everything is in English — the prose included.** The repository held two languages for a long
time: French prose, English public identifiers (A26, A67, A180, A183). The owner removed the border
itself on 2026-09-07 (**A184**): *two languages in one repository is a reader who must know which one
applies where before knowing what is being said.* The register keeps the successive borders, each
with its motive.

⛳ What does **not** move: the content the protocol carries stays in the language of whoever writes
it. *"relever la vanne avant la crue"* is a user's sentence, not the repository's.

**The specification precedes the code.** When the two diverge, the specification is right and the
code is at fault.

⚠️ **Such a rule is dangerous the moment one stops comparing**: it then speaks with authority for a
bygone state, and "fixing the code" means undoing what had been factored out. That happened here. So
one step of the chain compares the two surfaces, and **any public item this corpus does not name
turns the repository red**.

## Licence

MIT. No reciprocity, no disclosure obligation: a consumer can import it into a closed repository
without opening anything.
