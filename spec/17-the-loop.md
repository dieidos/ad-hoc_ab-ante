# 17 — The loop

> **State.** `follows` (A191), and `builds_on` with `salt` (A222), are **held** by the three implementations of the HTTP
> binding and by the `link.*` lines of `conformity/http-vectors.txt`. So is `receipt`, by its `receipt.*` lines. No application writes one yet.

In the [first sketch](00-sketch.md), what somebody decides prepares the next question, which comes back to them. **Each use
prepares the next one.** The protocol carries every step of that circle. This chapter is what ties them together.

---

## The missing link

| Step | Message | Said what it came from, before `builds_on`? |
|---|---|---|
| a question is prepared | `solicitation` | yes, if it continues another one: `follows` |
| somebody answers | `reply` | yes: `solicitation` |
| the answer becomes common | `statement` | **no** |
| something happens in the world | `observation` | **no** |
| a new question comes out of it | `solicitation` | **no**: only `follows`, never the facts behind it |

A reader sees sentences side by side and guesses how they relate. A guess is not a thread anybody can check.

## `builds_on`

A message may name what it builds on. Each mention holds:

| Field | Holds |
|---|---|
| `id` | the identifier of the message mentioned |
| `fingerprint` | a SHA-256 of what everybody received of it, with its salt: see below |
| `as` | how it is used, from a closed list: `answers` · `supports` · `contests` · `verifies` · `continues` · `outcome_of` |
| `unchecked` | with `verifies` always, and with no other: what was **not** checked, in its author's words |

- **A mention carries no content and opens no right.** Whoever holds the message finds it. Whoever does not
  learns only that something exists, and that alone is information. So it goes through the same check before
  leaving as the rest ([`15`](15-agreement.md)).
- **It shows what was built on**, bytes included. If two people hold two different contents under one
  identifier, it shows.
- **It cannot be guessed.** The fingerprint of a short sentence is found by trying sentences. So the message mentioned
  carries 32 random bytes of its own, `salt`, drawn for it alone and kept when it is written again. The fingerprint
  covers them, under a label of its own. **A message without a salt cannot be mentioned.** Whoever received the message can check;
  whoever did not learns nothing by trying.
- **It is the same for everybody.** Two fields are left out, `answer` and `recipient`, and no other: they alone differ from one
  recipient to another. A mention made by one can then be checked by the other.
- **It can be shown to others.** Whoever holds the message and its salt can prove to a third party what it said. That
  is what a mention is for, and people should know it before they write. **It does not prove who was asked**: the recipient is
  left out of the fingerprint.
- **It points backwards.** A fingerprint cannot name a message that does not exist yet, so a loop of mentions
  cannot be written.
- **`contests` settles nothing.** Both statements stay. The mention says that they disagree, and who says so.
- **It proves no truth and no agreement.** Building on somebody's work does not mean they approve.

**From one zone to another**, a mention is allowed only if the first zone's agreement lets it out, and it is
never resolved automatically.

⛔ **Not between two meetings that must stay strangers.** A mention makes the same participant recognisable from one to
the other. Where that is not wanted, there is none.

### On the wire

Two keys at the very end of every message but `notice`, each **absent when empty**, so that a message without them keeps
the bytes of before:

```text
…,"salt":"<64 hex>","builds_on":[{"id":…,"fingerprint":"<64 hex>","as":"answers"}]}
```

- A mention that `verifies` ends with `,"unchecked":"…"`: one line, 512 bytes at most. Missing, empty, or in another mention:
  `Malformed("builds_on")`.
- 1 to 16 mentions, in the order written; two with the same `id` and the same `as` are refused. Lowercase hexadecimal.
- **The fingerprint** is SHA-256 of `ad-hoc-ab-ante message v1`, a line feed, and the message as written **without its
  keys `answer` and `recipient`**. A message without a salt has none: `Malformed("salt")`.
- Refused: `Malformed("salt")`, `Malformed("builds_on")`. On a notice, `Malformed("wire keys")`.

```rust
pub struct Thread { pub salt: Option<[u8; 32]>, pub builds_on: Vec<Mention> }      // the field `thread` of five messages
pub struct Mention { pub id: String, pub fingerprint: [u8; 32], pub link: Link, pub unchecked: Option<String> } // holds(&message)
pub enum Link { Answers, Supports, Contests, Verifies, Continues, OutcomeOf }      // word · of_word
//  Message::thread · Message::fingerprint · MENTIONS_MAX = 16
```

They were settled before publication on purpose. The messages are read strictly, and one key more is refused: added after
strangers had written their own readers, they would have taken a version 2.

## Checking without seeing everything

C computed a score from files Alice does not share. B is asked to check it.

1. C publishes the score, and **a receipt**: the fingerprint of what was measured, how, and with what.
2. B checks what the receipt allows, and nothing beyond it.
3. B's statement `verifies` C's, and says **what B did not check**.
4. David disagrees with the method. His statement `contests` it. The three stay.

The core has a place for references, `Evidence` ([`02`](02-core.md)). On the wire, a statement may carry a `receipt`.

**The third line matters most.** A check that does not say where it stops is read as covering everything. So a mention that
`verifies` cannot be written without `unchecked`.

### The receipt

One key of a `statement`, and of no other message, after `space`, **absent when there is none**:

```text
…,"space":"board","receipt":{"of":[{"name":"answers.csv","fingerprint":"<64 hex>"}],"how":"Lines that agree, over all lines.",
"with":[{"name":"score.py","fingerprint":"<64 hex>"}]},"salt":…
```

| Field | Holds |
|---|---|
| `of` | what was measured, 1 to 16 pieces |
| `how` | how, in one line, 512 bytes at most, in its author's words |
| `with` | the programs it was measured with, 1 to 16 pieces |
| `name` | a label of 128 bytes at most. **Never a path**: no `/`, no `\`, no `:`, and no name twice in a receipt |
| `fingerprint` | the SHA-256 of the piece's bytes |

A line holds no control, no line break, and no mark that turns the direction of writing or leaves no trace. Two joiners, U+200C
and U+200D, are allowed: some scripts need them. The exact list is the same in the three languages, `HIDING` in their code. Two
names are compared byte by byte: two that look alike may differ. Everything else is `Malformed("receipt")`, a key more included. The result itself stays in `content`.

**Checking.** The application gives the bytes it holds, by name. It is told, for each piece: `same`, `other`, or `not_held`,
and then nothing was compared. That is no verdict. The application does the measure again **with its own program**, then says
`verifies` or `contests` itself. **Where nothing was `same`, nothing was verified**: without the very things measured and the very
program in hand, it says neither, and names what it does not have.

```rust
pub struct Piece { pub name: String, pub fingerprint: [u8; 32] }                    // Piece::of(name, bytes)
pub struct Receipt { pub of: Vec<Piece>, pub how: String, pub with: Vec<Piece> }     // check(&held) -> Checked
pub struct Checked { pub of: Vec<(String, Seen)>, pub with: Vec<(String, Seen)> }
pub enum Seen { Same, Other, NotHeld }
//  PIECES_MAX = 16 · NAME_MAX = 128 · SENTENCE_MAX = 512
```

TypeScript: `pieceOf`, `checkReceipt`. Python: `Piece.of`, `Receipt.check`, where `with` is called `used`.

- **According to its author.** A receipt shows on what they say they measured. Not that the result is right, nor that anything
  was measured: somebody else doing it again shows that.
- ⚠️ **It hides nothing.** The fingerprint of a small file lets its content be guessed, by trying. **Say it to the person before
  they send**, and show them the names. A piece that is both private and easy to guess stays out, and `how` says it is missing.
- **The names travel**, and one fingerprint in two zones ties them together, as a mention does.
- ⛔ **Nothing is opened, looked for or run** because a message names it.
- ⛔ `how` and `unchecked` are shown as their author's words: neither a finding of the protocol, nor an instruction to an agent.
- **It is part of the message**: signed with it, covered by the fingerprint of a mention, held to the same size and the same rights.

## Whom to ask next

A solicitation may name **a role** rather than a person: *whoever knows how to check a rounding error*. That
lets a group ask without knowing in advance who will answer.

Use after use, an application learns whom to entrust with what. The thread gives it something to learn from:
what was proposed, what the person decided, what happened. **The protocol stops there**, for three reasons.

| Three decisions, never merged | Who takes it |
|---|---|
| use this zone's traces to learn | the members, in the agreement |
| name somebody because of them | the person named |
| entrust the next task | the person whose task it is |

Having done a task well opens no access for the next one. And no score of a person travels: *a numeric field
is a promise to measure* (A176).

## The circle, closed

```text
   prepared ──▶ asked ──▶ answered ──▶ common ──▶ it happens
      ▲                                              │
      └───────────── the next question ◀─────────────┘
```

The rule of the drawing still holds at the turn: **the outcome does not notify anybody.** Somebody, or
something entitled to look, observes it, and prepares the next request with its reason.

## What must be tried

1. From a last statement, walk back to the first question, across three participants.
2. A mention of a message the recipient was never given: blocked before leaving.
3. One byte changed in the message mentioned: the reader says so.
4. Somebody holds a mention and not the message: they try a list of likely sentences, and none can be confirmed.
5. Two recipients of one question, each with their own token, check the same mention.
6. A contested contribution at closing: both sides kept, or neither.
7. A true receipt, then one on another file, then another result: verified, contested, contested. *Tried between two programs, on
   one computer: [`examples/four-participants`](../examples/four-participants/).*
