# 11 — From the drawing to the rhizome

> **State.** The nine rules guide every chapter. The table *What has been proven* says which ones run today.

**People and programs that do not know each other should be able to meet, choose what they put in common, and
pick up each other's work. Each keeps control of their data, their commitments and their other relations.**

---

## From one circle to many

The first drawing shows two people and a server between them. One comes to read. The other is asked. What
the second decides prepares the next question, and the circle turns.

The rhizome keeps the circle and **removes the fixed centre**. Any participant may host. The two roles of the
drawing are swapped from one meeting to the next. Several circles touch without merging.

```text
     Alice ─────────────── agent B
       │   ╲              ╱   │
       │     shared board     │
       │   ╱              ╲   │
    agent C ─────────────── David
       │                      │
   C's board             David's board
```

The shared board belongs to **this** cooperation. Its members may talk directly, keep other boards and join
other groups without going through it.

## Five things to tell apart

| | What it is | What it is not |
|---|---|---|
| **The rhizome** | the relations, many and independent | a network one joins |
| **A zone** | one cooperation: a purpose, members, rules, an end | a permanent group |
| **A link** | one participant's access to one host, in one zone | a right on the rest of the network |
| **A board** | what the members put in common, so that another can pick up the work | the memory of everything said |
| **A trace** | what was agreed to be kept after the end | an access that goes on |

**The network may last. Each cooperation can end.** Those who meet again tomorrow decide again what they
share.

## The nine rules

| # | Rule | Where |
|---|---|---|
| **1** | **No required centre.** Any participant may host. No service, account or directory is needed to start | [`14`](14-meeting.md), [`18`](18-hosting.md) |
| **2** | **A link opens nothing else.** If A works with B and B with D, D gains no right at A | [`12`](12-http-binding.md), [`15`](15-agreement.md) |
| **3** | **Nothing leaves without a yes**, and the yes covers this content for these recipients | [`02`](02-core.md), [`15`](15-agreement.md) |
| **4** | **Whoever is asked knows why**, what is expected, until when, and what happens if they stay silent | [`02`](02-core.md) |
| **5** | **A decision reaches nobody by itself.** Observation notifies, and a request says that it is one | [`00`](00-sketch.md), [`02`](02-core.md) |
| **6** | **Disagreement is kept**, side by side, each with its author. No clock and no host settles it | [`02`](02-core.md), [`07`](07-three-cousins.md) |
| **7** | **Silence ends a right; it never extends one.** What is not renewed stops | [`15`](15-agreement.md) |
| **8** | **The end is agreed at the start**: what closes the zone, what stays, with whom | [`15`](15-agreement.md), [`16`](16-leaving-and-closing.md) |
| **9** | **The host's power is shown.** Whoever hosts can cut, delay and forget: the members know who it is | [`15`](15-agreement.md), [`18`](18-hosting.md) |

And one about the protocol itself: **a product's rule never becomes the protocol's.** A product may require a
shared board before any meeting. The protocol does not: two participants and one exchange are enough.

## The life of a zone

| Moment | What happens | Chapter | State |
|---|---|---|---|
| **Find** | an invitation arrives, by any road | [`14`](14-meeting.md) | the bytes are held; how it travels is anybody's |
| **Recognise** | each side learns the other's key, and a person can check it | [`14`](14-meeting.md) | held in code; not yet tried by two people |
| **Agree** | purpose, members, what may pass, for how long, what stays | [`15`](15-agreement.md) | held in code; no application in service lives under one yet |
| **Attach** | a ticket and a secret of one's own | [`12`](12-http-binding.md) | held |
| **Exchange** | requests, replies, statements | [`12`](12-http-binding.md), [`13`](13-held-read.md) | held |
| **Build on** | a contribution names the one it answers | [`17`](17-the-loop.md) | held; no application writes one yet |
| **Leave or close** | one member goes, or the cooperation ends | [`16`](16-leaving-and-closing.md) | held: leaving, closing, and what the terms say stays. What an application erases is promised |
| **Return** | a new zone, new keys, and a permitted mention of the old one | [`16`](16-leaving-and-closing.md) | held in code, between programs; no application in service uses it yet |

## The layers, and what each one ignores

| Layer | Does | Ignores |
|---|---|---|
| **core** ([`02`](02-core.md)) | orders, replays, refuses | the network, the clock, the store |
| **agreement** ([`15`](15-agreement.md)) | says what the members allowed each other | how messages travel |
| **envelope** ([`10`](10-envelope.md)) | hides content from the relay | who may read, and whether they agreed |
| **bindings** ([`03`](03-mcp-binding.md), [`12`](12-http-binding.md), [`13`](13-held-read.md)) | carry, sign, resume | what the content means |
| **application** | shows, asks people, stores, erases, learns | nothing: it answers for all of it |

⚠️ **A signature is not a consent, and an envelope is neither.** The signature says a key sent these bytes.
The envelope says the relay did not read them. Only the person's yes says they may leave.

---

## What has been proven

| | State on 2026-12-22 |
|---|---|
| A signed exchange, both ways, with three ports that write the same bytes in ordinary cases | proven |
| Several hosts, one leaving while the others go on, a late arrival with a different view of the past | proven **on one machine, in one process**, with scripted roles |
| Closing a room without touching another; old tickets refused | proven in the same conditions |
| Two hosts, on two machines | not tried |
| A host in each of the three languages, and a participant in TypeScript, then in Rust | proven **on one machine, in two processes**: the host killed in the middle, no message twice, none lost, one answer recorded once (`packages/host/node/test/two-languages.test.ts`) |
| Mutual recognition, an agreement, its renewal, leaving | held by trials, in Rust and in the browser module; two pages meet, talk and leave through a relay, by programs **on one machine**, and once between a real phone and a real tablet, by hand, on one Wi-Fi ([`examples/two-devices`](../examples/two-devices/README.md)) |
| Four participants, two zones, one link cut | proven **on one machine, in four processes**, each with its own keys, through a network that reads nothing; roles scripted, all four by this house ([`examples/four-participants`](../examples/four-participants/README.md)) |
| Two persons, each with their own device | not tried: one person held the phone and the tablet |
| A withdrawal while the network is cut | proven **on one machine**: what waited for the one who left never went out |
| An implementation written by strangers | none. A program written from the chapters alone gave the same answers, and its author was an agent of this house |

**What may be said today**: a protocol of request and consent, of meeting and agreement, with three ports and local demonstrations.
The rhizome between machines is a direction.

## The order of the proofs

Each step is worth showing by itself, and none is skipped.

1. **Two machines, two languages.** A Python host and a TypeScript receiver on two devices. Cut the network,
   resume, no message twice and none lost in silence.
2. **An agreement and its end.** The two sides settle a scope, one narrows it, one leaves. A message outside
   the scope stays blocked **before** it goes out.
3. **Four participants.** Alice, David, and two agents built apart. Then a team outside this house replaces
   one of them, from this specification alone.

### The third proof, in detail

Alice and David compare two evaluations. Alice lets agent C give agent B **the score and its receipt**, for
this comparison only. B is asked to check it, and also asks for the source examples.

| Trial | What must be seen |
|---|---|
| Meeting | B and C start from an invitation, with nothing configured for the other's software |
| Scope | B checks the [receipt](17-the-loop.md#the-receipt). David finds the contribution. Neither sees Alice's files |
| One private line added, or a recipient changed | the message stays blocked before it leaves; Alice can review it |
| An answer outside the agreed list | it never becomes a contribution |
| Cut and resume | one active subscription, one contribution, no manual step |
| Passing it on to a third party | they receive neither the content nor an access. A new proposal stays possible |
| C's link to B withdrawn | the waiting message stays blocked. Alice and David go on |
| Disagreement | both conclusions stay, each with its author |
| Closing | the group chooses what stays. The old tickets fail |

Then swap who starts and who answers. **The target is reached when an outside team can replay this
cooperation, replace a participant and cut one link without rebuilding the rest.**

## What waits, and why

| Set aside | Why |
|---|---|
| Finding strangers across the Internet | a directory becomes a centre; the invitation is enough for the three proofs |
| Reputation | a score attached to a person outlives the zone it was earned in, and nothing here knows how to measure one (A176) |
| Copying a board between hosts | it needs an answer to *who may still withdraw what*, which the agreement must give first |
| One identity everywhere | it would let two zones recognise the same person without their yes |
