"""The client side of ``packages/http/python``, against a consumer stub that verifies like a consumer: every signed call
checked as received, a key admitted only by its header, a lapsed cursor refused by its name."""

import json
import os
import re
import sys
import unittest
from urllib.parse import urlparse

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), os.pardir))

from ad_hoc_ab_ante_http import Refused, secret_from_text, sign, verify  # noqa: E402
from ad_hoc_ab_ante_http.client import (  # noqa: E402
    Answered, Attachment, ask, attach_by_key, detach_by_key, observe, read, read_held, receive, reply,
)

HERE = os.path.dirname(os.path.abspath(__file__))
# The vector's own secret (the Standard Webhooks example), read from the file — never written here (A31).
with open(os.path.join(HERE, os.pardir, os.pardir, os.pardir, os.pardir, "conformity", "http-vectors.txt"), encoding="utf-8") as f:
    SIGNING = next(line.partition("=")[2] for line in f.read().splitlines() if line.startswith("sig.secret="))
NOW = 1_700_000_000
PAGE = '{"spec":"ad-hoc-ab-ante-http/1","messages":[],"cursor":"c-3"}'
BASE = "https://consumer.example/base"


def stub():
    seen = []

    def post(url, headers, body):
        path = urlparse(url).path[len("/base/"):]
        seen.append((path, dict(headers), body))
        out = lambda status, b: (status, json.dumps(b))  # noqa: E731
        if path.startswith("key/"):
            if headers.get("x-ab-ante-key") != "cab/dk_1":
                return out(401, {"code": "ATTACHMENT_REFUSED"})
            if path == "key/attach":
                return out(200, {"ticket": "tk-1", "attachment": "cab/tk-1", "secret": SIGNING})
            return out(200, {"detached": True})
        verify(secret_from_text(SIGNING), headers["webhook-id"], headers["webhook-timestamp"],
               headers["webhook-signature"], body, NOW)
        if path == "read":
            return out(410, {"code": "READ_LAPSED"}) if json.loads(body)["cursor"] == "c-0" else out(200, {"page": PAGE})
        return out(200, {"ok": True})

    return post, seen


class Client(unittest.TestCase):
    def in_clear(self, call, what):
        with self.assertRaises(Refused, msg=what) as why:
            call()
        self.assertEqual((why.exception.refusal, why.exception.what), ("Malformed", "address"), what)

    def test_an_address_passes_or_is_refused_as_the_shared_list_says(self):
        with open(os.path.join(HERE, os.pardir, os.pardir, os.pardir, os.pardir, "conformity", "addresses.txt"), encoding="utf-8") as f:
            lines = [re.sub(r"(\d+)-(\d+)-(\d+)-(\d+)", r"\1.\2.\3.\4", line).split("\t") for line in f.read().splitlines() if line and not line.startswith("#")]
        for passes, base in lines:
            told = []

            def post(url, _headers, _body):
                told.append(url)
                return 200, '{"detached":true}'
            if passes == "yes":
                self.assertTrue(detach_by_key(post, base, "cab/dk_1", "cab/tk-1"), base)
            else:
                self.in_clear(lambda: detach_by_key(post, base, "cab/dk_1", "cab/tk-1"), base)
            self.assertEqual(len(told), int(passes == "yes"), base)
        self.assertEqual([sum(p == word for p, _ in lines) for word in ("yes", "no")], [9, 28])

    def test_no_call_leaves_in_clear_and_an_observation_goes_only_where_a_call_may(self):
        told = []

        def post(url, _headers, _body):
            told.append(url)
            return 200, "{}"
        a = Attachment("http://consumer.example/base", "cab/tk-1", SIGNING, "observe")
        o = {"id": "o", "space": "s", "codes": {}, "provenance": "generated", "now": NOW}
        for name, call in {
            "attach": lambda: attach_by_key(post, a.base, "cab/dk_1", platform="webhook", endpoint=None, spaces=[], ab_ante="pull", ad_hoc="pull"),
            "detach": lambda: detach_by_key(post, a.base, "cab/dk_1", a.attachment),
            "read": lambda: read(post, a, "ad_hoc", None, NOW),
            "reply": lambda: reply(post, a, id="r", solicitation="m", answer="t", outcome="decline", expected=None, now=NOW),
            "ask": lambda: ask(post, a, id="a", space="s", request="raised_hand", codes={}, now=NOW),
            "observe": lambda: observe(post, a, **o),
            "held": lambda: list(read_held(post, a, "ab_ante", None, lambda: NOW)),
        }.items():
            self.in_clear(call, name)
        self.assertEqual(told, [])
        safe = lambda path: Attachment("https://consumer.example/base", "cab/tk-1", SIGNING, path)  # noqa: E731
        for path in ("http://other.example/o", "HTTP://other.example/o", "http://localhost@other.example/", "ftp://other.example/o"):
            self.in_clear(lambda: observe(post, safe(path), **o), path)
        self.assertEqual(told, [])
        for path in ("../o", "//other.example/o", "http://localhost:8080/o"):
            observe(post, safe(path), **o)
        self.assertEqual(told, ["https://consumer.example/o", "https://other.example/o", "http://localhost:8080/o"])

    def test_a_platform_subscribes_reads_replies_asks_and_unsubscribes(self):
        post, seen = stub()
        a = attach_by_key(post, BASE, "cab/dk_1", platform="n8n", endpoint=None, spaces=["board.solicitation"],
                          ab_ante="pull", ad_hoc="pull")
        self.assertEqual(a, Attachment(BASE, "cab/tk-1", SIGNING))
        self.assertEqual(read(post, a, "ab_ante", None, NOW).cursor, "c-3")
        self.assertEqual(seen[-1][2], '{"half":"ab_ante","cursor":null}')
        reply(post, a, id="r-1", solicitation="msg-2", answer="tok-1", outcome="accept", expected="yes", now=NOW)
        ask(post, a, id="a-1", space="board.solicitation:x", request="raised_hand", codes={"person": "pt-1"}, now=NOW)
        self.assertTrue(detach_by_key(post, a.base, "cab/dk_1", a.attachment))
        self.assertEqual([s[0] for s in seen], ["key/attach", "read", "reply", "ask", "key/detach"])
        self.assertTrue(all(s[1]["x-ab-ante-attachment"] == "cab/tk-1" for s in seen[1:4]))

    def test_the_reply_body_is_the_typescript_client_s_bytes(self):
        post, seen = stub()
        a = Attachment(BASE, "cab/tk-1", SIGNING)
        reply(post, a, id="r-1", solicitation="msg-2", answer="tok-1", outcome="accept", expected=None, now=NOW)
        self.assertEqual(seen[0][2], '{"spec":"ad-hoc-ab-ante-http/1","kind":"reply","id":"r-1","solicitation":"msg-2",'
                                     '"answer":"tok-1","outcome":"accept","expected":null,"sentence":null,'
                                     '"provenance":"dictated"}')

    def test_a_reply_carries_its_codes_ascending_between_expected_and_sentence(self):
        post, seen = stub()
        a = Attachment(BASE, "cab/tk-1", SIGNING)
        reply(post, a, id="r-2", solicitation="msg-2", answer="tok-1", outcome="accept", expected="yes", now=NOW,
              codes={"reaction": "joy", "idea": "i-12"})
        self.assertIn('"expected":"yes","codes":{"idea":"i-12","reaction":"joy"},"sentence":null', seen[0][2])

    def test_a_wrong_key_and_a_lapsed_cursor_are_refused_by_their_names(self):
        post, _ = stub()
        with self.assertRaises(Answered) as e:
            attach_by_key(post, BASE, "cab/dk_x", platform="zapier", endpoint="https://hooks.example/h",
                          spaces=["board.effect"], ab_ante="push", ad_hoc="pull")
        self.assertEqual(e.exception.code, "ATTACHMENT_REFUSED")
        with self.assertRaises(Answered) as e:
            read(post, Attachment(BASE, "cab/tk-1", SIGNING), "ab_ante", "c-0", NOW)
        self.assertEqual((e.exception.status, e.exception.code), (410, "READ_LAPSED"))

    def test_a_push_is_received_as_sent_and_a_tampered_one_is_refused(self):
        body = '{"spec":"ad-hoc-ab-ante-http/1","kind":"notice","id":"msg-1","space":"board.solicitation:d","fingerprint":"ab"}'
        headers = {"Webhook-Id": "w-1", "Webhook-Timestamp": str(NOW),
                   "Webhook-Signature": sign(secret_from_text(SIGNING), "w-1", NOW, body)}
        msg_id, m = receive(headers, body, SIGNING, NOW)
        self.assertEqual((msg_id, m.kind), ("w-1", "notice"))
        with self.assertRaises(Refused):
            receive(headers, body.replace("ab", "cd"), SIGNING, NOW)

    def test_an_observation_goes_to_the_path_the_attachment_named_and_nowhere_without_one(self):
        seen = []

        def post(url, headers, body):
            seen.append((url, dict(headers), body))
            if url.endswith("/key/attach"):
                return 200, json.dumps({"attachment": "cab/tk-1", "secret": SIGNING, "observe": "../shadow"})
            verify(secret_from_text(SIGNING), headers["webhook-id"], headers["webhook-timestamp"],
                   headers["webhook-signature"], body, NOW)
            return 200, json.dumps({"ok": True, "status": "observed"})

        a = attach_by_key(post, "https://consumer.example/api/zdr/sortie", "cab/dk_1", platform="n8n", endpoint=None,
                          spaces=["board.effect"], ab_ante="pull", ad_hoc="pull")
        self.assertEqual(a.observe, "../shadow")
        out = observe(post, a, id="o-1", space="board.effect", codes={"tool": "invoices_create", "person": "pt-1"},
                      provenance="generated", now=NOW)
        self.assertEqual(out["status"], "observed")
        self.assertEqual(seen[1][0], "https://consumer.example/api/zdr/shadow")
        self.assertIn('"codes":{"person":"pt-1","tool":"invoices_create"}', seen[1][2])
        with self.assertRaises(Answered) as e:
            observe(post, Attachment(a.base, a.attachment, a.secret), id="o-2", space="board.effect", codes={},
                    provenance="generated", now=NOW)
        self.assertEqual(e.exception.code, "NO_OBSERVATION_DOOR")
        self.assertEqual(len(seen), 2)


if __name__ == "__main__":
    unittest.main()
