# 03 — The MCP binding

> **State: held** by `crates/ad-hoc-ab-ante-mcp`. The transport is supplied by the application.

How a participant writes on a shared board served over MCP. It is **one** binding: the core works without it,
and so does a meeting. *A board is a good way to pick up somebody's work. It is not a condition for meeting
them.*

---

## What crosses

Four fields, and not one more: **session identifier · author · content · space**.

| Stays in the local journal | Crosses to the board |
|---|---|
| seed · rank · digest · provenance · waypoints | the **sentence** · its **space** |

What crosses is less than what is kept, on purpose (A20). A local `undo` therefore undoes nothing on the board:
withdrawing what has crossed is a second gesture, everybody can see it, and it adds a sentence.

**The author transmitted is never a proof.** The server compares it with the identity it attested itself.

## The two doors

`project` is the only road out (A178), and it asks for both:

1. a **session** entitled to write, `Session::allows(Tool::Write)`, otherwise `NotAllowed`;
2. the **crystallization** of this entry, or of its withdrawal, otherwise `WrongEntry`. The space comes from
   it, never from a string.

**And it checks a third thing: the bytes** (A221). `project` utters the sentence **once**, compares it with what
the person was shown, and sends that same string. If they differ, `NotWhatWasShown`: show it again, ask again.

## The content is read aloud

- short sentences, lists of three to five;
- nothing essential carried by bold, colour or position;
- a client that ignores every convention still reads **sentences in spaces**.

That is the binding's test. If it breaks, the convention has become a lock.

## Asking the person

The elicitation capability lets the server put a question to the human. It is required in order to **write**,
never in order to read (A16).

⚠️ **Declare it always.** Attaching a fresh session requires it, and attaching precedes reading. A client that
thinks *I only read* would be refused the reading too.

**Three outcomes, never two** (A14): `accept`, `decline`, and `cancel`, which decides nothing and leaves the
request pending. A request is **kept**, and shown when its recipient comes back: nobody is assumed to stay
connected.

## Reading

Reading is the source of truth. If the server says how fresh a read is, the application passes it on 🤝. If it
does not, the application says so: *a cache one cannot say is stale is a silent lie.*

Any other road an application opens to the same data must authenticate as strongly (A17).

---

## The status of a rule

A shared board may carry a rule's status, **reinforced · pending · pruned**, in the three spaces reserved for
it ([`04`](04-spaces.md)). One road writes it, one road reads it.

**Reading.** `read_rule_status(rule, what_came_back)` gives three answers that are never merged:

| | |
|---|---|
| `Ok(Emitted(_))` | one status |
| `Ok(NoEmitter)` | **nobody emits**. 🔒 A `match` that forgets this case does not compile |
| `Err(StatusDisagreement)` | two statuses contradict each other. No method settles it |

An unknown qualifier gives no status: it is never read as the nearest one. An application that receives nothing
says so on screen, with `RuleReading::NO_EMITTER_NOTICE`, and shows no other measure instead (A8).

**Writing.** `StatusEmission::new(session, author, rule, status)` is the only road.

- 🔒 the space follows from the status and cannot be chosen;
- 🔒 there is no place for what established the status;
- `project` refuses an ordinary entry aimed at these spaces, naming the road that remains;
- 🤝 nothing stops a payload assembled by hand: the application owns its transport (D13).

| Field | Value |
|---|---|
| `content` | **the rule's sentence, in clear**, and it alone |
| `space` | `ab-ante.rule:reinforced` · `:pending` · `:pruned` |

One emission per change, never a state repeated at intervals.

## The binding's public surface, named

| Type | What it carries |
|---|---|
| `Tool` | the **four** public tools — `Read`, `Write`, `Decide`, `Deliberate` — and `mutates()`, which says which ones require elicitation |
| `Transport` | **the trait the consumer implements**: `type Error` — its own, never mixed with protocol refusals — and `call` |
| `AsyncTransport` | the same, **awaited** (A196): `type Error` and `call`, no executor and no thread bound imposed |
| `Session` · `SessionId` | the session, and its identifier as the host gives it |
| `Capabilities` | what the client can do, **observed at connection time** |
| `Attachment` | `Attached` or `Fresh` — and `Fresh` without elicitation **fails at connection time** |
| `SessionRefusal` | the two refusals, which name **the cause and the gesture** |
| `Outgoing::FIELDS` | the four names that cross, in order — used by the *no new key* trial |
| `Outgoing::to_wire` | the four fields on the wire (A195): one JSON object, in this order and no other — `projection.wire` |
| `RuleReading::NO_EMITTER_NOTICE` | the sentence to put on screen when nobody emits |

**What can be called:**

| | |
|---|---|
| `Session::open` | opens a session — **refuses at connection time** if it is `Fresh` without elicitation |
| `Session::allows` | says whether a gesture is allowed, and **names the refusal** otherwise |
| `project(&Session, &Crystallization, &Entry, &utter)` | **the only route** of crossing: session, crystallization, entry, utterance |
| `RuleStatus::from_space` | recognises a status in a protocol space, and **yields `None` for an unknown qualifier** |
| `StatusEmission::outgoing` | the payload, borrowed — a duplicate that consumed it was removed (A177) |


## Refusals

The binding refuses **closed**: if an authorisation is not verifiable, it refuses — it does not write
elsewhere, does not degrade, does not silently retry.

Every refusal names **the cause and the gesture**.

| `ProjectionRefusal::NotAllowed` | the session has no right to write — the session refusal, carried as is |
|---|---|
| `ProjectionRefusal::WrongEntry` | the crystallization covers another entry — **both identifiers** are named |
| `ProjectionRefusal::NotWhatWasShown` | the sentence or the author is not what the person saw when they said yes |
| `ProjectionRefusal::ReservedSpace` | the space belongs to the protocol — the remaining route is named |

---

## The binding's public fields

| Field | What it carries |
|---|---|
| `Capabilities.elicitation` | **the client can solicit the human**. It is the capability A16 requires in order to **mutate** |
| `StatusDisagreement.one` · `.other` | the **two** contrary emissions, each in its own status space |
