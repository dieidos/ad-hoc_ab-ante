# Contributing

## Where things go

| Folder | What it is for |
|---|---|
| [`quickstart`](quickstart/README.md) | try it, in one command |
| [`examples`](examples/README.md) | see whole cases |
| [`packages`](packages/README.md) | install it: Node, Python, signed HTTP |
| [`integrations`](integrations/README.md) | plug it into n8n, Make or Zapier |
| [`spec`](spec/README.md) | read the rules |
| [`conformity`](conformity/README.md) | check that another version follows them |
| [`crates`](crates/README.md) | read the core, in Rust |
| [`tools`](tools/README.md) | check this repository |

Every folder opens on a README that says what it is for, what does not go there, and where to start. There is no other folder at the
root: `tools/check-tree.py` refuses it.

A number such as `A212` names a decision, in a register that is not published. You never need it to understand: the reason that matters is
written beside it.

## Proposing a change

1. **Bring the real case.** A change starts from something that somebody could not do, or that went wrong.
2. **To change a rule**, read [chapter 6](spec/06-amendments.md) first. When the code and the specification disagree, the
   specification decides.
3. **Bring a test** that fails without your change.
4. **Run the checks**: `sh tools/verify.sh`. A check it could not run is named, and is not a success.

Never regenerate a file of `conformity/` to make a test pass. A fault that touches security goes through
[SECURITY.md](SECURITY.md), not through a public issue.
