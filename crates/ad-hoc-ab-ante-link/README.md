# ad-hoc-ab-ante-link, for Rust

A private link between two programs, over any road that carries text, in twelve words.

```rust
use ad_hoc_ab_ante_link::{connect, listen, terms, Given, Offer};

// One side. Give a.receive(&text) every text that comes.
let a = listen(Offer::on(["chat", "sum"]), Given::new(send).confirm(compare))?;
a.subscribe("sum", sum, true)?; // true: the other side may call it, and gets its answer
let invite = a.invite().unwrap(); // to hand to the other side

// The other side, elsewhere. Give b.receive(&text) every text that comes.
// The person reads the whole of it, in sentences, and says yes or no.
let says = terms(invite, &[])?.says;
let b = connect(invite, Given::new(send).confirm(compare))?;
b.publish("chat", "hello")?;
let six = b.call("sum", json!([1, 2, 3]))?.wait(Duration::from_secs(600))?;
b.close();
```

The whole program is in [`examples/link.rs`](examples/link.rs): `cargo run -p ad-hoc-ab-ante-link --example link`.

The words are those of the [Node](../../packages/link/node/README.md) and [Python](../../packages/link/python/README.md) packages, and their README says what each does, what protects
the link and what does not. A link in Rust and a link there understand each other: each pair of languages is
[tried](../../packages/link/python/tests/test_three_languages.py) in both directions, on one computer.

## What is Rust's own

- `send`, `confirm`, `on_open`, `on_close` and `on_error` are given at the start, in `Given`. They run in the thread that calls the link, `receive`, `publish`
  or `close` alike, and `send` also takes there what other threads left waiting; `on_close`, at the hour agreed, runs in a thread of the link's own.
- `call` gives an `Answer`: `.wait(…)` for it, or `.await` it. **Not in the thread that calls `receive`**: the answer comes by it. Past the wait, `NotSent`:
  the call was not given to `send` yet, and never will be; or **`Timeout`, no answer in time, which does not mean that nothing was done**. Dropped, it is given up too.
- `close` throws away what was not given to `send` yet, a `confirm` included. A yes that had already left may still open the host, alone,
  until the hour agreed: only a `call` tells it that nobody is there. `close` does not wait for a text that another thread is giving to `send` at that very
  moment: that one may still leave. `send` returns nothing. If it panics, the texts that follow leave, then the panic goes on.
- `subscribe` gives a `Subscribed`, whose `undo()` unsubscribes. A function that holds the link keeps it in memory: give it what it needs, not the link.
- **An invitation serves once.** What was used is remembered until the program stops. To remember it longer, `Given::used(UsedFolder::new("…/used")?)`: a folder of this
  device's own disk, that programs in Node and Python may share. Or a store of yours: its `add` looks and keeps **in one go**.
- The options are words of `Offer`: `from_host`, `from_guest`, `keeps`, `people`, `enter`, `purpose`, `lasts`, `reversible`, `cites`. `short` and `long` write an invitation
  for a QR code, and read it back.
- `on_close` is told why, an `Ended`, that `ended()` also gives. `missing()`, on a `Lost`, says how many texts will never come.
- **When your road was cut and carries again, call `link.back()`**: [what the other side did not read is given again](../../spec/19-link.md#when-the-road-is-cut-and-comes-back). Put the new connection
  in place first; while there is none, drop the text and do not panic. What is due later leaves from a thread of the link's own, so `send` may run there.
- **The functions of a `Used` of yours do not call the link they serve**: the link waits for them, and both would wait for ever.
- **What is erased, and what is not.** In Rust, the private keys are zeroed when the link ends:
  [a trial](tests/memory.rs) searches the whole heap for them, on one computer, and finds none. It does not
  search the stack, where the compiler may leave copies. Texts may stay in memory for a while. The WebAssembly packages also zero each
  block they give back; here, that is the choice of your program's allocator.

## The other crates

This one is enough for a link. Each of these is a dependency of its own:

| Crate | What it holds |
|---|---|
| [`ad-hoc-ab-ante-core`](../ad-hoc-ab-ante-core/) | the journal, the consent, the request, the disagreement |
| [`ad-hoc-ab-ante-envelope`](../ad-hoc-ab-ante-envelope/) | a message sealed for one device |
| [`ad-hoc-ab-ante-host`](../ad-hoc-ab-ante-host/) | hosting others: seats, queues, open questions |
| [`ad-hoc-ab-ante-http`](../ad-hoc-ab-ante-http/) | the messages and their signature; with its option `client`, the ready participant: subscribe, read, hold a read open, reply, ask, observe, receive. You give the HTTP client |
| [`ad-hoc-ab-ante-zone`](../ad-hoc-ab-ante-zone/) | the meeting, the agreement, leaving |

To keep in one file what a host knows, add [`ad-hoc-ab-ante-host-sqlite`](../ad-hoc-ab-ante-host-sqlite/).
