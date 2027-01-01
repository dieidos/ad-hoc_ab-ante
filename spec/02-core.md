# 02 — The core

> **State: held.**

`ad-hoc-ab-ante-core` orders, replays, reconciles, and refuses what must not be expressible. It touches no
network, no file and no clock.

> The core is **inert**. Everything that acts belongs to the application, and that is what lets products with
> incompatible rules share it.

- **Time enters by argument** (A34). `Timestamp(u64)` is supplied by the caller. *A journal that reads the
  clock never replays the same trajectory twice.*
- **Nothing is stored** (A48). `record` returns the entry; the application keeps it.
- **Nothing is sent** (A33). The bindings carry.

The core is one participant's side. It knows neither zones nor hosts: chapters [`14`](14-meeting.md) to
[`18`](18-hosting.md) are built around it.

---

## The journal

**One journal per space** (A46).

```rust
pub struct Journal<P> { space: Space, /* … */ }

pub struct Entry<P> {
    pub id:           EntryId,           // DERIVED, never drawn at random (A40)
    pub rank:         Rank,              // monotonic within the journal's space
    pub prev_digest:  Digest,            // the chain
    pub author:       Actor,             // opaque, and NEVER a proof
    pub confirmed_by: Option<Actor>,     // distinct from the author
    pub provenance:   Provenance,
    pub seed:         Seed,
    pub body:         Body<P>,           // Said(P), or Undone(Rank)
}

pub enum Provenance { ByHand, Dictated, Hypothesis, Generated }
```

- **The journal is the authority; the state is derived by replay.**
- `Actor` is an opaque string. Identity is established elsewhere, and whoever authorises on this field is
  mistaken.
- **The seed travels in the journal.** Without it a replay is plausible; with it, it is true.

| Gesture | Effect |
|---|---|
| `record(ticket, …)` | chains, assigns the rank, **returns the entry to persist** |
| `restore(space, entries)` | takes back what the application reread |
| `entries()` | the ordered sequence |
| `standing::<R>()` | the state, by replay, compensated entries skipped |
| `undo()` / `undo_one(rank)` | **write a compensation** |
| `waypoint(name)` / `waypoints()` / `rewind_to(waypoint)` | named points, and the return to one |
| `pending()` | the entries laid down as hypotheses and not compensated. An entry is never changed: settling one is recording another, or undoing it |
| `verify_chain()` | checks the chain, and **returns the head it leads to** (A221) |

### Undoing is writing

`undo` **adds** an entry and removes nothing (A39): *one entry more, not one entry less.* The history stays
verifiable, and an `undo` never looks like an alteration.

### What the chain proves

Each entry carries the digest of the one before. An entry removed from the middle, moved or altered breaks the
next link.

Every entry's identifier is recomputed, the first and the last included, so an altered end is seen too (A221).

⚠️ **The chain cannot see its own end.** Nothing comes after the last entry: *removed*, it leaves a chain that
holds. That is why `verify_chain` returns a head instead of saying yes:

- the application compares it with **a head kept elsewhere** 🤝;
- with no such head, the answer is *consistent as far as it goes*, never *intact*.

And even complete, it detects **accidents**. Whoever can rewrite the whole journal can rewrite the whole
chain. Only a head already given to somebody else shows it.

---

## Reconciliation

Its two inputs are the local journal and what came back from the collective (A42).

```rust
pub struct Statement { pub author: Actor, pub said: String, pub space: Space }

pub fn reconcile<P, R: Reducer<P>>(local: &Journal<P>, returned: &[Statement], r: &R)
    -> Vec<SideBySide<P>>;

pub struct SideBySide<P> {
    pub mine:   Entry<P>,        // my entry, entire
    pub theirs: Statement,       // the collective statement, exactly as it came back
}
```

**The core does not settle, and offers no way to** (A51). *The most recent wins* would need a clock and would
overwrite in silence. *The host's order wins* would give the host the last word. A `Statement` carries no
order at all: *we do not carry what it takes to settle a thing we have decided never to settle* (A177).

`Reducer` carries the fold and the key: whoever knows how to fold knows how to say that two things aim at the
same object (A35, A43).

---

## Authority

```rust
pub enum Authority { RemoteCore, LocalHost, InProcess }

impl Authority {
    pub fn ticket(&self, r: &Resolution) -> Result<WriteTicket, Refusal>;
    pub fn observe(&self, level: ObservationLevel) -> ObserveTicket;   // always issued (A178)
}
```

**One does not write without having asked.** `record` consumes a `WriteTicket`.

| Authority | When its last answer is stale |
|---|---|
| `RemoteCore` | **refused**, naming the failure and the gesture |
| `LocalHost` · `InProcess` | issued: the authority is here |

> A stale read is corrected by the next one; a stale write stays where it fell.

**Looking takes a ticket too, and it is never refused.** The authority sets how far one looks; the ticket keeps
who allowed it. *Every ticket is a witness of provenance*: who holds the `Authority` object is 🤝.

---

## A request to somebody

```rust
pub struct Contribution {
    pub audience:  Audience,
    pub evidence:  Evidence,     // MANDATORY, may be empty: it then reads "no evidence supplied"
    pub handling:  Handling,
}

pub enum Audience {
    Broadcast,
    Addressed {                          // built ONLY from a Noticed
        recipient: Recipient,            // Person(Actor), or Role(RoleName)
        expiry:    Expiry,               // { deadline, lapse }
        reason:    Reason,
        expected:  Expected,             // one value of a finite list
    },
}

pub enum Lapse { Remind, Escalate, Proceed }
```

`Contribution` is a reference payload, **never the journal's type** (A2).

### 🔒 A decision never reaches somebody directly

`Audience::Addressed` is built only from a `Noticed`, and `Observant::notice` is its only source (A54). A
decision has no path to a recipient. It is not forbidden: it is inexpressible.

The token attests **that a look took place**, never what it fell on (A57).

### 🔒 A request says everything

Recipient, reason, expected answers and expiry are inline, without `Option` (A55). The answers form a finite
list (A59): *an answer in free text turns the request into an endless chore.* A recipient may be a role (A58),
which lets one ask *whoever knows how*.

`expiry.on_lapse(now)` gives the instruction once the time has passed, and nothing before. The core relaunches
nothing (A23).

**`Proceed` never means yes.** Whoever asked goes on as if no answer had come: an invitation nobody answers gives no
seat. No lapse turns a silence into a consent.

### Evidence is a reference

`Proof { space, reference }` says where an item is to be found, never the item (A45). It does not travel on the
wire yet: [`17`](17-the-loop.md) proposes its road.

---

## Handling: three instructions, and no number

```rust
pub struct Handling { pub side_by_side: bool, pub fold: bool, pub rejoin: bool }
```

- `side_by_side`: show both versions, **do not arbitrate**;
- `fold`: may be folded in with what is there;
- `rejoin`: invite the author to rejoin the current line.

🔒 It implements neither `Display` nor an order: it can be neither shown by accident nor ranked. ⚠️ `Debug` is
kept, so an application that must never show it holds the rest itself.

> **A numeric field is a promise to measure** (A176). Nothing here knows how to measure an agreement.

---

## Observation and consent

```rust
pub enum ObservationLevel { Preparation, Shadow }
pub enum Retention { None, For(/* private */) }
pub enum ConsentKind  { Publish, BeSolicited, Observation }
pub enum ConsentState { Granted, Declined, Expired, NeverAsked }
```

- **Four states, not a boolean**: one does not ask in the same way somebody who said no and somebody who was
  never asked.
- **One single object**, so that everything one agreed to can be listed, and withdrawn, in one gesture.
- **A consent is asked about at an instant** (A179). `is_granted_at(now)`; past its date, `Expired` is
  computed, never written.
- **Keeping needs a consent; looking does not.** `Observant::ephemeral(ticket)` keeps nothing.
  `Observant::retaining(ticket, consent, duration, now)` requires a standing consent and a bounded duration.
  🔒 A retention without a limit cannot be written.
- An observation crosses neither a person, nor a node, nor a duration (A25): *two observations of the same
  node, six months apart, recompose into a profile.*

---

## The crystallization

```rust
pub struct Crystallization { /* private: identifier, rank, space, fingerprint of what was shown */ }
impl Crystallization {
    pub fn from<P>(c: &Consent, entry: &Entry<P>, shown: &str, space: Space, now: Timestamp) -> Result<Self, Refusal>;
    pub fn covers(&self, author: &str, sentence: &str) -> bool;
}
```

The one point where what is mine becomes common. It needs a standing `Publish` consent, whose default is
**no**, and it is `project`'s only door (A178). What crosses is the entry that crystallized. Its withdrawal is
accepted by the same crystallization, and puts nothing on the wire.

**A yes covers what was shown** (A221). `shown` is the sentence the person had under their eyes, byte for byte.
The crystallization keeps its fingerprint, with the author and the space, and `project` compares: another
sentence, another author or another place does not cross.

- The fingerprint is private, absent from `Debug`, never written and never sent: a short sentence can be found
  again from its fingerprint by trying.
- ⚠️ `shown` comes from the caller. The type proves that nothing else crosses; it does not prove that a screen
  showed it 🤝. Nor does it cover the session: an application whose screen names one checks it itself 🤝.

---

## Spaces and closed lists

`Space::parse` never fails: a space is known, or foreign and kept as it is ([`04`](04-spaces.md)).

```rust
pub trait Enumerable: Copy + Eq + 'static { fn all() -> &'static [Self]; }   // the list, PROVEN finite
pub trait Criterion: Enumerable {}      // why something crystallizes
pub trait Expected: Enumerable {}       // what a request accepts as an answer
```

A free string cannot implement `Enumerable`: that is what proves the list closed (A47).

---

## What the application supplies

```rust
pub trait Store     { /* the durable write, entry by entry */ }
pub trait Purgeable { type Error; fn purge(&mut self, k: &PurgeKey) -> Result<(), Self::Error>; }
pub trait Reducer<P>{ /* the fold and the key */ }
pub trait Utterance<P> { fn say(&self, p: &P) -> String; }
```

- `Store` asks for no atomicity across entries: a partial write is a state with a name, and the chain shows it
  (A28).
- **Rereading is replaying** (A190): store the gestures, replay them, compare each identifier, check the
  chain.
- `PurgeKey` is opaque (A44): a space, a client, a participant, a zone.
- `Utterance` supplies **the sentence** that crosses (A52). The core invents none.

---

## Trait members — public **without carrying the word `pub`**

What an application writes lives here: a member of a `pub trait` is public without being marked `pub`.

| Trait | What the consumer writes |
|---|---|
| `Store` | `type Error` · **`append`** — persists an entry · `entries` — rereads a space, in order |
| `Purgeable` | `type Error` · `purge` — erases everything belonging to a key |
| `PurgeSubject` | `write_under` · `count_under` · `purge` — the three gestures the control arm requires |
| `Reducer` | `type State` · `type Key` · **`initial`** — the fold's starting state · `fold` · `key` · `key_said` |
| `Utterance` | `say` — the sentence, as it will be read aloud |
| `Enumerable` | `all` — the finite list, **proven** |
| `AsChainBytes` | **`chain_bytes`** — what a value gives to the digest. *The length prefix prevents sliding* |

📌 **`type Error` is the store's own, never a `Refusal`**: *write errors must not be mixed with
protocol refusals.* That is why each trait declares it instead of imposing one.

## The rest of the public surface, named

| Type | What it carries |
|---|---|
| `Enumerable` | **the trait the consumer implements** to prove a list closed |
| `PurgeSubject` | **the trait the consumer implements** so that their purge is triable: `write_under`, `count_under`, `purge` |
| `Waypoint` | a named point of the journal — `{ name, at }`. It is what `rewind_to` comes back to |
| `Cause` | the "why" half of `Refusal { gesture, cause }` — enumerated, never a free string; owed to whoever has proven who they are, never to an observant without proof (A211) |
| `BoundedDuration` | the duration of a `Retention::For`, **with a private field**: it is built only by `bounded`, hence never without a consent |
| `Digest::ROOT` | the digest of the predecessor **of the first entry** — thirty-two zeros |

## The callable surface, named

**Building, and refusing:**

| | |
|---|---|
| `Resolution::fresh` · `Resolution::stale` · `is_fresh` | the resolution served by the authority, and its freshness. A `stale` one under `RemoteCore` **refuses the ticket** |
| `Authority::observe` · `ObserveTicket::level` · `granted_by` | the look ticket — always issued, it carries the level granted and who granted it (A178) |
| `Crystallization::rank` | the rank of what crystallized — the one its compensation aims at |
| `Expiry::on_lapse` | the instruction, returned only once the expiry has fallen (A178) |
| `Observant::ephemeral` · `Observant::retaining` | an observant that retains nothing, and one that retains — **both consume a ticket** — the second **requires a consent**, and that is why it returns a `Result` |
| `Consent::never_asked` · `Consent::granted` · `granted_until` · `is_granted_at` · `state_at` | the states of a consent, **at an instant** (A179): the protocol does not expire an agreement by itself |
| `Audience::addressed` | **the only** way to build an addressed audience — it requires reason, expiry, expected reply **and** observation token |
| `Evidence::none` · `is_empty` | the absence of evidence, said rather than implied |

**Reading, without ever settling:**

| | |
|---|---|
| `Journal::head` · `is_compensated` | the chain head, the replayed journey, and what has been compensated — *a compensation removes nothing, it adds* |
| `Digest::bytes` · `hex` · `EntryId::hex` | the bytes of a digest, and its legible form |
| `Digest::from_bytes` · `EntryId::from_bytes` | **for the reread, never for the write** (A190): a consumer hands back to `Journal::restore` the bytes its store reread; a NEW entry's digest and identifier are derived, and only the journal derives them |
| `Space::as_text` · `is_protocol` | the space as it will cross, and whether it belongs to the protocol |
| `BoundedDuration::value` | a bounded value, **returned without ever becoming comparable** between retentions |
| `Observant::level` · `retention` | the observation level and what it retains |
| `Timestamp::from_raw` · `raw` | time **enters by argument**: there is no `now()`, and that is a step of the chain |

## What the type must make inexpressible

These are not rules to document: they are programs that must not compile. **Ten of them**, one file
each, and each paired with a positive trial that proves the legitimate path still works (A93):

- writing without an authority ticket — `write_without_ticket`;
- **observing without a ticket** — `observe_without_ticket`;
- **reaching a recipient without an observation token** — `recipient_without_notice`, and *a
  fortiori* from a decision;
- a lasting retention without a consent, or beyond its bound — `retention_without_consent`;
- **displaying** a `Handling` by interpolation — `handling_not_displayable`;
- **comparing or ordering** a `Handling` — `handling_not_orderable`;
- crossing towards the collective without a crystallization — `cross_without_crystallization`;
- attaching to a status emission what established it — `emission_with_its_readings`;
- reaching `ab-ante.rule:*` by a second route — `emission_by_another_route`;
- reading a rule status without handling the empty case — `reading_without_the_empty_case`.

⚠️ And resolving a `SideBySide` is **not** on this list, deliberately: there is nothing to refuse,
because there is nothing to call. *An absent interface leaves no program to fail.*

---

## The public fields

| Field | What it carries |
|---|---|
| `Entry.body` | what the entry carries — a statement (`Said`) or a compensation (`Undone`). ⚠️ There is **no accessor**: a consumer filters `Body::Said` themselves, and that is deliberate — *a compensated entry is not a statement* |
| `Waypoint.at` | the **rank reached** when the point was laid down. A rank, never a date |
| `Consent.until` | the expiry of the agreement itself, **in the consumer's time** — the core does not read the clock (A34) |
| `Consent.bound` | the **duration bound** the agreement admits, if the consumer sets one |
| `Proof.reference` | what designates the item **over there**, at the consumer's — never the item, and never a proof of identity |
| `SideBySide.mine` · `SideBySide.theirs` | the entry entire, and the collective statement **exactly as it came back**. ⛔ Both are **kept**: *the protocol shows the disagreement, it does not arbitrate it* |
