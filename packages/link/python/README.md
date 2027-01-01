# ad hoc & ab ante, for Python

A private link between two programs, over any road that carries text: a WebSocket, a queue, a file, a chat.

```python
from ad_hoc_ab_ante_link import connect, listen, terms

def confirm(digits):
    return ask(f"Do they read {digits}?")  # True or False


# One side. Give a.receive(text) every text that comes.
a = listen(socket.send, confirm, terms=["chat", "sum"])
a.subscribe("sum", sum, answers=True)
show(a.invite)

# The other side, elsewhere. Give b.receive(text) every text that comes.
# The person reads the whole of it, in sentences, and says yes or no
if not agree(terms(invite)["says"]):
    raise SystemExit("declined")
b = connect(invite, socket.send, confirm)
b.publish("chat", "hello")
print(b.call("sum", [1, 2, 3]).result(600))  # 6, from another thread than the one that receives
b.close()
```

## Twelve words, and no other to learn

| | Word | |
|---|---|---|
| **Come in** | `listen` | waits for the other side |
| | `connect` | says yes to an invitation, and joins |
| **Agree** | `publish` | sends on a topic. Said before the link opens, it waits |
| | `subscribe` | your function for what comes on a topic |
| | `invite` | what `listen` gives, to hand to the other side |
| | `confirm` | your function: it shows six digits, and says whether the other side reads the same |
| **Exchange** | `terms` | what may pass, and nothing else. One side gives the topics; the other reads them in the invitation, with the functions each may run and the hour it ends. Show it before `connect` |
| | `call` | asks the function the other side subscribed to a topic with `answers=True`, and gives its answer |
| | `send` | your function: it carries a text to the other side |
| | `receive` | give it every text that comes from there |
| **Leave** | `close` | takes your agreement back. Nothing more leaves, and nothing more is read |
| | `reversible` | begins again once it is over, from either side: a new invitation, a new agreement, six digits again |

## The life of a link

```text
connecting  ──  both confirmed  ──>  open  ──  close, or the hour both signed  ──>  closed
     ^                                                                                      │
     └────────────────────  reversible: a new invitation, a new agreement  ─────────────────┘
```

| State | What happens | What undoes it |
|---|---|---|
| `connecting` | nothing leaves but the steps of the meeting. What you publish waits | `close`: what waited is thrown away |
| `open` | what both agreed passes, both ways | `subscribe` gives the function that unsubscribes; `close` ends it all |
| `closed` | the link is over: what comes is no longer read, calls still waiting are refused, the module erases its keys | `reversible`: another link, that takes nothing from this one but its terms and your functions |

**All of it is reversible**: started from either side, left alone at any moment without a reason, begun again together. What was
read stays read: nothing can take it back.

- **Only the topics both signed pass**, until the hour both signed.
- **The six digits are the protection.** Whoever carries the texts carries the invitation too: skip the comparison, and it may sit
  in the middle. Once compared, it cannot read; it can still delay, cut, and see that something passes.
  Between two programs, a `confirm` that always says yes takes this protection away.
- `send` takes each text at once and carries them in order, and is not `async`, nor gives back something to await: inside `asyncio`, let it put the text in a queue that a task empties. It may deliver at once. If it raises, that text is lost, and
  the next ones leave: `publish` and `call` say so, or `onerror` when nobody is waiting. This package opens no connection, and writes no file unless you give it a folder.
- **`close` throws away what was not given to `send` yet**, a `confirm` included. A yes that had already left may still open the host, alone,
  until the hour agreed: only a `call` tells it that nobody is there. `close` does not wait for a text that another thread is giving to `send` at that
  very moment: that one may still leave. To be sure that a last message arrived, `call`, and leave after the answer.
- **When your road was cut and carries again, call `back()`.** What the other side did not read is given again, each message once and in order, for 15 minutes at most: beyond, the other side's `onerror` is
  told `Lost`, and its `missing` says how many. Put the new connection in place first; while there is none, drop the text and raise nothing. Too soon, twice, or once it is over, `back()` breaks nothing.
  A message read by the link may not have reached your function yet: only the answer to a `call` proves it. [The rules](../../../spec/19-link.md#when-the-road-is-cut-and-comes-back).
- **12 texts at most leave before the other side says that it read them.** The next ones wait here, where `close` still takes them back.
- **On a topic of both, each side may run the functions the other opened there.** A function answers only if you wrote
  `answers=True`: what it returns then leaves. On a topic given in `from_host` or `from_guest`, one side alone speaks, and nobody calls (`OneWay`). Give it only what you would let them do, and check what it receives.
- **After `reversible`, whoever comes may be somebody else.** The functions you had opened are open to them too, once you confirm.
- The agreement names topics, not functions: a `call` travels as an ordinary message on its topic.
- **`terms` is one yes, not a yes to each text.** The agreement sets the frame. Your program asks its person for what it sends, and for what its
  functions give back.
- **A message holds about 83,000 letters of plain text**, and half as many quotes or new lines ([the table](../../../spec/19-link.md#how-long-a-message-may-be)). Beyond, it is
  refused (`TooLong`), nothing leaves, and the refusal's `over` says how many bytes to remove. Past 1,700 letters it leaves in several texts, all of the same size:
  whoever carries them can count them. The other side reads it once whole, never a part of it.
- **A number that, once read as a 64-bit number, is beyond 9007199254740991 is refused** (`BadNumber`), because the other language would round it: write a
  long identifier as text.
- **Nothing tells you that the other side vanished.** A program that stops, or a road that is cut, sends no goodbye: `state` stays `open`
  until the hour both signed, and `publish` reports nothing. To know, `call` a function that answers, and give `.result(…)` a limit.
- **`.result()` with no number waits as long as the link lasts.** `.result(30)` gives up after 30 seconds, the meeting included. While
  people still have digits to compare, give it longer. Past it, one of two refusals: `NotSent`, the call was not given to `send` yet, and never will be;
  or **`Timeout`, no answer in time, which does not mean that nothing was done**: the function may have run.
- **Without `confirm` or `oncode`, nobody is asked**, and the link stays `connecting` with no warning, then closes at the hour
  of the invitation, 15 minutes at most after it was made.
- Each open link has a thread of its own, which waits for the hour agreed, and for what it must say again. A thousand links are a thousand threads.
- A program that stops loses its link. An open link does not keep a program from stopping, and it ends by itself at its hour.
- **What is erased, and what is not.** The module zeroes every block of memory it gives back, and its stack after each call: once the
  link ends, neither a key nor a text stays there. One that you drop without `close` is zeroed at the module's next use: call `close`. Copies held by Python stay until it cleans its memory: what you were given, what you
  sent, the random bytes that made the keys. Your computer may also have written memory to its disk, when short of it or asleep.

<details><summary>Options, when you need them</summary>

- `purpose` and `lasts` (seconds): what the invitation says, and when it ends. One hour unless given.
- `person` says that a person speaks here. Without it, the other side is told that it is a program. Nothing proves it.
- `people` asks for a person on both sides: whoever does not declare one is refused (`PersonNeeded`).
- `from_host` and `from_guest`: the topics on which one side alone speaks. The host is the one who calls `listen`. If the guest begins again, each side keeps what was its own.
- `keeps`: what stays once it is over, and for what, signed by both and shown by `terms`:
  `{"what": "the score", "by": "host", "use": "the ranking", "until": 1830000000}`. Without `until`, it has no end date, and the other person reads it so. It is a promise, not a proof.
- `enter`: how long the invitation waits, 60 to 900 seconds.
- **For a QR code**, `short(invite, way)` writes the invitation in about a quarter of the letters, with up to 200 bytes of yours: how to reach this program. `long(text)` gives back both.
  Whoever sees the code has the whole invitation. The way comes from a stranger: follow one that your program already knows, never an address as it stands.
- Set `onerror`: it says what was refused, and what your own functions threw. Without it, both stay silent.
- `state`, `peer`, and the functions `onopen`, `onclose`, `onerror` say what happens. `onclose` is told why, as `ended` says it: `left`, `other`, `hour`, `unopened`, `road` or `broken`
  ([the list](../../../spec/19-link.md#leaving-and-beginning-again)). `oncode` replaces `confirm` when the answer comes later.
- An invitation serves once. What was used is remembered until this program stops. Longer, in a folder of this device's own disk, that programs in Node and Rust may share:
  `used=UsedFolder("…/used")`. Or a store of yours: `add(line, until)` looks for the line and keeps it **in one go**, until that hour at least, and gives `True` when it was not
  there yet. Anything else, and the answer does not leave: the link ends.
- `ClockWentBack` says that the clock of this device was wrong, or is now. Once a person has checked it, `clock_checked()` lets new invitations in.
- `listen(…, reversible=True)` signs that a later invitation may cite this agreement, and `reversible()` then does. After a restart, `cites` gives
  the old text yourself (`link.agreement`), if the person asked to keep it. A citation proves nothing about who invites, and
  `terms` says so. **Tell the person first**: whoever saw the old agreement, or the invitation that carried it, can tell that the
  two go together.
- A refusal is a `Refused`. Its `name` says why.
- More members, precise terms, a place kept across a restart: `ad_hoc_ab_ante_link.steps`.

</details>

The rules and the keys live in one WebAssembly file, the same Rust code in the browser, Node and Python.

## Build it

Not published yet: it is built from this repository, once. You need [Rust](https://rustup.rs), its WebAssembly target, and Python 3.9 or newer, with `wasmtime`, which runs the module.

```sh
rustup target add wasm32-unknown-unknown
python -m pip install wasmtime
python packages/build.py
python packages/link/python/tests/test_link.py
python packages/link/python/tests/test_options.py
python packages/link/python/tests/test_cut.py
python packages/link/python/tests/test_nothing_kept.py
```
