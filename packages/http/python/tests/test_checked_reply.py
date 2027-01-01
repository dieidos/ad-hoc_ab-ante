"""The local decision must precede every transmission."""
import base64
import secrets
import sys
import unittest
from dataclasses import replace
from pathlib import Path
from unittest.mock import Mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from ad_hoc_ab_ante_http import Refused, Reply, Solicitation, to_wire
from ad_hoc_ab_ante_http.client import Attachment, checked_reply, receive


class CheckedReplyTest(unittest.TestCase):
    def setUp(self):
        self.peer = Attachment("https://peer.example", "room/ticket",
                               "whsec_" + base64.b64encode(secrets.token_bytes(32)).decode())
        self.ask = Solicitation("q", "review", ("role", "reviewer"), "your_turn",
                                ("yes", "no"), 101, "remind", None, "t", None)
        self.choice = Reply("r", "q", "t", "accept", "yes", None, "generated")
        self.post = Mock(return_value=(200, '{"ok":true}'))

    def test_exact_bytes(self):
        approve = Mock(return_value=True)
        checked_reply(self.post, self.peer, self.ask, self.choice, authorize=approve, clock=lambda: 100)
        self.post.assert_called_once()
        url, headers, body = self.post.call_args.args
        approve.assert_called_once_with(url, self.peer.attachment, body)
        self.assertEqual(body, to_wire(self.choice))
        self.assertEqual(receive(headers, body, self.peer.secret, 100)[1], self.choice)

    def test_wrong_question_or_unexpected_value(self):
        approve = Mock(return_value=True)
        for changes in (dict(answer="other"), dict(solicitation="other"), dict(expected="maybe"),
                        dict(codes=(("extra", "one"),)), dict(outcome="decline")):
            with self.assertRaises(Refused):
                checked_reply(self.post, self.peer, self.ask, replace(self.choice, **changes),
                              authorize=approve, clock=lambda: 100)
        approve.assert_not_called()
        self.post.assert_not_called()

    def test_refusal_and_changed_recipient(self):
        for policy in (lambda *_: False, lambda *_: "yes",
                       lambda url, ticket, body: ticket == self.peer.attachment):
            with self.assertRaises(Refused):
                checked_reply(self.post, replace(self.peer, attachment="room/other"),
                              self.ask, self.choice, authorize=policy, clock=lambda: 100)
        self.post.assert_not_called()

    def test_expired_before_or_during_approval(self):
        for times in ([101], [100, 101]):
            with self.assertRaises(Refused):
                checked_reply(self.post, self.peer, self.ask, self.choice,
                              authorize=lambda *_: True, clock=iter(times).__next__)
        self.post.assert_not_called()
