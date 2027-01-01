# ad hoc & ab ante, for Node

A private link between two programs, over any road that carries text: a WebSocket, a queue, a file, a chat.

```js
import { connect, listen, terms } from "ad-hoc-ab-ante-link";

const send = (text) => socket.send(text);
const confirm = (digits) => ask(`Do they read ${digits}?`); // true or false

// One side
const a = listen({ terms: ["chat", "sum"], send, confirm });
socket.onmessage = (e) => a.receive(e.data);
a.subscribe("sum", (list) => list.reduce((x, y) => x + y, 0), { answers: true });
show(a.invite);

// The other side, elsewhere
// The person reads the whole of it, in sentences, and says yes or no
if (!(await agree(terms(invite).says))) throw new Error("declined");
const b = connect(invite, { send, confirm });
socket.onmessage = (e) => b.receive(e.data);
b.publish("chat", "hello");
console.log(await b.call("sum", [1, 2, 3], { timeout: 600_000 })); // 6
b.close();
```

**In a page**, on a phone, a tablet or a computer, the same words come once their module is loaded:

```js
import load from "ad-hoc-ab-ante-link/browser";

const { connect, listen, terms } = await load();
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
| | `call` | asks the function the other side subscribed to a topic with `{ answers: true }`, and gives its answer |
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
- `send` takes each text at once and carries them in order. It may deliver at once. If it throws, that text is lost, and the next ones leave: `publish` and
  `call` say so, or `onerror` when nobody is waiting. An `async` one is not waited for: its failure goes to `onerror`, or to who called, and
  what it is still carrying is yours to count. This package opens no connection, and writes no file unless you give it a folder.
- **`close` throws away what was not given to `send` yet**, a `confirm` included. A yes that had already left may still open the host, alone,
  until the hour agreed: only a `call` tells it that nobody is there. To be sure that a last message arrived, `call`, and leave after the answer.
- **When your road was cut and carries again, call `back()`.** What the other side did not read is given again, each message once and in order, for 15 minutes at most: beyond, the other side's `onerror` is
  told `Lost`, and its `missing` says how many. Put the new connection in place first; while there is none, drop the text and throw nothing. Too soon, twice, or once it is over, `back()` breaks nothing.
  A message read by the link may not have reached your function yet: only the answer to a `call` proves it. [The rules](../../../spec/19-link.md#when-the-road-is-cut-and-comes-back).
- **12 texts at most leave before the other side says that it read them.** The next ones wait here, where `close` still takes them back.
- **On a topic of both, each side may run the functions the other opened there.** A function answers only if you wrote
  `{ answers: true }`: what it returns then leaves. On a topic given in `fromHost` or `fromGuest`, one side alone speaks, and nobody calls (`OneWay`). Give it only what you would let them do, and check what it receives.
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
  until the hour both signed, and `publish` reports nothing. To know, `call` a function that answers: after its `timeout`, it is
  refused (`Timeout`).
- **A `call` waits 30 seconds unless you say otherwise**, and the time runs from the call, the meeting included. While people still have
  digits to compare, give it longer. Past it, one of two refusals: `NotSent`, the call was not given to `send` yet, and never will be; or
  **`Timeout`, no answer in time, which does not mean that nothing was done**: the function may have run.
- **Without `confirm` or `oncode`, nobody is asked**, and the link stays `connecting` with no warning, then closes at the hour
  of the invitation, 15 minutes at most after it was made.
- A program that stops loses its link. An open link does not keep a program from stopping, and it ends by itself at its hour.
- **What is erased, and what is not.** The module zeroes every block of memory it gives back, and its stack after each call: once the
  link ends, neither a key nor a text stays there. One that you drop without `close` is zeroed once JavaScript has noticed, which may be much later: call `close`. Copies held by JavaScript stay until it cleans its memory: what you were given, what you
  sent, the random bytes that made the keys. Your computer may also have written memory to its disk, when short of it or asleep.

<details><summary>Options, when you need them</summary>

- `purpose` and `lasts` (seconds): what the invitation says, and when it ends. One hour unless given.
- `person` says that a person speaks here. Without it, the other side is told that it is a program. Nothing proves it.
- `people` asks for a person on both sides: whoever does not declare one is refused (`PersonNeeded`).
- `fromHost` and `fromGuest`: the topics on which one side alone speaks. The host is the one who calls `listen`. If the guest begins again, each side keeps what was its own.
- `keeps`: what stays once it is over, and for what, signed by both and shown by `terms`:
  `{ what: "the score", by: "host", use: "the ranking", until: 1830000000 }`. Without `until`, it has no end date, and the other person reads it so. It is a promise, not a proof.
- `enter`: how long the invitation waits, 60 to 900 seconds.
- **For a QR code**, `short(invite, way)` writes the invitation in about a quarter of the letters, with up to 200 bytes of yours: how to reach this program. `long(text)` gives back both.
  Whoever sees the code has the whole invitation. The way comes from a stranger: follow one that your program already knows, never an address as it stands.
- Set `onerror`: it says what was refused, and what your own functions threw. Without it, both stay silent.
- `state`, `peer`, and the functions `onopen`, `onclose`, `onerror` say what happens. `onclose` is told why, as `ended` says it: `left`, `other`, `hour`, `unopened`, `road` or `broken`
  ([the list](../../../spec/19-link.md#leaving-and-beginning-again)). `oncode` replaces `confirm` when the answer comes later.
- An invitation serves once. What was used is remembered until this program stops. Longer, in a folder of this device's own disk, that programs in Python and Rust may share:
  `import { usedFolder } from "ad-hoc-ab-ante-link/used-folder"`, then `used: usedFolder("…/used")`. Or a store of yours: `add(line, until)` looks for the line and keeps it **in one go**,
  until that hour at least, and gives `true`, or a promise of it, when it was not there yet. Anything else, and the answer does not leave: the link ends.
- `ClockWentBack` says that the clock of this device was wrong, or is now. Once a person has checked it, `clockChecked()` lets new invitations in.
- `listen({ reversible: true })` signs that a later invitation may cite this agreement, and `reversible()` then does. After a restart, `cites` gives
  the old text yourself (`link.agreement`), if the person asked to keep it. A citation proves nothing about who invites, and
  `terms` says so. **Tell the person first**: whoever saw the old agreement, or the invitation that carried it, can tell that the
  two go together.
- A refusal is a `Refused`. Its `reason` says why.
- More members, precise terms, a place kept across a restart: `ad-hoc-ab-ante-link/steps`.

</details>

The rules and the keys live in one WebAssembly file, the same Rust code in the browser, Node and Python.

## In a page

- `load()` fetches one file, `ad_hoc_ab_ante.wasm`, beside `browser.js`. It opens no other connection. If your tools move that file, say
  where it is: `load(address)`. If it fails, it says why, and may be called again.
- Without a bundler, serve this folder and import `./browser.js`. If the page has a security policy, it needs `script-src 'self' 'wasm-unsafe-eval'` and
  `connect-src 'self'`, and what your own road needs.
- **Whoever serves the page can change its code**, and so read what it reads. Serve it over HTTPS, from a site both sides trust.
- **Any other script in the page, and any browser extension allowed on it, can read as much.** Load no third party's script there.
- **A page that reloads, or that the phone puts to sleep for good, loses its link.** Begin again with a new invitation, or keep the place with
  `steps`, which `load()` gives beside the words, if the person asked for it. `keep` seals the place under a secret, `wrap`: **stored beside the
  sealed text, that secret protects nothing**, and whoever reads the device takes the place. Then it is a convenience, not a protection.
- A page forgets its used invitations when it reloads. Keep them on the device: two tabs then never use the same one.

```js
import { usedPage } from "ad-hoc-ab-ante-link/used-page";

const b = connect(invite, { send, confirm, used: await usedPage(), person: true });
```

  The browser may erase them, when it lacks room or when the person clears the site: an invitation waits 15 minutes at most, and nothing else protects that time.
  If `usedPage()` fails, stop there and say so: an invitation used from another store could serve twice.

## Build it

Not published yet: it is built from this repository, once. You need [Rust](https://rustup.rs), its WebAssembly target, and Python 3.9 or newer, with Node 20 or newer.

```sh
rustup target add wasm32-unknown-unknown
python packages/build.py
node quickstart/link.mjs   # see it work
python packages/link/node/test/browser.py   # in Chromium and WebKit, if you have playwright for Python
cd packages/link/node && npm test
```
