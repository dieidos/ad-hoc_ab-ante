# 18 — Hosting

> **State.** The rules are **promised** 🤝: they detail D17 to D24 of [`05`](05-conformity.md) and chapters
> [`12`](12-http-binding.md) and [`13`](13-held-read.md). A module holds eleven of them for whoever hosts, in Python, in TypeScript
> and in Rust (A222), and the reference host shows eight: each has its trial. **H4 is held by the module and stays a proposal for the others.**

Chapter 12 says what crosses the door. This one says what stands behind it. Almost every fault found in the
first two applications was there: **the messages were right, and the bookkeeping around them was not.**

Anybody may host, so these rules are for a phone as much as for a server.

---

## What a host keeps

| | Until |
|---|---|
| **invitations**: a fingerprint of the key, seats taken and left, deadline | the zone closes |
| **attachments**: a fingerprint of the ticket, the secret, the invitation it came from, its spaces, its end | it detaches or lapses |
| **queues**: what waits, per ticket and per half, each message with its cursor | it is acknowledged, or the announced window passes |
| **open questions**: the solicitation, its single-use token, its state | it is answered or lapses |
| **what was seen**: fingerprints of identifiers, never the identifiers (A210) | the scope they guard ends |

**If this state is lost, the tickets die with it.** A host that restarts empty and accepts its old tickets no
longer knows what it has already seen.

## The rules

### Seats

| # | Rule | The fault it closes |
|---|---|---|
| **H1** | **A seat is taken before any waiting.** Checking and marking are one gesture, with nothing awaited between the two | four answers sent together took four seats with one ticket |
| **H2** | **A seat comes back** when its holder detaches or lapses, once | a room showed full with nobody in it |
| **H3** | **Wrong codes are counted per source**, with a slower global limit that never shuts out the others | five wrong codes locked everybody out for a minute |
| **H4** | **A seat nobody has used is freed early.** An attachment that never made a signed call within a short, declared time lapses | a page reloaded before entering blocked its own guest for five minutes |

### Queues

| # | Rule | The fault it closes |
|---|---|---|
| **H5** | **Reading does not erase.** A message leaves the queue when the receiver comes back with a cursor past it, or when the announced window ends. **A host never queues a message its receiver must refuse**, one beyond `MESSAGE_MAX` for instance: it refuses it to whoever writes it | an answer lost on the way took its messages with it, without a word; and one refused message, served again each time, blocked all the others |
| **H6** | **A new stream picks up what the old one had not delivered** | a question vanished when one stream replaced another |
| **H7** | **A space covers itself and its own levels, never its look-alikes.** `board.wall` covers `board.wall:d-1`, not `board.wallpaper` | a narrow subscription received its neighbours |

### Replies

| # | Rule | The fault it closes |
|---|---|---|
| **H8** | **Record, then burn the token**, in one transaction. A failed write leaves the token usable | the token was spent, the reply was not kept, and the retry was refused |
| **H9** | **The same reply again gets the same answer.** It is recognised by its own `id`, not by `webhook-id`, **within its seat**: leaving and coming back changes the ticket, not the person. Same `id`, other bytes: refused | a reply lost on the way could never be sent again |
| **H10** | **`cancel` decides nothing** (A14). The question stays open, the token stays good, the ticket lives | cancelling threw the guest out |
| **H11** | **Provenance is kept to the end.** What a tool sent is never filed as written by hand | a tool's answer was recorded as a person's |

### Rights

| # | Rule | The fault it closes |
|---|---|---|
| **H12** | **A call that changes a secret is accepted once.** Its `webhook-id` is remembered for at least twice the tolerance | a captured rotation, replayed, gave out the new secret |
| **H13** | **What cannot be checked is refused.** If the record of withdrawals does not answer, reading stops | a withdrawn person's data went on flowing while a service was down |
| **H14** | **Rights are read when the message leaves**, not when it was queued | — a rule of [`15`](15-agreement.md), kept here so that nobody optimises it away |
| **H15** | **One guard for addresses**, used by every road out, at every hop | a second, weaker guard was waiting in another module |

H12 says twice the tolerance because a signature is good before and after its own time.

Two more for the application 🤝, learnt behind a product's door (A223):

| # | Rule | The fault it closes |
|---|---|---|
| **D31** | **A refusal is never shown as a silence, nor a silence as a refusal.** The application shows three things apart: nothing there, not open to you, no answer. A stranger still learns only `Refused` | a host refused an invitation, and the screen said that it did not answer |
| **D32** | **A long work reads its rights again before each write**, and says it when they end on the way | a right ended in the middle of a work that went on writing |

## The order, when a reply arrives

```text
 1  read the attachment header, find the ticket           unknown → one refusal, nothing said
 2  verify the signature and the time, on the raw bytes
 3  read the body strictly
 4  the reply's id already seen in this seat?             same bytes → the same answer as before
                                                          other bytes → refused
 5  find the question; compare the token in constant time. It belongs to the question, not to the ticket
    that received it
 6  the ticket, the question and the right still hold?
 7  check the value and the codes against the question
 8  together: record the reply, remember its id, keep the answer; and, for accept or decline only,
    close the question and burn its token
 9  answer
```

**Nothing is awaited between the checks of 4 to 6 and the end of 8**, or they are made again inside the
transaction. That is where H1, H8 and H9 are won or lost.

## The other side of the door

| | |
|---|---|
| **a failed read is not the end** | try again, with a pause. End only on a refusal by name, or when the person leaves |
| **move the cursor after applying**, not on receipt | otherwise a crash between the two loses the message |
| **send again with the same `id`** | a new `webhook-id` and a new time, and the same message inside |
| **keep attempts and the person's gesture apart** | five sendings of one yes are one yes |

## Where the reference host stands

[`examples/reference-server/meeting_host.py`](../examples/reference-server/meeting_host.py) shows a meeting on one machine, in
memory. It is an example of these rules, and **not** a host to put on a network.

| | |
|---|---|
| Holds, with a trial each | H1 · H2 · H5 · H6 · H8 with H9 · H10 · H11 · fingerprints kept instead of keys, tickets and identifiers (A210) · a lapsed cursor said by its name, to a caller already verified · `SESSION_FULL`, to whoever shows a genuine key · what one seat may make it keep is bounded · its deadline erases by itself · a held read that ends with its ticket |
| Chooses | the question belongs to **the seat**: leaving and coming back neither asks it twice nor lets anybody answer it twice. At the deadline every key is erased, so an old invitation is refused like any stranger, without `INVITATION_ENDED` |
| Not concerned | H3, no code short enough to guess · H4, proposed · H7, a single space · H12, no rotation · H13, no record of withdrawals · H14, one fixed right · H15, it calls nobody |
| Would lack, on a network | everything a stop loses, TLS, limits per source, a cap on held reads |

Its trials are in `packages/http/python/tests/test_reference_host.py`.

## The module

It does this work for an application, in three languages, by the same rules and the same names:

| | The host | Its store in one file |
|---|---|---|
| Python | [`ad_hoc_ab_ante_host`](../packages/host/python/ad_hoc_ab_ante_host/__init__.py) | in it, `SqliteStore` |
| TypeScript | [`index.ts`](../packages/host/node/src/index.ts) | [`sqlite.ts`](../packages/host/node/src/sqlite.ts), with Node 22.13 or newer |
| Rust | [`ad-hoc-ab-ante-host`](../crates/ad-hoc-ab-ante-host/) | [`ad-hoc-ab-ante-host-sqlite`](../crates/ad-hoc-ab-ante-host-sqlite/) |

It knows no web framework: it takes the path, the headers and the raw body of a `POST`, and gives a status and a body. In
Python:

```python
host = Host(store, name="room", record=record, allowed=allowed)
key, participant = host.invite(["review"], until=deadline)      # shown once; one participant, or many=True
host.address(participant, solicitation)                         # waits for them, attached or not
host.publish(statement)                                         # to every invitation that covers its space
status, body = host.handle(path, headers, raw)                  # the door
status, pieces = host.hold(headers, raw)                        # a held read
host.sweep()                                                    # now and then: erases what has ended
```

The names are the same in TypeScript, where `handle` and `hold` are awaited. In Rust the application is one type that implements
`Application`, the rest is given in `Settings` (`keep_s`, `unused_s`, `observations`, a clock), `hold` gives a `Held` to go through, and a
gesture of the application is refused by a `HostRefusal`:

```rust
let store = SqliteStore::open_file("room.db", Duration::from_secs(10))?; // or MemoryStore::new()
let host = Host::new(store, application, "room", Settings::default());
let Invited { key, participant } = host.invite(&["review"], deadline, 1, false)?; // seats, and whether each is somebody else
let (status, body) = host.handle(path, &headers, raw);
```

`revoke` ends an invitation, everything it attached, and what waited.

| It asks the application | |
|---|---|
| `record(participant, message, question)` | keep a reply, an ask or an observation, inside the transaction. If it raises, nothing is kept and the token stays good. **It recognises a message by its `id`**: a process stopped between it and the end of the transaction gets the same one again |
| `allowed(participant, message)` | may this still pass, now? Asked when a message leaves and when one comes in. If it raises, nothing passes |
| a store | `open()` is a transaction that keeps everything or nothing, with `get`, `put`, `drop` (`erase` in Rust) and `all`; one that cannot answer raises `OSError`, or gives `Unavailable` in the two others. Two are given: `MemoryStore`, which keeps nothing across a stop, and `SqliteStore`, one file, with which the tickets survive |

| | |
|---|---|
| Holds, with a trial each on both stores | H1 · H2 · H4, after 60 seconds · H5 to H11 · H12, for every signed call · H13 · H14 · the order above |
| Chooses | what was asked and answered belongs to **the participant**, whatever ticket they use. A question stays in the queue, read or not, until it is answered or lapses. A cursor serves its own ticket only. When its store or the application does not answer, it says 503, `UNAVAILABLE` |
| Leaves to others | H3 and a cap per address, which take the network's view; its keys are 24 random bytes, with no short form · H15, since it calls nobody: no `push` · TLS · changing an attachment's secret, which the door has no path for |

- **A host opens its own file, and none that came from elsewhere**: a crafted one has made some versions of SQLite give back
  what was left in memory. The Rust store compiles a corrected one; Node and Python use the one they came with.
- **Whoever reads the store can speak for every participant, and read what waits.** The attachments' secrets and the messages
  are in it as they are. Let its owner alone read it, and keep it out of backups and synchronised folders. It is not
  encrypted: the key would lie beside it. What is erased is overwritten
  in the file, not in copies of the disk, nor in the temporary journal SQLite writes beside it.
- **`allowed` and `record` are asked inside the transaction**: a slow one holds everybody up. Let them read and write near by.
  In TypeScript they answer at once: a promise is refused as no answer, since a transaction that waits lets others in.
- **From inside `allowed` or `record`, the host refuses to be called**: do not revoke from there. One exception, `publish` and
  `address` from `record`: the Python and TypeScript hosts are called as usual. In Rust `record` receives a `Room` for
  it.
- In Rust every call blocks its thread, a held read above all: an asynchronous server gives each one a thread that may wait.
- **The three write the same file.** What one kept, another goes on with, once the first has stopped. So nothing is kept that
  one of them could not read: `until` and `seats` are whole numbers, 2^53 - 1 at most; half a character is refused, in a space
  as in what `record` gives back, and so is an answer nested beyond 32 levels.
- **No call stops a host.** A fault nobody foresaw is refused like any stranger, and nothing is kept. In TypeScript `onerror`
  is told of it.
- **One process.** A held read hears what its own process receives, not what another writes in the same file.
- A body longer than a message is refused before it is read. What stands in front refuses it sooner, before receiving it all.
- The answers remembered for H9 are the last 256 of a participant, for the announced window. An older reply finds its
  question closed; an older ask or observation reaches `record` again, which knows its `id`.

Its trials bear the same names in `packages/host/python/tests/test_host.py`, `packages/host/node/test/host.test.ts` and
`crates/ad-hoc-ab-ante-host/tests/rules/mod.rs`. In `packages/host/node/test/two-languages.test.ts` a participant in TypeScript speaks to
the three hosts, each one killed twice, then to one file that the three take over from one another; one in Rust speaks to each, killed once. It names no product, and no
product uses it yet.
