"""The twelve words in real browser engines: `python packages/link/node/test/browser.py` (once `packages/build.py` has run).

Chromium as a phone and WebKit as another meet, talk, leave, and begin again from the other side. Then a page meets a program.
Simulated phones, on one computer: it does not replace two real ones. Needs `playwright`, with `chromium` and `webkit`.
"""
import json
import subprocess
import threading
import unittest
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from playwright.sync_api import sync_playwright

HERE = Path(__file__).resolve().parent
# What a careful page allows: its own scripts, the module, and nothing else.
POLICY = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; connect-src 'self'"
WORDS = {"listen", "connect", "publish", "subscribe", "invite", "confirm", "terms", "call", "send", "receive", "close", "reversible"}

# In each page: `out` holds the texts to carry, `digits` what the person reads, `got` what came.
SIDE = """async () => {
  const words = await (await import("/browser.js")).default();
  const { usedPage } = await import("/used-page.js");
  Object.assign(window, { words, out: [], got: [], refused: [], digits: null, link: null });
  window.given = {
    person: true,
    send: (text) => out.push(text),
    confirm: (six) => new Promise((said) => { window.digits = six; window.answer = said; }),
    used: await usedPage(),
  };
  window.follow = (link) => { window.link = link; link.onerror = (e) => refused.push(e.reason ?? String(e)); return link; };
}"""


class Files(SimpleHTTPRequestHandler):
    extensions_map = {**SimpleHTTPRequestHandler.extensions_map, ".js": "text/javascript", ".wasm": "application/wasm"}

    def do_GET(self):
        if self.path == "/":
            self.send_response(200)
            self.send_header("content-type", "text/html")
            self.end_headers()
            return self.wfile.write(b"<!doctype html><title>trial</title>")
        return super().do_GET()

    def end_headers(self):
        self.send_header("content-security-policy", POLICY)
        super().end_headers()

    def log_message(self, *_):
        pass


class Browsers(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.server = ThreadingHTTPServer(("localhost", 0), partial(Files, directory=str(HERE.parent)))
        threading.Thread(target=cls.server.serve_forever, daemon=True).start()
        cls.base = f"http://localhost:{cls.server.server_port}/"
        cls.play = sync_playwright().start()
        cls.engines = [cls.play.chromium.launch(), cls.play.webkit.launch()]

    @classmethod
    def tearDownClass(cls):
        for engine in cls.engines:
            engine.close()
        cls.play.stop()
        cls.server.shutdown()

    def page(self, engine, device):
        context = self.engines[engine].new_context(**self.play.devices[device])
        self.addCleanup(context.close)
        page = context.new_page()
        page.goto(self.base)
        page.evaluate(SIDE)
        return page

    def phones(self):
        return self.page(0, "Pixel 7"), self.page(1, "iPhone 15")

    def carry(self, a, b, until):
        """The road: carries what each side sends, until `until` holds."""
        for _ in range(200):
            for one, other in ((a, b), (b, a)):
                texts = one.evaluate("out.splice(0)")
                self.seen += texts
                other.evaluate("(texts) => texts.forEach((t) => link.receive(t))", texts)
            if until():
                return
            a.wait_for_timeout(10)
        self.fail("never: " + str([p.evaluate("[link.state, refused]") for p in (a, b)]))

    def meet(self, host, guest, given="{}"):
        """The guest reads the agreement, says yes, and both read the same six digits."""
        invite = host.evaluate("link.invite")
        shown = guest.evaluate("(invite) => words.terms(invite)", invite)
        guest.evaluate(f"(invite) => void follow(words.connect(invite, {{ ...window.given, ...{given} }}))", invite)
        self.carry(host, guest, lambda: host.evaluate("digits") and guest.evaluate("digits"))
        read = [p.evaluate("digits") for p in (host, guest)]
        self.assertRegex(read[0], r"^\d{6}$")
        self.assertEqual(read[0], read[1])
        self.assertEqual([p.evaluate("link.state") for p in (host, guest)], ["connecting"] * 2)
        for p in (host, guest):
            p.evaluate("() => { answer(true); window.digits = null; }")
        self.carry(host, guest, lambda: host.evaluate("link.state") == guest.evaluate("link.state") == "open")
        return invite, shown, read[0]

    def setUp(self):
        self.seen = []

    def test_twelve_words_on_two_engines(self):
        a, b = self.phones()
        said = set()
        a.evaluate("""() => { follow(words.listen({ ...given, terms: ["score", "chat"], purpose: "Play one meeting.", lasts: 900, reversible: true }));
          link.subscribe("chat", (d) => void got.push(d)); link.subscribe("score", (n) => n * 2, { answers: true }); }""")
        invite, shown, first = self.meet(a, b)
        said |= {"listen", "invite", "connect", "confirm", "send", "receive"}
        self.assertEqual((shown["purpose"], shown["topics"], shown["reversible"]), ("Play one meeting.", ["chat", "score"], True))
        self.assertIn("Either side may leave before", " ".join(shown["says"]))
        said.add("terms")

        b.evaluate("link.publish('chat', 'h\\u00e9 \\ud83c\\udfb2')")
        self.carry(a, b, lambda: a.evaluate("got.length"))
        self.assertEqual(a.evaluate("got"), ["h\u00e9 \U0001f3b2"])
        said |= {"publish", "subscribe"}

        b.evaluate("() => { link.call('score', 21).then((n) => window.answered = n); }")
        self.carry(a, b, lambda: b.evaluate("window.answered"))
        self.assertEqual(b.evaluate("answered"), 42)
        said.add("call")
        self.assertEqual(b.evaluate("() => { try { link.publish('file', 1); } catch (e) { return e.reason; } }"), "UnknownTopic")
        self.assertEqual(b.evaluate("link.call('score', 1, { timeout: 30 }).catch((e) => e.reason)"), "Timeout")
        b.evaluate("out.splice(0)")

        a.evaluate("link.close()")
        self.carry(a, b, lambda: b.evaluate("link.state") == "closed")
        self.assertEqual(b.evaluate("() => { try { link.publish('chat', 1); } catch (e) { return e.reason; } }"), "Closed")
        said.add("close")

        # Over, it begins again from the other end: the guest invites, by a new agreement.
        b.evaluate("() => void follow(link.reversible())")
        again, new, second = self.meet(b, a)
        self.assertNotEqual((again, second), (invite, first))
        self.assertTrue(new["cites"])
        b.evaluate("link.publish('chat', 'again')")
        a.evaluate("() => void link.subscribe('chat', (d) => void got.push(d))")
        self.carry(a, b, lambda: a.evaluate("got.length") == 2)
        said.add("reversible")

        self.assertEqual(said, WORDS)
        self.assertEqual([p.evaluate("refused") for p in (a, b)], [[], []])
        self.assertFalse([t for t in self.seen if "again" in t or "chat" in t or "Play one" in t], "the road reads nothing")

    def test_a_cut_between_two_engines(self):
        a, b = self.phones()
        a.evaluate("""() => { follow(words.listen({ ...given, terms: ["chat"] })); link.subscribe("chat", (d) => void got.push(d)); }""")
        self.meet(a, b)
        b.evaluate("() => { for (const n of [1, 2, 3]) link.publish('chat', n); }")
        self.assertEqual(len(b.evaluate("out.splice(0)")), 3)  # lost on the way
        for page in (a, b):
            page.evaluate("link.back()")
        self.carry(a, b, lambda: a.evaluate("got.length") == 3)
        self.assertEqual([p.evaluate("[got, refused]") for p in (a, b)], [[[1, 2, 3], []], [[], []]])

    def test_no_is_a_no(self):
        a, b = self.phones()
        a.evaluate("() => void follow(words.listen({ ...given, terms: ['chat'] }))")
        b.evaluate("(invite) => void follow(words.connect(invite, given))", a.evaluate("link.invite"))
        self.carry(a, b, lambda: a.evaluate("digits") and b.evaluate("digits"))
        b.evaluate("answer(false)")
        a.evaluate("answer(true)")
        self.carry(a, b, lambda: b.evaluate("link.state") == "closed")
        self.assertNotEqual(a.evaluate("link.state"), "open")

    def test_an_invitation_serves_once_even_after_a_reload(self):
        a, b = self.phones()
        a.evaluate("() => void follow(words.listen({ ...given, terms: ['chat'] }))")
        invite, _, _ = self.meet(a, b)
        b.reload()
        b.evaluate(SIDE)
        self.assertEqual(b.evaluate("(i) => { try { words.connect(i, given); } catch (e) { return e.reason; } }", invite), "Spent")

    def test_two_tabs_never_use_the_same_invitation(self):
        """The same page open twice. Then a clock that goes ahead, comes back, and is checked."""
        line, other = "ab" * 32, "cd" * 32
        for one in self.phones():
            two = one.context.new_page()
            two.goto(self.base)
            two.evaluate(SIDE)
            until = one.evaluate("Math.floor(Date.now() / 1000) + 900")
            ask = "([l, u]) => { window.told = given.used.add(l, u).catch((e) => e.reason ?? String(e)); }"
            for i in range(20):  # asked in one, then in the other, and only then awaited
                mine = f"{i:02x}" * 32
                for tab in (one, two):
                    tab.evaluate(ask, [mine, until])
                self.assertEqual(sorted(tab.evaluate("told") for tab in (one, two)), [False, True])
            add = "([l, u]) => given.used.add(l, u).catch((e) => e.reason ?? String(e))"
            shift = "(s) => { const real = window.real ??= Date.now; Date.now = () => real() + s * 1000; }"
            self.assertEqual(one.evaluate(add, ["../x", until]), "Malformed")
            one.evaluate(shift, 901)
            one.evaluate("given.used.sweep()")
            self.assertEqual(two.evaluate(add, ["00" * 32, until]), "InvitationEnded")  # erased in one tab, refused in the other
            self.assertIs(two.evaluate(add, [line, until + 900]), True)
            one.evaluate(shift, 100_000)
            self.assertIs(one.evaluate(add, [other, until + 100_000]), True)
            one.evaluate(shift, 200_000)
            one.evaluate("given.used.sweep()")
            self.assertEqual(two.evaluate(add, [other, until]), "ClockWentBack")
            two.evaluate("given.used.clockChecked()")
            self.assertEqual(two.evaluate(add, [other, until]), "InvitationEnded")
            self.assertIs(two.evaluate(add, [other, until + 1_000]), True)

    def test_topics_in_the_order_of_the_protocol(self):
        # Beyond U+FFFF, the order of JavaScript is not the order of the bytes: a wrong one is refused by the module.
        topics = ["\U0001f3b2", "\uff5e", "a", "ab", "\u00e9"]
        for page in self.phones():
            page.evaluate("(terms) => void follow(words.listen({ ...given, terms }))", topics)
            self.assertEqual(page.evaluate("[...link.terms]"), sorted(topics, key=str.encode))

    def test_a_page_and_a_program(self):
        page = self.page(1, "iPad Pro 11")
        page.evaluate("""() => { follow(words.listen({ ...given, terms: ["sum"] }));
          link.subscribe("sum", (list) => list.reduce((x, y) => x + y, 0), { answers: true }); }""")
        with subprocess.Popen(["node", str(HERE / "peer.mjs")], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, encoding="utf-8") as program:
            def tell(**what):
                program.stdin.write(json.dumps(what) + "\n")
                program.stdin.flush()

            heard = {}
            lines = []
            threading.Thread(target=lambda: [lines.append(json.loads(line)) for line in program.stdout], daemon=True).start()
            tell(invite=page.evaluate("link.invite"))
            yes = False
            for _ in range(500):
                while lines:
                    line = lines.pop(0)
                    if "text" in line:
                        page.evaluate("(t) => link.receive(t)", line["text"])
                    else:
                        heard.update(line)
                for text in page.evaluate("out.splice(0)"):
                    tell(text=text)
                if not yes and "code" in heard and page.evaluate("digits"):
                    self.assertEqual(heard["code"], page.evaluate("digits"))
                    page.evaluate("answer(true)")
                    tell(yes=True)
                    yes = True
                if "sum" in heard:
                    break
                page.wait_for_timeout(10)
            self.assertEqual(heard.get("sum"), 6)
            self.assertEqual(page.evaluate("link.peer.person"), False)
            program.stdin.close()

    def test_a_failed_load_says_so_and_may_be_asked_again(self):
        for page in self.phones():
            page.route("**/*.wasm", lambda route: route.fulfill(status=404, body=""))
            page.reload()
            asked = "import('/browser.js').then((m) => m.default()).then((w) => typeof w.listen, (e) => e.message)"
            self.assertIn("404", page.evaluate(asked))
            page.unroute("**/*.wasm")
            self.assertEqual(page.evaluate(asked), "function")

    def test_the_whole_protocol_comes_with_the_words(self):
        for page in self.phones():
            self.assertEqual(page.evaluate("words.steps.connectionOf('ab'.repeat(16)).length > 0 && typeof words.steps.Resumed"), "function")


if __name__ == "__main__":
    unittest.main()
