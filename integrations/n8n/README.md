# n8n

**What it is for.** Three nodes: **Ab ante Trigger** receives what is pushed, **Ad hoc Trigger** looks for it at intervals, **Ad hoc** replies or asks.

**What does not go here.** A published package. It is built and mounted by hand, for now.

**Start here.** In this folder: `npm install`, then `npm run build`, and mount `dist` in n8n. The whole path, tried on a local image, is in [`e2e`](e2e/README.md).

You need an attachment key from the program you connect to: `<consumer>/dk_…`, issued by whoever runs it.

`npm test` checks the nodes against the protocol's vectors, without n8n.
