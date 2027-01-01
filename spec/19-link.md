# 19 — The link

> **State: held.** Node, Python and Rust each replay [`link-vectors.txt`](../conformity/link-vectors.txt) in their own process, and each pair of them
> meets, calls, goes on after a cut and leaves, on one computer. Nobody outside this house has written one yet.

What two programs say to each other once they have met, and what each must do with it. A program that follows this chapter, with
[`14`](14-meeting.md) for the meeting and [`15`](15-agreement.md) for the agreement, understands the three packages `ad-hoc-ab-ante-link`.

---

## What it is made of

| Step | Written in |
|---|---|
| the invitation, the six digits, the seats | [`14`](14-meeting.md) |
| the text both sign | [`15`](15-agreement.md), in the one form below |
| the sealed letter that carries each message | [`14`](14-meeting.md) and [`10`](10-envelope.md) |
| the message inside: a `statement` | [`12`](12-http-binding.md) |
| **the content of that statement** | here |

## The agreement of a link

Two places, one each; topics; an end; what stays; nobody else. **The text is compared byte by byte**: these names in this order, no space, no line
break, and characters written as themselves, except what JSON must escape. Here it is, on several lines to be read:

```text
{"spec":"ad-hoc-ab-ante-zone/1","zone":ZONE,"revision":1,"follows":null,"purpose":PURPOSE,
 "host":{"key":KEY,"exchange":EXCHANGE,"role":"host","successor":null},
 "members":[{"role":"guest","places":1,"nature":NATURE,"needed":true},{"role":"host","places":1,"nature":NATURE,"needed":true}],
 "spaces":TOPICS,
 "passes":[{"from":"host","to":["guest"],"kind":"statement","spaces":OF_HOST,"codes":[],"mentions":[]},
           {"from":"guest","to":["host"],"kind":"statement","spaces":OF_GUEST,"codes":[],"mentions":[]}],
 "onward":[],"reads":"after","renewal":LASTS,"ends":{"deadline":ENDS,"event":null,"closed_by":"any"},
 "ends_without":["guest","host"],"keeps":KEEPS,"clear":"everything","again":true,"cites":FINGERPRINT}
```

| Value | |
|---|---|
| `ZONE` | 16 bytes drawn at random, in lowercase hexadecimal |
| `KEY`, `EXCHANGE` | the host's two public keys, in lowercase hexadecimal |
| `NATURE` | `"any"`, or `"person"` if a person is asked for on both sides: then whoever does not declare one is refused, `PersonNeeded` |
| `TOPICS` | all of them, at least one, each once, in the order of their UTF-8 bytes |
| `OF_HOST`, `OF_GUEST` | the topics on which each speaks, in the same order. On those that are in both lists, each may publish, call and answer. On a topic of one side only, that side publishes, and nobody calls. A side that speaks on none has no entry in `passes` |
| `KEEPS` | `[]`, or 8 lines at most: `{"what":TEXT,"by":"host","use":TEXT,"until":HOUR}`, where `by` may be `"guest"`, and `HOUR` is `null`, with no end date, or not before `ENDS` nor after the year 9999 |
| `LASTS`, `ENDS` | seconds; the hour it ends, in seconds since 1970: the hour of the invitation, plus `LASTS` |
| `again` | there only if the link is `reversible`, and then `true` |
| `cites` | there only if it cites an old agreement: its fingerprint ([`15`](15-agreement.md)) |

The invitation carries this text whole as `offer`:

```text
{"spec":"ad-hoc-ab-ante-meeting/1","host":"http://localhost/","offer":AGREEMENT,"offer_at":null,
 "bindings":["ad-hoc-ab-ante-http/1","ad-hoc-ab-ante-link/1"],"deadline":UNTIL,"key":SECRET}
```

`UNTIL` is 15 minutes later, or sooner if the host says so, from 60 seconds; or `ENDS` if it comes first. `SECRET` is 32 bytes drawn at random. Both texts are
compact JSON in UTF-8, in the order shown. `offer` is the agreement itself, an object and not a text. `SECRET` is written as 64 lowercase hexadecimal digits.

**Whoever reads an invitation writes the agreement and the invitation again from these values, and refuses any other text**, `OtherTerms`: what the person reads is
all there is. So does an `ENDS` more than `LASTS` and two minutes away, or an `UNTIL` more than 17 minutes away. Without `ad-hoc-ab-ante-link/1` in
`bindings`, the host numbers nothing, below: `OtherVersion`.

[`link-vectors.txt`](../conformity/link-vectors.txt) holds three whole invitations: the plain one, one that cites, and one with every option.

## The invitation as a short text

For a QR code, the same invitation in about a quarter of the letters: only what changes from one to another. **Whoever sees it has the whole invitation**, its
secret included. It is `ABANTE1:`, then these bytes in base32, `A` to `Z` and `2` to `7`, without `=`:

| Bytes | |
|---|---|
| 1 | `1`, the version |
| 1 | `1` if `again`, plus `2` if it cites, plus `4` if people are asked for |
| 16, 32, 32, 32 | `ZONE`, `KEY`, `EXCHANGE`, `SECRET` |
| 32 | `FINGERPRINT`, only if it cites |
| 6, 6, 4 | `UNTIL`, `ENDS`, `LASTS`, the greatest byte first |
| | `PURPOSE`, as a word: one byte for its length less one, then its UTF-8 bytes |
| | three lists of topics, those of both sides, of the host only, of the guest only: one byte for how many, then each as a word |
| | one byte for how many lines stay, then for each: `0` for the host or `1` for the guest, 6 bytes for its hour, `0` without one, `what` and `use` as words |
| | **the way**: one byte for its length, 200 at most, then its UTF-8 bytes. What the other program needs to reach this one. The link neither reads it nor signs it |

2,000 letters at most; beyond, `TooLong`, and the whole invitation still serves. **There is one way to write each**: whoever reads one writes it again, and refuses any
other text, `NotAnInvitation`. The way comes from a stranger: a program follows one that it already knows, never an address as it stands.

## One letter

What is sealed is a JSON object of one of three forms, and nothing else in it. All are filled up to the same size, signed, sealed, and good for 15 minutes:

| | |
|---|---|
| `{"no": 7, "heard": 5, "message": TEXT}` | **a letter**: its number, the last number read from the other side, and the text of a statement |
| `{"no": 8, "gesture": TEXT}` | **a goodbye**: its number, and the signed text of a departure |
| `{"back": 3, "heard": 5, "from": 1, "far": false, "ask": true}` | **a service word**: where this side is, below. Its own number is `back`, from 1 |

**Each side numbers what it seals**, from 1, one by one, the goodbye included, as each letter is given to the road for the first time. Letters are read in this order, each once:

| `no` | |
|---|---|
| the one after the last | read |
| further, in a letter | neither read nor counted: it comes again in its turn |
| further, in a goodbye | `Lost`, with `missing`, how many will never come: told first; then the goodbye is read |
| the last, or before it | left aside, with nothing told: it was read |
| absent, in a letter of the form without numbers | `OtherVersion`: the link ends, with a goodbye |
| anything else | `Malformed`, and the link goes on. A letter of the meeting is one, except the text that opened this side: left aside, with nothing told |

- The number counts as soon as the letter opens in its turn, even if what it says is then refused.
- **Read means read by the link, not handled by the program.** Only the answer to a `call` says that a function ran.
- `heard` says that all the letters up to this number were read. Smaller than one that came before, it says nothing. Greater than what was given, it is `Malformed`, and nothing is forgotten.
- The hour of a letter is judged before it is opened, and the latest hour seen counts: a clock set back gives nothing more to read.

In the statement, `session_id` is the zone, `author` is the sender's role, `space` is the topic, and `content` is an object, as text, in one of five forms:

| `content` | Says |
|---|---|
| `{"data": …}` | **published**: nothing comes back |
| `{"call": id, "data": …}` | **called**: one answer is awaited. `id` is 32 lowercase hexadecimal digits, drawn at random for each call |
| `{"reply": id, "data": …}` | **answered**, with what the function gave |
| `{"reply": id, "error": true}` | **answered**: it failed. Never why |
| `{"piece": [i, n], "text": …}` | **a piece** of one of the four others, too long for one letter: below |

- An absent `data` is `null`.
- **Between two forms, there is nothing**: `call` with `reply` or `error`, `error` without `reply`, `error` with `data`, an `error` that is not `true`, an `id` that is not one, all
  are refused, `Malformed`, before the data is looked at. A call so refused gets no answer. A name that is not in this table is left aside. A name written twice counts for the last.
- An answer goes by the topic of its call, once. One that nobody awaits, that comes twice, or on another topic is refused, `NotAsked`.
- A call to a topic with no function, or whose function answers nothing, gets `error`. So does one whose data is refused, below, or whose answer cannot leave.
- On a topic of one side only, a call is refused, `OneWay`, and gets no answer.
- Messages leave in the order they were said, and are read in that order, whatever the road does.
- Whatever is refused changes nothing else, and the link goes on.

## What data may cross

JSON, as the three languages all read it. What one of them would read otherwise is refused by the one that sends it, and by the one that receives it.
**Every whole number that crosses is exact.** A decimal is first read as the nearest 64-bit number, and the limit is looked at after that:
`9007199254740991.1` becomes `9007199254740991`, and crosses.

| Data | |
|---|---|
| a number that, once read, is beyond 9007199254740991 (2^53 - 1), either way | refused, `BadNumber`. **Write a long identifier as text** |
| what is not a number, or infinite | refused, `BadNumber`. In Rust, `json!` has already written `null` |
| a decimal | crosses as the nearest 64-bit number, the same in the three languages. For money, use whole cents, or text |
| `1` and `1.0` | the same number: a language may give back one for the other |
| half a character (a lone surrogate) | refused, `Malformed` |
| more than 100 levels, one inside the other | refused, `TooDeep` |
| the order of the names in an object | says nothing |

## How long a message may be

**2,048 bytes for all that one letter seals.** Each is filled up to that size, so that its length says nothing. A `content` that fits in one letter leaves in one.
**Longer, it leaves in pieces, 64 at most**, each in a letter of its own. Beyond, `TooLong`: nothing left, and the refusal carries `over`, the number of bytes too many.

The data is written as text three times, one inside the other, so a quote costs far more than a letter. The longest text of one repeated character, published by
a guest on a topic of five letters:

| Character | In one letter | In 64 pieces |
|---|---|---|
| `a` | 1,751 | 82,933 |
| `é` | 875 | 41,466 |
| `🌿` | 437 | 20,733 |
| a new line | 642 | 41,466 |
| `"` | 642 | 41,466 |

A longer topic takes as much from it; a call or an answer takes about 60 bytes more. **How many pieces leave, and when, can be seen by whoever carries them.**

A piece is `{"piece":[i,n],"text":TEXT}`, with `i` from 1 to `n`, and nothing else. `TEXT` is the next bytes of the whole `content`, in base64url without `=`.

- Every piece but the last is full: 3 bytes for each 4 letters left, once all the rest of the letter is counted, with `[64,64]` and the greatest number, 2^53 - 1, as `no` and as `heard`.
- The pieces of one message follow each other, and share nothing with another: each is a whole statement, judged alone. All are on the topic of the first.
- **The message is read once it is whole, never before.** If a piece will never come, the loss is told once, and the rest is left aside. If another message begins
  instead, it is `GivenUp`.
- There is one way to cut: a piece of another size, letters that no encoder writes, a whole that would fit in one letter, or a piece inside a piece are refused,
  `Malformed`.
- Whoever receives holds one unfinished message at a time, 84,000 bytes at most.

## Four delays, never mistaken for each other

| Delay | Lasts | Then |
|---|---|---|
| **the invitation** | until its own `deadline` | it no longer opens anything: `connecting` becomes `closed`, at that hour on both sides |
| **the link** | until the hour both signed | `closed`, on each side alone, and whoever waits is told `Closed` |
| **a letter** | 15 minutes, from when it was said, before the link opened too | not given to the road yet, it never leaves, `NotSent`; on the road, the other side refuses it, `TooOld` |
| **the wait for an answer** | as the caller says | `NotSent` or `Timeout`, below |

The wait is said in each language's own way:

| | Node | Python | Rust |
|---|---|---|---|
| a call gives | a `Promise` | a `Future` | an `Answer` |
| how long | `call(…, { timeout })`, in milliseconds | `.result(seconds)` | `.wait(duration)` |
| counted from | the call | `.result` | `.wait` |
| unless said | 30 seconds | as long as the link | always said; awaited, as long as the link |
| given up otherwise | | `.cancel()` | dropped |

## When a message has left

**A message belongs to who said it until it is given to the road.** It goes through four moments, and only the first two can be undone:

| Moment | Given up, or `close` |
|---|---|
| 1. it waits for the link to open | it never leaves |
| 2. it waits for the road, busy with another text, or for the other side to read the 12 before it | it never leaves |
| 3. it was given to the road, sealed and numbered: the link calls `send` with it at once, and again if it must | nothing calls it back, but `close` stops giving it again |
| 4. the other side received it | nothing calls it back |

When two things happen at once:

| At once | Then |
|---|---|
| the time of a call ends, and its turn to leave comes | the time wins, even if the program was too busy to see it: `NotSent`. Between two of its pieces too: the next ones do not leave, and the function cannot run |
| an answer comes, and the time ends | the answer, if it was read before the time. Otherwise `Timeout`, even if the program was too busy to see it, and the answer is refused, `NotAsked` |
| a call is cancelled, and the link opens | it is taken back first: it never leaves |
| `close`, and the road is busy | what waits is thrown away, and the goodbye leaves next |
| `close` during the meeting | the letters of the meeting that still wait are thrown away too, a yes included. Nobody is told goodbye: the other side stays `connecting` until the hour of the invitation |
| the guest leaves, and their yes had left | the host may open, alone: a guest who is not in yet cannot sign a goodbye. The host stays `open` until the hour agreed, and only a `call` tells it that nobody is there |
| a thread leaves, or gives a call up, while another is giving a text to the road | that one text is given, and no other: its `send` may even begin just after `close` returned. No program can look and act in the same instant |
| the hour both signed comes, and the road is busy | what waits is thrown away, even if the program was too busy to see the hour |
| both sides leave | each is told once that it is closed |
| the link ends while a function runs for the other side | it runs to its end, and its answer does not leave |

## What became of a call

| The caller learns | The function on the other side |
|---|---|
| an answer | ran |
| `Failed` | ran and failed, or was not open. Nothing says which |
| `NotSent` | **did not run, and never will**: the wait ended before the call was given to the road |
| `Timeout` | **nobody knows.** The call was given to the road; no answer came in time. It may have run, or may still |
| `Closed` | nobody knows either, unless the link never opened |

**`Timeout` does not mean that nothing was done, and it cancels nothing.** Before asking again for something that must happen once, give it an
identifier of your own and let the function recognise it.

## Before it opens, and while it does

- What is published or called while `connecting` waits, 1,000 letters at most; then `Full`. A long message counts for each of its pieces, and enters whole or not at all. `close` throws it away.
- Once open, no more than 1,000 letters wait behind a road, or another side, slower than what is said; then `Full` too. The goodbye always finds room.
- At the opening, what waited leaves first, in order. What is said meanwhile comes after.
- **The state changes before anything leaves.** A road may deliver at once, inside `send`, and call `receive` before `send` returns: the message is
  taken like any other. It may reach your function before `onopen`.
- `connect` may call `send` before it returns: a road inside one program keeps that first text until both sides exist.

## When the road is cut, and comes back

A phone changes network, a page sleeps, a relay starts again: what was on its way is lost, and neither side knows what the other has. **The road says that it carries again, by `back()`**,
and the link gives again what the other side may not have: **the same bytes**, never sealed anew. `back` is not one of the twelve words: it is for who writes the road.

**What a side keeps.** Each letter, sealed, until the other side says that it read it; 15 minutes at most, in memory only, and nothing once the link ends. **12 letters at most are so
unread**; the next ones wait where they can still be given up. A letter that became too old, or that the road refused, is not given again.

| In a service word | Says |
|---|---|
| `heard` | all up to this number is read here |
| `from` | nothing before this number will be given again. What is missing before it is `Lost`, with `missing`, told once; a long message that was coming is given up with it |
| `far` | a letter further than the next one came |
| `ask` | say where you are |

One whose `back` was already seen is left aside. One of another form is `Malformed`.

**What is given again**: every letter that is not read, in order, when this road calls `back()`, or when the other side says `far` or `ask`. Without `back()`, never the same letter twice
in less than 5 seconds: then it leaves once they have passed. A plain `heard` makes nothing leave again. **While a letter is to be given again, no new one leaves**: come too early, it would
have to be given again too, and so would the next ones, without end.

| A service word leaves when | `ask` |
|---|---|
| this road calls `back()` | yes |
| something is not read, for 5 seconds, then 10, 20, 40, and each 60 | yes |
| 6 letters were read, or 2 seconds passed since the last one, with nothing else to say: any letter that leaves says as much by its `heard` | no |
| a letter already read came | no |
| a letter further than the next one came, with `far` | no |
| the other side says a `heard` that stops before `from` | no |
| the other side says `ask`, and nothing else leaves | no |

- **One a second at most. What must wait waits, and is not lost.** One alone does not wait: the word that 6 letters called, all new and read in their turn since this side last said `heard`.
- An answer never calls for another. Nothing to say, and nothing unread: nothing leaves, for as long as it lasts.

**While the meeting lasts**, each side keeps the last letter it gave, and `back()` gives it again. The same letter, whole, gets the same answer, once a second at most: the welcome for the very
arrival it answered; the values to compare; the yes; and the letter that opens the guest, until something is read from there. Nothing is computed again, nobody is asked
again, and the invitation ends at its hour. No service word leaves before it opens. If the letter that opens the guest is lost, those that come before it does are refused there,
`Malformed`, and change nothing: they come again in their turn.

**What the road does:**

- With no connection, it drops the text and throws nothing: the link keeps what matters. A `send` that fails says something else: this text never leaves.
- It closes the old connection, puts the new one in place, then calls `back()`. Too soon, twice, or once the link is over, `back()` breaks nothing.
- Who is away, who came back, when to give up, and the beats that keep a connection alive are its own matters.
- **A goodbye said during a cut does not arrive**: nothing is given again once the link ends, and the other side stays `open` until the hour both signed.

## When the road fails

`send` takes a text at once, becomes responsible for it, and carries texts in the order it was given them. `send` that fails says that this text did not
leave. It is never sent again, its number is closed by the next `from`, and the other side learns `Lost`; if it is a piece, the next ones stay too. If this text had been given before, it may have
arrived: it stays among those to give again, and `onerror` is told. **It is not awaited**: Python refuses an `async` one, and one that gives back something to await: that text failed; Node takes one, does not wait for it, and tells its failure like any
other, but the 1,000 letters above do not count those it is still carrying.

| Text | Who is told |
|---|---|
| published, called or closed just now | whoever asked: `publish`, `call` or `close` fails with the road's own error |
| what waited, or leaves while another text is leaving | a call: its answer fails with that error. The rest: `onerror` |
| the first text of `connect` | in Node, `onerror`, and the link closes; in Python and Rust, `connect` itself fails |
| the host's last letter of the meeting | whoever confirmed, or `onerror`; and the link closes, since the other side cannot open |
| another letter of the meeting | whoever confirmed, or `onerror`; the link stays `connecting` until it ends |

The next texts leave all the same. In Rust, `send` returns nothing: only a panic counts, and it goes on once the rest has left. **A road that loses a text says nothing to
who sent it**: the link gives it again, for 15 minutes. For the sender, only an answer proves that a message arrived.

## Leaving, and beginning again

`close` throws away what was not given to the road yet, sends a `withdraw` ([`15`](15-agreement.md)) as `gesture` if the other side could open, and erases the keys. What the road already
has may still arrive. A call so thrown away learns `Closed`; a publication, nothing: you are the one who left. At the hour both signed, or when the other side leaves,
what waits is thrown away the same. **To be sure that a last message arrived, `call`, and leave after the answer.** Whoever receives it closes too. If it is
lost, the other side stays `open` until the hour both signed.

A road may throw away what it was still carrying when one side leaves. If the goodbye still passes, the other side learns `Lost`, then the goodbye: nothing is broken.

**`ended` says why a link is over**, in one word:

| `ended` | |
|---|---|
| `left` | this side left, or said no to the digits |
| `other` | the other side signed that it leaves |
| `hour` | the hour both signed came |
| `unopened` | the invitation ended first |
| `road` | a letter of the meeting did not leave, and it could not go on |
| `broken` | this side could not open, could not keep the used invitation, or met one that numbers nothing |


`reversible` begins again, from either side, once it is `closed`. It is a whole new meeting:

| Taken from the old link | New |
|---|---|
| the purpose, the topics, how long it lasts, what stays, whether people are asked for | the zone, the keys, the invitation, the end |
| your functions, those subscribed included | the six digits, to compare again: **whoever comes may be somebody else** |
| `cites`, the fingerprint of the old agreement, if both had signed `again` and the link did open | |

What waited or was awaited is not taken. **Each side keeps what was its own**: if the former guest begins again, it is now the host, so the topics on which it
alone spoke are now those of the host, and a line that it keeps is now kept by the host.

## An invitation serves once

Before its first letter, and again before the one that says yes, the guest looks for the invitation among those already used. **Just before that yes leaves, it writes it there, in one go**: if
it was there already, or could not be written, the yes does not leave, `Spent` or `NotKept`, and the link ends.

A road may give a letter twice. While the meeting lasts, the same letter gets the same answer: it writes nothing more there, and the person is not asked again. In a page, the store answers
later: until it does, nothing leaves, no digits are shown, any other letter is `Refused`, and if the link has ended meanwhile, nothing leaves at all. The invitation stays used.

What is written is a fingerprint of `SECRET`, 64 hexadecimal digits, and the hour of the invitation. The line is erased once that hour has come, and **the floor** remembers the latest hour
so erased: an invitation that ended by the clock or by the floor is refused, `InvitationEnded`, so a clock set back does not bring one to life again. A floor more than
17 minutes ahead says that the clock was wrong, then or now: `ClockWentBack`, until a person has checked the hour of the device.

| Kept | Node | Python | Rust |
|---|---|---|---|
| in the program, unless you say otherwise | until it stops | until it stops | until it stops |
| in a folder of this device | `used-folder` | `UsedFolder` | `UsedFolder` |
| in a page | `used-page`, in the browser's base | | |

**The three languages share one folder format**: one file for each line, named by it, that holds its hour in decimal digits; the system lets only one program create it. The floor is an empty file,
`floor-` and its hour, created before the lines it stands for are erased. A program looks at the floor before it creates its line, and after. No lock: a program that dies leaves nothing locked.
The folder is on the device's own disk, neither on a network nor copied elsewhere.

## What none of this proves

- **An invitation does not say who invites.** Its hour and its terms are signed by nobody until the meeting. The six digits, compared by voice, are the protection.
- **The floor stops the same text, shown to a clock set back, and not a text rewritten.** The line is the fingerprint of `SECRET` alone: whoever saw an invitation can write it again with a
  later hour, and show it once its line is erased. What stops them then is the host, which holds its own hour, opens once, and keeps its keys in memory only; and the six digits.
- `keeps`, and what is not in it, are promises. So is `person`.
- `Lost` tells how many letters will not come, not why, nor who took them.
- **Whoever carries the texts can make a side answer.** An old letter shown again calls for one service word a second at most, whatever is shown; and the other side calls for one more with each 6 new
  letters. So both can wear out a relay that counts: with 256 messages, reading some 1,536 letters without a word is enough. Neither an old letter nor a service word is ever read twice, and
  whoever carries them reads none.

## Conformity

[`link-vectors.txt`](../conformity/link-vectors.txt) plays the other side, sentence by sentence. Its first lines say how to read it. Then try what no file shows: two sides on a road
that delivers at once, on one that fails once at the opening, and on one that is cut at each letter, then comes back.
