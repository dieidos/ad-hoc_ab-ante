"""The whole protocol from Python (needs `wasmtime`, and `packages/build.py` run once)."""
import copy
import gc
import json
import pickle
import subprocess
import sys
import threading
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "packages/link/python"))
from ad_hoc_ab_ante_link import steps as p  # noqa: E402

T0 = 1_700_000_000


def vectors(name):
    lines = (ROOT / "conformity" / name).read_text(encoding="utf-8").splitlines()
    return dict(l.split("=", 1) for l in lines if "=" in l and not l.startswith("#"))


Z, E, H = vectors("zone-vectors.txt"), vectors("envelope-vectors.txt"), vectors("http-vectors.txt")


def invitation(host):
    old = json.loads(Z["agreement.wire"])["host"]
    return Z["meeting.invitation"].replace(old["key"], host.key()).replace(old["exchange"], host.exchange())


def met():
    """A whole meeting: host, guest, terms, seat."""
    host = p.Host("a1" * 16)
    card = invitation(host)
    host.open(card, T0 + 100, nature="person", now=T0)
    guest = p.Guest(card, "guest", T0 + 100, nature="person", now=T0)
    a = host.arrive(guest.first(), now=T0)
    b = guest.receive(a["envelope"], now=T0)
    c = host.receive(b["envelope"], now=T0)
    d = guest.receive(c["envelope"], now=T0)
    assert b["next"] == "spend" and c["digits"] == d["digits"] and len(c["digits"]) == 6
    host.receive(guest.confirm(True), now=T0)
    host.confirm(a["guest"], True)
    seat = guest.receive(host.seat(a["guest"], now=T0)["envelope"], now=T0)
    return host.member(seat["guest"]), guest.member(), p.invitation_terms(card), seat


def view(terms, own, seat):
    v = p.View(terms, own)
    for k in ("host", "guest", "admit"):
        assert v.receive(seat[k], now=T0)
    return v


class Package(unittest.TestCase):
    def refused(self, name, f, *a, **k):
        with self.assertRaises(p.Refused) as e:
            f(*a, **k)
        if name:
            self.assertTrue(e.exception.name.startswith(name), e.exception.name)

    def test_two_devices_meet_speak_come_back_and_leave(self):
        host, guest, terms, seat = met()
        sealed = host.seal("héllo", T0 + 900)
        self.assertNotIn("héllo", sealed)
        self.assertEqual(guest.open(sealed, now=T0 + 1), "héllo")
        self.refused("Double", guest.open, sealed, now=T0 + 1)

        mine, theirs = view(terms, guest.key(), seat), view(terms, host.key(), seat)
        kept = guest.keep(mine, bytes(range(32)), 1, "beside", now=T0 + 2)
        self.refused(None, p.Resumed, kept, bytes(range(1, 33)), 0, now=T0 + 2)
        again = p.Resumed(kept, bytes(range(32)), 1, now=T0 + 2)
        self.assertEqual((again.beside(), again.count()), ("beside", 1))
        back, seen = again.member(), again.view()
        self.assertIsNone(again.member())
        self.refused("Double", back.open, sealed, now=T0 + 2)
        here = p.connection_of("n" * 22)
        answer = back.come_back(seen, host.ask_return(here, now=T0 + 2), here, now=T0 + 2)
        self.assertEqual(host.came_back(theirs, answer, now=T0 + 2), {"key": guest.key(), "connection": here})

        message = Z["judge.statement"]
        theirs.allowed(guest.key(), message, host.key(), now=T0)
        self.assertTrue(theirs.receive(back.withdraw(terms, now=T0 + 3), now=T0 + 3))
        self.refused(None, theirs.allowed, guest.key(), message, host.key(), now=T0 + 3)
        self.refused(None, p.View.restored(theirs.state()).allowed, host.key(), message, guest.key(), now=T0 + 3)

    def test_different_digits_end_the_meeting(self):
        host = p.Host("a1" * 16)
        card = invitation(host)
        host.open(card, T0 + 100, nature="person", now=T0)
        guest = p.Guest(card, "guest", T0 + 100, nature="person", now=T0)
        b = guest.receive(host.arrive(guest.first(), now=T0)["envelope"], now=T0)
        guest.receive(host.receive(b["envelope"], now=T0)["envelope"], now=T0)
        self.refused("NotRecognised", guest.confirm, False)
        self.refused(None, guest.member)

    def test_the_shared_vectors(self):
        secret, seed = (bytes.fromhex(E[f"envelope.{k}"]) for k in ("recipient_secret", "sender_secret"))
        sender, to, wire = bytes.fromhex(E["envelope.sender"]), E["envelope.recipient"], E["envelope.wire"]
        self.assertEqual(p.signing_public(seed), sender)
        p.verify_envelope(wire)
        self.assertEqual(p.open_envelope(wire, secret, sender, to, now=50).decode(), E["envelope.matter"])
        self.refused(None, p.open_envelope, wire, secret, sender, to, now=101)
        self.refused(None, p.open_envelope, wire, secret, sender, "person:p-2", now=50)
        bad = {k: w for k, w in E.items() if k.startswith("envelope.refused_wire.")}
        self.assertGreater(len(bad), 10)
        for name, w in bad.items():
            with self.subTest(name):
                self.refused(None, p.verify_envelope, w)
        # The same bytes drawn give the same envelope, byte for byte.
        drawn = [bytes.fromhex(E[f"envelope.{k}"]) for k in ("ephemeral_secret", "nonce")]
        made = p._ask("seal", None, E["envelope.matter"].encode(), to, 100, "proceed", p.exchange_public(secret), seed, *drawn)
        self.assertEqual(made, wire)
        mine = p.seal_envelope(b"\0\xff", to, 100, "proceed", p.exchange_public(secret), seed)
        self.assertEqual(p.open_envelope(mine, secret, sender, to, now=50), b"\0\xff")

    def test_a_signed_call(self):
        with p.Signer("whsec_" + "QUFB" * 8) as s:
            signed = s.sign("m-1", T0, "{}")
            s.verify("m-1", str(T0), signed, "{}", now=T0)
            self.refused(None, s.verify, "m-1", str(T0), signed, "{ }", now=T0)
            self.refused(None, s.verify, "m-1", str(T0), signed, "{}", now=T0 + 3600)
        self.refused("Closed", s.sign, "m-1", T0, "{}")

    def test_keys_do_not_leave_and_a_dropped_object_is_gone(self):
        host = p.Host()
        for f in (copy.copy, copy.deepcopy, pickle.dumps):
            with self.assertRaises(TypeError):
                f(host)
        at = host._id
        del host
        gc.collect()
        self.refused("Call", p._ask, "MeetingHost.key", at)
        with self.assertRaises(TypeError):
            p.Member()

    def test_what_is_not_a_text_stops_nothing(self):
        for bad in ("", "é", "\0", "\ud800", None, 3, "x" * 300_000):
            self.refused(None, p.invitation_terms, bad)
        self.assertEqual(len(p.Host().key()), 64)

    def test_several_threads(self):
        host, guest, _, _ = met()
        wrong = []

        def one(n):
            for i in range(20):
                text = f"{n}-{i}"
                if guest.open(host.seal(text, T0 + 900), now=T0) != text:
                    wrong.append(text)
        threads = [threading.Thread(target=one, args=(n,)) for n in range(6)]
        [t.start() for t in threads]
        [t.join() for t in threads]
        self.assertEqual(wrong, [])

    def test_python_meets_node(self):
        """The guest is in Node, in another process, through the Node package."""
        order = ["node", str(ROOT / "packages/link/node/test/guest.mjs")]
        with subprocess.Popen(order, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, encoding="utf-8") as node:
            def tell(**what):
                node.stdin.write(json.dumps(what) + "\n")
                node.stdin.flush()

            def hear():
                return json.loads(node.stdout.readline())
            host = p.Host("a1" * 16)
            card = invitation(host)
            host.open(card, T0 + 100, nature="person", now=T0)
            tell(invitation=card, now=T0)
            a = host.arrive(hear()["envelope"], now=T0)
            tell(envelope=a["envelope"])
            c = host.receive(hear()["envelope"], now=T0)
            tell(envelope=c["envelope"])
            told = hear()
            self.assertEqual(told["digits"], c["digits"])
            host.receive(told["envelope"], now=T0)
            host.confirm(a["guest"], True)
            seat = host.seat(a["guest"], now=T0)
            tell(envelope=seat["envelope"])
            me = host.member(seat["guest"])
            tell(envelope=me.seal("de Python à Node", T0 + 900))
            self.assertEqual(me.open(hear()["envelope"], now=T0), "Node a lu : de Python à Node")
            node.stdin.close()
            self.assertEqual(node.wait(20), 0)


if __name__ == "__main__":
    unittest.main()
