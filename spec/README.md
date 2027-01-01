# The specification

**Two parties meet, agree on what may pass between them, work, and part.** This folder says how, precisely
enough for a stranger to write their own implementation.

The chapter numbers never move: code, vectors and other repositories cite them. **The order to read them in
is this one, not theirs.**

**What it is for.** Reading the rules, precisely enough to write another version.

**What does not go here.** Code. What it runs is in [`crates`](../crates/README.md) and [`packages`](../packages/README.md).

**Start here.** With [`11`](11-rhizome.md), or with [the technical overview](overview.md): the journey in twelve steps, the diagram, how it is checked.

## Reading order

| To understand | |
|---|---|
| [`11`](11-rhizome.md) From the drawing to the rhizome | what the protocol is for, its nine rules, and what has been proven |
| [`07`](07-three-cousins.md) Three cousins | why it is neither a subscription, nor a blockchain, nor Git |
| [`00`](00-sketch.md) The sketch | the first sketch, transcribed |

| To hold one side | |
|---|---|
| [`02`](02-core.md) The core | the journal, the consent, the request, the disagreement |
| [`04`](04-spaces.md) The spaces | how a contribution is filed, and who names the places |
| [`17`](17-the-loop.md) The loop | how one contribution builds on another |

| To meet somebody | |
|---|---|
| [`14`](14-meeting.md) The meeting | inviting, and recognising who came |
| [`15`](15-agreement.md) The agreement | what the parties settle before anything passes |
| [`19`](19-link.md) The link | what two programs say to each other once they have met: publish, call, answer, and what may cross |
| [`16`](16-leaving-and-closing.md) Leaving and closing | what stops, what stays, what returns |

| To carry messages | |
|---|---|
| [`12`](12-http-binding.md) The HTTP binding | the messages, the door, the signature |
| [`13`](13-held-read.md) The held read | a read kept open |
| [`10`](10-envelope.md) The envelope | crossing a relay that must not read |
| [`03`](03-mcp-binding.md) The MCP binding | writing on a shared board |
| [`18`](18-hosting.md) Hosting | what the side that admits others must keep, and in which order |

| To prove and to change it | |
|---|---|
| [`05`](05-conformity.md) Conformity | what you must prove, and what the code does not hold yet |
| [`08`](08-conformity-bench.md) The bench | how a port proves it, in any language |
| [`09`](09-access.md) Access | how to depend on this repository |
| [`06`](06-amendments.md) Amendments | who proposes, who measures, who decides |

The register of decisions is not published. A number such as `A76` names one of its decisions; the reason that matters is written beside it.

**In a hurry?** To write a receiver, read `12`, then `05`. To write a link that understands the packages, `14`, then `19`. To host, add `18`. To decide whether any of this
is for you, read `11`.

## Four states, and every chapter says which is its own

A specification that mixes what runs with what is hoped for misleads whoever builds on it.

| State | What it means | May you rely on it? |
|---|---|---|
| **Held** | the code does it, and a named trial fails the day it stops | yes |
| **Promised** 🤝 | the protocol cannot impose it; whoever consumes it must do it and try it | only if the other side proves it |
| **Due** | the rule is written, and the code of this repository breaks it | no: the list is in [`05`](05-conformity.md), *What the code does not hold yet* |
| **Proposed** | a design to test: nothing runs, nothing is frozen | no, and nobody can claim to conform to it |

🔒 marks, inside what is held, what **the type itself** holds: the program that breaks it does not compile.

## The words used everywhere

| Word | Meaning |
|---|---|
| **participant** | a person or a program that acts under its own key |
| **host** | the participant that admits others and keeps their queues, for one zone. A role, never a rank |
| **receiver** | the one that is admitted |
| **consumer** | whoever builds on the protocol, on either side. In [`12`](12-http-binding.md) and [`13`](13-held-read.md), the host's application |
| **zone** | one cooperation: its purpose, its members, its rules, its end |
| **link** | what lets one participant read or write at one host, in one zone |
| **board** | what the members of a zone put in common |
| **statement** | one sentence that crossed to a board, with its author |
| **solicitation** | a request prepared for somebody, with its reason, its answers and its deadline |
