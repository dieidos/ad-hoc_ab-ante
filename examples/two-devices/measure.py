#!/usr/bin/env python3
"""How long a message takes between two pages, on this computer: `python examples/two-devices/measure.py`.

Needs Playwright for Python, with its Chromium and its WebKit, and the browser module built in `pkg/` (README). The devices are PLAYED:
a phone's browser engine, screen and touch, never its radio nor its processor. The time runs from the press on "Send" to the change of
the other page; both pages read the same clock, to the millisecond. It says nothing
of a real network.
"""
import os
import re
import subprocess
import sys
import time

from playwright.sync_api import sync_playwright

HERE = os.path.dirname(os.path.abspath(__file__))
MESSAGES = 60
PAIRS = (("iPhone 13", "Pixel 7"), ("Pixel 7", "iPad (gen 7)"), ("Pixel 7", "Pixel 7"))
WATCH = r"""() => {
  window.came = {};
  const said = document.querySelector("#said");
  new MutationObserver(() => {
    const now = Date.now();
    for (const [, n] of said.textContent.matchAll(/z(\d+)z/g)) came[n] ??= now;
  }).observe(said, { childList: true, subtree: true, characterData: true });
}"""
PRESS = """() => {
  const now = Date.now();
  [...document.querySelectorAll("button")].find((b) => b.textContent === "Send").click();
  return now;
}"""


def meet(base, contexts):
    host, guest = pages = [c.new_page() for c in contexts]
    for page in pages:
        page.set_default_timeout(12_000)
        page.goto(base)
    host.get_by_text("Invite somebody").tap()
    guest.get_by_label("The code").fill(host.locator(".big").inner_text())
    guest.get_by_text("Join with a code").tap()
    guest.get_by_text("I accept").tap()
    digits = [p.locator(".big").filter(has_text=re.compile(r"^\d{6}$")).inner_text() for p in pages]
    if digits[0] != digits[1]:
        sys.exit("the digits differ")
    for page in pages:
        page.get_by_text("They are the same").tap()
    for page in pages:
        page.locator("#said").wait_for(state="attached")
        page.evaluate(WATCH)
    return pages


def measure(base, browsers, devices, one, other):
    contexts = [browsers[devices[d]["default_browser_type"]].new_context(
        **{k: v for k, v in devices[d].items() if k != "default_browser_type"}, locale="en-GB") for d in (one, other)]
    pages, times = meet(base, contexts), []
    for i in range(MESSAGES):
        here, there = pages if i % 2 else pages[::-1]
        here.get_by_label("Write…").fill("z%dz" % i)
        sent, came, end = here.evaluate(PRESS), None, time.monotonic() + 5
        while came is None:
            if time.monotonic() > end:
                sys.exit("message %d never came" % i)
            came = there.evaluate("(i) => came[i] ?? null", str(i))
        times.append(came - sent)
        time.sleep(0.03)
    for context in contexts:
        context.close()
    times.sort()
    return times[MESSAGES // 2], times[MESSAGES * 95 // 100], times[-1]


def main():
    relay = subprocess.Popen([sys.executable, os.path.join(HERE, "serve.py"), "0"], stdout=subprocess.PIPE, text=True)
    try:
        base = relay.stdout.readline().strip()
        with sync_playwright() as p:
            browsers = {"webkit": p.webkit.launch(), "chromium": p.chromium.launch()}
            print("%d messages a pair, both ways, in milliseconds" % MESSAGES)
            for one, other in PAIRS:
                got = measure(base, browsers, p.devices, one, other)
                print("%-10s %-14s median %3d   95%% %3d   worst %3d" % ((one, other) + got))
            print("Chromium %s, WebKit %s" % (browsers["chromium"].version, browsers["webkit"].version))
    finally:
        relay.kill()


if __name__ == "__main__":
    main()
