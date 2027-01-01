# four-participants

Alice and David compare two evaluations. One agent computes, another checks. It is the third proof of
[chapter 11](../../spec/11-rhizome.md), **on one machine and with scripted roles**.

Build the browser module once, then run, from the repository root:

```sh
python packages/build.py --browser
node --experimental-strip-types --test examples/four-participants/four.test.mjs
```

Each participant is a process that holds its own keys (`participant.mjs`). The trial plays the network, which passes sealed envelopes,
and the persons, who compare digits and approve a text for named recipients.

| Tried | Seen |
|---|---|
| the two agents meet by themselves, in a zone of their own | other keys there: nothing ties it to the board |
| a result with its receipt, checked by an agent that has the same answers and the same program | it does the measure again, says `verifies`, and names what it did not see |
| another result, or a receipt made on another file | it says `contests`, and what does not match |
| the right result, on things the checker does not have | it says neither, and names what it does not have |
| a check that does not say where it stops, a file named by a path | the message never leaves |
| one line added, or another recipient | nothing leaves: the approval is for these bytes and these recipients |
| a member of the board who is not in the agents' zone | receives nothing of it |
| an answer outside the list | never on the board |
| an envelope sent twice, or given to somebody else | changes nothing |
| a link given up while a message waits | the message never leaves; the board goes on |
| an agent that gave up writing | still reads, and no more |
| a contested result | both sides stay, each with its author |
| one leaves, then the host | the others go on, then the board closes for all |

## What it does not show

- **Two machines, or an outside team.** One hand wrote all four.
- **That persons understand** what they approve: the script says yes for them.
- **A model.** The two agents are plain programs.
- **Who is behind a key**, between two guests: they believe the host. Two who will not meet directly, as the two agents do here.
