# 14 — The meeting

> **State.** The bytes, the checks and the order of the six steps are **held** by the crate `ad-hoc-ab-ante-zone` and
> by `conformity/zone-vectors.txt` (A222). The commitments, the digits and the seed are computed by a second
> implementation as well. **No two people on two devices have used it yet**: what a person understands of the six digits is still to be
> seen.

---

## What is already settled

An invitation is **a key that says how many it admits, and until when** (A207).

- It admits. **It never proves who issued it, nor who holds it**: whoever sees it may use it.
- It commands nothing. No gesture of the host is admitted by it.
- Each attachment made with it receives its own ticket and its own secret.
- Past its seats it answers `SESSION_FULL`; past its deadline, `INVITATION_ENDED`.
- Its short form, the one a person can type, can be guessed. An attachment made by it **waits for the host's
  yes**.

## The invitation, complete

What is missing is what the invited side needs in order to decide: who is calling, and for what.

| Field | Holds | Why |
|---|---|---|
| `spec` | `ad-hoc-ab-ante-meeting/1` | an unknown version is refused before anything else is looked at |
| `host` | the address where the door is served | `https`, without a backslash, which a browser reads as `/`; `http` towards the machine itself only, for trials |
| `offer` | the terms proposed, whole ([`15`](15-agreement.md)), first revision | they are read before anything is opened. They name the zone and the host's two keys, written once |
| `offer_at` | null, or the address where the terms are read | then `offer` is their fingerprint |
| `bindings` | what the host speaks, at least one, names like a role ([`15`](15-agreement.md)), for example `ad-hoc-ab-ante-http/1`, ascending | nothing in common: say so and stop |
| `deadline` | when the invitation stops admitting | the whole meeting is over by then. Never after the end of the agreement |
| `key` | 32 random bytes, the key of A207 | the only secret of the list |

**How it travels is nobody's business but the participants'**: a code on a screen, a file, a message. In a
link, it goes after the `#`, which a browser does not send to the server. The key is never put in the path or
the query of an address, where logs keep it.

Too long for a code on a screen? The invitation then carries the offer's fingerprint and the address where it is read
**without the key**. The device checks the bytes against the fingerprint, and the person is told that reading them
contacts the host.

**Declining costs nothing.** Reading a whole invitation contacts nobody. The person sees the purpose, the host and
the terms before their device opens a connection.

## Recognising each other

### One key pair per zone

A participant draws a new signing key and a new exchange key **for each zone**. Two zones cannot tell that
they hold the same person **from the keys**. An address on the network, an endpoint kept from one zone to the next,
or the name of whom a program acts for can still give it away. When the zone ends, the private keys are erased.

Being recognised from one zone to the next is a choice, and it is made **before** the keys are erased. Either the
new key is signed with the old one while it still exists, or the person keeps, on purpose, a separate key that serves
only for that. The protocol never does it for them.

### What each side knows

| Road of the invitation | The invited side knows | The host knows |
|---|---|---|
| read face to face, on the host's screen | this key is the one on that screen | somebody who saw the screen |
| sent through a channel both trust | this key came through that channel | somebody who had the channel |
| forwarded, or found in a list | nothing | nothing |

So the host **confirms each arrival**, and sees what it is confirming.

The invited side answers with **an envelope sealed for the host's exchange key** ([`10`](10-envelope.md)). No new
primitive is needed. Inside, and nowhere else:

| | |
|---|---|
| **the invitation's key** | compared in constant time |
| a commitment | see *Checking by eye* |
| its acceptance of the offer | signed ([`15`](15-agreement.md)). It names the zone, the role and its two public keys. The key that signs it must be the envelope's `sender`. A key that proves nothing is refused on arrival ([`10`](10-envelope.md)) |

**This first envelope is the one exception of chapter 10.** The host cannot know the sender beforehand, so it opens
with the `sender` written on the envelope, and believes nothing yet. What makes the key trustworthy is inside: the
invitation's key, and the same signing key repeated. **One function does all of it**, `Door::arrive`: open, check the invitation's
key, the repeated key and the terms, then give everything or a refusal. None gives out content marked "unverified": somebody
would end up using it.

**Sent again, it takes no second place.** Whoever relays it may repeat it. The same bytes get the same answer, and the
same keys keep the same seat.

⚠️ **`for` is read by the others.** It never holds an age, a child's name, or that somebody is a child. `null` is then the
right value, and whoever agreed for them stays on the device.

Whoever carries the envelope can neither read the key nor swap the others: it covers the host's keys as they were
read. The outside says only *host* or *guest*, never an account, and lapses with the meeting. Every envelope of a
meeting has **the same size**, or the size says which step it is. The ephemeral key and the nonce are new each
time.

### Checking by eye

Both screens show the same six digits. Two people compare them aloud, and **both confirm**.

**This is the rule, not the exception.** Nobody can tell that a road was safe. The digits are left out in one case only:
the device itself read the invitation on the other's screen, with its own camera.

⚠️ **Six digits alone protect nothing.** Whoever sits in the middle can draw keys until the digits match. So each side
first commits to a value the other has not seen.

⚠️ It protects only if the digits are compared **by another road than the link**: side by side, or by voice. Read out
in the same chat, they prove nothing.

What the application would show, a state, a drawing, a name, leaves after both have confirmed, and not before.

### The six steps

```text
guest  1  arrive    invitation's key · commitment · acceptance     ───▶
       ◀───  2  welcome   the host's commitment                         host
guest  3  reveal    its value          ⛔ the invitation is spent  ───▶
       ◀───  4  reveal    the host's value       both show six digits
guest  5  confirm   its person said: the same                      ───▶
       ◀───  6  seat      the host's acceptance · its yes · ticket
```

Each step is one JSON object, written and read as [`12`](12-http-binding.md) says, its keys in this order:

| | Text |
|---|---|
| 1 | `{"spec":"ad-hoc-ab-ante-meeting/1","step":"arrive","key":…,"commitment":…,"accept":{the signed acceptance}}` |
| 2 | `{"spec":…,"step":"welcome","commitment":…}` |
| 3 · 4 | `{"spec":…,"step":"reveal","value":…}` |
| 5 | `{"spec":…,"step":"confirm"}` |
| 6 | `{"spec":…,"step":"seat","accept":{the host's},"admit":{its yes},"ticket":null or text,"secret":null or text}` |

Bytes are written in lowercase hexadecimal. `ticket` and `secret` are 1 to 128 visible ASCII characters, without `"` nor
`\`. The matter of the envelope is the text **followed by spaces, 2,048 bytes in all**, for every step and for what
follows the meeting on the same road. A text that does not fit is refused when it is written. The envelope's recipient
is the role `host` or `guest`, its deadline the invitation's, its lapse `remind`.

**What is computed.** `K` is six lines joined by a line feed: the zone, the agreement's fingerprint, the host's signing
key, its exchange key, the guest's signing key, its exchange key. Every hash is SHA-256 of a label, a line feed, then what follows.
**Keys, values and fingerprints enter it as their lowercase hexadecimal text**, never as raw bytes:

| | Label | Followed by |
|---|---|---|
| a commitment | `ad-hoc-ab-ante meeting commit v1` | `K`, LF, `host` or `guest`, LF, the value |
| the digits | `ad-hoc-ab-ante meeting digits v1` | `K`, LF, the host's value, LF, the guest's. The first 8 bytes, big-endian, modulo 1,000,000, on six digits |
| the seed | `ad-hoc-ab-ante meeting seed v1` | the same. 32 bytes both sides have in common, for the application to draw from. ⛔ **Never a key** |
| the invitation's name | `ad-hoc-ab-ante invitation v1` | its key |

**What each side holds to:**

1. Each value is 32 random bytes drawn **for this meeting alone**. A commitment identical to one's own is refused.
2. **The guest never starts again.** Whoever holds the host's place knows the digits before step 4, and could stay silent
   until they suit. So before step 3 leaves, the list of spent invitations is **read again**, and this one is stored in
   it: two meetings may have begun on one invitation, in two windows. Reading and storing are one gesture. From then on this device draws
   no new value and no new key for it, after a restart either. It may only send the same bytes again.
3. **The host answers one value per guest key**, and 8 guests at most wait for their seat. **A guest that goes silent
   keeps its place until the invitation ends**: freeing it would give whoever stands in the middle as many tries as they want.
   Three failures end the invitation: a failure is digits refused, or a commitment that does not hold. So whoever stands in
   the middle has at most ten pairs of digits before the end: ten chances in a million, not one.
   **An invitation opens one door, once.** Its name is stored before it is served; after a restart, a new one is issued.
   A door opened again would forget its failures, its places and who waits.
4. **One try.** Digits that differ end the meeting, and nothing is sent to say so. The guest erases its keys.
5. **The host's person always says yes.** Nothing in the bytes says how the invitation was read, and a photograph of a
   code is enough to come. They skip the digits only by declaring that they see the other person.
6. The host gives the seat when both have said yes, and signs it: `admit`, in [`15`](15-agreement.md).
7. The same envelope again gets the same answer. Other bytes from the same guest at step 1 are refused.

### For a program

A program has no eyes. It compares the key it was given by a road its owner trusts, or it stops and asks a
person. **It never accepts a changed key by itself.**

## What a meeting proves, and what it does not

| It proves | It does not prove |
|---|---|
| the same key speaks from the first message to the last | the name of the person behind it |
| the terms accepted are the terms proposed | that the person understood them |
| nobody else holds this seat's secret, if it travelled sealed | that the device was not shared |

⚠️ **Some people cannot agree alone**: a child, for example. The protocol does not know a person's age. An
application that may meet one must settle, before the meeting, who agrees for them. It never reads an accepted
invitation as that proof.

## Refusals

| Name | When | Told to |
|---|---|---|
| `SESSION_FULL` · `INVITATION_ENDED` | no place left, or too many waiting · the deadline, or three failures | whoever shows a genuine key |
| `Refused` | everything else at the door | anybody, without a detail (A211) |
| `Spent` | this device already used the invitation up to step 3, or already opened a door for it | one's own person |
| `NoCommonBinding` | nothing in `bindings` is known on this side | the guest's own person |
| `NotRecognised` | the digits differ, or a commitment does not hold | one's own person |
| `NotConfirmed` | both have not said yes yet | the host's own person |

## The surface

The crate `ad-hoc-ab-ante-zone`. It reads no clock, draws nothing and opens no socket.

```rust
pub struct Invitation { pub host: String, pub offer: Offer, pub bindings: Vec<String>, pub deadline: Timestamp, pub key: [u8; 32] }
pub enum Offer { Whole(Box<Agreement>), Printed { fingerprint: [u8; 32], at: String } }
//  Invitation: to_wire · from_wire · with_offer · terms · common · fingerprint

pub struct Draw { pub ephemeral: [u8; 32], pub nonce: [u8; 24] }             // random, for one envelope; zeroed on drop
pub struct Yes { pub role: String, pub nature: Nature, pub acts_for: Option<String>, pub until: Timestamp }

pub struct Guest;   // arrive(invitation, spent, hand, exchange_secret, value, yes, now, draw) · receive(wire, spent, now, draw)
                    // confirm · into_parts
pub enum GuestNext { Spend { spent, envelope }, Compare(String), Seated(Box<Seated>) }

pub struct Door;    // open(invitation, opened, exchange_secret, accept) · arrive · receive · confirm · seat
pub enum HostNext { Answer { guest, envelope }, Compare { guest, envelope, digits }, Confirmed { guest } }
pub struct Seated { pub guest, pub host, pub admit: SignedGesture, pub ticket, pub secret: Option<String>, pub seed: [u8; 32] }

pub enum Side { Host, Guest }
pub struct Heard;   // default · first(envelope, now) · in_time(envelope, now)
pub fn seal_matter(text, to: Side, exchange, hand, deadline, draw) -> Result<String, ZoneRefusal>;
pub fn open_matter(wire, to: Side, exchange_secret, sender, now) -> Result<String, ZoneRefusal>;
```

**With several members**, two methods of `Zone` do it whole (A224): they find the exchange key in the seat this device judged, and
choose the side.

```rust
//  Zone: seal_to(&mut self, hand, to, text, answered, deadline, draw, now) · open_from(&self, hand, exchange_secret, sender, envelope, now)
```

- **One envelope for one recipient**, with its own `Draw`. The side is `host` for the key that opened the zone and `guest` for
  every other, for the whole life of the zone.
- **Three things pass, each as written on the wire**: a gesture of this zone, terms of this zone, a message of the protocol. Any
  other text is `Malformed("text")`, in both directions: a fault of writing would go round the agreement.
- Terms and messages need an agreement that stands, a zone still open and both present; a message is judged by `allowed` on
  the way. **A signed gesture goes to any seat that did not leave**, even lapsed: otherwise two members that both lapsed could
  never renew. A lapsed member may so learn who has entered since.
- `open_from` says who wrote, and nothing on whether it may be used: `allowed` is asked again. **An envelope opens once**: `Heard::first`
  notes it, by sender and until its deadline, and answers `Double` the next time. A clock that ran ahead, then was set right, refuses what
  lapses before the latest hour seen; short deadlines keep the room free. The browser module asks it by itself, `Member.open`
  included.
- **What was lost, or came in another order, is not seen by the module.** The twelve words number each letter ([`19`](19-link.md)): then `Heard::in_time`, asked before opening, judges the
  hour alone, `TooOld`, and nothing is listed: `Member.hear`, in the browser module. Otherwise the application numbers its messages, or each one mentions
  the one before as `continues` ([`17`](17-the-loop.md)). A message sent again after a loss is sealed anew: the application knows it
  by its sender and its `id`.
- A new member is shown to the others, by its acceptance and its admission, before anything is sent to it.
- ⛔ **You believe the host when it says whose key it is.** It cannot sign with somebody else's key; it can present one of its own
  and say "this is David", then write as David. Two guests who will not believe it meet directly.

- **Terms proposed carry words, and need no pass.** A member that may send nothing can still send some. The application shows them as
  a proposal, never as a message.

`MEETING_SPEC` · `MATTER` 2,048 · `WAITING_MAX` 8 · `FAILURES_MAX` 3 · `HANDED_MAX` 128 · `HEARD_MAX` 4,096 envelopes alive, for one sender.

**In the browser** (`ad-hoc-ab-ante-wasm`): `MeetingGuest`, `MeetingHost`, then `Member` for what follows, with
`invitation_terms` and `agreement_fingerprint`. `MeetingHost` keeps its door open and speaks with several, by `seal_to` and
`open_from`, which `Member` has too; its `member` is for a meeting of two, and ends it. Every key stays in the module; the page hands random bytes and gets
texts, digits and a seed. WebCrypto is not needed. ⚠️ **A page closed ends its membership**, and coming back takes a new
invitation, unless the person asked to keep the place ([`16`](16-leaving-and-closing.md), A225).

**In TypeScript** (`packages/http/node/src/zone.ts`): `covered`, `commitment`, `digits`, `seed`, and nothing that seals.

### In twelve words

The packages for Node and Python, and the crate `ad-hoc-ab-ante-link` for Rust, hold the whole meeting behind twelve words: `listen`,
`connect`, `publish`, `subscribe`, `invite`, `confirm`, `terms`, `call`, `send`, `receive`, `close`, `reversible`. They write one kind of agreement and no
other: two places, the topics on which both speak or one alone, an end, what stays, nobody else. **An invitation whose terms say anything more is refused**, `OtherTerms`:
what the person reads is all there is. What passes once it is open, and what each refusal means, is in [`19`](19-link.md). In Rust:

```rust
pub fn listen(offer: Offer, given: Given) -> Result<Link, Refused>;
pub fn connect(invite: &str, given: Given) -> Result<Link, Refused>;  // the yes to the terms
pub fn terms(invite: &str, kept: &[&str]) -> Result<Terms, Refused>;
pub struct Terms { purpose, topics, from_host, from_guest, people, ends, keeps, reversible, cites, says }
pub fn short(invite: &str, way: &str) -> Result<String, Refused>;     // for a QR code
pub fn long(text: &str) -> Result<(String, String), Refused>;         // the invitation, and the way
pub struct Offer;                                  // Offer::on(topics) or new, from_host, from_guest, keeps, people, enter, purpose, lasts, reversible, cites
pub struct Stays { what, by, usage, until }        // one line of what stays; by: Side
pub struct Given;                                  // Given::new(send), send, confirm, person, used, on_code, on_open, on_close, on_error
pub trait Used { read, add }                       // the invitations already used: looked for and kept in one go, before the answer leaves
pub struct UsedHere;                               // in this program: new, sweep, clock_checked
pub struct UsedFolder;                             // in a folder of this device: new, sweep, clock_checked
pub struct Link;
impl Link { state, invite, agreement, topics, code, peer, receive, confirm, publish, call, subscribe, back, close, ended, reversible }
pub enum State { Connecting, Open, Closed }
pub enum Ended { Left, Other, Hour, Unopened, Road, Broken }
pub struct Peer { key, person }
pub struct Answer;                                 // of a call, to come: Answer::wait(longest), or awaited
pub struct Subscribed;                             // Subscribed::undo
pub trait Gives { given }                          // what a subscribed function may return
pub struct Refused;                                // Refused::reason: the name, the same in the three languages; over: how many bytes too many; missing: how many letters never came
```

Each pair of languages meets, calls, goes on after a cut and leaves, in both directions, in two processes on one computer
(`packages/link/python/tests/test_three_languages.py`).

## Finding, without a centre

A directory is a convenience, chosen by each participant. It may list an address, the versions spoken, what
the participant offers to do, and until when. It never lists a key that admits, the content of a board, or who
meets whom.

**The protocol works with no directory at all.** That is what keeps rule 1 of [`11`](11-rhizome.md) true.

## What must be tried

1. Two devices that never met start from a code shown on one screen, with nothing configured.
2. An invitation seen by a third person: the host sees an unknown arrival, says no, and nothing leaked.
3. A relay that swaps the host's key: the invited side stops, by name. One that swaps a key **after** the commitments:
   the digits differ.
4. The same person joins two zones: no key, ticket or identifier the two hosts hold is common to both. What else could
   link them is listed, address first.
5. An unknown version: refused before the key is sent.
