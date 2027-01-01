# Signed HTTP messages

**What it is for.** Speaking the protocol over HTTP, from a program with a server or without one, which then comes to read its messages: signed messages, strict reading, a guard on where a message may go. The rules are in [chapter 12](../../spec/12-http-binding.md).

**What does not go here.** The link between two programs in twelve words: that is [`link/node`](../link/node/README.md), [`link/python`](../link/python/README.md) or [`ad-hoc-ab-ante-link`](../../crates/ad-hoc-ab-ante-link/README.md), for Rust. Hosting others is in [`host`](../host/README.md).

**Start here.** In Python, no dependency: `python -m pip install ./packages/http/python` from the root, then [`examples/meeting.py`](python/examples/meeting.py). For TypeScript, import [`src/client.ts`](node/src/client.ts), with Node 22.6 or newer, or [build the package](../README.md).

| | Python | TypeScript | Rust |
|---|---|---|---|
| sign, check, read | [`__init__.py`](python/ad_hoc_ab_ante_http/__init__.py) | [`index.ts`](node/src/index.ts) | [`ad-hoc-ab-ante-http`](../../crates/ad-hoc-ab-ante-http/) |
| take part | [`client.py`](python/ad_hoc_ab_ante_http/client.py) | [`client.ts`](node/src/client.ts) | the same crate, with its option `client`; you give the HTTP client |

## Which way it goes

```text
              ab ante: a notice, a question prepared for you
   HOST  ───────────────────────────────────────────────────────>  YOU
         <───────────────────────────────────────────────────────
              ad hoc: your answer, your request, what you observe

         ───────────────────────────────────────────────────────>
              ad hoc: what the others said
```

**Ab ante** always comes to you: somebody prepared it. **Ad hoc** is what comes up now, and goes both ways.

| Word | In plain words |
|---|---|
| `solicitation` | a question addressed to one person or one role, with an end |
| `expected` | the answers it accepts, and no other |
| `lapse` | what happens when nobody answered in time |
| `statement` | what somebody said, with their name |
| `attachment` | your ticket and your secret, received once |
| crystallization | the moment when what is yours becomes common, because you said yes to that exact sentence |

## The address you give

It is complete: `https://`, the host, then the path. In clear, only this same computer: `http://localhost`. A relative address, such as
`/host`, is refused (`Malformed`, `address`), in the three languages and in a page too: there, write `new URL("/host", location.href).href`.

## When a message is refused

A refusal names the field, by the same word in Rust, Python and TypeScript. The three most frequent:

| Refusal | What to look at |
|---|---|
| `Malformed`, `wire form` | the content may be right, but not its exact text. One message has one text: keys in their order, no space, no needless escape, no key twice. Never write it with a general JSON function: use `to_wire` or `toWire`, and sign and send those very bytes |
| `Malformed`, `lapse` | one of `remind`, `escalate`, `proceed` |
| `Malformed`, `outcome` | one of `accept`, `decline`, `cancel` |

Every field, its order and its values are in [chapter 12](../../spec/12-http-binding.md).
