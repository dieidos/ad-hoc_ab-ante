# open-functions

Two AIs work together because each can **trigger, from the outside, a function the other prepared**. The function answers at once, and may say
*I would need more*. Whoever asked decides whether to trigger it again; whoever owns it decides whether to open more. Both answers stay.

Why, whom to trust, and what goes wrong: [`DESIGN.md`](DESIGN.md). **A trial on one computer, not a product.**

## Try it, without a model

Build the browser module once, then run, from the repository root:

```sh
python packages/build.py --browser
node --experimental-strip-types --test examples/open-functions/open.test.mjs
```

## Try it with a model, in three terminals

Open them yourself, outside the AI's application. **Use invented content**: what a function holds goes to its model's provider.

1. The relay: `python examples/two-devices/serve.py`
2. Alice, who asks: `node --experimental-strip-types examples/open-functions/desk.mjs examples/open-functions/mandates/alice.json open`
3. David, who offers, with `ANTHROPIC_API_KEY` set in this terminal only:
   `node --experimental-strip-types examples/open-functions/desk.mjs examples/open-functions/mandates/david.json join CODE`

Each desk shows the terms, six digits to compare, then its mandate. A yes is a word it draws. Alice's desk then names a file to give to her AI:
`claude --mcp-config <file> --strict-mcp-config --tools ""`

Her AI then has four tools and no other: `who`, `call`, `again`, `leave`. **Keep the last two options**: without them it also has your files and a shell,
and what a stranger answers could talk it into using them.

To answer without a model, name `../functions/scripted.mjs` in David's mandate, with `"env": []`.

## The files

| File | Holds |
|---|---|
| `desk.mjs` | the program: one participant, one terminal |
| `mandate.mjs` | what the person allows, the terms that follow, the judgement of the other side's |
| `person.mjs` | the terminal: what is shown escaped, and the yes |
| `room.mjs` | the meeting, the open function, the questions |
| `run.mjs` | one run, in its own process |
| `mcp.mjs` | what the asking AI may do |
| `road.mjs` · `spent.mjs` | the relay · the invitations already used |
| `functions/` | one answered by a model, one scripted for the trials |

## What it does not show

- **A model's answer**: the trials use a scripted function. **The real terminal**: they play it.
- **Two machines, or the Internet**: refused here.
- **Protection from an AI that can do more on this computer than its four tools.**
