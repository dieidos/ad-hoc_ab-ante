# Zapier

**What it is for.** The source of a private Zapier app: two triggers that subscribe on their own, one that looks at intervals, and actions that reply, ask and observe.

**What does not go here.** A published app. You push it to your own Zapier account.

**Start here.** `index.js`, with the Zapier Platform CLI.

You need an attachment key from the program you connect to: `<consumer>/dk_…`, issued by whoever runs it.

`npm test` checks what it signs and reads, without an account. It was not run inside Zapier by this repository.
