# Conformity

**What it is for.** Checking that another version, in any language, follows the same rules. Each file gives inputs and the exact outputs expected.

**What does not go here.** The internal tests of this repository: they stay beside the code they try.

**Start here.** [chapter 8](../spec/08-conformity-bench.md), which says how to replay the files.

| File | What it checks |
|---|---|
| [`vectors.txt`](vectors.txt) | the core |
| [`http-vectors.txt`](http-vectors.txt) | HTTP messages and signatures |
| [`addresses.txt`](addresses.txt) | where a participant may send |
| [`envelope-vectors.txt`](envelope-vectors.txt) | sealed envelopes |
| [`zone-vectors.txt`](zone-vectors.txt) | the meeting, the agreement, the return |
| [`link-vectors.txt`](link-vectors.txt) | the invitation, whole and short; what two sides say once their link is open; how long a message may be |
| [`golden-case.txt`](golden-case.txt) | three identifiers every target must find |
| [`consumer`](consumer/) | a program outside the workspace, which uses only what is public |

The checks compare these files and never rewrite them: a difference is a fault to understand. Where each comes from is in [chapter 8](../spec/08-conformity-bench.md).
