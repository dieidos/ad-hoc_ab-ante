# keep-a-place

A page is loaded anew, a guest's or a host's of two, and takes its place again ([chapter 16](../../spec/16-leaving-and-closing.md)). `keep.mjs` is the page's half:
the key the page cannot read, the store, one tab at a time, the erasing. The module does the rest.

```js
await sweep();                                // as soon as the page opens: places whose time is over are erased
const place = await claim(zone, { Resumed }); // `Resumed` from the module; after the person's yes; throws NOT_SECURE or OTHER_TAB
await place.save(member, view, beside);       // ⛔ before anything signed leaves, and before what was opened is used
const back = await place.load();              // { member, view, beside }, or null; what fails is erased
await place.erase();                          // on leaving, at the end, or when the person changes their mind
```

`beside` is a text of yours, 1 MiB at most, stored in the same writing: the signed texts that did not leave yet, the questions that wait,
the reply tokens used, your own message numbers.

`save` refuses a page that did not `load` what is held (`READ_FIRST`), and the member that `load` replaced (`OTHER_MEMBER`).

After `load`, the host asks for a proof on the **new** connection: `ask_return` on its side, `come_back` on the guest's, `came_back` on its side. Both name the
connection by `connection_of` its ticket: the guest from the ticket it uses, the host from the fingerprint its relay shows.

## What it is not

- **Not for a shared device.** Whoever opens the browser while the place is kept takes the place.
- **Not a protection from the page.** A script in it can open everything.
- **Nothing erases a place by itself.** If no page opens again, it stays on the disk after its time. The module refuses it; a script of the
  page could still open it.
- **Not for a host whose door is still open**, nor with more than two places: a door opens once. `examples/two-devices` keeps both sides.
- It needs `https` or `localhost`: a page served on a home network over plain HTTP has no WebCrypto, and offers nothing.

`node --test examples/keep-a-place/keep.test.mjs` runs the real module and the real WebCrypto. The store and the locks are played by the
test. The first application to use this file reports a real reload and a real IndexedDB in WebKit and Chromium, on a computer: **no phone
has run it yet**.
