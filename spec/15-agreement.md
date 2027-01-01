# 15 — The agreement

> **State.** The terms, the signed gestures and the judgement are **held** by the crate `ad-hoc-ab-ante-zone`, and by a
> second implementation that gives the same answers on `conformity/zone-vectors.txt` (A222). **No application lives
> under one yet.** The consent of one person for one sentence is held by [`02`](02-core.md), and nothing here replaces it.

**The agreement is the zone.** It says why the members are there, what may pass between them, until when, and
what will be left. Before it, there is an invitation. After it, there is a trace, or nothing.

---

## What it does not replace

| | Answers | Given by | Covers |
|---|---|---|---|
| **the agreement** | what *may* pass here? | every member | a scope |
| **the consent** | does *this* leave? | the person concerned | one content, for its recipients |
| **the mandate** | what may my agent do for me? | the person who sends it | the agent's gestures |

An agreement never publishes anything. A message leaves only if the three allow it. **The narrowest one
wins.**

## What it says

| Field | Holds |
|---|---|
| `spec` | `ad-hoc-ab-ante-zone/1` |
| `zone` · `revision` | the zone's identifier, and a number that starts at 1 |
| `purpose` | one sentence a person can read aloud |
| `host` | the key of whoever hosts, and `successor`: **a role with a single place**, who may take over, or null. Its key comes with its acceptance, as every member's does |
| `members` | for each **role**: `places`, `nature`, and whether the zone `needed` it to stand. No key but the host's. `nature` says **who agrees**: `person` covers what that person's own device computes and sends for them; `program` is an agent that accepts and renews by itself; `any` is either |
| `spaces` | the places used here ([`04`](04-spaces.md)). They mean something inside this zone only |
| `passes` | the list of what may pass: from which role, to which roles, which kind of message, in which spaces, which codes, and which `mentions` ([`17`](17-the-loop.md)). It opens a possibility: the dated yes of a person for one content stays needed |
| `onward` | who else may receive it: nobody, or a list |
| `reads` | what a late arrival sees: what comes after them, the current state, or the past from a given point |
| `renewal` | how long a right holds without being renewed, in seconds: 1 to 2,678,400 (31 days) |
| `ends` | a safety `deadline`, always present; the `event` that closes the zone sooner; and `closed_by`, who may close it: `any` member, the `host`, or a `majority`. **There is no default** |
| `ends_without` | the roles whose departure ends the zone |
| `keeps` | what stays after the end: `what`, `by` whom, for what `use`, `until` when. `null` means **no end date**, and is shown as such before the yes. **An empty list means nothing stays** |
| `clear` | what the host can read: everything, codes only, or nothing |
| `again` | `true`: once this is over, another agreement may cite it ([`16`](16-leaving-and-closing.md)). **Unwritten when it may not** |
| `cites` | in a first revision, the fingerprint of the last agreement of a zone that is over. **Unwritten when there is none** |

**What is not listed does not pass.** An agreement has no "etc.", and a field left out makes it malformed
rather than open. Only `again` and `cites` are left out when they do not serve: `false` or `null` is malformed, and one agreement keeps one text.

**The offer names no key.** Nobody can put a guest's key in the terms before having met them. Keys enter with the
acceptances, below.

It is written as the messages of [`12`](12-http-binding.md) are: one JSON object, its keys in a fixed order,
integers only, read strictly. Its **fingerprint** is the SHA-256 of those bytes. Two people who hold the same
fingerprint read the same terms, because one text has one reading (A221).

```text
{"spec":"ad-hoc-ab-ante-zone/1","zone":"<32 hex>","revision":1,"follows":null or "<64 hex>","purpose":…,
 "host":{"key":"<64 hex>","exchange":"<64 hex>","role":…,"successor":null or role},
 "members":[{"role":…,"places":1..64,"nature":"person"|"program"|"any","needed":true|false}],"spaces":[…],
 "passes":[{"from":role,"to":[roles],"kind":…,"spaces":[…],"codes":[…],"mentions":[…]}],"onward":[…],
 "reads":"after"|"state"|{"since":seconds},"renewal":seconds,
 "ends":{"deadline":seconds,"event":null or text,"closed_by":"any"|"host"|"majority"},"ends_without":[roles],
 "keeps":[{"what":…,"by":role,"use":…,"until":null or seconds}],"clear":"nothing"|"codes"|"everything"
 [,"again":true][,"cites":"<64 hex>"]}
```

- The fingerprint's label is `ad-hoc-ab-ante agreement v1`, followed by a line feed and the text.
- A role or a code: an ASCII letter or digit, then visible ASCII, 64 characters at most. A text a person reads: 1 to 256
  bytes, without a control character, and **nothing that hides**: U+061C, U+200B, U+200E, U+200F, U+2028 to U+202E,
  U+2060 to U+206F, U+FEFF, U+E0000 to U+E007F. The two joiners stay: Persian and many emoji need them. Integers up to 2⁵³ − 1. Bytes in lowercase hexadecimal.
- **A list that is a set is strictly ascending by code point**: `members` by role, `to`, `spaces`, `codes`, `mentions`,
  `onward`, `ends_without`. In JavaScript, `<` compares UTF-16 units, which is another order.
- `passes` and `keeps` keep the order they are written in, without a double: the rank of an entry of `passes` names a
  right. 64 entries at most in a list, 32,000 bytes in all.
- Refused when it contradicts itself: a role nobody holds; a host or a successor whose role has more than one place, or
  who are the same; a space outside `spaces`; an entry without a recipient or a space; a first revision with `follows`,
  another without; a key that proves nothing.
- `spaces` and `onward` are texts a person reads: `onward` says in words to whom, outside the zone, something goes on.
- An address, here and in an invitation: `https://`, visible ASCII, 512 characters at most, no backslash, no `@` before the path.
  `http://` only towards `localhost`, for trials.

## The gestures

| `do` | Effect | What it carries besides |
|---|---|---|
| `propose` | the terms named are put forward. They travel beside it | |
| `accept` | they are accepted | `exchange`, `role`, `nature` (`person` or `program`), `for` (whom one acts for, as one says, 128 bytes at most, or null), `until` |
| `admit` | the host's yes to one acceptance ([`14`](14-meeting.md)) | `accept`: the fingerprint of that gesture |
| `decline` | they are declined. No reason is owed | |
| `renew` | one's rights go on | `until`, `rights`: **the whole list** |
| `withdraw` | some are given up, or all | `rights`: **what remains**. Empty, one leaves |
| `close` | the zone may close, as far as one is concerned | |
| `takeover` | the successor hosts from now on | `address` |

```text
{"gesture":{"spec":"ad-hoc-ab-ante-zone/1","do":…,"zone":…,"revision":…,"agreement":"<fingerprint>","key":"<signer>",
            "number":1.., …},"signature":"<128 hex>"}
```

- The signature is Ed25519, verified strictly, over `ad-hoc-ab-ante gesture <do> v1`, a line feed, and the text of
  `gesture`. **One label per kind**, none shared with an envelope or a receipt: the same key signs them all.
- A gesture is named elsewhere by the SHA-256 of `ad-hoc-ab-ante gesture v1`, a line feed, and the same text.
- A right is `send:<n>` or `receive:<n>`, `n` the rank in `passes`, from 0. The list is ascending by code point:
  `send:10` comes before `send:2`.
- **`number` grows with each gesture of a key in a zone.** It is stored **before** the signature leaves. Two different
  texts under one number stop the key, for the whole zone and for good. A device restored from a backup does not know
  which numbers it used: it draws a new key. A page loaded anew may go on only from a place kept whole ([`16`](16-leaving-and-closing.md)).

A gesture cannot be played again later or elsewhere, nor taken for another. The host can carry it, but not write it.

**Narrowing is a precise word, and nobody claims it.** Every field allows the same or less: fewer spaces, fewer
recipients, a shorter time, less kept. Going from a date to no end date is wider. Whoever reads computes the difference,
**from the terms in force on their own device** and never from the revision named by `follows`: when two revisions have
crossed, a widening would look like a narrowing. Anything wider is a new proposal, and is read as one.

⚠️ **A yes to a revision takes all its rights again**, those given up under the former one included, even when no field
widens. The person is told which ones, beside the difference. They give them up again by a withdrawal on the new one.

## The judgement

Each device judges alone, from the signatures it received. **The order in which they come changes nothing to the seats and the
rights of a given revision.** It stores when it first received each gesture, that a revision once stood, and that a zone
closed: these cannot be found again from the signatures.

⚠️ **The order can change which revision stood**, since standing is judged at an instant. A device that receives a departure before the
admission that would have made the first revision stand never sees it stand, where another saw it stand and close. They
differ until a revision everybody accepts. A gesture that names terms not known yet is kept, and judged when they come.

**A seat**, under one revision:

1. A key accepts **one agreement per revision number**. Accepting another one under the same number stops the key, like two texts under
   one gesture number: `TwoTexts`. Otherwise a member could take back its seat long after others counted on it. It may accept the
   same agreement again: that is how one comes back.
2. The host's own acceptance seats it, in its own role, with the keys of the terms. Nobody else holds that role.
3. Another acceptance gives a seat when the host admitted it, or when the same key already held, under the revision this
   one follows, the same role with the same exchange key, and did not leave between its two acceptances.
4. The seat follows the **last acceptance that gives one**. A new one not yet admitted replaces nothing.
5. The host seats first, then those carried, in the order of their former seats, then those admitted, in the order of the host's
   numbers. Beyond `places`, none. **A place is free after a departure**, not after a lapse, nor when a key is stopped. An
   acceptance gives nothing when its `nature` is not the role's, or its `revision` is not that of the agreement it names.

**What it still may do**, from the gestures on this very revision, numbered above that acceptance:

- its rights are those of its role, less everything a `renew` or a `withdraw` leaves out;
- it holds `until` the last renewal says, or the acceptance; **never more than one period after that gesture was first
  received**;
- it has **left** if a `withdraw` with an empty list is numbered above the acceptance, **whatever revision it names**.
  Coming back takes a new acceptance and a new admission.

**Present is not the same as having rights.** Present: it has not left, its key is not stopped, and `until` has not come.
A host whose role sends nothing is present with an empty list, and renews it.

**A revision stands** when each role it needs has somebody present and, if another is in force, everybody present there is
present here. Then it stays: a renewal that comes late does not undo it. The device shows **who was left out**:
seated under the revision replaced, not gone from it, and without a seat here.

**While nothing stands**, a revision after the first needs two more things: the yes of **this device's own key**, and that
everybody present under the revision it follows is present here. Without them, a member alone could write terms of which
it is the host, fill every role with its own keys, and take the zone before the guest arrives.

**A revision may replace the one in force** when its number is greater and it follows that one, *or one of its
ancestors*. So when two revisions cross, a third that follows their common ancestor settles them, and all end on the
highest complete one. A revision whose former one is unknown waits.

⚠️ **The limit of that rule.** If the second revision let somebody in, a device that knows them stays there while
another moves to the third. Nothing leaves outside terms its sender accepted. **A fourth repairs it**, when it follows the
last revision both sides know and everybody accepts it, the newcomer first.
To avoid it, a device refuses to sign a revision that would leave out somebody present there, who entered since the terms
it follows and has not accepted it. It also refuses a revision older than one it accepted.

⛔ **Silence is not an acceptance**, and neither is attaching, reading or paying attention.

## Silence stops the sending

A right that lasts until somebody remembers to withdraw it lasts too long. So a right **lapses unless it is
renewed**.

```text
accepted ──── renewed ──── renewed ──── silence ────▶ the sending stops
              └ one renewal period ┘
```

- Each member's own device renews, while its owner is still in. **The renewal is signed by the member**: a host that
  could renew for somebody could keep them in. A device refuses to sign one that reaches further than one period ahead.
- **A renewal says which rights it renews.** Somebody who gave up part of their rights goes on renewing the rest. If the
  renewal did not say so, a host could hide the withdrawal for ever and show the renewals. Here, the first renewal that
  gets through **applies the withdrawal** the host kept back.
- **A renewal gives nothing back.** Only a new acceptance does.
- Whoever sends checks, **just before sending**, that the recipient's right and its own still hold.
- When it cannot check, it **waits**. A cut network delays a message; it does not widen a right.

⟹ **The delay of a withdrawal is known in advance.** Even if the host hides it, even if the network is cut,
nothing new leaves later than one renewal period after the last yes, plus the difference between the clocks.
The interface can say this number.

The period is a choice: seconds for a game played together, a day for a study. A program renews only within
its mandate. **It never extends the relation by itself.**

## The check before leaving

The sender checks, on the exact bytes about to go:

1. the revision in force, and that it still holds;
2. the kind, the space, the codes, the mentions and the recipients, against `passes`, in **one entry** that fits them all.
   A reply has no space: it is judged in the space of the question it answers;
3. what the message refers to ([`17`](17-the-loop.md)): a mention counts as something that passes;
4. the person's consent, given to **these bytes** and **these recipients**;
5. the destination, address included.

**In this order, the first that fails is said**: `NotStanding` · `Closed` · `Lapsed(sender)`, then `Lapsed(recipient)`, for whoever has no
seat, left, is stopped, or whose time has come · `NotAllowed(recipient)` when there is none · `NotAllowed(solicitation)`, a reply without the
question it answers · `NotAllowed(passes)`, no entry fits the message with a `send` right the sender still has ·
`NotAllowed(recipient)`, none of those is still received by every recipient.

One difference blocks the message on the sender's side. Nothing is cut out to make it fit: *a message cleaned
in silence is no longer the one the person approved.* They see what differs, and may propose a wider scope.

The receiver checks again, because it has no reason to trust the sender's check.

## Changing it

| Change | What it takes |
|---|---|
| **somebody fills a place the offer foresaw** | their acceptance, passed on to all **before** anything is sent to them |
| **somebody else arrives** | a new revision, signed by all who are present |
| **a newcomer, whichever way** | what was approved for the former members is not delivered to them. `reads` may offer the past: each part of it then needs **a new yes from its author** |
| **a wider scope** | the same |
| **less for oneself** | `withdraw`, alone and at once. It is no revision: it stands on top of the one in force, and nobody can refuse it |
| **another host, willingly** | a new revision that names it, signed by all, the outgoing host included. The new host issues new tickets, and the former ones die |
| **another host, because the first vanished** | the `successor` of the agreement. All signed that name beforehand, so nobody waits for the one who is gone. It may start **once the host is no longer present**: lapsed, gone, or stopped. From then on it is the one that admits. Anybody else, or too early: `NotYet` |

⚠️ **Each device dates the takeover by its own clock.** An admission the former host signed before, and that arrives
after, counts on one device and not on another; and whoever receives the whole history later cannot judge the takeover at
all, since no signature says when the host was last heard. So a takeover is a bridge: **its first act is to propose a
revision that names the successor as the host**. Accepted, it gives everybody the same members, a newcomer included.

Each member judges by the last renewal **they themselves received**, never by the successor's word. **It is final**: the first host,
back, takes nothing up again without a new revision. ⚠️ So a successor that can hold back the host's renewals for one period,
because it carries the messages of the others, becomes the host. Name as successor somebody who is trusted with that, or nobody.

**What waits is judged again.** A message approved under revision 2 and not yet gone when revision 3 takes
hold is checked against revision 3. If its audience grew, it needs a new yes.

## The host's power, in view

Whoever hosts can refuse an arrival, delay a message, cut a member or lose the board. No protocol removes that
power. The agreement **shows** it: who hosts, who may invite, who may close, who holds a copy, whether the host
can read. Handing over the host's role is a gesture of the agreement, and the first thing worth demonstrating:
the guest becomes the host, and the group goes on.

## For a program

- It names the person or the body it acts for.
- It accepts only what fits its mandate. Otherwise it answers with a narrower revision, or asks.
- It never treats a text received in the zone as a change of its mandate.
- When its owner leaves, it leaves.
- **Whoever entrusts can take back at any moment** 🤝, and the other has nothing to do or to answer (A223).

**Outside a zone**, taking back has no message of its own (A224), and needs none: the right is kept by whoever entrusted, who
ends it at home and at its door. The other learns it by a refusal, or by a `statement` that says so. A word that had to arrive to take effect
would make them wait for the other.

## A seat without a key

Many hosts seat people who hold no key: an account, a code, a line in a store (A224). **That is not this agreement**, and it is a
sound way to host: chapters [`12`](12-http-binding.md) and [`18`](18-hosting.md) carry it, with an invitation as a `solicitation`. What it cannot
claim is said plainly: the yes is a record of the host, that nobody else can check, and the host alone judges who is there.
The words may be shared, purpose, role, until, keeps; the proof is not. A member who draws a key enters by a meeting.

## What is still open

- **Which way of closing suits whom.** The agreement must say `any`, `host` or `majority`; the protocol recommends none.
- **More than a few members.** "Everybody signs" suits four. It does not suit forty.
- **A network cut in two.** One half may follow the first host while the other follows the successor. Nothing prevents
  it. The two groups are shown as two, and never merged in silence.
- **A member that proposes without end.** It can use up its own room and the 256 revisions a device holds. The terms in
  force go on; a zone nobody can revise any more is replaced by a new one.
- **A host that fills places with its own keys.** It cannot sign for somebody else, but it can admit a second key of its
  own, and present it under somebody's name. Only the meeting, person to person, tells who is behind a key.

## Nobody fills somebody else's room

What a device holds is bounded, and **each key has its own room**, or a stranger could stop the renewals of the members
and let them all lapse.

| | At most |
|---|---|
| gestures of one key | 256, the last 8 kept for leaving and closing. A renewal followed by another that gives no more is forgotten, and does not count |
| gestures of a key without a place · of all of them together | 16 · 256 |
| gestures of a zone | 4,096; a member may still leave or close |
| revisions no member proposed or accepted · all revisions | 16 · 256 |

An acceptance the host has admitted finds its place whatever strangers sent: **the admission is handed over first**.
Beyond a limit, `Full`. **The host has no other room than the members**: every admission counts, so after 248 gestures that
stay, admissions above all, it can no longer renew. A zone that lives long starts again as a new one before that. The limits hold when the state is written as when it is read.

## Closing

`close` holds for the zone, whatever revision its signer names. Under `any`, one member is enough; under `host`, the host,
or the successor once it took over; under `majority`, more than half of the members who have not left, lapsed ones
counted. A stopped key does not vote. Under `any`, a `close` numbered before its signer's departure still counts. The zone also closes when nobody holds a role of `ends_without` any more, because
whoever did has left, and from the second of the deadline: that of the first agreement while nothing stands. What follows is in [`16`](16-leaving-and-closing.md).

## The surface

```rust
pub struct Agreement { pub zone, pub revision, pub follows, pub purpose, pub host: Host, pub members: Vec<Place>, pub spaces,
    pub passes: Vec<Pass>, pub onward, pub reads: Reads, pub renewal, pub ends: Ends, pub ends_without, pub keeps: Vec<Keep>, pub clear: Clear }
//  to_wire · from_wire · fingerprint · place · widens
pub enum Nature { Person, Program, Any }   pub enum ClosedBy { Any, Host, Majority }   pub enum Clear { Nothing, Codes, Everything }
pub enum Kind { Notice, Solicitation, Statement, Reply, Observation, Ask }             pub enum Reads { After, State, Since(Timestamp) }

pub enum Right { Send(u64), Receive(u64) }                    // word · of_role
pub enum Act { Propose, Accept { … }, Admit { accept }, Decline, Renew { until, rights }, Withdraw { rights }, Close, TakeOver { address } }
pub struct Gesture { pub zone, pub revision, pub agreement, pub key, pub number, pub act: Act }          // fingerprint
pub struct SignedGesture;                                     // from_wire verifies · to_wire · gesture
pub struct Hand;                                              // new · restored · state · public · sign · accept_next · come_back

pub struct Zone;    // new(first, own) · learn · receive · settle · in_force · members · left_out · host · closed
                    // widens · regained · allowed
                    // gestures · revisions · state · restored
pub struct Seat { pub key, pub exchange, pub role, pub nature, pub acts_for, pub until, pub rights, pub left, pub stopped }   // present
pub enum Closed { Deadline, Members, Role }
```

- `Zone::allowed` answers one of three questions: does **the agreement** allow it? The person's yes and the address stay
  the application's. So does checking that whoever receives a mention received the message it names, and that the
  question a reply answers came from **this zone**.
- `TwoTexts` is a refusal that **changes the state**: store it as after any gesture. **Pass the refused gesture on as well**:
  `gestures()` does not hold it, and a device that has seen only one of the two texts goes on counting that key.
- There is no way to hold a `SignedGesture` that was not verified. `Hand` gives no key back.
- `ZONE_SPEC` · `AGREEMENT_MAX` · `GESTURE_MAX` 8,192 bytes · `ADDRESS_MAX` 512 · `ACTS_FOR_MAX` 128 · `RENEWAL_MAX` ·
  `PLACES_MAX` · `REVISIONS_MAX` 256 · `GESTURES_MAX` 4,096 · `GESTURES_OF_KEY_MAX` 256.

`ZoneRefusal` says why, by name: `Malformed` with the field · `Unsigned` · `OtherZone` · `UnknownTerms` · `AlreadyAccepted` ·
`LeavesOut` · `TwoTexts` · `NotYet` (a takeover before its time) · `Full` · `Double`, an envelope opened before · `NotStanding` · `Closed` · `Lapsed` with
`sender` or `recipient` · `NotAllowed` with `passes`, `recipient` or `solicitation`; and those of [`14`](14-meeting.md).

**In the browser**: `ZoneView`, the same judgement; `Member` renews, withdraws and closes. **In TypeScript**:
`packages/http/node/src/zone.ts`, which verifies signatures by WebCrypto and signs nothing.

## What must be tried

1. One side narrows, the other sees only the difference, both hold the same fingerprint.
2. A message outside the scope never reaches the network: look at the wire, not at the screen.
3. A withdrawal while the network is cut: measure the real delay, compare it with the announced one. The same with a
   host that hides **a partial withdrawal** and passes on every renewal; and with one that repeats an old renewal.
4. A late arrival receives nothing approved before them, without a new yes from its author.
5. The host changes in the middle of the work. No contribution is lost, and the old tickets fail.
6. The host vanishes. The successor takes over after the announced time, and the first host, back, serves nobody.
7. The host announces a member nobody accepted for: the others see that the signature is missing.
