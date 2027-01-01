# 12 — The HTTP binding

> **State: held** by `crates/ad-hoc-ab-ante-http`, its two ports and `conformity/http-vectors.txt` (A197–A222).
> The sealed mode is **proposed**: no client asks for it.

How the protocol travels over plain HTTP between a **consumer**, who serves the door, and a **receiver**, who
comes to it or is called by it: a workflow tool, another server, a page, another participant.

The two names say who serves, **not who matters**. In a zone where both host, each is the consumer of one link
and the receiver of the other.

---

## The whole exchange, once

```text
receiver                                        consumer
   │  POST key/attach    (the key)                 │
   │ ────────────────────────────────────────────▶ │  a ticket, a secret, said once
   │  POST read          (the ticket, signed)      │
   │ ────────────────────────────────────────────▶ │  a page: a question, addressed
   │        … a person answers …                   │
   │  POST reply         (the ticket, signed)      │
   │ ────────────────────────────────────────────▶ │  checked, recorded, once
   │  POST read          (the other half)          │
   │ ────────────────────────────────────────────▶ │  what became common
   │  POST key/detach    (the key)                 │
   │ ────────────────────────────────────────────▶ │  the ticket is dead
```

## Two halves

| Half | On the wire | Towards the receiver | From the receiver |
|---|---|---|---|
| **ab ante**: what was prepared for somebody | `ab_ante` | `notice`, `solicitation` | |
| **ad hoc**: what is situated | `ad_hoc` | `statement` | `reply`, `observation`, `ask` |

Between the two stands the consent: nothing that comes in becomes common without a crystallization (A178).

⛔ **It is not a subscription.** What only goes out is the school loudspeaker of [`07`](07-three-cousins.md).
An integration that does not expose what comes in does not conform.

## Pushed, or fetched

The receiver chooses, for each half:

| | `push` | `pull` |
|---|---|---|
| Who opens the connection | the consumer | the receiver |
| Needs | an address the consumer may call | nothing |
| Usual for | ab ante | ad hoc |

A receiver that can hold a connection keeps its `read` open: [`13`](13-held-read.md). Two participants behind
home routers cannot call each other: one of them must be reachable, or both go through a relay.

---

## The messages

One JSON object each, UTF-8, no space between tokens, **its keys in the order below**, beginning with
`"spec":"ad-hoc-ab-ante-http/1"`, then `kind`, then `id`.

| `kind` | What it is | Keys after `spec`, `kind`, `id` |
|---|---|---|
| `notice` | a look took place: it **knocks and carries nothing** | `space`, `fingerprint` |
| `solicitation` | a request to somebody | `space`, `recipient`, `reason`, `expected`, `codes`?, `expiry`, `sentence`, `answer`, `follows` |
| `statement` | what became common | `session_id`, `author`, `content`, `space`, `receipt`? ([`17`](17-the-loop.md#the-receipt)) |
| `reply` | the answer to a solicitation | `solicitation`, `answer`, `outcome`, `expected`, `codes`?, `sentence`, `provenance` |
| `observation` | what the receiver saw, in codes | `space`, `codes`, `provenance` |
| `ask` | somebody raises a hand | `space`, `request`, `codes`, `sentence`, `provenance` |

**Every kind but `notice` may end with two more keys**, `salt`? then `builds_on`?: what a contribution builds on
([`17`](17-the-loop.md), A222).

`?`: absent when empty, never written as `{}` nor as `null`. In an `observation` or an `ask`, `codes` is always there, and may
be `{}`.

| Key | Holds |
|---|---|
| `recipient` | `{"person": …}` or `{"role": …}` |
| `reason` | a short word the application explains |
| `expected` | in a solicitation, the list of answers accepted; in a reply, one of them, or null |
| `codes` | in a solicitation, each key a reply may carry and the longest value it admits; elsewhere, an object of strings, keys ascending |
| `expiry` | `{"deadline": <seconds>, "lapse": "remind" \| "escalate" \| "proceed"}` |
| `answer` | a single-use token: the reply gives it back |
| `follows` | the solicitation this one continues, or null (A191) |
| `session_id` | the session the consumer wrote the statement in. It says nothing about the receiver's own ticket |
| `outcome` | `accept` · `decline` · `cancel`. The last one decides nothing (A14) |
| `provenance` | `dictated` · `generated`, **never by hand**: a machine's signature attests a machine. An `ask` is always `dictated` |

One of each, exactly as it travels, is in `conformity/http-vectors.txt`. Here is one exchange, from the question to
what became common:

```json
{"spec":"ad-hoc-ab-ante-http/1","kind":"solicitation","id":"msg-2","space":"board.solicitation:d-12","recipient":{"person":"p-7"},"reason":"your_turn","expected":["yes","no"],"expiry":{"deadline":1700000060,"lapse":"remind"},"sentence":null,"answer":"tok-1","follows":null}
{"spec":"ad-hoc-ab-ante-http/1","kind":"reply","id":"r-1","solicitation":"msg-2","answer":"tok-1","outcome":"accept","expected":"yes","sentence":null,"provenance":"dictated"}
{"spec":"ad-hoc-ab-ante-http/1","kind":"statement","id":"msg-4","session_id":"s","author":"witness","content":"one","space":"test.thing"}
```

### One message, one text

> Two readers that see two contents in the same bytes make one signature vouch for two messages.

A reader accepts exactly what a writer writes (A221). Once it has read a message, **it writes it again and
compares**: any difference is `Malformed("wire form")`. That single comparison closes, at any depth:

- a key written twice, or in another order;
- a space between tokens, an escape that was not needed;
- a number written `1.0`, `1e3`, `-0` or `01`.

⚠️ **Carry the text, never the object.** Many JSON libraries sort the keys of an object they write again. A message read into a
generic object, then written into another answer, is no longer the one text, and a strict reader refuses it. Inside
another document, a message travels as **a string** that holds its text. The same goes for an envelope and an agreement
(A223).

**How a string is written.** As itself, in UTF-8. Only `"`, `\` and the characters below U+0020 are escaped:
`\b` `\t` `\n` `\f` `\r`, and `\u00xx` in lower case for the others. `/` and U+007F are not. Half of a surrogate
pair is no text, and is refused.

Refused as well, each by its name:

| Refused | |
|---|---|
| a key more, a key missing, a wrong type, an unknown word, another `spec` | |
| an integer that is negative, or above 2⁵³ − 1 | the last one every language holds exactly |
| **an empty text, wherever one is expected**: identifiers, `answer`, `reason`, `content`, a recipient, an entry of `expected`, a value of `codes`… | what is absent is null, or its key is not there. The list `expected` may be empty: such a question can be declined or cancelled, and not accepted |
| a bound of 0 in the `codes` of a `solicitation` | |
| a key of `codes` that does not begin with an ASCII letter or digit, or holds a space or a non-printable character | A214, A218 |
| a text longer than its bound, **looked at before parsing** | `Malformed("size")` |

| Bound | Bytes, in UTF-8 |
|---|---|
| a message, [`MESSAGE_MAX`] | 32,000 |
| a page, [`PAGE_MAX`] | 4,194,304 |
| a held event, [`EVENT_MAX`] | 65,536 |
| a cursor, [`CURSOR_MAX`] | 256 |

A message written again inside an event, where every quote doubles, still fits. So **whatever a `pull` can serve, a
held read can serve**.

**A writer refuses what its own reader refuses**, by the same name, and writes nothing: it reads back what it is
about to give. And a reader refuses; it never crashes, whatever the depth or the length.

### Reading a reply

[`check_expected`] reads it against the solicitation, before anything else:

- `accept` carries one value of `expected`; `decline` and `cancel` carry none;
- a code the solicitation did not name, or longer than its bound, is `Unexpected`;
- a code's value is printable ASCII without a space.

**The token belongs to the question, not to the ticket that received it.** A workflow tool receives with one node
and answers with another, each with its own ticket. The host accepts the answer from any ticket the question's
recipient holds, once.

---

## The door

One base address, and these paths under it. Everything is a `POST` with a JSON body.

| Operation | Path | Admitted by | Body |
|---|---|---|---|
| attach | `key/attach` | `x-ab-ante-key: <consumer>/<key>` | below |
| detach | `key/detach` | the same key | `{"ticket": …}` |
| read | `read` | the ticket, signed | `{"half": …, "cursor": … \| null}` |
| reply · ask | `reply` · `ask` | the ticket, signed | the message |
| observe | the path the attachment named | the ticket, signed | the message |

*The ticket, signed* means `x-ab-ante-attachment: <consumer>/<ticket>` and the three `webhook-*` headers.
**Each value has one source** (A216): the ticket is in its header and never in the body as well. A `read` whose body
has a key more, or a key missing, is refused.

### Attach

```json
{"platform":"webhook","endpoint":null,"spaces":["review"],"ab_ante":"pull","ad_hoc":"pull"}
```

| Key | Holds |
|---|---|
| `platform` | `webhook`, or `n8n` · `zapier` · `make` when that tool is attaching. It opens no right. Anyone else says `webhook` |
| `endpoint` | the address to call, for a half in `push`; null otherwise |
| `spaces` | what the receiver asks to read. The consumer may give less |
| `ab_ante` · `ad_hoc` | `push` or `pull` |

The answer, given once:

```json
{"attachment":"room/7f3a…","secret":"whsec_…","observe":"observations"}
```

| Key | Holds |
|---|---|
| `attachment` | `<consumer>/<ticket>`, to be sent back as it is |
| `secret` | what signs both ways. Never shown again |
| `observe` | where to send observations, relative to the base (A204). **Absent: this consumer takes none**, and the client refuses to send any |

⚠️ How far the receiver may look, and whether it may keep what it reads, are **not** in this body: the
authority set them when it issued the key. The receiver ignores what it does not know in the answer.

### Detach

The body holds the ticket **without** the consumer's prefix. The answer is `{"detached":true}`. A key detaches
only what it attached. Revoking a key detaches everything it attached.

### Read

```json
{"half":"ab_ante","cursor":null}
```

Both keys, always. The answer wraps the page **as a string**, so that the page keeps its exact bytes:

```json
{"page":"{\"spec\":\"ad-hoc-ab-ante-http/1\",\"messages\":[…],\"cursor\":\"c-41\"}"}
```

- **The page is not signed.** HTTPS is what protects it on the way. Only a push and a held event carry a
  signature of their own.
- **A repeat is recognised by `kind` and `id` together**, within one ticket: a statement may carry the `id` of
  the question it came from.
- Each half has its own cursor, given back as received.
- **A cursor is visible ASCII, 1 to 256 characters** ([`CURSOR_MAX`], A221). It travels in a header, in a line of a
  stream and in JSON, and each must give it back as it was. A page or an event with another one is refused.
- The cursor is opaque. It says where **this** receiver stopped, **never an order between messages** (A177).
- Coming back with a cursor acknowledges what came before it. *Reading does not erase*
  ([`18`](18-hosting.md), H5).
- What is no longer kept is said, never skipped: status **410**, code `READ_LAPSED`. The receiver starts again
  from null, and tells its user that something may be missing.

### Reply, ask, observe

Any 2xx status means **recorded**. The body of the answer is a JSON object the receiver does not have to read.

**An `ask` opens nothing by itself.** Somebody confirms it, in the consumer's own interface. Its `codes` say whose
hand it is, by a code the consumer gave, **never by a name**. An ask that names nobody the consumer knows is refused.

**To ask for a precision before answering** is an `ask`, not a reply (A224): `request` is a word of the consumer's list, for example
`precise`, and `sentence` holds the question. It mentions the solicitation in `builds_on`, as `continues`, when that one has a
salt ([`17`](17-the-loop.md)). The solicitation stays open and its token stays good. What comes back is a new solicitation, whose
`follows` names the first; the consumer then closes the first, so that one question has one answer.

A reply lost on the way is sent again with **the same `id`**, under a new `webhook-id`. The host records it once
and gives the same answer 🤝 ([`18`](18-hosting.md), H9).

### Refusals

Any other status carries `{"code": "<NAME>"}`.

| Code | Means |
|---|---|
| `READ_LAPSED` (410) | the cursor is older than what is kept |
| `SESSION_FULL` | no seat left on this invitation (A207). Said to whoever shows its genuine key |
| `UNAVAILABLE` (503) | the host could not check, or could not record: nothing passed. Send the same message again later |
| `INVITATION_ENDED` | its deadline has passed (A207). The same, for as long as the host still knows the key |

⛔ **Whoever has not proven who they are gets one refusal, the same for every cause** (A211): it does not say
whether the room, the ticket or the message exists. A wrong key, a bad signature and a ticket already detached
look alike. Its status and its code are the host's choice, always the same; the reference host answers 400,
`ATTACHMENT_REFUSED`. A receiver that gets it stops, and says that it no longer has access.

### An invitation

An authority may issue a key that carries **a number of seats and a deadline** (A207).

- Each attachment has its own ticket and its own secret. None learns another's.
- A seat comes back when its holder detaches or lapses. No ticket outlives the invitation.
- **It admits; it proves nobody.** It is shown on a screen, and whoever sees it may use it.
- It commands nothing, and neither does a ticket obtained with it.
- Attaching again takes a new seat.
- Its short form can be guessed: an attachment made by it waits for the authority's yes.

What should surround it is in [`14`](14-meeting.md).

---

## Signature, time, replay

**Standard Webhooks, both ways**, so that existing libraries verify it.

```text
webhook-id:        an identifier of this message, kept when it is sent again. Visible ASCII, no dot, not empty
webhook-timestamp: seconds since 1970: 0, or a digit from 1 to 9 followed by ASCII digits, up to 2⁵³ − 1
webhook-signature: v1,<base64(HMAC-SHA256(secret, "{id}.{timestamp}.{body}"))>
```

- The secret is written `whsec_<base64>`, **24 to 64 bytes** once decoded (A215). Draw 32.
- **Base64 has one spelling** (A221), for the secret and for the signature: the standard alphabet, padded, without a
  space, its unused bits at zero.
- **Verify the bytes received**, before parsing them, in constant time.
- **An id with a dot is refused, by the writer and the reader** (A221): with one, `{id}.{timestamp}` could be cut in
  two ways. A time is checked on its text, before any number is made of it.
- The time may be off by [`TOLERANCE_S`], 300 seconds, before or after. Beyond it: `Stale`.
- **Changing the secret.** For an overlap the consumer declares, the header holds two signatures separated by a
  space, one per secret, and either is accepted. Then the new one alone.
- **At least once.** For a push or a held event, the receiver recognises a repeat by its `webhook-id` 🤝. The
  consumer recognises a repeated reply, observation or ask by the message's own `id` 🤝 (D18).

⚠️ Both sides hold the same secret. The signature proves that the message comes from **one of the two**, to
each other. It proves nothing to a third party. A receipt meant for others is signed by a key of one's own
([`10`](10-envelope.md), [`17`](17-the-loop.md)).

## The address

[`destination_allowed`] is asked at attachment, **at every delivery after resolution**, and at every
redirection followed. The connection goes to the address that was checked, not to a second resolution of the
name.

**Refused unless known to be public.**

| | Allowed |
|---|---|
| IPv4 | everything but private, loopback, link-local, shared, unspecified, multicast, broadcast, documentation, benchmark, former 6to4 relay and reserved ranges |
| IPv4 mapped into IPv6 | judged as its IPv4 |
| IPv6 | `2000::/3` only, without `2001::/23`, `2001:db8::/32`, `2002::/16` and `3fff::/20` |

The list is IANA's special-purpose registries, read on 2026-12-21. What wraps an IPv4 address in IPv6 is refused:
NAT64, 6to4, Teredo, IPv4-compatible.

⚠️ **What the guard cannot do alone:**

- **Every address the name resolves to is judged**, and the connection goes to one of them 🤝.
- An address with a zone (`%eth0`) is refused by the ports. Rust's address type has none: the text does not parse.
- **A network's own NAT64 prefix looks like any public address.** A host on such a network lists its prefix itself 🤝.

## What travels in clear

A consumer **declares** what the receiver and any relay can read, the same both ways: sentences, codes only,
or nothing (A195). In a zone, the agreement says it ([`15`](15-agreement.md)).

**Sealed mode, proposed.** `content` and `sentence` inside an envelope ([`10`](10-envelope.md)) for a receiver
that gave its exchange key. The envelope is addressed **to the attachment, never to a person**. It needs a place for
that key at attachment, which the door does not have.

---

## The secret in a page

A page that signs holds its attachment's secret (A213).

| Rule | |
|---|---|
| **Two ways to sign, not three** | WebCrypto in a secure context, or the browser target's [`Signer`] anywhere. Never a signature written by hand in JavaScript |
| **One attachment** | losing it gives away one seat of one zone. Detaching ends it |
| **In memory only** | a WebCrypto key that cannot be exported, or a [`Signer`]. Never in `localStorage`, `sessionStorage`, a cookie, the URL, the page, a log or the bundle |
| **Closed at the end** | [`Signer`] `close` zeroes its copy, and so does dropping it |
| **No third party's script** | and a strict content policy: any script of the page can use a key it cannot export |

**Plain HTTP on a home network protects nothing on the way.** Whoever is on that network can read the secret or
change the page. The signature then tells the seats apart between honest devices, and nothing more. Such a
secret is worth only at the local relay that gave it, never at a public door.

**In a native app** (A217), the UniFFI target's [`Signer`] signs. The secret stays in the process's memory,
never in the app's storage. The text it arrived as remains in the JavaScript engine until collected: the
zeroing covers the [`Signer`]'s copy.

Keeping a secret across a reload or a restart changes these rules, and is reviewed as such.

---

## What the crate leaves to the application

It opens no connection, reads no clock, keeps nothing and delivers to nobody. Tickets, queues, cursors, seen
identifiers and retries are the host's: [`18`](18-hosting.md).

The three languages also carry **the receiver's client**: attach, detach, read, reply, ask, observe, receive a push, hold a
read. In Rust it is the option `client` of `ad-hoc-ab-ante-http`. Its `checked_reply` (`checkedReply` in TypeScript) lets a
local policy see the final address and the exact bytes before they leave. **It calls over HTTPS only**, except this same computer
(`localhost`, or its own loopback address, IPv4 or IPv6): elsewhere in clear, whoever is on the way reads the key and the secret, and changes a page, which is not
signed. An address with a user part, a space or a backslash is refused too, and so is an observation path that leads to one:
`Malformed("address")`, before anything is sent. `conformity/addresses.txt` holds what passes and what does not. **The host's side** is carried in the three languages
too: [`18`](18-hosting.md).

⚠️ **The workflow integrations (n8n, Zapier, Make) do not read strictly.** They verify the signature on the bytes
received, then hand the message to the tool with its own JSON reader, which keeps the last of two identical keys. A
conforming consumer never writes such a message. What they write themselves is held by the vectors. Zapier reads again from
the beginning at each poll: the tool drops the doubles by `id`, and the host's window is what bounds the reading.

## The surface

```rust
pub const SPEC: &str = "ad-hoc-ab-ante-http/1";
pub const TOLERANCE_S: u64 = 300;
pub const MESSAGE_MAX: usize = 32_000;             // bytes on the wire (A221)
pub const PAGE_MAX: usize = 4_194_304;
pub const EVENT_MAX: usize = 65_536;
pub const CURSOR_MAX: usize = 256;                 // characters
pub enum HttpRefusal { Malformed(&'static str), Unsigned, Stale, ReadLapsed, Unexpected, DestinationRefused }
pub enum Half { AbAnte, AdHoc }                    // Half::word → "ab_ante" | "ad_hoc"
pub enum Origin { Dictated, Generated }            // Origin::word
pub enum Outcome { Accept, Decline, Cancel }       // Outcome::word
pub struct Notice { id, space, fingerprint }
pub struct SolicitationMsg { id, space, recipient, reason, expected, codes, expiry, sentence, answer, follows }
pub struct StatementMsg { id, session_id, author, content, space, receipt }
pub struct Reply { id, solicitation, answer, outcome, expected, codes, sentence, provenance }
pub struct Observation { id, space, codes, provenance }
pub struct Ask { id, space, request, codes, sentence }
pub enum Message { Notice, Solicitation, Statement, Reply, Observation, Ask }
impl Message { kind, half, comes_in, id, to_wire, from_wire }  // to_wire -> Result: refuses what from_wire refuses (A219, A221)
pub struct Page { messages, cursor }               // Page::to_wire, Page::from_wire
pub fn sign(secret, id, timestamp, body) -> Result<String, HttpRefusal>;
pub fn verify(secret, id, timestamp, signatures, body, now, tolerance_s) -> Result<(), HttpRefusal>;
pub fn secret_from_text(text) -> Result<Vec<u8>, HttpRefusal>;
pub fn check_expected(reply, asked: &SolicitationMsg) -> Result<(), HttpRefusal>;  // its list, then its codes and bounds (A214)
pub fn destination_allowed(ip: IpAddr) -> bool;
```

The receiver's client in Rust (`ad_hoc_ab_ante_http::client`). `post(url, headers, body)` is given by the application, gives the status and the
text of the answer, stops after `ANSWER_MAX` bytes, and **never follows a redirection**; the clock
is given too. The held read is in [`13`](13-held-read.md):

```rust
pub type Failure = Box<dyn Error + Send + Sync>;   // what the given network fails with
pub enum ClientError { Refused(HttpRefusal), Answered { status, code }, Road(Failure), NoRandom }
pub struct Attachment { base, attachment, observe }  // Attachment::new, Attachment::secret: zeroed on drop, absent from Debug
pub struct Wanted { platform, endpoint, spaces, ab_ante, ad_hoc }
pub enum Platform { N8n, Zapier, Make, Webhook }
pub enum Movement { Push, Pull }
pub struct Choice { id, solicitation, answer, outcome, expected, codes }
pub fn attach_by_key(post, base, credential, wanted: &Wanted) -> Result<Attachment, ClientError>;
pub fn detach_by_key(post, base, credential, attachment) -> Result<bool, ClientError>;
pub fn read(post, a: &Attachment, half, cursor, now) -> Result<Page, ClientError>;
pub fn reply(post, a, choice: Choice, now);        // what a person chose
pub fn checked_reply(post, a, asked, proposed: &Reply, authorize, clock);  // a program's, after a local yes
pub fn ask(post, a, id, space, request, codes, now);
pub fn observe(post, a, id, space, codes, provenance, now);  // at the path the attachment named, and nowhere without one
pub fn receive(headers, raw_body, secret, now) -> Result<(String, Message), ClientError>;
```

The demonstration's surface, in the browser target (`ad-hoc-ab-ante-wasm`, module `demo`) — two times four clicks, each
answering what happened and what crossed:

```rust
pub enum YesNo { Yes, No }                         // the expected list of the demonstration's question
pub struct Demo;                                   // the two people, the collective and the simulated gate
impl Demo { new, write, publish, look, ask, lapse, reply, decide, see_both, withdraw }
```

Its signing surface, for a page where WebCrypto is absent or not wanted (A213), and the same in the UniFFI target
(`ad-hoc-ab-ante-ffi`) for a native app (A217) — the secret enters once and never comes out:

```rust
pub struct Signer;                                 // holds one attachment's secret, zeroed on close and on drop
impl Signer { new(secret_text), sign(id, timestamp, body), verify(id, timestamp, signatures, body, now), close }
pub fn seal(...); pub fn open(...);                // browser target only: the envelope's, as chapter 10 writes them
pub fn signing_public(seed); pub fn exchange_public(secret);  // the two public keys a page announces
```

## Conformity

`conformity/http-vectors.txt` holds the signature example of the standard, two secrets refused for their length,
every `kind` both ways, a page, the strict-reading refusals, the texts that are not the one text, the odd ids and
times, the bodies of the door, the replies refused against their solicitation, and the addresses allowed and refused.
**Each implementation replays every line.** The bounds are built by each trial: a line of 32,001 bytes shows nothing.

What the consumer promises is in [`05`](05-conformity.md), D17 to D24.

[`Signer`]: #the-surface
[`check_expected`]: #the-surface
[`TOLERANCE_S`]: #the-surface
[`MESSAGE_MAX`]: #the-surface
[`PAGE_MAX`]: #the-surface
[`EVENT_MAX`]: #the-surface
[`CURSOR_MAX`]: #the-surface
[`destination_allowed`]: #the-surface
