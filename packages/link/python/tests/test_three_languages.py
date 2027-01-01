"""The twelve words between two processes, for each pair of languages and in both directions, then each language alone against
`conformity/link-vectors.txt` (once `packages/build.py` has run).

The Rust side is built before: `cargo build -p ad-hoc-ab-ante-link --example peer`. Its path is given in `AB_ANTE_RUST_PEER`; without
it, the pairs that need it are skipped, and say so."""
import base64
import json
import os
import queue
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from concurrent.futures import ThreadPoolExecutor
from itertools import product
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "packages/link/python"))
from ad_hoc_ab_ante_link import connect, listen, steps, terms  # noqa: E402

VECTORS = [line.split("=", 1) for line in (ROOT / "conformity/link-vectors.txt").read_text(encoding="utf-8").splitlines() if line[:1] not in ("", "#")]
RUST = os.environ.get("AB_ANTE_RUST_PEER", "")
STARTS = {
    "Python": [sys.executable, str(ROOT / "packages/link/python/tests/peer.py")],
    "Node": ["node", str(ROOT / "packages/link/node/test/peer.mjs")],
    "Rust": [RUST],
}


class Side:
    def __init__(self, name, language, heard):
        self.process = subprocess.Popen(STARTS[language], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, encoding="utf-8")
        self.told, self.one = {}, threading.Lock()

        def listen():
            for line in self.process.stdout:
                heard.put((name, json.loads(line)))
            heard.put((name, None))
        self.reader = threading.Thread(target=listen, daemon=True)
        self.reader.start()

    def tell(self, **what):
        with self.one:  # a link may speak from its own thread
            self.process.stdin.write(json.dumps(what) + "\n")
            self.process.stdin.flush()

    def end(self):
        self.process.stdin.close()
        code = self.process.wait(20)
        self.reader.join(20)
        self.process.stdout.close()
        return code


class ThreeLanguages(unittest.TestCase):
    def meet(self, host, guest):
        heard = queue.Queue()
        sides = {"a": Side("a", host, heard), "b": Side("b", guest, heard)}
        try:
            options = {"from_host": ["heard"], "from_guest": ["up"], "people": True, "person": True, "enter": 300, "reversible": True, "keeps": [
                {"what": "a \"list\"", "by": "host", "use": "é"}, {"what": "b", "by": "guest", "use": "c", "until": int(time.time()) + 90_000}]}
            sides["a"].tell(listen=["été 🌿", "a \"b\"", "sum"], options=options)
            closing, long = False, "é🌿\"\n" * 5_000
            while not all("closed" in s.told for s in sides.values()):
                name, said = heard.get(timeout=30)
                self.assertIsNotNone(said, f"{name} stopped")
                side, other = sides[name], sides["b" if name == "a" else "a"]
                if "text" in said:
                    other.tell(text=said["text"])
                    continue
                side.told.update(said)
                if "short" in said:
                    other.tell(short=said["short"], person=True)
                if "code" in said:
                    side.tell(yes=True)
                if "open" in said and name == "a":
                    side.tell(publish=["heard", long])  # many letters
                if not closing and all("sum" in s.told for s in sides.values()) and "heard" in sides["b"].told:
                    closing = True
                    sides["b"].tell(close=True)
            a, b = sides["a"].told, sides["b"].told
            self.assertEqual(a["code"], b["code"])
            self.assertEqual(a["says"], b["says"])  # the person reads the same sentences on both sides
            self.assertEqual((a["sum"], b["sum"]), ([2, 4, 6], [2, 4, 6]))
            self.assertEqual((b["heard"], a["ended"], b["ended"]), (long, "other", "left"))
            self.assertEqual((a["refused"], "error" in a, "error" in b), ("OneWay", False, False))  # the host may not listen where it alone speaks
            self.assertEqual([s.end() for s in sides.values()], [0, 0])
        finally:
            for side in sides.values():
                side.process.kill()

    def test_each_pair_in_both_directions(self):
        for host, guest in product(STARTS, STARTS):
            with self.subTest(host=host, guest=guest):
                if "Rust" in (host, guest) and not RUST:
                    self.skipTest("AB_ANTE_RUST_PEER is not given")
                self.meet(host, guest)


    def cut(self, host, guest, at, alone=False):
        """The road loses its text number `at`, and all that follow until it comes back; or, `alone`, that one only. Gives how many letters
        the guest refused because they came before the one that opens its side: they are read later, in their turn."""
        heard = queue.Queue()
        sides, count, lost = {"a": Side("a", host, heard), "b": Side("b", guest, heard)}, 0, None
        long, early = "é🌿\"\n" * 2_000, 0
        try:
            sides["a"].tell(listen=["heard"])
            while not ("heard" in sides["a"].told and "heard" in sides["b"].told):
                if lost and time.monotonic() > lost:
                    lost = False
                    for side in sides.values():
                        side.tell(back=True)
                try:
                    name, said = heard.get(timeout=0.05 if lost else 20)
                except queue.Empty:
                    self.assertTrue(lost, f"nothing more came: {[s.told for s in sides.values()]}")
                    continue
                self.assertIsNotNone(said, f"{name} stopped")
                side, other = sides[name], sides["b" if name == "a" else "a"]
                if "text" in said:
                    count += 1
                    if count == at:
                        lost = time.monotonic() + 0.2
                    if count != at if alone else not lost:
                        other.tell(text=said["text"])
                    continue
                if name == "b" and "open" not in side.told and said == {"error": 'Malformed("step")'}:
                    early += 1  # on a slow machine, a letter leaves during the cut and comes after it
                    continue
                self.assertFalse(side.told.keys() & said.keys(), f"twice: {said.keys()}")
                side.told.update(said)
                if "invite" in said:
                    other.tell(invite=said["invite"])
                if "code" in said:
                    side.tell(yes=True)
                if "open" in said:
                    side.tell(publish=["heard", long if name == "a" else "short"])
            self.assertIs(lost, False)
            self.assertEqual((sides["b"].told["heard"], sides["a"].told["heard"]), (long, "short"))
            self.assertFalse({"error", "refused"} & (sides["a"].told.keys() | sides["b"].told.keys()))
            self.assertEqual([s.end() for s in sides.values()], [0, 0])
            return early
        finally:
            for side in sides.values():
                side.process.kill()

    def test_a_letter_that_comes_before_the_one_that_opens_is_read_in_its_turn(self):
        languages = [name for name in STARTS if name != "Rust" or RUST]
        with ThreadPoolExecutor(4) as some:
            tried = {(name, at): some.submit(self.cut, name, name, at, alone=True) for name in languages for at in range(1, 10)}
        for name in languages:
            with self.subTest(language=name):
                self.assertGreater(sum(tried[name, at].result() for at in range(1, 10)), 0)  # this trial does meet the case

    def test_each_pair_goes_on_after_a_cut_wherever_it_falls(self):
        languages = [name for name in STARTS if name != "Rust" or RUST]
        places = [(host, guest, at) for host, guest in product(languages, languages) for at in range(1, 13)]
        with ThreadPoolExecutor(4) as some:  # each place is two processes, that mostly wait
            tried = {place: some.submit(self.cut, *place) for place in places}
        for place, done in tried.items():
            with self.subTest(host=place[0], guest=place[1], at=place[2]):
                done.result()

    def test_one_folder_for_all_the_languages_uses_each_invitation_once(self):
        languages = [name for name in STARTS if name != "Rust" or RUST]
        heard, until = queue.Queue(), int(time.time()) + 900
        sides = {name: Side(name, name, heard) for name in languages}
        with tempfile.TemporaryDirectory() as folder:
            try:
                for i in range(40):  # all at once, each time
                    for side in sides.values():
                        side.tell(used=[folder, f"{i:064x}", until])
                added = [heard.get(timeout=30)[1]["added"] for _ in range(40 * len(sides))]
            finally:
                for side in sides.values():
                    side.end()
            self.assertEqual((added.count(True), added.count(False)), (40, 40 * (len(sides) - 1)))
            self.assertEqual(sorted(os.listdir(folder)), [f"{i:064x}" for i in range(40)])


class Bare:
    """The other side, that says what it wants: it meets as the package does, then writes and reads each `content` itself."""

    def __init__(self, language):
        self.heard = queue.Queue()
        self.tried = Side("tried", language, self.heard)
        self.told, self.left, self.last = [], [], None
        self.codes = []

    def meet(self, topics=None, invite=None):
        send = lambda t: self.tried.tell(text=t)  # noqa: E731
        if topics:
            self.link = listen(send, terms=topics, reversible=True)
            self.tried.tell(invite=self.link.invite)
        else:
            self.link = connect(invite, send)
        self.link.oncode = self.codes.append
        yes = False
        while self.link.state != "open" or {"open": True} not in self.told:
            self.step()
            if self.codes and not yes and any("code" in t for t in self.told):
                yes = True
                self.link.confirm(True)
                self.tried.tell(yes=True)
        self.told.clear()

    def step(self):
        _, said = self.heard.get(timeout=10)
        if said is None:
            raise AssertionError("it stopped")
        if "text" not in said:
            self.told.append(said)
        elif self.link.state == "open":
            inside = json.loads(self.link._member.hear(said["text"]))
            if "back" in inside:  # where the other side is: the link of this side reads it, and answers by itself
                self.link._do(lambda _: self.link._service(inside))
                return
            self.link._do(lambda _: self.read_one())
            if inside["no"] != self.link._heard:
                raise AssertionError(f"letter {inside['no']} came instead of {self.link._heard}")
            if "gesture" in inside:
                self.link._view.receive(inside["gesture"])
                return
            message = json.loads(inside["message"])
            self.left.append([message["space"], json.loads(message["content"])])
        else:
            self.link.receive(said["text"])

    def read_one(self):
        """The link of this side counts the letter, so that it tells the other side what was read."""
        self.link._heard += 1
        self.link._unsaid += 1
        self.link._read_at = time.monotonic()

    def say(self, topic, content):
        self.write(topic, json.dumps(content))

    def write(self, topic, content):
        message = {"spec": "ad-hoc-ab-ante-http/1", "kind": "statement", "id": os.urandom(16).hex(),
                   "session_id": json.loads(self.link.agreement)["zone"], "author": self.link._side, "content": content, "space": topic}
        with self.link._lock:
            self.link._said += 1
            text = self.link._seal({"no": self.link._said, "heard": self.link._heard, "message": json.dumps(message, ensure_ascii=False, separators=(",", ":"))})
        self.tried.tell(text=text)

    def expect(self, told, left):
        """These, and nothing else: a last call and its answer show that nothing more was coming."""
        while len(self.told) < len(told) or len(self.left) < len(left):
            self.step()
        end = os.urandom(16).hex()
        self.say("echo", {"call": end})
        while not self.left or self.left[-1][1].get("reply") != end:
            self.step()
        self.left.pop()
        found = self.told[:], self.left[:]
        self.told.clear(), self.left.clear()
        return found


class Vectors(unittest.TestCase):
    TOPICS = ["echo", "fails", "heard", "nobody"]

    def replay(self, language):
        side = Bare(language)
        try:
            side.meet(topics=self.TOPICS)
            for name, value in VECTORS:
                with self.subTest(language=language, name=name):
                    getattr(self, name.split(".")[0])(side, value)
            self.leave_and_meet_again(side)
            self.assertEqual(side.tried.end(), 0)
        finally:
            side.tried.process.kill()

    def story(self, side, value):
        step = json.loads(value)
        if "do" in step:
            side.tried.tell(**step["do"])
        if "comes" in step:
            topic, content = json.loads(json.dumps(step["comes"]).replace('"ID"', json.dumps(side.last)))
            side.say(topic, content)
        told, left = [step["told"]] if "told" in step else [], [step["leaves"]] if "leaves" in step else []
        found, gone = side.expect(told, left)
        if gone and "call" in gone[0][1]:
            side.last = gone[0][1]["call"]
            self.assertRegex(side.last, "^[0-9a-f]{32}$")
            gone[0][1]["call"] = "ID"
        self.assertEqual((found, gone), (told, left))

    def invitation(self, side, value):
        t = json.loads(value)["offer"]
        self.assertEqual(terms(value)["topics"], t["spaces"])  # it accepts only the text it would write; Node and Rust do the same in their own trials

    def raw(self, side, value):
        content, refused = json.loads(value)
        call = '"call"' in content
        side.write("echo", content)
        left = [["echo", {"reply": "0" * 31 + "9", "error": True}]] if call else []
        self.assertEqual(side.expect([1], left), ([{"error": refused}], left))

    def same(self, side, value):
        side.tried.tell(publish=["heard", json.loads(value)])
        self.assertEqual(side.expect([], [1]), ([], [["heard", {"data": json.loads(value)}]]))
        call = os.urandom(16).hex()
        side.say("echo", {"call": call, "data": json.loads(value)})
        self.assertEqual(side.expect([], [1]), ([], [["echo", {"reply": call, "data": json.loads(value)}]]))

    def most(self, side, value):
        one, most, longest, over = json.loads(value)
        for count, of in ((most, 1), (most + 1, 2), (longest, 64)):
            side.tried.tell(publish=["heard", one * count])
            told, left = side.expect([], [1] * of)
            if left[0][1] == {"data": one * count}:
                self.assertEqual((told, of), ([], 1))
                continue
            self.assertEqual((told, [(topic, content["piece"]) for topic, content in left]), ([], [("heard", [i + 1, of]) for i in range(of)]))
            parts = [base64.urlsafe_b64decode(content["text"] + "==") for _, content in left]
            self.assertEqual({len(part) for part in parts[:-1]} - {self.ROOM}, set())
            self.assertEqual(json.loads(b"".join(parts)), {"data": one * count})
            side.link.publish("heard", one * count)  # and it reads as many
            self.assertEqual(side.expect([1], []), ([{"heard": one * count}], []))
        side.tried.tell(publish=["heard", one * (longest + 1)])
        self.assertEqual(side.expect([1], []), ([{"refused": "TooLong", "over": over}], []))

    def room(self, side, value):
        self.ROOM = int(value)

    def short(self, side, value):
        pass  # each language reads and writes these in its own trials

    def leave_and_meet_again(self, side):
        old = side.link.agreement
        side.tried.tell(close=True)
        while side.link.state != "closed" or not any("closed" in t for t in side.told):
            side.step()
        side.told.clear(), side.codes.clear()
        side.tried.tell(again=True)
        while not side.told:
            side.step()
        invite = side.told.pop()["invite"]
        said = terms(invite, kept=[old])
        self.assertEqual((said["topics"], said["reversible"], said["cites"]), (self.TOPICS, True, steps.agreement_fingerprint(old)))
        side.meet(invite=invite)
        new = json.loads(side.link.agreement)
        self.assertEqual({k for k, v in json.loads(old).items() if new[k] != v}, {"zone", "host", "ends"} - ({"ends"} if new["ends"] == json.loads(old)["ends"] else set()))
        call = "0" * 32
        side.say("echo", {"call": call, "data": "again"})  # the functions are the same
        self.assertEqual(side.expect([], [1]), ([], [["echo", {"reply": call, "data": "again"}]]))

    def test_node(self):
        self.replay("Node")

    def test_python(self):
        self.replay("Python")

    @unittest.skipUnless(RUST, "AB_ANTE_RUST_PEER is not given")
    def test_rust(self):
        self.replay("Rust")


if __name__ == "__main__":
    unittest.main()
