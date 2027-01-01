# ad hoc & ab ante

[Lire en français](README.fr.md)

**The agreement before the connection.** An open protocol for people, machines and AI agents. Both sides sign an agreement on what may pass, and until when. Each can then trigger what the other has prepared, and leave at any time.

<picture><source media="(max-width: 640px)" srcset=".github/visuels/poles-narrow-en.svg"><img src=".github/visuels/poles-en.svg" alt="Four networks on the same points. Centralised: everything goes through one point. Decentralised: everything goes through a few points. Distributed: several ways between all points. Reversible: groups form, exchange both ways, then come apart; only the points are left, and everything can start again. Below, the twelve words of the packages light up each at its step, from listen to reversible."></picture>

The first three networks say **where the links go** (Paul Baran, 1964). The fourth, ours, adds **time**: groups form, exchange, then come apart. It is a **rhizome**, with no required centre. *In the drawing, only the points are left at the end; in real life, each can keep what they have read.*

- **An exchange despite zero retention.** Each side keeps its own data, and chooses what it sends. Only the topics in the agreement are accepted. The protocol requires no server, not even ours. By default, with our packages, the agreement says that nothing is kept after the end. It is a commitment: nobody can force the other to erase. [What passes, what stays ↓](#what-passes-what-stays)
- **A pocket server, each in turn.** Each becomes the other's, for as long as the exchange lasts. It comes up when needed (**ad hoc**), with rules set beforehand (**ab ante**).
- 📐 **Three gestures shared with mathematics:** the mirror, the act that someone else checks, reversibility. [The link with the article *Presence, Convergence, Emergence* ↓](#-three-gestures-shared-with-mathematics)

> **Experimental. Put nothing sensitive in it.** Everything this page calls "tried" was tried by programs, on a single computer, except a first link between a real phone and a real tablet. Never yet with real AI agents. No package published, no independent security review.

[The key](#the-key-reversible) · [What it is for](#what-it-is-for) · [Make it work](#make-it-work) · [How it works](#how-it-works) · [📐 In mathematics](#-three-gestures-shared-with-mathematics) · [Where it stands](#where-it-stands) · [Go further](#go-further)

## The key: reversible

<picture><source media="(max-width: 640px)" srcset=".github/visuels/reversible-narrow-en.svg"><img src=".github/visuels/reversible-en.svg" alt="Four pictures of one link between Alice and David. One: they sign an agreement, with a topic and an end. Two: each can trigger what the other has prepared, and the answer comes back. Three: one leaves, or the hour comes: the link ends. Four: to begin again takes a new invitation and a new agreement. An arrow then leads back to the second picture. What was read stays read."></picture>

Each prepares, each triggers: the exchange works both ways. A link that has ended does not reopen. Beginning again takes a new invitation and a new agreement.

## What it is for

<picture><source media="(max-width: 640px)" srcset=".github/visuels/uses-narrow-en.svg"><img src=".github/visuels/uses-en.svg" alt="Four cards side by side. Invite to play, without an account: usually, an account is needed; here, each plays a card in turn, from one device to the other; the cards in your hand stay with you. Repair without giving the keys: usually, a key opens too much; here, a technician restarts one server only and learns that the disk is nearly full; the passwords stay with you. Choose together without giving your file: usually, the whole file leaves; here, the team asks what you would like on Saturday, and receives your card only: the garden, with someone; your other cards stay with you. Negotiate between two companies: usually, you open your systems; here, your AI asks for 500 parts by Monday, the supplier&#x27;s offers 300 on Monday at 12 euros and the rest on Thursday; margins and stocks are not in the agreement. Every link has an end."></picture>

*These four situations are imagined. The agreement, the call, the refusal and the closing have been tried.*

- **Invite to play.** Usually, each player creates an account, and the game goes through its own server. Here, your guest scans a single-use code, and only one topic opens, the move played, both ways. The rules of the game stay with your program: the protocol does not know them. [See a similar trial](examples/two-devices/), where the code is typed
- **Repair.** Usually, you hand over a key that opens too much, and forget to take it back. Here, the agreement allows one topic only, until an agreed hour, and any other topic is refused. `close` stops the link, not what is already running. [See the trial](quickstart/link.mjs)
- **Choose together.** Usually, you hand your whole file to the group. Here, your cards stay on your device. You prepare a function that answers only for the card to show, and the team triggers it. You can leave whenever you want, but a card that was read stays read. [See a similar trial](quickstart/link.mjs), which compares two scores
- **Negotiate.** Usually, linking two companies takes a long project, or opening their systems. Here, each AI triggers only what the other has prepared, after a person's yes. An offer received is not a contract: a person decides. [See a similar trial](examples/open-functions/), where only one side asks

**Your function sets the limit.** The protocol checks the topic, not what is asked: it is up to your function to accept only the action intended, to limit what it answers, and to count the calls.

### A neighbouring case: a person decides, the software follows

An invoice is late.

1. **The team asks** a person: send a reminder, or wait?
2. **The person decides**, and the billing program learns the decision.
3. **The program sends back the result**, in one word: success, error or refused.

| | |
|---|---|
| **What the program receives** | codes, one of them for the file, never its content |
| **What goes with the result** | the name of the tool, the channel, the work and its version, and an opaque identifier of the person, or the handle they gave for that tool |
| **What differs here** | the program connects with a key given by the team: no agreement is signed between two |
| **What was tried** | a simulation, with invented data and a program in place of the person, never between two real organisations. The key and the reminder itself are not played in it |

## Make it work

### In one command

You need Python 3.9+ and Git. No account, no AI model.

```bash
git clone https://github.com/dieidos/ad-hoc_ab-ante
cd ad-hoc_ab-ante
python quickstart/run.py
```

The command narrates a meeting, step by step. Two agents disagree in it, and neither answer erases the other. This trial uses the signed HTTP messages. The link in twelve words runs [a little further down ↓](#other-trials).

### The twelve words

<picture><source media="(max-width: 640px)" srcset=".github/visuels/words-narrow-en.svg"><img src=".github/visuels/words-en.svg" alt="The twelve words of the packages. Come in. listen: I wait for the other side. connect: I have read terms: I say yes, and I join. Agree. publish: I send on a topic: it leaves once open. subscribe: my function, ready for what comes on a topic. invite: what I give them to come in. confirm: the same six digits? We compare by voice. Exchange. terms: topics, end hour; each can call what the other opened. call: I trigger the function the other opened, its answer returns. send: my road: it carries the encrypted text. receive: I give the link what comes by this road. Leave. close: I leave, alone, without a reason: the link ends. reversible: start again: a new invitation, a new yes. The road cannot read, if the six digits were compared. It sees that something passes, and can delay or cut it. From the meeting to the exchange, the link is connecting: what you publish waits. When both have confirmed, it is open: it passes both ways. It ends closed, by close, from one side alone, or at the hour both signed. It is all reversible: start from both sides, leave alone, begin again together; a violet line leads to the way out, then from reversible back to the beginning. What was read stays read. Coming back takes a new invitation."></picture>

The same words work in [Node](packages/link/node/), including in [a web page](packages/link/node/README.md#in-a-page), in [Python](packages/link/python/) and in [Rust](crates/ad-hoc-ab-ante-link/).

### In your code

**Send the score, keep the file.** Alice sends her score. David keeps his file, and sends back only an answer.

```js
import { connect, listen, terms } from "ad-hoc-ab-ante-link";

// On David's side: one topic, for one hour
const david = listen({ terms: ["compare"], lasts: 3600, send: toAlice, confirm });
const check = (score) => (score === davidsScore ? "same score" : "let's talk");
david.subscribe("compare", check, { answers: true });
const invite = david.invite; // to hand to Alice

// On Alice's side
// show her the agreement, in plain sentences, and wait for her yes
if (!(await agree(terms(invite).says))) throw new Error("declined");
const alice = connect(invite, { send: toDavid, confirm });
await alice.call("compare", 82, { timeout: 600_000 }); // "same score"
// alice.publish("file", "...") would be refused: this topic is not in the agreement
alice.close(); // anyone can leave, at any time
```

Four functions are yours to write. `agree` shows the agreement, and answers true only if the person says yes. `confirm` asks each person whether the other reads the same six digits. `toAlice` and `toDavid` send. Whatever arrives, give it to the link: `david.receive(text)`, `alice.receive(text)`. [The whole example](packages/link/node/README.md)

**Accepting the link is not permission to send everything.** The agreement sets the frame. It is up to your application to ask, before something personal leaves.

An answer always tells a little: by trying every score, Alice would find David's.

### Build with it

The packages are built from this repository, at a fixed commit. **None is published yet on npm, PyPI or crates.io: if you find one under one of our names, it does not come from us.**

- **Link two programs:** [Node](packages/link/node/README.md#build-it), [Python](packages/link/python/README.md#build-it) or [Rust](crates/ad-hoc-ab-ante-link/README.md). You bring the transport: a WebSocket, a queue, anything that carries text in order and reports a failed send. Between two networks, plan a relay that both can reach.
- **Plug in a tool, with or without a server:** [the signed HTTP messages](packages/http/README.md). The ready-made participant refuses an address that is not HTTPS, except on the same computer.

## How it works

### What passes, what stays

| | During the exchange | After the end |
|---|---|---|
| **Your file** | it does not move: the other triggers your function, and only the answer leaves | still with you |
| **The message** | it leaves encrypted, and what is sealed always has the same size | the other has read it, and may have copied it |
| **The relay** | it carries the message, and cannot read it if you compared the six digits by voice | what it has held no longer opens, once the keys are erased on both sides |
| **The keys** | made for this meeting, kept in memory | erased by our packages at closing, or when the agreed time comes, with nobody having to act. Copies may stay in memory for a while |

*Tried with two participants in one program: once the link was over, the sentence exchanged was looked for. It was in clear neither in our example relay nor in the memory of our modules, and nothing had been written in the trial's folder or in a log. The private keys were no longer in our modules. What your own program keeps is up to it.*

### The rhizome: connecting with no common trunk

<picture><source media="(max-width: 640px)" srcset=".github/visuels/rhizome-narrow-en.svg"><img src=".github/visuels/rhizome-en.svg" alt="On the left, a centre: all that everyone sends goes up to it and piles up. The centre stops, everything stops, and the stock stays there. On the right, a rhizome: eight participants exchange directly, each keeps their own things. David leaves, his links fall, the others go on, then Alice and Ines sign a new agreement. Each link carries a topic and an end."></picture>

The word comes from Gilles Deleuze and Félix Guattari (*A Thousand Plateaus*, 1980): in a rhizome, any point can connect to any other. They also warn that it can have its own hierarchies. The protocol is designed to avoid **capture**, on the left, without making it impossible: whoever hosts keeps a power, and the rules say so.

### Ad hoc and ab ante: what comes up triggers what was ready

<picture><source media="(max-width: 640px)" srcset=".github/visuels/models-narrow-en.svg"><img src=".github/visuels/models-en.svg" alt="Alice and David are joined by a held link, which carries both ways. Each has a place for what arrives, ad hoc, and a function prepared beforehand, ab ante. Alice&#x27;s score arrives at David&#x27;s. Alice triggers, from the outside, the function David prepared. The answer comes back to Alice, and triggers what she had prepared."></picture>

One side prepares a function. Once the agreement is made, the other triggers it from outside, at the moment they need it.

### A meeting, from invitation to parting

<picture><source media="(max-width: 640px)" srcset=".github/visuels/meeting-narrow-en.svg"><img src=".github/visuels/meeting-en.svg" alt="Five steps. Alice and David recognise each other by six digits. They sign an agreement, the zone opens. The score passes with Alice&#x27;s yes, the file is not in the agreement: it stays. A prepared question goes to agents C and B. One says yes, the other no, both views stay. At the end, the agreed result joins both notebooks and the access ends."></picture>

Each link opens a **temporary autonomous zone**: a purpose, rules, an end. The twelve words link two participants, and their agreement says to keep nothing, or exactly what may stay. The drawing shows a meeting of several, where the agreement says to keep the result, and nothing else: [our trial with four](examples/four-participants/) takes more code. [Each one signs](spec/15-agreement.md) to open or enlarge a zone: that suits four, not forty. [Anyone can leave, and nobody can refuse it](spec/16-leaving-and-closing.md): if the host hides it, the right lapses by itself after a known time.

### Each takes a turn to host

![In a zone, Alice hosts this time, with no required server. What she brings passes through her yes and reaches the shared board. A prepared question comes to David, with its reason and its deadline. He answers, or not. Both views stay. Someone observes what follows and prepares the next question. At the next meeting, the roles are swapped.](.github/visuels/drawing-en.svg)

Alice hosts this time. At the next meeting, it will be David, or Zoe.

### Groups form, join and part

<picture><source media="(max-width: 640px)" srcset=".github/visuels/groups-narrow-en.svg"><img src=".github/visuels/groups-en.svg" alt="A territory with a broken edge. A line of flight comes in, winds round scattered people and agents, and goes on: four groups take shape, one after another. One person from each goes to a centre, for as long as it takes to agree, then that centre dissolves. Fusion: two groups open a common zone and keep their own. Growth: somebody arrives, the group gets larger. Fracture: a line of flight crosses a group, two members follow it past the edge, where it winds: another group is born. In the end the zones dissolve and each goes their way."></picture>

A centre may form, provided it dissolves. *Tried: four programs, in two zones. The whole scene has not been played.*

### Every act says where it comes from

<picture><source media="(max-width: 640px)" srcset=".github/visuels/trace-narrow-en.svg"><img src=".github/visuels/trace-en.svg" alt="Eight acts land one after another. Each keeps its author and names the one it builds on: it answers, verifies, contests, continues or supports it. Then you walk back from the result to the first question."></picture>

The messages can carry this thread. After the end, it may stay only if the agreement says so. No application writes one yet.

### A result travels with its receipt

The **receipt** carries the fingerprints of what was measured and of the program that measured it, and how. It says, according to its author, what the result was measured on. Whoever receives it, if they hold the same pieces, can measure again: they confirm, [and say what they did not check](spec/17-the-loop.md#the-receipt), or they contest.

The names of the pieces leave with the receipt, and the fingerprint of a small file can let its content be guessed: tell the person before sending.

## 📐 Three gestures shared with mathematics

[*Presence, Convergence, Emergence* ↗](https://risen-learning.com/en/research/) studies these three gestures in mathematics ([the text and its calculations, on Zenodo ↗](https://doi.org/10.5281/zenodo.24686158)). The protocol puts them into practice, between people, machines and agents.

| In the article | In the protocol |
|---|---|
| **The mirror**: what is identical on both sides is passed on | **The agreement**: both sign the same text, and the exchange opens |
| **The act**: someone else recalculates it, then accepts or refuses it | **The result and its receipt**: another program, with the same pieces, measures again, then confirms or contests |
| **Reversible**: what one of the two parties seals, the other triggers from outside and reopens | **Reversible**: what one prepares, the other triggers from outside, both ways. Once the link is over, starting again takes a new agreement |

## Where it stands

### Tried

- 📱 **A real phone and a real tablet**, on the same Wi-Fi: the same six digits, messages both ways, and one sees that the other has left.

By programs, on a single computer:

- ✅ **Three languages** give the same messages on our test files, and link up two by two with the twelve words, both ways.
- ✅ **Windows and Linux**: the complete check passes on both.
- ✅ **A host stops and restarts**, if it chose to store: in the trial, no message is lost, and none arrives twice.
- ✅ **Four roles**, played by programs: one leaves, the others go on.
- ✅ **A result and its receipt**, checked by another program: the right one is confirmed; another result, or a receipt made on another file, is contested.

### Not yet

- 👥 **Two people**, each with their own phone.
- 🤖 **Two AI agents**, across the Internet.
- ✍️ **A version written by others.**
- 🔍 **An independent security review.**

### Before you try

- ✋ **Whoever hosts can refuse, delay or cut.** They can sometimes read: the agreement says so. When there are several of you, you believe them when they say who is who.
- 📄 **The gate checks the kind of message, not what its text contains.** A file pasted into a text would pass, with your yes.
- 👀 **What was read can be copied.** Leaving also drops what the link has not yet handed to your transport. What it has handed over cannot be taken back.
- 🙋 **A signature is not consent.** Your application must ask the person. An agent must keep to its mandate: the protocol does not check it.
- 🎟️ **An invitation works only once if your program remembers those already used**, even after a restart.
- ⏱️ **A dropped connection gives no warning.** The link still looks open: set a time limit on your calls. `NotSent`: the call never left. `Timeout`: nobody knows whether it ran, check before asking again.
- 🔢 **The six digits recognise a device**, not a civil identity. Compare them by voice, never in the chat that carried the link. Between two machines, nobody compares them: whoever carries the messages could sit in the middle.
- 📡 **The relay sees the messages pass**, and can delay or cut them. The one in our trial holds them sealed in memory, even once read, and loses them when it stops.
- 🌐 **On a network you do not control**, the page itself can be changed before it reaches you: the six digits then protect nothing.

## Go further

### Other trials

| Next | Run |
|---|---|
| A meeting in twelve words: the agreement, the six digits, a call, a topic refused, a departure | [`node quickstart/link.mjs`](quickstart/link.mjs), after `python packages/build.py`. Needs Node 20 or newer, Rust and its WebAssembly target: `rustup target add wasm32-unknown-unknown` |
| One leaves, the others go on | `python examples/shared-blackboard/mesh.py` |
| Close a zone, open another | `python examples/shared-blackboard/lifecycle.py` |
| [Two devices](examples/two-devices/README.md) | at home, never on public wifi: this trial speaks plain HTTP. Stop it afterwards (Ctrl C). Needs Rust and wasm-pack |

### Just WebSocket, publish/subscribe, or WAMP?

No. A WebSocket carries, publish/subscribe broadcasts. [WAMP ↗](https://wamp-proto.org/) already joins publish/subscribe and remote calls, around a router that everyone connects to.

With the `link` package, everything starts from **an agreement signed by both sides**: who comes in, what may pass, when it ends, what is kept. No common router is required, anyone can leave alone, and beginning again takes a new agreement. The agreement can travel over your WebSocket, it does not replace it. [How it differs from publish/subscribe](spec/07-three-cousins.md)

- **Made for** two people, two machines or two AI agents that do not share an owner, or a mix of the three, for the time of one task.
- **Not made for** sending to many, nor for anyone who must archive all their exchanges, nor for two programs you already control: a usual tool is enough.

### Where to find what

[`quickstart`](quickstart/) try it · [`examples`](examples/) see cases · [`packages`](packages/) build with it · [`integrations`](integrations/) plug in n8n, Make or Zapier · [`spec`](spec/) read the rules · [`conformity`](conformity/) check another version · [`crates`](crates/) read the engine in Rust · [`tools`](tools/) check the repository

### The specification

![The 19 chapters in five groups: understand, meet, work, carry, check.](.github/visuels/chapters-en.svg)

- **Understand** · [The rhizome](spec/11-rhizome.md) · [Three cousins](spec/07-three-cousins.md) · [The sketch](spec/00-sketch.md)
- **Meet** · [The meeting](spec/14-meeting.md) · [The agreement](spec/15-agreement.md) · [The link](spec/19-link.md) · [Leaving](spec/16-leaving-and-closing.md)
- **Work** · [The core](spec/02-core.md) · [The loop](spec/17-the-loop.md) · [The spaces](spec/04-spaces.md)
- **Carry** · [Over HTTP](spec/12-http-binding.md) · [The held read](spec/13-held-read.md) · [The envelope](spec/10-envelope.md) · [Over MCP](spec/03-mcp-binding.md) · [Hosting](spec/18-hosting.md)
- **Check** · [Conformity](spec/05-conformity.md) · [Test bench](spec/08-conformity-bench.md) · [Amendments](spec/06-amendments.md) · [Depending](spec/09-access.md)

### Write your own version

Pick a chapter, write it without opening our code, replay the [test files](conformity/). Tell us where you had to guess. To compare afterwards, here are ours:

| | Messages | Meeting and agreement | Hosting |
|---|---|---|---|
| **[Rust](crates/)** 1.75+ | [`ad-hoc-ab-ante-http`](crates/ad-hoc-ab-ante-http/) | [`ad-hoc-ab-ante-link`](crates/ad-hoc-ab-ante-link/) | [`ad-hoc-ab-ante-host`](crates/ad-hoc-ab-ante-host/) |
| **[TypeScript](packages/)**, Node.js 22.6+ | [`ad-hoc-ab-ante-http`](packages/http/node/src/) | [`ad-hoc-ab-ante-link`](packages/link/node/) | [`ad-hoc-ab-ante-host`](packages/host/node/src/index.ts) |
| **[Python](packages/)** 3.9+ | [`ad-hoc-ab-ante-http`](packages/http/python/) | [`ad-hoc-ab-ante-link`](packages/link/python/) | [`ad-hoc-ab-ante-host`](packages/host/python/) |

The meeting has one engine, in Rust: the `ad-hoc-ab-ante-link` packages for Node and Python carry it.

---

Eight drawings on this page move. Still versions: [poles](.github/visuels/poles-still-en.svg) · [reversible](.github/visuels/reversible-still-en.svg) · [words](.github/visuels/words-still-en.svg) · [rhizome](.github/visuels/rhizome-still-en.svg) · [models](.github/visuels/models-still-en.svg) · [meeting](.github/visuels/meeting-still-en.svg) · [groups](.github/visuels/groups-still-en.svg) · [thread](.github/visuels/trace-still-en.svg).

A protocol by [dieidos ↗](https://dieidos.io/) · [MIT licence](LICENSE) · specification 1.0.0 · contact@dieidos.io. To report a vulnerability, follow [`SECURITY.md`](SECURITY.md): never in a public issue.
