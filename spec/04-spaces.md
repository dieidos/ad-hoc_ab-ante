# 04 — The spaces

> **State: held** for the grammar and the three reserved spaces. Naming spaces inside a zone is **proposed**
> ([`15`](15-agreement.md)).

A space says **where a contribution is filed**. It is the protocol's only notion of extent: it files, it
sequences, it is what one subscribes to. It never says to whom: that is the audience.

---

## The grammar

```text
<product>.<genre>[:<qualifier>[:<qualifier>…]]
```

- lower case, `[a-z0-9-]`, a dot after the product, colons between levels;
- no level is empty. What the levels mean belongs to whoever writes them (A66);
- names are in English: a space is a string others write into their code (A90).

**Every unknown space is filed, never rejected.** `Space::parse` does not fail.

> A grammar that refuses what it does not know turns a convention into a lock, and the first newcomer breaks.

**A space covers itself and its own levels**, not its look-alikes: `board.wall` covers `board.wall:d-1` and
never `board.wallpaper` ([`18`](18-hosting.md), H7).

## Who names the places

**Two strangers cannot register a name in a file kept here**, and they must not have to: that file would be a
centre.

| Where | Who names |
|---|---|
| **inside a zone** | the members, in their agreement. `review` or `board.wall:d-12` means what they said, and only there |
| **on a board shared by several products** | the prefix table below, so that two products do not collide |
| **for the protocol itself** | `ab-ante.`, reserved |

The same space in two zones is **two places**. Nothing goes from one to the other because the names match.

⚠️ **A name of space can say too much.** It travels in clear, even beside a sealed content, and logs keep it.
No person's name, no client's name: an opaque identifier.

## The prefixes

| Prefix | Declared genres |
|---|---|
| `ab-ante.` | **reserved for the protocol**: `rule:reinforced` · `rule:pending` · `rule:pruned` |
| `board.` | `intention` · `joint` · `wall` · `effect` · `lab` · `solicitation` · `chain` · `membership` |
| `bpm.` | **frozen**: `vision` · `proposition` · `arbitrage` · `raccord` · `enseignement` |
| `lms.` | **frozen**: `holds` · `flows` · `lives` · `rehearsal` · `instruction` · `anticipation` · `support` · `imprint` |
| `studio.` | reserved, no genre declared |
| `hlux.` | `project` · `views` · `facility` |
| `dieidos.` | `poche` · `baggage` |

- A prefix names a kind of product, never an organisation or a client.
- **Frozen is not withdrawn** (A189): old boards still carry these names, so nobody else takes them.
- A product whose collective is a board writes in `board.*` (A194). Its own prefix keeps what never crosses.
- Adding a line is the owner's decision ([`06`](06-amendments.md)). It is asked for before the first writing.

### `board.` and its levels

| Space | What one finds there |
|---|---|
| `board.intention:<topic>:<id>:<key>` | **one sentence per key**: the statement, the trigger, the source, the recipient, the deadline |
| `board.joint:<topic-a>:<topic-b>` | what two intentions have in common |
| `board.wall:<topic>` | what crossed a second consent |
| `board.effect:<topic>:<id>` | what happened, set against what was announced |
| `board.lab:<topic>` · `board.solicitation:<topic>` · `board.chain:<topic>` | findings · a request and its deadline · the head of a journal's chain |
| `board.membership:<topic>` | a member arriving or leaving, a consent given or withdrawn |

One sentence per key, rather than an object in a sentence: *a structure one puts inside a sentence has not
crossed the grammar, it has hidden from it.*

⛳ `board.chain` is where the head of a chain can be kept elsewhere, which [`02`](02-core.md) needs in order to
say *intact*.

## The protocol's spaces

| Space | Content |
|---|---|
| `ab-ante.rule:reinforced` · `:pending` · `:pruned` | the rule, in clear. The space carries its status, and nothing says what established it |

| | |
|---|---|
| 🔒 the road offered has no place for what established the status | `StatusEmission::new` does not take it |
| 🔒 no second road to `ab-ante.rule:*` | the field is private |
| 🔒 an ordinary entry does not go there | `project` refuses, naming the road that remains |
| 🤝 no payload assembled by hand aims there | the application's promise (D13) |

The protocol reserves these spaces and does not write in them. One emitter exists, at a consumer. A reader that
finds nothing reads `NoEmitter`, *nobody emits*, which is not *pending* (A75).

## Rank and purge

- **Rank follows the space** (A29): one journal per space, and no order between two of them.
- **Purge does not** (A44): its key is opaque and chosen by the application. It may be a space, a client, a
  participant or a zone.
