# 08 — The conformity bench

> **State: held** for the vector files. The two-sided bench is **proposed**.

How a port proves that it holds the protocol, **in any language, without importing a line of it**.

> A conformity one can only declare is a conformity nobody measures.

---

## The files

| File | Holds | For whom | Comes from | Compared here by |
|---|---|---|---|---|
| [`golden-case.txt`](../conformity/golden-case.txt) | three identifiers of the core | whoever builds the core for another target | by hand | the Rust, C and WebAssembly builds |
| [`vectors.txt`](../conformity/vectors.txt) | the core: journal, projection, refusals, purge | whoever keeps a journal | the crate `ad-hoc-ab-ante-mcp` | its test `vectors` |
| [`http-vectors.txt`](../conformity/http-vectors.txt) | the messages, the signature, the refusals, the addresses, the held events | whoever sends or receives | by hand | Rust, TypeScript and Python |
| [`addresses.txt`](../conformity/addresses.txt) | where a participant may send: HTTPS, or this same computer | whoever calls a host | by hand | Rust, TypeScript and Python |
| [`envelope-vectors.txt`](../conformity/envelope-vectors.txt) | one envelope, from fixed keys to its bytes on the wire | whoever seals | by hand | Rust, and the module of the packages |
| [`zone-vectors.txt`](../conformity/zone-vectors.txt) | agreements, gestures, one meeting, and stories to judge | whoever meets, agrees or hosts | the crate `ad-hoc-ab-ante-zone` | its test `vectors`, and the module of the packages |
| [`link-vectors.txt`](../conformity/link-vectors.txt) | the invitation, whole and short; what two sides say once their link is open; how long a message may be | whoever writes a link ([`19`](19-link.md)) | by hand | Node, Python and Rust, each in its own process |

Plain text: `key=value`, one per line, and `#` before a remark. `addresses.txt` alone has another form: `yes` or `no`, a tab, then the address.
A receiver over HTTP needs `http-vectors.txt` only; whoever sends or calls a host, `addresses.txt` too.

## The core's seven families

| Family | What a port must reproduce |
|---|---|
| **Trajectory** | the identifiers and the head, for the given space, words and seeds |
| **Chain** | that a removed entry is **detected**, and at which rank |
| **Compensation** | that an `undo` **adds**, keeps the chain whole, and does not cross |
| **Projection** | the **four** outgoing fields, and the list of what stays |
| **Refusal** | the refusals, with their text |
| **Rule status** | the reserved spaces, the empty reading, an emission |
| **Purge** | the three arms, and the shape of the derived neighbour |

Seven families of outputs, and one prefix more in the file, `input.`, which carries the inputs.

## How to use them

1. Read the file.
2. Replay each input in **your own** code.
3. Compare byte for byte.

- **Refusals are compared too.** Refusing at the right moment without naming the gesture and the cause does not
  conform. A port that translates the texts says where its table is.
- **First identifier right, the next ones wrong?** Look at what advances from one entry to the next, the seed,
  not at the derivation.
- **Say how you got the file.** *Read* at a given commit, or *received* from somebody: the second rests on their
  word.
- **Report a difference, do not absorb it.** Two ports that did so found a fault of the reference (A123).

## What it does not prove

- **The ten compile refusals.** They belong to Rust's types. A port that cannot reproduce one downgrades it
  from 🔒 to 🤝 and says so.
- **An empty result.** `compensation.crosses=no` is satisfied by a port that projects nothing. So
  `compensation.neighbour_crosses` must cross in the same chain (A126). For each line, ask: *do I hold this, or
  can nothing fail here?*
- **The bookkeeping.** Seats, queues, repeated replies, withdrawal: no file can show them. They need two sides
  that talk.
- **An outside view.** Two ports reproduce the figures without the crate, in Python and in TypeScript. Both come
  from this house, and rely on the same hash functions. **Nobody outside has done it yet.**

## What came with A221

A correction without its vector is not finished. These lines came with the corrections of
[`05`](05-conformity.md):

| Lines | Show |
|---|---|
| `chain.broken_if_last_entry_altered` · `chain.broken_if_first_id_altered` · `chain.head_if_last_entry_removed` | what the chain sees of its ends, and what only a head shows |
| `refusal.not_what_was_shown` | the text of a refusal |
| `form.*` | every other way of writing a message, each refused, alone and inside a page |
| `form.timestamps` · `form.webhook_ids` | the odd times and ids, as JSON lists |
| `form.cursors` · `form.secrets` | what is no cursor, and the secrets whose base64 is not the one spelling |
| `projection.wire_escapes` | how the core writes a string, like the HTTP binding |
| `envelope.refused_sender` · `envelope.refused_recipient_public` | the keys that prove nothing |
| `door.*` | the bodies of the door, byte for byte |
| `dest.refused_ipv6` · `dest.refused_text` | each wrapped form of an address, and what is no address |

| `link.*` | a mention, its fingerprint, and what is refused of it ([`17`](17-the-loop.md)) |

**In `zone-vectors.txt`** (A222), every key comes from a repeated byte and protects nothing:

| Lines | Show |
|---|---|
| `agreement.*` · `gesture.*` | the text and the fingerprint. `.refused.` lines hold `[the refusal, the text]`, and the names are compared |
| `weak.signing` · `weak.exchange` | every spelling of a key that proves nothing |
| `meeting.step.*` · `meeting.envelope.*` | the six steps, open and sealed. The guest's exchange secret is `0c` repeated, the host's `0b` |
| `meeting.digits` · `meeting.seed` | what both sides compute |
| `return.*` | a ticket, the fingerprint that names its connection, and the answer of a guest that comes back ([`16`](16-leaving-and-closing.md)). The challenge is `09` repeated |
| `judge.story.*` | what a device learns and receives, and all it must conclude |

`judge.statement`, `judge.question` and `judge.reply` are the messages the stories try to pass. **A story** is one object:

| Key | Holds |
|---|---|
| `own` · `first` | the device's own key, and the first agreement |
| `events` | in order: `{"learn": agreement}`, or `{"at": seconds, "receive": signed gesture, "gives": word}`. The word is `new`, `known`, or the refusal's name |
| `now` | when everything below is asked |
| `expect.in_force` | the revision, or null while nothing stands |
| `expect.members` | `[key, role, until, rights, left, stopped, present]`, in the order of the seats. While nothing stands, those of the first agreement; the host too |
| `expect.left_out` · `host` · `address` | who was left out; who hosts; the successor's address, or null |
| `expect.closed` | `Members`, `Role`, `Deadline`, or null |
| `expect.allowed` | `[sender, recipient, "statement"\|"question"\|"reply", "ok" or the refusal]`, for every pair of members, oneself included |

**Each rule of the judgement has a story that fails when that rule alone is removed.** It was measured with the program of
somebody who had read only the chapters: 26 of its 44 single faults passed the first stories. The three that still pass change
nothing one can see.

**`Malformed` names a field to help whoever looks for the fault.** Nothing is decided on that name, and no chapter lists them: the
`.refused.` lines are the list. A port that finds another fault first is no less strict.

**What a refusal names is not compared for `form.*`**: one language stops at the number, another at the form. That it
is refused, is.

## The two-sided bench

*Proposed.* Files prove that two programs write the same bytes. They do not prove that two programs **get
along**. The next bench is a partner:

| Bench | Plays | Checks |
|---|---|---|
| **the difficult host** | cuts, repeats, sends out of order, lapses a cursor, rotates a secret | that a receiver resumes, recognises repeats, tells its user, and never answers twice |
| **the difficult guest** | sends four replies at once, repeats one after a cut, changes a byte under the same `id`, comes back after leaving | the rules H1 to H15 of [`18`](18-hosting.md) |

Each takes an address and a key, and prints what held and what did not. A team outside can then try its
implementation without asking us anything, which is what the third proof of [`11`](11-rhizome.md) needs.

## How the files are kept true

`vectors.txt` and `zone-vectors.txt` are **written by a crate, when somebody decides it**, by a test that never runs by itself. The other files are
written by hand. `verify` compares them all and rewrites none: *a chain that regenerates what it compares no longer compares anything.*

```sh
cargo test -p ad-hoc-ab-ante-mcp --test vectors -- --ignored --nocapture
cargo test -p ad-hoc-ab-ante-zone --test vectors -- --ignored
```

A second trial checks what the protocol **says**, so that a wrong generator does not agree with itself: an
`undo` never breaks the chain, a compensation does not cross, four fields and no more, every refusal long enough
to name something. *A wrong vector does not mislead this crate only: it teaches the wrong protocol to everyone
who replays it.*
