# 13 — The held read

> **State: held** (A212, A221): the crate writes an event, both clients read a stream, and the reference host
> serves one. The three hosting libraries give each event, by `hold`; the HTTP server that carries them is yours.

A `read` of [`12`](12-http-binding.md), **kept open**. It adds no message, no verb, and no way to write.

---

## Why

`push` needs an address the consumer may call. A page has none, and a tablet at home has one the gate rightly
refuses. Repeating a `pull` every half second costs a request each time and still lags.

So **the receiver opens the connection**, and the consumer writes on it as soon as something is there. There is
no destination to guard.

## The request

A `read`, with three differences:

- `accept: text/event-stream`;
- the body is `{"half": …}` alone;
- the cursor, if any, is in `Last-Event-ID`, **and nowhere else**.

Admission is that of any `read`: the attachment header and the three signature headers. Never a cookie, never
the address. So a page reads it with `fetch`, because `EventSource` can set no header.

⚠️ **The cursor is outside the signature**, because that is where a stream's resumption puts it. Somebody on
the path could change it, and so make the receiver read again or miss messages of its own ticket. They could
already hold those messages back. They never reach another ticket's.

## An event

```text
id: <the cursor after this message>
event: <kind>
data: {"webhook-id":"<id>","webhook-timestamp":"<seconds>","webhook-signature":"v1,<base64>","body":"<the message>"}
                                                                                      an empty line ends the event
```

One event is one message, signed exactly as a push would be ([`sign`]). The receiver verifies each one
([`verify`]). *What is held open is the connection, never the trust.*

- `cache-control: no-store`. The origins a page may read from are a list the consumer keeps, never the origin
  it received, sent back.
- **An event is at most 65,536 bytes**, and a message at most 32,000: a `pull` and a held read always serve the
  same thing (A221). The rest of the event is the cursor's, which the host keeps short.
- The order of the events is not an order between messages (A177).

## Cutting and resuming

| What happens | What follows |
|---|---|
| the network drops | reopen with the last cursor, after a pause that grows 🤝. **Both clients end the read by that error**: starting again is the caller's |
| the consumer closes cleanly at the end of the stream's life | reopen **at once**: nothing failed. An opening that gave a message, or lived 30 seconds, counts as such (A221). A shorter, empty one is followed by a pause |
| the cursor is no longer kept | 410 `READ_LAPSED`, said to the person; start again without a cursor |
| the one refusal of [`12`](12-http-binding.md), on a resumption | the cursor or the ticket may be at fault, and the answer does not say which: try **once** without a cursor, then stop. The caller's too 🤝: both clients end the read by the refusal |
| any other refusal, by name | stop |

⛔ **A failed read never ends the session** ([`16`](16-leaving-and-closing.md)).

A message written again keeps its `webhook-id` and takes a new time and a new signature. The receiver
recognises it, and never has to widen its tolerance.

## The life of a stream

- **It never outlives what admitted it** (D24). The ticket is checked again at every event and every keep-alive
  line. The stream closes when the ticket ends or its secret changes.
- **It lives at most [`TOLERANCE_S`].** Then the receiver opens another, signed anew.
- **A comment line** (`: \n`) goes out more often than the shortest idle limit on the path 🤝.
- **Every opening counts** in the read's bound (A209).
- **One stream per ticket.** A second one closes the first, and takes over what the first had not delivered.
  The consumer also declares a cap per network address.

**To follow both halves**, a receiver holds the one that matters and pulls the other. Two streams on one
ticket would close each other in turn.

> *Open point.* One stream per ticket **and per half** would be simpler for a receiver that follows both. It
> would change A212 and D24, so it waits for a decision.

## Upward

`reply`, `observation` and `ask` go by the POST routes of chapter 12. A WebSocket was set aside: it would
bring its own framing, signature and replay for what a POST already does.

## The surface

```rust
pub fn held_event(secret, id, timestamp, message: &Message, cursor: &str) -> Result<String, HttpRefusal>;
```

[`held_event`] writes the bytes of one event. It refuses, as `Malformed` and never cleaned, what is
not a cursor ([`12`](12-http-binding.md)), an id with a dot, and an event beyond [`EVENT_MAX`]. The connection, its timers and its flush are the host's
([`18`](18-hosting.md)).

In Rust, the reading side (`ad_hoc_ab_ante_http::client`):

```rust
pub const HELD_PENDING_MAX: usize;                 // EVENT_MAX: what waits for its end, before any verification
pub const HELD_PAUSES_S: [u64; 6];                 // 1, 2, 4, 8, 16, 30
pub const HELD_QUIET_S: u64 = 30;
pub struct HeldMessage { cursor, id, message }
pub enum Held { Message(Box<HeldMessage>), Lapsed }
pub struct HeldReader;                             // HeldReader::new(secret), feed(piece, now): each event verified
pub struct HeldRead;                               // an iterator: one read kept open, reopened, paused when nothing comes
impl HeldRead { new(open, a, half, cursor, clock), max_s, stop, sleep, cursor }
```

## Conformity

`conformity/http-vectors.txt` holds one held event per `kind` that goes out. The signature inside is the
push's, byte for byte.

[`sign`]: 12-http-binding.md#the-surface
[`verify`]: 12-http-binding.md#the-surface
[`held_event`]: #the-surface
[`TOLERANCE_S`]: 12-http-binding.md#the-surface
[`EVENT_MAX`]: 12-http-binding.md#the-surface
