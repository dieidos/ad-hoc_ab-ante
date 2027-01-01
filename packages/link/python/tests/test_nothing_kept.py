"""The agreement keeps nothing: one known sentence passes, the link ends, and the sentence is looked for (chapter 16, trial 3).

The road is the relay of `examples/two-devices`, over real HTTP. Each search is first tried where it must find something. What a person, or
the program that uses the package, wrote down on its own is out of reach: that is the commitment, and nothing here can try it.
"""
import base64
import contextlib
import gc
import io
import json
import os
import sys
import tempfile
import threading
import time
import unittest
import urllib.request
import weakref
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
sys.path[:0] = [str(ROOT / "packages/link/python"), str(ROOT / "examples/two-devices")]
import serve  # noqa: E402
from ad_hoc_ab_ante_link import Refused, connect, listen, steps, terms  # noqa: E402

SENTENCE = "the orange heron reads at noon"
PURPOSE = "Two blue kettles, on a boat."


def forms(raw: bytes) -> list:
    """Bytes as they may lie somewhere: as they are, in hexadecimal, and in base64 wherever they begin."""
    inside = [base64.b64encode(b"\0" * n + raw)[4 if n else 0:-4] for n in range(3)]
    return [raw, raw.hex().encode(), *inside]


def found(where: bytes, text: str = SENTENCE) -> bool:
    return any(form in where for form in [*forms(text.encode()), text.encode("utf-16-le")])


def module_memory() -> bytes:
    """All the memory of the WebAssembly module, freed parts included."""
    m = steps._module
    return bytes(m._memory.read(m._store, 0, m._memory.data_len(m._store)))


def files(folder: str) -> dict:
    return {str(p): p.read_bytes() for p in Path(folder).rglob("*") if p.is_file()}


class Drawn:
    """`os`, for `steps`, that remembers what it drew: the private keys of both sides come from there, and from nowhere else."""

    def __init__(self):
        self.all = []

    def __getattr__(self, name):
        return getattr(os, name)

    def urandom(self, n):
        self.all.append(os.urandom(n))
        return self.all[-1]

    def in_memory(self) -> set:
        """Which 32 bytes among those drawn lie in the module, at any place a key may have been taken from."""
        memory = module_memory()
        return {(i, at) for i, drawn in enumerate(self.all) for at in range(0, len(drawn) - 31, 8)
                if any(form in memory for form in forms(drawn[at:at + 32]))}


class Used:
    def __init__(self):
        self.all = ""

    def read(self, until=None):
        return self.all

    def add(self, line, until):
        new = line not in self.all
        self.all += line + "\n"
        return new


class NothingKept(unittest.TestCase):
    def setUp(self):
        # Whatever would be written lands in one empty folder, and whatever would be said in `log`.
        self.folder, self.log = tempfile.TemporaryDirectory(), io.StringIO()
        self.addCleanup(self.folder.cleanup)
        self.before = (os.getcwd(), {k: os.environ.get(k) for k in ("HOME", "USERPROFILE", "TMPDIR", "TEMP", "TMP")})
        os.chdir(self.folder.name)
        os.environ.update({k: self.folder.name for k in self.before[1]})
        self.addCleanup(self.back)
        for said in (contextlib.redirect_stdout(self.log), contextlib.redirect_stderr(self.log)):
            said.__enter__()
            self.addCleanup(said.__exit__, None, None, None)
        serve.rooms.clear()
        self.relay = serve.Server(("localhost", 0), serve.Relay)
        threading.Thread(target=self.relay.serve_forever, args=(0.05,), daemon=True).start()
        self.addCleanup(self.relay.server_close)
        self.addCleanup(self.relay.shutdown)

    def back(self):
        os.chdir(self.before[0])
        for name, value in self.before[1].items():
            os.environ.pop(name) if value is None else os.environ.update({name: value})

    def http(self, path, body=None):
        host, port = self.relay.server_address[:2]  # the address it took: a name may be looked up for seconds, at each call
        asked = urllib.request.Request(f"http://{host}:{port}{path}", body and body.encode(), {"content-type": "application/json"})
        with urllib.request.urlopen(asked, timeout=10) as answer:
            return json.load(answer)

    def meet(self, **more):
        """Two sides through the relay, and `carry`, that brings each what waits for it."""
        room, read = {}, {"host": 0, "guest": 0}
        host = listen(lambda t: self.http(f"/room/{room['is']}/guest", t), terms=["chat", "ask"], purpose=PURPOSE, **more, confirm=lambda _: True)
        room["is"] = self.http("/room", host.invite)["room"]
        invite = self.http(f"/room/{room['is']}")["invitation"]
        guest = connect(invite, lambda t: self.http(f"/room/{room['is']}/host", t), confirm=lambda _: True, used=Used())

        def carry():
            moved = True
            while moved:
                moved = False
                for name, side in (("host", host), ("guest", guest)):
                    for text in self.http(f"/room/{room['is']}/{name}/{read[name]}")["envelopes"]:
                        read[name], moved = read[name] + 1, True
                        side.receive(text)
        carry()
        self.assertEqual((host.state, guest.state), ("open", "open"))
        return host, guest, carry, room["is"]

    def test_the_search_finds_what_is_there(self):
        for text in (SENTENCE, f"..{SENTENCE}..", f".{SENTENCE}"):
            for lying in (text.encode(), text.encode().hex().encode(), base64.b64encode(text.encode()), text.encode("utf-16-le")):
                self.assertTrue(found(lying), lying)
        self.assertFalse(found(b"the orange heron"))

    def test_the_sentence_is_nowhere_once_the_link_ends(self):
        host, guest, carry, room = self.meet()
        self.assertIn("Both agree to keep nothing of what passes, once it ends.", "\n".join(terms(host.invite)["says"]))
        self.assertEqual(terms(host.invite)["keeps"], [])
        heard = []
        host.subscribe("chat", heard.append)
        host.subscribe("ask", lambda q: q, answers=True)
        guest.publish("chat", SENTENCE)
        answer = guest.call("ask", SENTENCE)
        carry()
        self.assertEqual((heard, answer.result(1)), ([SENTENCE], SENTENCE))
        # Handed over, it is no longer in the module, though the link lasts. The purpose is: the search is not blind.
        self.assertFalse(found(module_memory()), "the module still holds the sentence")
        self.assertTrue(found(module_memory(), PURPOSE))
        # The relay holds the envelopes, and never the sentence.
        held = json.dumps(serve.rooms).encode()
        self.assertIn(b'\\"sealed\\"', held)
        self.assertFalse(found(held))
        guest.publish("chat", SENTENCE)  # on its way when the link ends
        guest.close()
        carry()
        self.assertEqual((host.state, guest.state), ("closed", "closed"))
        self.assertFalse(found(module_memory()), "the module still holds the sentence")
        self.assertFalse(found(module_memory(), PURPOSE), "the module still holds the agreement")
        self.assertFalse(found(json.dumps(serve.rooms).encode()), "the relay holds the sentence")
        for side in (host, guest):
            self.assertFalse(found(repr({k: v for k, v in vars(side).items() if k != "_fns"}).encode()), "a link holds the sentence")
        self.assertEqual(files(self.folder.name), {}, "a file was written")
        self.assertEqual(self.log.getvalue(), "", "something was said in a log")

    def test_a_text_that_grew_in_the_module_leaves_nothing(self):
        # Each line end is written `\\n`: the module copies the text as it reads it, and takes a larger block again and again.
        host, guest, carry, room = self.meet()
        heard = []
        host.subscribe("chat", heard.append)
        guest.publish("chat", SENTENCE + "\n" * 300)
        self.assertFalse(found(module_memory()), "the module still holds what it sealed")
        carry()
        self.assertEqual(heard, [SENTENCE + "\n" * 300])
        self.assertFalse(found(module_memory()), "the module still holds what it opened")

    def test_no_private_key_stays_once_the_link_ends(self):
        for ends, more in (("a side closes", {}), ("the hour comes", {"lasts": 4})):
            with self.subTest(ends):
                steps.os = drawn = Drawn()
                self.addCleanup(setattr, steps, "os", os)
                host, guest, carry, room = self.meet(**more)
                host.subscribe("ask", lambda q: q, answers=True)
                answer = guest.call("ask", SENTENCE)
                carry()
                self.assertEqual(answer.result(1), SENTENCE)
                # The control: two keys a side, to sign and to open, and the search finds the four while the link lasts.
                self.assertEqual(len(drawn.in_memory()), 4)
                if more:
                    time.sleep(4.4)  # and nobody touches the links
                else:
                    guest.close()
                    carry()
                self.assertEqual(drawn.in_memory(), set(), "the module still holds a private key")
                self.assertEqual((host.state, guest.state), ("closed", "closed"))

    def left(self, what):
        """Two sides on a road in this program, then `what`, then nobody holds them any more. Gives what would still find them."""
        way, road = {"a": [], "b": []}, {"cut": False}

        def send(to):
            def carry(text):
                if road["cut"]:
                    raise OSError("the road")
                way[to].append(text)
            return carry
        a = listen(send("b"), terms=["chat"], purpose=PURPOSE, confirm=lambda _: True)
        b = connect(a.invite, send("a"), confirm=lambda _: True, used=Used())

        def carry():
            while way["a"] or way["b"]:
                for name, side in (("a", a), ("b", b)):
                    texts, way[name][:] = way[name][:], []
                    for text in texts:
                        side.receive(text)
        carry()
        self.assertEqual((a.state, b.state), ("open", "open"))
        self.assertTrue(found(module_memory(), PURPOSE))
        what(a, b, carry, road)
        return weakref.ref(a), weakref.ref(b)

    def test_a_link_that_nobody_holds_leaves_nothing_at_once(self):
        """Neither side was closed, and Python's collector is stopped: a link held by its own letters, or by an error, would stay with its keys."""
        def said(a, b, carry, road):
            b.publish("chat", SENTENCE)

        def read(a, b, carry, road):
            a.subscribe("chat", lambda _: None)
            b.publish("chat", SENTENCE)
            carry()

        def asked(a, b, carry, road):
            a.subscribe("chat", lambda q: q, answers=True)
            b.publish("chat", SENTENCE)
            answer = b.call("chat", 1)
            carry()
            self.assertEqual(answer.result(1), 1)

        def waits(a, b, carry, road):
            b.call("chat", 1)

        def back(a, b, carry, road):
            b.publish("chat", SENTENCE)
            b.back()

        def refused(a, b, carry, road):
            road["cut"] = True
            with self.assertRaises(OSError):
                b.publish("chat", SENTENCE)
            with self.assertRaises(OSError):
                b.call("chat", 1)
            with self.assertRaises(Refused):
                a.publish("other", 1)

        def told(a, b, carry, road):
            b.publish("chat", SENTENCE)
            road["cut"] = True
            b.onerror = lambda e: None
            b.back()
        gc.collect()
        gc.disable()
        self.addCleanup(gc.enable)
        for what in (said, read, asked, waits, back, refused, told):
            with self.subTest(what.__name__):
                steps.os = drawn = Drawn()
                self.addCleanup(setattr, steps, "os", os)
                self.assertEqual([side() for side in self.left(what)], [None, None])
                with self.assertRaises(Refused):  # the module zeroes what nobody holds at its next use, whatever it is
                    steps.invitation_terms("")
                self.assertEqual(drawn.in_memory(), set(), "the module still holds a private key")
                self.assertFalse(found(module_memory(), PURPOSE), "the module still holds the agreement")

    def test_an_envelope_the_relay_kept_opens_no_more(self):
        host, guest, carry, room = self.meet()
        heard, told = [], []
        host.subscribe("chat", heard.append)
        guest.publish("chat", SENTENCE)
        kept = list(serve.rooms[room]["host"])[-1]  # the relay keeps it back: the host never had it
        # The control: it is read while the link lasts, and once only.
        host.receive(kept), host.receive(kept)
        self.assertEqual(heard, [SENTENCE])
        member = host._member
        guest.close()
        host.close()
        host.receive(kept)
        with self.assertRaises(Refused) as e:
            member.open(kept)
        self.assertEqual(e.exception.name, "Closed")
        # The next link of the same two draws other keys.
        again = listen(lambda t: None, terms=["chat"], confirm=lambda _: True)
        again.onerror = told.append
        again.receive(kept)
        self.assertEqual((heard, len(told)), ([SENTENCE], 1))

    def test_the_relay_forgets_a_room_at_its_time_though_nobody_calls(self):
        room = self.http("/room", "an invitation")["room"]
        time.sleep(0.2)
        self.assertIn(room, serve.rooms)
        serve.rooms[room]["until"] = time.monotonic()
        for _ in range(100):
            if not serve.rooms:
                break
            time.sleep(0.02)
        self.assertEqual(serve.rooms, {})


if __name__ == "__main__":
    unittest.main()
