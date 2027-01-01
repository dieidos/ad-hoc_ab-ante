"""A222 — what a message builds on: the bytes, the fingerprint, and what is refused."""
import json
import unittest
from dataclasses import replace
from pathlib import Path

from ad_hoc_ab_ante_http import Mention, Notice, Refused, Statement, fingerprint, from_wire, to_wire

_FILE = Path(__file__).resolve().parents[4] / "conformity" / "http-vectors.txt"
V = dict(line.split("=", 1) for line in _FILE.read_text(encoding="utf-8").splitlines()
         if "=" in line and not line.startswith("#"))


class Link(unittest.TestCase):
    def test_the_bytes_and_the_fingerprints_are_those_of_the_file(self):
        for name in ("a", "b", "reply", "statement"):
            m = from_wire(V[f"link.{name}"])
            self.assertEqual(to_wire(m), V[f"link.{name}"])
            self.assertEqual(fingerprint(m), V[f"link.{name}.fingerprint"])
        self.assertEqual(V["link.a.fingerprint"], V["link.b.fingerprint"])

    def test_what_is_refused_is_refused_by_its_name(self):
        for k in (k for k in V if k.startswith("link.refused.")):
            why, text = json.loads(V[k])
            with self.assertRaises(Refused) as caught:
                from_wire(text)
            self.assertEqual(caught.exception.what, why, k)

    def test_one_byte_changed_in_the_message_mentioned_shows(self):
        said = from_wire(V["link.statement"])
        mention = Mention(said.id, fingerprint(said), "supports")
        self.assertTrue(mention.holds(said))
        self.assertFalse(mention.holds(replace(said, content=said.content + "!")))
        self.assertFalse(mention.holds(replace(said, salt=None)))

    def test_a_message_without_a_salt_cannot_be_mentioned(self):
        for m in (Statement("m", "s", "a", "yes", "x"), Notice("n", "x", "f")):
            with self.assertRaises(Refused) as caught:
                fingerprint(m)
            self.assertEqual(caught.exception.what, "salt")


if __name__ == "__main__":
    unittest.main()
