# two-devices

Two persons, each with their own device, meet, compare six digits aloud, talk, and leave
([chapter 14](../../spec/14-meeting.md)). The keys stay in each page. The program between them passes sealed envelopes.

Build the browser module once, from the repository root:

```sh
python packages/build.py --browser
```

Then:

```sh
python examples/two-devices/serve.py          # this computer: two windows, one of them private
python examples/two-devices/serve.py --lan    # two phones on the same network
```

The relay holds each read until an envelope comes: nothing is asked again and again, and a message arrives at once.

Open the address it prints. One person invites and says the code; the other types it.

**What to try.** Say that the digits differ: nobody gets a seat. Reload a page: it lost its keys, and comes back only by a new
invitation. Tick "Keep my place", on either side, and reload it: the conversation goes on. Leave on one side: the other can send nothing more.

## What it is not

- **Not a host for the open network.** It speaks plain HTTP and keeps everything in memory. Whoever controls the network can
  change the page itself before it reaches a phone, and then no digit protects anything. Use a network you trust.
- **It hands the invitation over**, so it holds the invitation's key. That is why the digits are always compared.
- **Whoever knows the code can stop a meeting**: each side waits for 256 envelopes at most, and they can be used up. They
  can also slow it down: the relay holds two reads for each side, and answers the others at once, empty. They
  cannot read it, and they get a seat only if both persons say that the digits are the same.
- A departure that could not be sent can be tried again for 15 minutes: it was sealed before the keys went. Later, the other side is told nothing, and
  its conversation ends at the hour both signed.
- Two tabs of one browser, at the same instant, can use the same invitation twice: the page reads its list, then writes it.
- **What is erased.** The module zeroes this side's keys when you leave, when it learns that the other side left, or at the hour both signed, page
  still open. A trace may stay on its stack until other calls write over it. What was said stays on the screen until the page is closed, and in the
  memory of JavaScript until it cleans it.
- The page signs one text only, the one its words describe, and refuses an invitation that carries any other.
- **A place is kept only if the person asked**, an hour at most, on this device, sealed ([chapter 16](../../spec/16-leaving-and-closing.md)). The browser
  offers it only over `https` or on `localhost`. What was said is not kept: the page comes back empty. A store put back as it was may
  show old messages again; the page reads what the relay holds before it sends anything. If the relay stopped, the place is erased.
- Reload a page that keeps its place, and WebKit logs one "access control checks" error: the held read that the reload cuts. Seen in a played
  iPhone and iPad, at each reload, never when the network goes away; the conversation goes on. No real one has been
  reloaded: the one meeting held between a real phone and a real tablet, on one Wi-Fi, did not try it.
- A code opens a door for whoever types it first. The digits tell whether it was the right person.

## How fast

`python examples/two-devices/measure.py`, on 23 December 2026, on one Windows 11 computer that was doing other work:

```text
60 messages a pair, both ways, in milliseconds
iPhone 13  Pixel 7        median   8   95%  16   worst  29
Pixel 7    iPad (gen 7)   median   9   95%  16   worst  17
Pixel 7    Pixel 7        median   7   95%   8   worst  17
Chromium 156.0.8078.4, WebKit 27.2
```

From the press on "Send" to the other page showing it. An earlier run gave medians of 9, 10 and 7. **The devices are played, and nothing here
went over a real network.** The page needs its browser module, and the script needs Playwright.

`node --test examples/two-devices/meet.test.mjs examples/two-devices/place.test.mjs` plays both devices over the real relay, and a relay that puts its own keys in
between: the digits then differ.
