"""The Python port replays ``conformity/http-vectors.txt`` — the same bytes as the crate, both ways."""

import json
import os
import sys
import unittest
from dataclasses import replace

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), os.pardir))

from ad_hoc_ab_ante_http import (  # noqa: E402
    SPEC, TOLERANCE_S, Refused, check_expected, comes_in, destination_allowed, from_wire, half, held_event,
    page_from_wire, page_to_wire, secret_from_text, sign, to_wire, verify,
)

HERE = os.path.dirname(os.path.abspath(__file__))
VECTORS = {}
with open(os.path.join(HERE, os.pardir, os.pardir, os.pardir, os.pardir, "conformity", "http-vectors.txt"), encoding="utf-8") as f:
    for line in f.read().splitlines():
        if line.startswith("#") or not line.strip():
            continue
        k, _, v = line.partition("=")
        VECTORS[k] = v


def v(k):
    return VECTORS[k]


class Vectors(unittest.TestCase):
    def test_the_standard_webhooks_example(self):
        secret = secret_from_text(v("sig.secret"))
        ts = int(v("sig.timestamp"))
        self.assertEqual(sign(secret, v("sig.id"), ts, v("sig.body")), v("sig.signature"))
        verify(secret, v("sig.id"), v("sig.timestamp"), v("sig.signature"), v("sig.body"), ts)

    def test_rotation_tamper_and_staleness(self):
        secret = secret_from_text(v("sig.secret"))
        ts = int(v("sig.timestamp"))
        header = "v1,AAAA " + v("sig.signature")
        verify(secret, v("sig.id"), v("sig.timestamp"), header, v("sig.body"), ts)
        with self.assertRaises(Refused) as r:
            verify(secret, v("sig.id"), v("sig.timestamp"), header, "{}", ts)
        self.assertEqual(r.exception.refusal, "Unsigned")
        for now in (ts + TOLERANCE_S + 1, ts - TOLERANCE_S - 1):
            with self.assertRaises(Refused) as r:
                verify(secret, v("sig.id"), v("sig.timestamp"), v("sig.signature"), v("sig.body"), now)
            self.assertEqual(r.exception.refusal, "Stale")

    def test_every_kind_both_ways_its_half_and_direction(self):
        kinds = [("wire.notice", "ab_ante", False), ("wire.solicitation", "ab_ante", False),
                 ("wire.solicitation_role", "ab_ante", False), ("wire.solicitation_codes", "ab_ante", False), ("wire.statement", "ad_hoc", False),
                 ("wire.reply", "ad_hoc", True), ("wire.reply_codes", "ad_hoc", True), ("wire.observation", "ad_hoc", True), ("wire.ask", "ad_hoc", True)]
        for key, h, incoming in kinds:
            m = from_wire(v(key))
            self.assertTrue(v(key).startswith('{"spec":"%s",' % SPEC), key)
            self.assertEqual(to_wire(m), v(key), key)
            self.assertEqual(half(m), h, key)
            self.assertEqual(comes_in(m), incoming, key)

    def test_a_page_both_ways(self):
        self.assertEqual(page_to_wire(page_from_wire(v("wire.page"))), v("wire.page"))

    def test_strict_reading_names_what(self):
        for key, what in [("refuse.extra_key", "wire keys"), ("refuse.other_spec", "spec"),
                          ("refuse.unknown_kind", "kind"), ("refuse.by_hand", "provenance"),
                          ("refuse.ask_generated", "provenance"), ("refuse.reply_empty_codes", "codes"),
                          ("refuse.solicitation_empty_codes", "codes"), ("refuse.solicitation_zero_bound", "codes"),
                          ("refuse.reply_codes_key_underscore", "codes"),
                          ("refuse.observation_codes_key_underscore", "codes"),
                          ("refuse.ask_codes_key_underscore", "codes")]:
            with self.assertRaises(Refused) as r:
                from_wire(v(key))
            self.assertEqual((r.exception.refusal, r.exception.what), ("Malformed", what), key)

    def asked(self):
        return page_from_wire(v("wire.page")).messages[1]

    def test_a_reply_against_the_solicitation_it_answers(self):
        reply = from_wire(v("wire.reply"))
        self.assertEqual(reply.codes, ())
        check_expected(reply, self.asked())
        for bad in (replace(reply, expected="maybe"), replace(reply, outcome="decline")):
            with self.assertRaises(Refused) as r:
                check_expected(bad, self.asked())
            self.assertEqual(r.exception.refusal, "Unexpected")
        check_expected(replace(reply, outcome="decline", expected=None), self.asked())

    def test_a214_codes_only_under_the_keys_and_bounds_named(self):
        reply = from_wire(v("wire.reply_codes"))
        self.assertEqual(reply.codes, (("idea", "i-12"), ("path", "3-7-9"), ("reaction", "joy")))
        bounded = replace(self.asked(), expected=(reply.expected,), codes=(("idea", 8), ("path", 5), ("reaction", 3)))
        check_expected(reply, bounded)
        cases = [replace(bounded, codes=())] + [(bounded, c) for c in (
            (("idea", "i-12"), ("path", "3-7-9-1")), (("idea", "i 12"),), (("idea", "i-\u00e9"),), (("idea", "i\x07"),),
            (("other", "x"),))]
        for case in cases:
            asked, codes = (case, reply.codes) if not isinstance(case, tuple) else case
            with self.assertRaises(Refused, msg=repr(codes)) as r:
                check_expected(replace(reply, codes=codes), asked)
            self.assertEqual(r.exception.refusal, "Unexpected")

    def test_a214_a_solicitation_names_its_codes_absent_when_empty(self):
        base = self.asked()
        self.assertNotIn('"codes"', to_wire(base))
        named = replace(base, codes=(("idea", 8), ("reaction", 3)))
        wire = to_wire(named)
        self.assertIn('"expected":["yes","no"],"codes":{"idea":8,"reaction":3},"expiry":', wire)
        self.assertEqual(from_wire(wire), named)
        for bad in ('{}', '{"idea":0}', '{"idea":-1}', '{"idea":1.5}', '{"idea":"8"}', '{"idea":true}', '{"":8}', '[]',
                    'null'):
            with self.assertRaises(Refused, msg=bad) as r:
                from_wire(wire.replace('"codes":{"idea":8,"reaction":3}', '"codes":' + bad))
            self.assertEqual((r.exception.refusal, r.exception.what), ("Malformed", "codes"), bad)

    def test_a212_held_events_have_the_bytes_of_the_file(self):
        import json
        secret = secret_from_text(v("sig.secret"))
        ts = int(v("sig.timestamp"))
        for kind in ("notice", "solicitation", "statement"):
            message = self.asked() if kind == "solicitation" else from_wire(v("wire." + kind))
            event = held_event(secret, v("sig.id"), ts, message, "c-41")
            self.assertEqual(event, json.loads(v("held." + kind)), kind)
            data = json.loads(event.split("\n")[2][len("data: "):])
            verify(secret, data["webhook-id"], data["webhook-timestamp"], data["webhook-signature"], data["body"], ts)
        notice = from_wire(v("wire.notice"))
        for msg_id, cursor, what in (("w-1", "", "cursor"), ("w-1", "c-41\nid: c-0", "cursor"),
                                     ("w-1", "c-41\r", "cursor"), ("", "c-41", "id")):
            with self.assertRaises(Refused) as r:
                held_event(secret, msg_id, 1, notice, cursor)
            self.assertEqual((r.exception.refusal, r.exception.what), ("Malformed", what), repr(cursor))

    def test_a214_the_file_s_replies_against_wire_solicitation_codes(self):
        asked = from_wire(v("wire.solicitation_codes"))
        check_expected(from_wire(v("wire.reply_codes")), asked)
        for key in ("check.unexpected_key", "check.too_long", "check.not_printable"):
            with self.assertRaises(Refused, msg=key) as r:
                check_expected(from_wire(v(key)), asked)
            self.assertEqual(r.exception.refusal, "Unexpected")

    def test_a214_a_key_of_codes_begins_with_a_letter_or_a_digit(self):
        for key in ("_x", "-x", "x y", "\u00e9"):
            wire = v("wire.solicitation_codes").replace('"codes":{', '"codes":{' + json.dumps(key) + ":3,")
            with self.assertRaises(Refused, msg=key) as r:
                from_wire(wire)
            self.assertEqual((r.exception.refusal, r.exception.what), ("Malformed", "codes"))

    def test_a218_every_reader_refuses_a_key_of_an_observation_s_or_an_ask_s_codes_the_rule_refuses(self):
        for name in ("wire.observation", "wire.ask"):
            for key in ("__proto__", "_x", "-x", "x y", "\u00e9", ""):
                wire = v(name).replace('"codes":{', '"codes":{' + json.dumps(key) + ':"x",')
                with self.assertRaises(Refused, msg=f"{name} {key}") as r:
                    from_wire(wire)
                self.assertEqual((r.exception.refusal, r.exception.what), ("Malformed", "codes"))
            self.assertEqual(to_wire(from_wire(v(name))), v(name))

    def test_a218_every_writer_refuses_a_key_the_rule_refuses_whatever_the_kind(self):
        for name in ("wire.solicitation_codes", "wire.reply_codes", "wire.observation", "wire.ask"):
            m = from_wire(v(name))
            self.assertEqual(to_wire(m), v(name), name)
            value = 3 if m.kind == "solicitation" else "x"
            for key in ("__proto__", "_x", "-x", "x y", "\u00e9", ""):
                with self.assertRaises(Refused, msg=f"{name} {key}") as r:
                    to_wire(replace(m, codes=tuple(sorted(m.codes + ((key, value),)))))
                self.assertEqual((r.exception.refusal, r.exception.what), ("Malformed", "codes"))

    def test_a212_the_file_s_cursors_with_cr_and_nul_are_refused(self):
        import json
        secret = secret_from_text(v("sig.secret"))
        notice = from_wire(v("wire.notice"))
        for key in ("refuse.cursor_cr", "refuse.cursor_nul"):
            with self.assertRaises(Refused, msg=key) as r:
                held_event(secret, "w-1", 1, notice, json.loads(v(key)))
            self.assertEqual((r.exception.refusal, r.exception.what), ("Malformed", "cursor"))

    def test_a215_a_secret_is_24_to_64_bytes_once_decoded(self):
        import base64
        for key in ("refuse.secret_short", "refuse.secret_long"):
            with self.assertRaises(Refused) as r:
                secret_from_text(v(key))
            self.assertEqual((r.exception.refusal, r.exception.what), ("Malformed", "secret"), key)
        self.assertEqual(len(secret_from_text(v("sig.secret"))), 24)
        for n, ok in ((23, False), (24, True), (64, True), (65, False), (0, False)):
            text = "whsec_" + base64.b64encode(bytes([7]) * n).decode()
            if ok:
                self.assertEqual(len(secret_from_text(text)), n)
            else:
                with self.assertRaises(Refused, msg=n):
                    secret_from_text(text)

    def test_destinations(self):
        # An IPv4 address is written with dashes in the vector (A31); `-` reads as `.`.
        for ip in v("dest.allowed").split(","):
            self.assertTrue(destination_allowed(ip.replace("-", ".")), ip)
        for ip in v("dest.refused").split(","):
            self.assertFalse(destination_allowed(ip.replace("-", ".")), ip)


if __name__ == "__main__":
    unittest.main()
