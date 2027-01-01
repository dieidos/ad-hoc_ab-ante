"""The reference host holds the rules it says it holds (``spec/18-hosting.md``): one trial per fault."""
import sys
import threading
import time
import unittest
from concurrent.futures import ThreadPoolExecutor
from dataclasses import replace
from http.client import HTTPConnection
from pathlib import Path
from unittest import mock
from urllib.parse import urlsplit

ROOT = Path(__file__).resolve().parents[4]
for folder in ("examples/reference-server", "examples/reference-peer"):
    sys.path.insert(0, str(ROOT / folder))

from meeting_host import REPLIES_MAX, Room, serve  # noqa: E402
from meeting_peer import Peer, now  # noqa: E402

from ad_hoc_ab_ante_http import Reply, to_wire  # noqa: E402
from ad_hoc_ab_ante_http.client import Answered, HeldMessage, _signed, read, read_held  # noqa: E402


def reply(post, ticket, message, at):
    return _signed(post, ticket, "reply", to_wire(message), at)


class ReferenceHost(unittest.TestCase):
    def setUp(self):
        self.room = Room()
        door = serve(self.room)
        self.base = door.__enter__()
        self.addCleanup(door.__exit__, None, None, None)
        self.key = self.room.invite("Alice")

    def peer(self, key=None):
        return Peer(self.base, key or self.key, "Alice")

    def question(self, peer):
        return read(peer.post, peer.ticket, "ab_ante", None, now()).messages[0]

    def refused(self, call, code="ATTACHMENT_REFUSED"):
        with self.assertRaises(Answered) as answered:
            call()
        self.assertEqual(answered.exception.code, code)

    def test_h1_one_invitation_gives_one_seat_to_calls_sent_together(self):
        def attempt(_):
            try:
                return self.peer()
            except Answered as answered:
                self.assertEqual(answered.code, "SESSION_FULL")
                return None
        with ThreadPoolExecutor(4) as four:
            self.assertEqual(sum(p is not None for p in four.map(attempt, range(4))), 1)

    def test_h2_a_seat_comes_back_once_and_the_question_is_not_asked_twice(self):
        peer = self.peer()
        peer.vote("yes", False)
        self.assertTrue(peer.close())
        self.refused(peer.close)
        again = self.peer()
        self.assertEqual(read(again.post, again.ticket, "ab_ante", None, now()).messages, ())
        self.refused(self.peer, "SESSION_FULL")
        self.refused(lambda: self.peer("room/dk_nobody"))

    def test_h5_reading_does_not_erase(self):
        peer = self.peer()
        self.assertEqual(self.question(peer), self.question(peer))

    def test_h9_the_same_reply_again_gets_the_same_answer(self):
        peer = self.peer()
        q = self.question(peer)
        yes = Reply("r-1", q.id, q.answer, "accept", "yes", None, "generated")
        reply(peer.post, peer.ticket, yes, now())
        reply(peer.post, peer.ticket, yes, now())
        self.assertEqual(len(self.room.board), 1)
        self.refused(lambda: reply(peer.post, peer.ticket, replace(yes, expected="no"), now()))
        self.refused(lambda: reply(peer.post, peer.ticket, replace(yes, id="r-2"), now()))

    def test_h10_cancelling_decides_nothing(self):
        peer = self.peer()
        q = self.question(peer)
        reply(peer.post, peer.ticket, Reply("r-1", q.id, q.answer, "cancel", None, None, "generated"), now())
        self.assertEqual(self.question(peer), q)
        self.assertEqual(peer.vote("no", False), "no")

    def test_cancelling_for_ever_does_not_fill_the_host(self):
        peer = self.peer()
        q = self.question(peer)
        with self.assertRaises(Answered):
            for n in range(REPLIES_MAX + 1):
                reply(peer.post, peer.ticket, Reply(f"r-{n}", q.id, q.answer, "cancel", None, None, "generated"), now())
        seat, = self.room.seats.values()
        self.assertEqual(len(seat.replies), REPLIES_MAX)

    def test_leaving_and_coming_back_does_not_start_the_count_again(self):
        with mock.patch("meeting_host.CALLS_MAX", 5):
            for _ in range(2):
                peer = self.peer()
                peer.updates()
                peer.updates()
                peer.close()
            peer = self.peer()
            peer.updates()
            self.refused(peer.updates)
        self.assertEqual(len(self.room.seen), 5)

    def test_the_deadline_erases_without_anybody_calling(self):
        room = Room(lifetime=1)
        room.invite("Alice")
        with serve(room):
            for _ in range(40):
                if room.closed:
                    break
                time.sleep(0.05)
            self.assertTrue(room.closed)
            self.assertEqual((room.seats, room.board), ({}, []))

    def test_declining_closes_the_question_and_not_the_ticket(self):
        peer = self.peer()
        q = self.question(peer)
        peer.vote("skip", False)
        self.refused(lambda: reply(peer.post, peer.ticket,
                                   Reply("r-9", q.id, q.answer, "accept", "yes", None, "generated"), now()))
        self.assertEqual(peer.updates(), [])

    def test_h11_the_board_keeps_whose_hand_it_was(self):
        self.peer().vote("yes", False)
        self.assertEqual([kept.provenance for kept in self.room.board], ["generated"])

    def test_a210_the_host_keeps_fingerprints_and_no_key_ticket_or_identifier(self):
        peer = self.peer()
        self.question(peer)
        kept = [*self.room.seats, *self.room.members, *self.room.seen]
        self.assertTrue(all(isinstance(k, bytes) and len(k) == 32 for k in kept))
        state = repr((self.room.seats, self.room.members, self.room.seen))
        for said in (self.key, peer.ticket.attachment):
            self.assertNotIn(said, state)

    def test_a_cursor_unknown_is_said_by_its_name_and_only_to_who_signed(self):
        peer = self.peer()
        self.refused(lambda: read(peer.post, peer.ticket, "ad_hoc", "lost", now()), "READ_LAPSED")
        stranger = replace(peer.ticket, secret="whsec_" + "A" * 43 + "=")
        self.refused(lambda: read(peer.post, stranger, "ad_hoc", "lost", now()))

    def held(self, peer, cursor=None, stop=lambda: False):
        """A held read by the library's own client, over a real connection."""
        def opening(url, headers, body):
            target = urlsplit(url)
            conn = HTTPConnection(target.hostname, target.port, timeout=5)
            conn.request("POST", target.path, body.encode(), headers)
            response = conn.getresponse()
            if response.status != 200:
                return response.status, iter([response.read().decode()])
            return 200, (line.decode() for line in response)
        return read_held(opening, peer.ticket, "ad_hoc", cursor, now, stop=stop, sleep=lambda _: None)

    def test_a_held_read_gives_what_comes_and_resumes_after_its_cursor(self):
        reader, writer = self.peer(), self.peer(self.room.invite("Bob"))
        late = threading.Timer(0.3, lambda: self.vote_as(writer, "Bob", "no"))
        late.start()
        first = next(e for e in self.held(reader) if isinstance(e, HeldMessage))
        self.assertEqual((first.message.author, first.message.content), ("Bob", "no"))
        again = next(e for e in self.held(reader) if isinstance(e, HeldMessage))
        self.assertEqual((again.id, again.cursor), (first.id, first.cursor))
        self.vote_as(reader, "Alice", "yes")
        after = next(e for e in self.held(reader, first.cursor) if isinstance(e, HeldMessage))
        self.assertEqual(after.message.author, "Alice")

    def vote_as(self, peer, name, choice):
        peer.name = name
        peer.vote(choice, False)

    def test_a_held_read_ends_with_its_ticket_and_a_second_takes_its_place(self):
        peer = self.peer()
        member, = self.room.members.values()

        def stream():
            token = member.stream = object()
            return self.room._events(member, token, "ad_hoc", None)
        first = stream()
        self.assertEqual(next(first), ": \n")
        second = stream()
        self.assertEqual(next(second), ": \n")
        self.assertEqual(list(first), [])
        self.assertTrue(peer.close())
        self.assertEqual(list(second), [])

    def test_a_captured_call_does_not_pass_twice(self):
        peer = self.peer()
        q = self.question(peer)
        sent = []

        def post(url, headers, body):
            sent.append((url, headers, body))
            return peer.post(url, headers, body)
        reply(post, peer.ticket, Reply("r-1", q.id, q.answer, "cancel", None, None, "generated"), now())
        self.assertEqual(peer.post(*sent[0])[0], 400)
        self.assertEqual(sent[0][2], to_wire(Reply("r-1", q.id, q.answer, "cancel", None, None, "generated")))


if __name__ == "__main__":
    unittest.main()
