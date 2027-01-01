# Security

**No independent security review yet: put nothing sensitive in it.**

## Reporting a fault

Use **Report a vulnerability**, in the Security tab of this repository. If you do not see it, write to contact@dieidos.io. Never in a
public issue.

Never put a key, a token, an invitation or somebody's data in a report. Say which version you read (the commit), what you did, and what
happened.

## What to know before using it

- A signature proves which key wrote, not who the person is, nor that they agreed. Your application must ask them.
- Six digits, compared by voice, recognise a device. Compared in the chat that carried the invitation, they protect nothing.
- A relay cannot read a sealed message. It sees that something passes, and can delay it or cut it.
- What was read can be copied. Leaving stops what comes next, not what came before.
- Build with a stable Rust. A nightly one, on some recent processors, brings in a known fault of a library the keys rely on
  ([RUSTSEC-2026-0620](https://rustsec.org/advisories/RUSTSEC-2026-0620.html)).
- The examples are for your computer or a network you trust, never for the open Internet.

What the code does not hold yet is listed in [chapter 5](spec/05-conformity.md).
