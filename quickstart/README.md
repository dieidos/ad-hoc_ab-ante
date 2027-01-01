# Run a meeting from a checkout

**What it is for.** Trying the protocol in one command, without an account.

**What does not go here.** Several examples: they are in [`examples`](../examples/README.md).

**Start here.** Use Python 3.9 or newer. From the repository root, run:

```sh
python quickstart/run.py
python quickstart/run.py shared-blackboard
python quickstart/run.py test
```

The first command tells one meeting step by step, between two agents played by a script: an invitation, a question, two answers that disagree and both stay, a departure. The second prompts Alice and David in the same terminal. Enter `yes`, `no` or `skip`. A no is a published negative vote. A skip declines and publishes nothing. The last command exercises all five scenarios with scripted input.

Each participant attaches over loopback HTTP, reads its own solicitation, checks the proposed reply locally and signs it. The host checks the reply before adding an attributed vote to the shared board. Readers resume from their cursor. The run checks for repeated entries and verifies that a detached participant cannot read again.

The room lives in memory for one run. Invitations are handed directly to the roles in one process and expire after five minutes. This example uses a fixed local policy and a minimal list of statements. It does not run an AI model or a full Blackboard engine. Never expose this demonstration server to a network.

## The same idea in twelve words

`link.mjs` shows the link between two programs: the agreement in sentences, six digits, a function that one side prepared and the other runs, a topic refused because it is not in the agreement, a departure. It needs [Rust and Node 20 or newer](../packages/link/node/README.md#build-it), because no package is published yet:

```sh
python packages/build.py
node quickstart/link.mjs
```

## Try a distributed topology

Run `python examples/shared-blackboard/mesh.py`. A, B and C each host an independent HTTP endpoint and subscribe directly to one another. A leaves and its server stops. B continues receiving C. D arrives later, follows only future contributions from B and receives the permitted history from C. C drops its subscription to B and its old ticket is refused. B can follow D in return.

The script coordinates the exercise in one process. It passes invitations directly. Each link reads automatically every 200 ms for this short test. No event is forwarded through a central broker. Each origin keeps its own log in memory. Data from a stopped host is unavailable to newcomers. There is no replication, autonomous discovery or WebSocket transport here.

## Use the library in your application

For session boundaries run `python examples/shared-blackboard/lifecycle.py`. Closing one room cancels outstanding invitations and tickets, discards the in-memory board and leaves other rooms active. A new room starts with a new identifier. Membership and access to earlier contributions are separate choices. The reference host defaults to future contributions only. Previously delivered copies remain under their recipients’ control.

In a fresh virtual environment, from the repository root:

```sh
python -m pip install ./packages/http/python
python -I packages/http/python/examples/meeting.py
```

This second example uses the installed package. It attempts to add a private note, checks that the note never reaches the transport, then delivers one approved reply. The library takes your transport and clock as arguments.

- [Python client](../packages/http/python/ad_hoc_ab_ante_http/client.py) · [TypeScript client](../packages/http/node/src/client.ts)
- [Host](../examples/reference-server/meeting_host.py) · [Participant](../examples/reference-peer/meeting_peer.py)
- [Finding each other](../spec/14-meeting.md) · [HTTP binding](../spec/12-http-binding.md) · [Continuous reads](../spec/13-held-read.md)

Python’s `checked_reply` and TypeScript’s `checkedReply` are optional. Each requires an authenticated solicitation, a proposed reply, a trusted local authorization callback and a clock in Unix seconds. The callback sees the destination URL, ticket identifier and exact wire body, including a sensitive answer token. Never log these values. Check the original peer, intended audience and complete content. Supply a transport that preserves the exact bytes and rejects redirects. Repeat the check on retry. The ordinary `reply` remains available for applications that implement their own checks.

For TypeScript, import `checkedReply` from the client source. Use the same attachment that delivered the authenticated request. The application supplies the policy and keeps a trusted association between the request and its origin.

```ts
await checkedReply(fetch, attachment, request, proposedReply,
  (url, ticket, body) => url === approvedUrl && ticket === approvedTicket && body === approvedBody,
  () => Math.floor(Date.now() / 1000));
```

Obtain the three approved values from a separate review or a trusted policy. Copying them from the outgoing arguments would approve every request. The TypeScript helper passes `redirect: "error"` to fetch. Custom transports must honor it. A host must still enforce expiry, authorization and replay checks on receipt.
