# 16 — Leaving, closing, and what remains

> **State.** Detaching, its effect on tickets, and the trial of a purge are **held**, on one machine. Agreeing
> on the end and carrying a withdrawal are judged by `ad-hoc-ab-ante-zone` (A222). A withdrawal
> crossed once between a real phone and a real tablet, by hand, on one Wi-Fi ([`11`](11-rhizome.md)).

A meeting that cannot end well is not entered freely. This chapter says what stops, what stays, and what the
protocol cannot do.

---

## Four events, never mistaken for each other

| Event | What goes on | What needs a new yes |
|---|---|---|
| **a cut** | the member resumes from its cursor, if its right still holds. A lost stretch is said | any wider right |
| **a member leaves** | the others' links | its return, and whatever acted in its name |
| **the zone closes** | what the agreement chose to keep, and nothing else | any new exchange |
| **a new zone** | a permitted mention of the old one | everything: members, scope, keys |

⛔ **A failed read is not a departure.** An application that ends the session because the network blinked turns
the first event into the second.

## Leaving

1. The member detaches. Its ticket dies, and its seat is free again.
2. Its programs stop acting for it in this zone.
3. What was waiting for it, and what was waiting from it, does not leave.
4. The others learn that it left. The reason is its own business.
5. The agreement says whether the zone goes on without that role.

Leaving one zone changes nothing elsewhere.

**Before the yes, say what leaving will not erase** 🤝, and how many things it will (A223). The yes to an erasure
covers the list that was shown: if the list has changed since, nothing is erased and it is shown again. The departure itself never waits for that.

**It cannot be refused.** If the host does not answer, the member stops renewing ([`15`](15-agreement.md)),
and its right ends anyway.

## Closing

A zone closes when the agreed event happens, when somebody entitled to close it does, or at the safety
deadline. The interface then asks one question:

> **What do we want to be able to pick up tomorrow, who may do so, and for what use?**

*Nothing* is an answer, and it is offered first.

- Every ticket, invitation and renewal of the zone dies **together**, whatever is kept.
- The board is cut down to what `keeps` allows. What the members agree to keep beyond it is a new revision,
  signed before the closing.
- Drafts that never crossed stay with their authors. They were never the zone's.
- **Being recognised later is decided now**, before the keys are erased ([`14`](14-meeting.md)).
- Whoever keeps something keeps with it the terms under which it was kept, and until when.

**Three separate decisions**, never one box to tick: keep a result, use it to learn, name somebody in it.

⚠️ Closing must not erase a dispute. If a member contests a contribution, both versions follow the same rule:
both stay, or both go.

## Coming back

Next month's comparison is **a new zone**: a new identifier, new keys, new tickets. It may mention the old one
if the old agreement allows it. An old ticket fails, and the host says no more than "refused".

An old invitation answers `INVITATION_ENDED` where the key it holds is still known, and "refused" once it is erased.
One that would work in both the old and the new zone is a fault of the host.

## Taking one's place again after a reload

**By default no key is kept**: a page loaded anew has lost its place, and comes back by a new invitation. A guest may ask otherwise
(A225). **A host may too, once its door is closed** (A226), in a zone of two places, in the first terms and in those in force, with both
present. Any other host has a door to keep, and a door opens once ([`14`](14-meeting.md)): its reload ends its meetings.

- The door is never kept. A hand taken again never opens one: the fingerprint of an invitation is stored **before it is shown**.
- **The side and the other member are read in what was signed**, never in what the application kept beside.
- A host's day is counted from the opening of its door.

**The person's choice** 🤝: off at first, with the time written beside it, and never offered as fit for a shared device.

| | |
|---|---|
| **what is kept** | all or nothing: both keys, the last number used, the terms accepted, the zone as judged, the envelopes opened; and beside, by the application, the signed texts that did not leave yet, the questions that wait, the reply tokens used, its own numbers. **Never the yes given to one sending** |
| **how** | one text, sealed by the module under XChaCha20-Poly1305. The zone, the key, the end and the count are bound to it. The sealing key is derived anew each time, from a key the page cannot read out (WebCrypto, HMAC-SHA-256) and a new salt |
| **how long** | the first of the zone's deadline, the member's own `until`, and **24 hours from its yes**. Storing again moves nothing |
| **when** | **the storing has ended before anything leaves**, and before what was opened is used. A storing that fails: nothing leaves |
| **who** | one tab at a time, under an exclusive lock. A page that wakes takes the lock and **reads again before it stores**. The count held is compared inside the transaction that writes: a page that did not read the last state cannot write over it |
| **erasing** | the key and the text at once: on leaving, at the end, at the deadline, on any refusal but an older count, which may be a new yes from another tab, or when the person changes their mind. A departure does not wait for it. **Nothing erases by itself**: a page erases what is over as soon as it opens, and if none opens, it stays on the disk |

No lock, no WebCrypto, or a page served in plain HTTP: the choice is not offered.

**Coming back is proven.** A place's number, or an old ticket, is not enough.

1. The host draws 32 new bytes, for 120 seconds at most, and for **one connection**.
2. The member signs, under the label `ad-hoc-ab-ante return v1`, the zone, the host's key, its own, those bytes, that end, and the
   fingerprint of the connection **as its own device has it**. A fingerprint that comes with the question proves nothing: whoever
   stands in between would show the question to the true member, and take the place with its answer.
3. The host verifies with the fingerprint **it** sees, and that the seat is present. Then, in this order: it cuts the former
   connection, whose ticket dies; it hands over the gestures missed; and only then content.

**The fingerprint of a connection** is SHA-256 of `ad-hoc-ab-ante connection v1`, a line feed, and the ticket drawn for that connection
(`connection_of`). A page does not see its own TLS connection, but it knows the ticket it uses. The relay draws it, 128 random bits at
least, and shows the host the fingerprint, never the ticket.

A question serves once, and **a return that fails cuts nothing**, the question included. Each connection has its own question, one at a
time: a stranger that asks to come back does not undo the question of the true member. Eight live at once; the relay limits who asks.

⚠️ **A dishonest relay** can still give one ticket to two connections, have the true member answer, and seat the other; or seat nobody. It can hold back, delay and count. It cannot read,
nor sign, nor write in the member's name.

⚠️ **What it does not protect from.** A script in the page can open everything, and the derived key is in the page for an instant that
nobody can promise is over. Whoever takes the device while the place is kept takes the place, and can open the old envelopes. A
whole store put back as it was is not seen on the device: it may have forgotten that the other left, and opens old envelopes again;
its next signature repeats a number, and stops the key. **So whoever comes back reads what the relay holds before it sends anything.**
Where a message starts a function, that is not enough: such a use is reviewed as such. If the room is gone, the place is erased, and it is said.

```rust
pub struct Kept;     // hand · exchange_secret · zone · heard · entered · count · beside — sealed · opened
pub struct ToKeep;   // the same, borrowed, before it is sealed
pub struct Return;   // challenge · until · connection
// connection_of(ticket) · Hand::come_back(zone, asked, now) · Zone::came_back(answer, asked, now)
```

`KEPT_SPEC` · `KEPT_FOR` 86,400 s · `BESIDE_MAX` 1 MiB · `RETURN_MAX` 120 s. In the browser module: `Member::keep`, `Resumed` (`member` · `view` ·
`beside` · `count`, the first two once), `Member::come_back`,
`connection_of`,
and `ask_return` · `came_back` on the host's side. The page's half is written once, in `examples/keep-a-place`.

## Beginning again after the end

**A meeting that is over never opens again** (A227). One makes another: another zone, other keys, other terms, a new yes, and the six digits
compared again. Nothing of the former one serves: no right, no key, no ticket.

The new terms may **cite** the former ones, `cites`, if those said `again` ([`15`](15-agreement.md)). Either side may do it.

⚠️ **It proves nothing about who invites.** Whoever saw the former agreement, or the invitation that carried it, can cite it with keys of
their own. A screen never says that somebody is back: it says which agreement is cited, that it proves nobody, and to compare the digits.
A device that did not keep that agreement says that it does not know it.

Citing takes the text of the former agreement, kept only if the person asked, and no key. The person is told beforehand that whoever holds that
text can tell that the two meetings go together. That the keys differ is promised of the host's alone.

`Agreement::is_cited_by(next)`; `agreement_cites(next, former)` in the browser module.

## Forgetting

| | |
|---|---|
| **on one's own device** | erased by whoever stores, and **tried with three controls**: the target goes, an unrelated key stays, a neighbouring key stays (C14 of [`05`](05-conformity.md)) |
| **at the host** | asked for. The host answers which keys it purged, and when |
| **at a member who read it** | asked for. **Nothing can force it, and nothing can prove it** |

An answer that says "erased" is a statement, signed by whoever makes it. The interface shows it as such, never
as a certainty. What the agreement settled about keeping is therefore settled **before** entering.

A purge also covers what points at the content: queues, seen identifiers, cursors, backups. If a backup keeps
it longer, the time is said.

## When the network is split

A host may not know that somebody left. A member may not know that the zone closed.

- Whoever cannot check a right does not send.
- Whoever learns late applies it at once, and does not deliver what it was holding.
- Nobody replays what waited during the cut without checking it against the revision in force.
- When the two sides meet again, **a departure is final for its key**: no renewal of that key revives it, whichever
  arrives first. Coming back takes a new acceptance.

## What must be tried

1. Close one zone while another, with the same members, is in the middle of a delivery. The second one loses
   nothing.
2. Withdraw a link with a message waiting. Cut the network, bring it back. The message never leaves.
3. Keep "nothing". Search the host's storage, queues and logs for one known sentence.
4. Come back with last month's ticket and last month's invitation. Both fail, and learn nothing of the new zone.
5. The host disappears without closing. Every right lapses by itself, within the announced time.
6. Cut a page that keeps its place between signing, storing and sending. Loaded anew, it sends the same bytes, and never a second text
   under one number. Open two tabs; change the text; let its time pass; show the answer on another connection.
