# 10 — The envelope

> **State: held** by `crates/ad-hoc-ab-ante-envelope`, the browser target and `conformity/envelope-vectors.txt`
> (A192, A195, A221). The road that carries it between two participants is **proposed**.

How content crosses **a relay that must not read it**. The envelope hides the content. It decides neither who
may read nor whether they agreed.

---

## What the relay sees

| In clear | Sealed |
|---|---|
| the recipient, a person or a role | the content |
| the deadline and its instruction | |
| the sender's key, a key for this envelope alone, a nonce | |
| the size, the time, the two addresses | |

⚠️ **The recipient and the size say something.** Write an opaque identifier, never a name. Keys drawn per zone
([`14`](14-meeting.md)) keep a relay from recognising the same person in two of them.

## The algorithm

```text
header  = "ab-ante-envelope/1" ‖ 0x0A
          ‖ ("person" | "role") ‖ 0x0A ‖ hex(utf8(recipient)) ‖ 0x0A
          ‖ decimal(deadline) ‖ 0x0A ‖ ("remind" | "escalate" | "proceed") ‖ 0x0A
          ‖ hex(sender_ed25519_public) ‖ 0x0A ‖ hex(ephemeral_x25519_public)          no line feed at the end
shared  = X25519(ephemeral_secret, recipient_x25519_public)
key     = HKDF-SHA256(ikm = shared, salt = ephemeral_public ‖ recipient_public, info = "ab-ante envelope v1", 32)
sealed  = XChaCha20-Poly1305(key, nonce[24]).seal(matter, aad = header)
sig     = Ed25519(sender_secret).sign(header ‖ nonce ‖ sealed)
```

Opening takes **the sender and the recipient expected**, goes in this order, and refuses closed: the sender
(`Stranger`), the recipient (`Misaddressed`), the signature (`Unsigned`), the deadline at the instant given
(`Lapsed(lapse)`, from the second of the deadline itself), the seal (`Unopenable`).

## What the application still owes

⛔ **The signature is checked with the key written in the envelope.** Anybody can sign one with their own key.
That is why `open` asks whom to expect (A221), and why the answer matters:

| It must 🤝 | Otherwise |
|---|---|
| **give the key learned at the meeting**, or in the agreement. Never the one read in the envelope | anybody passes for the other side |
| **give its own address**, in this zone | an envelope meant for one place is read in another |
| **refuse an envelope already seen**, for as long as its deadline allows | a relay delivers it twice |

⚠️ **One exception, the first envelope of a meeting** ([`14`](14-meeting.md)): the host cannot know its sender yet. It
opens with the key written there, and believes nothing before it has checked, inside, the invitation's key and the same
signing key repeated.

**Keys that prove nothing are refused** (A221). Some signing keys hold one fixed signature over any content, and some
exchange keys bring nothing to the shared secret, so that anybody could open. `signing_key_holds` and
`exchange_key_holds` say which. The first are refused when the envelope is
read and when it is verified; the second when it is sealed and when it is opened. An implementation in another language
refuses the same ones: they are in the vectors. **A signature is verified strictly**, as `verify_strict` of
`ed25519-dalek` does.

**Keys in memory.** The crate zeroes the secrets it is given and the key it derives. The browser target zeroes the
page's array as well, even when it refuses: the page passes a copy. The text or the array a secret came from is
the application's to erase. The native target neither seals nor opens.

**What it does not protect against.** Whoever takes the recipient's private key reads everything sealed for it,
past envelopes included: only the sender's side changes at each envelope. Keys drawn per zone and erased at its
end bound that to one zone.

## On the wire

One JSON object, its keys in this order:

```text
{"recipient":{"person"|"role":<name>},"expiry":{"deadline":<unix s>,"lapse":"remind"|"escalate"|"proceed"},
 "sender":<hex 32>,"ephemeral":<hex 32>,"nonce":<hex 24>,"sealed":<base64>,"signature":<hex 64>}
```

`from_wire` reads strictly: an envelope has one text, as a message does (A221): inside another document it travels as
a string ([`12`](12-http-binding.md)). It verifies no signature: `verify`
and `open` do. `seal` refuses what `from_wire` refuses: an empty recipient, a deadline beyond 2⁵³ − 1.

## Between two participants

*Proposed.* The keys come from the meeting ([`14`](14-meeting.md)). What is sealed is one message of
[`12`](12-http-binding.md), whole. The relay keeps it until its deadline, hands it to whoever proves they are
expected, and erases it. It learns who talks to whom and when, **and the agreement says so**
([`15`](15-agreement.md), `clear`).

A receipt meant to be checked by others is signed with the same Ed25519 key: unlike the secret of an
attachment, it convinces a third party.

## The surface (`crates/ad-hoc-ab-ante-envelope`)

```rust
pub const MAGIC: &str = "ab-ante-envelope/1";
pub const INFO: &[u8] = b"ab-ante envelope v1";
pub struct Envelope { recipient, expiry, sender, ephemeral, nonce, sealed, signature }
pub enum EnvelopeRefusal { Stranger, Misaddressed, Unsigned, Unopenable, Lapsed(Lapse), Malformed(&'static str) }
pub fn exchange_public(secret: [u8; 32]) -> [u8; 32];     // the X25519 public key
pub fn seal(matter, recipient, expiry, recipient_public, sender, ephemeral_secret, nonce) -> Result<Envelope, EnvelopeRefusal>;
pub fn signing_key_holds(key: &[u8; 32]) -> bool;             // false for a key that proves nothing (A222)
pub fn exchange_key_holds(key: &[u8; 32]) -> bool;            // the same, for the exchange
pub fn header(recipient, expiry, sender, ephemeral) -> Vec<u8>;
pub const fn lapse_word(l: Lapse) -> &'static str;
impl Envelope { pub fn header(&self); pub fn verify(&self); pub fn open(&self, &recipient_secret, sender, recipient, now) }
impl Envelope { pub fn to_wire(&self) -> String; pub fn from_wire(text: &str) -> Result<Envelope, EnvelopeRefusal> }
```

The browser target gives `seal`, `open`, and the two public keys a page needs: `signing_public(seed)` and
`exchange_public(secret)`.

It reads no clock, draws no randomness, keeps nothing and carries nothing (A23). ⚠️ The ephemeral secret and
the nonce come from the application's cryptographic generator, **new for each envelope**.

## Conformity

`conformity/envelope-vectors.txt`: fixed keys and nonce, and the keys to refuse. The Rust crate and a TypeScript port write the same
bytes, on the wire too. No trial yet replays this file in the browser of a real phone.
