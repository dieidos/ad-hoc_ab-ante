# Make

**What it is for.** The source of a private Make app: a trigger for what is pushed, and actions that read, reply, ask and observe.

**What does not go here.** A finished app. Make hosts it: you paste this source in an app of your own.

**Start here.** `app.json`. Install the four `protocol*.js` files as custom IML functions of the same names, then the modules it describes.

You need an attachment key from the program you connect to: `<consumer>/dk_…`, issued by whoever runs it.

`node --test protocolBody.test.mjs` checks what it writes against the protocol's vectors. It was not run inside Make by this repository.
