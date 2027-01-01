"""The receipt (chapter 17): the bytes of the file, what is refused, and what a reader is told, piece by piece."""
import base64
import json
import unittest
from dataclasses import replace
from pathlib import Path

from ad_hoc_ab_ante_http import NAME_MAX, SENTENCE_MAX, Piece, Refused, fingerprint, from_wire, to_wire

_FILE = Path(__file__).resolve().parents[4] / "conformity" / "http-vectors.txt"
V = dict(line.split("=", 1) for line in _FILE.read_text(encoding="utf-8").splitlines() if line.startswith("receipt."))


class AReceipt(unittest.TestCase):
    def test_it_has_the_bytes_and_the_fingerprint_of_the_file_and_a_mention_holds_to_it(self):
        self.assertEqual(to_wire(from_wire(V["receipt.joiners"])), V["receipt.joiners"])
        for name in ("statement", "verifies"):
            m = from_wire(V[f"receipt.{name}"])
            self.assertEqual(to_wire(m), V[f"receipt.{name}"])
            self.assertEqual(fingerprint(m), V[f"receipt.{name}.fingerprint"])
        said = from_wire(V["receipt.statement"])
        mention, = from_wire(V["receipt.verifies"]).builds_on
        self.assertTrue(mention.holds(said))
        self.assertFalse(mention.holds(replace(said, receipt=replace(said.receipt, how="Otherwise."))))
        self.assertFalse(mention.holds(replace(said, receipt=None)))

    def test_what_is_refused_is_refused_by_its_name_at_reading_and_at_writing(self):
        tried = 0
        for k, line in V.items():
            if k.startswith("receipt.half_"):
                with self.assertRaises(Refused):
                    from_wire(line)
            if k.startswith("receipt.refused."):
                why, text = json.loads(line)
                with self.assertRaises(Refused) as caught:
                    from_wire(text)
                self.assertEqual(caught.exception.what, why, k)
                tried += 1
        self.assertEqual(tried, 52)
        said = from_wire(V["receipt.statement"])

        def named(name, how="a"):
            return to_wire(replace(said, receipt=replace(said.receipt, of=(Piece.of(name, b""),), how=how)))
        with self.assertRaises(Refused) as caught:
            named("../a")
        self.assertEqual(caught.exception.what, "receipt")
        self.assertTrue(named("é" * (NAME_MAX // 2), "a" * SENTENCE_MAX))

    def test_a_reader_is_told_what_its_own_bytes_say_and_nothing_held_is_never_the_same(self):
        receipt = from_wire(V["receipt.statement"]).receipt
        held = {name: base64.b64decode(b) for name, b in json.loads(V["receipt.held"]).items()}
        told = receipt.check(held)
        self.assertEqual([list(one) for one in told.of + told.used], json.loads(V["receipt.checked"]))
        nothing = receipt.check({})
        self.assertEqual({seen for _, seen in nothing.of + nothing.used}, {"not_held"})


if __name__ == "__main__":
    unittest.main()
