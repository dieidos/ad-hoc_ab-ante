"""The host module holds the rules of ``spec/18-hosting.md``, over both stores, by the library's own client."""
import os
import sqlite3
import sys
import tempfile
import threading
import unittest
from concurrent.futures import ThreadPoolExecutor
from dataclasses import replace
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve()
sys.path[:0] = [str(HERE.parents[1]), str(HERE.parents[3] / "http/python")]
import ad_hoc_ab_ante_host as host_module  # noqa: E402
from ad_hoc_ab_ante_http import Notice, Reply, Solicitation, Statement, to_wire  # noqa: E402
from ad_hoc_ab_ante_http.client import (  # noqa: E402
    Answered, HeldMessage, _signed, ask, attach_by_key, detach_by_key, observe, read, read_held,
)
from ad_hoc_ab_ante_http import secret_from_text, sign  # noqa: E402
from ad_hoc_ab_ante_host import Host, MemoryStore, SqliteStore, Unavailable, covers  # noqa: E402

T0 = 1_700_000_000
YES = Reply("r-1", "q-1", "token", "accept", "yes", None, "generated")


#: What nobody writes in good faith.
HOSTILE = [
    '{"ticket":{"toString":null,"valueOf":null}}', '{"ticket":[]}', '{"ticket":{}}', '{"ticket":null}', '{"ticket":"\\ud800"}',
    '{"half":{"toString":null},"cursor":null}', '{"half":"ad_hoc","cursor":[]}', '{"half":[]}', "[]", "null", "1", '"x"', "", "{",
    "[" * 20_000, "9" * 5_000,
    '{"platform":[],"endpoint":null,"spaces":["board"],"ab_ante":"pull","ad_hoc":"pull"}',
    '{"platform":"webhook","endpoint":null,"spaces":[{}],"ab_ante":"pull","ad_hoc":"pull"}',
    '{"platform":"webhook","endpoint":null,"spaces":["board.\\ud800"],"ab_ante":"pull","ad_hoc":"pull"}',
]


class Rules:
    """Every trial below runs once per store."""

    def setUp(self):
        self.time = T0
        self.store = self.new_store()
        self.recorded, self.refusing, self.may = [], False, lambda who, message: True
        self.host = self.new_host()

    def new_host(self):
        def record(who, message, question):
            if self.refusing:
                raise OSError("the disk is full")
            self.recorded.append((who, message))
            return {"kept": len(self.recorded)}
        return Host(self.store, name="room", record=record, allowed=lambda w, m: self.may(w, m),
                    observations=True, clock=lambda: self.time)

    def post(self, url, headers, body):
        return self.host.handle(url[len("https://room.example"):], headers, body)

    def attach(self, key, spaces=("board",)):
        return attach_by_key(self.post, "https://room.example", key, platform="webhook", endpoint=None,
                             spaces=list(spaces), ab_ante="pull", ad_hoc="pull")

    def seated(self, **more):
        key, who = self.host.invite(["board"], until=T0 + 9_000, **more)
        return key, who, self.attach(key)

    def question(self, who, n=1):
        self.host.address(who, Solicitation(f"q-{n}", "board", ("role", "guest"), "check", ("yes", "no"),
                                            T0 + 5_000, "remind", "?", "token", None))

    def said(self, n, space="board"):
        self.host.publish(Statement(f"m-{n}", "s", "a", f"said {n}", space))

    def ids(self, ticket, half="ad_hoc", cursor=None):
        page = read(self.post, ticket, half, cursor, self.time)
        return [m.id for m in page.messages], page.cursor

    def reply(self, ticket, message=YES):
        return _signed(self.post, ticket, "reply", to_wire(message), self.time)

    def refused(self, call, code="ATTACHMENT_REFUSED"):
        with self.assertRaises(Answered) as answered:
            call()
        self.assertEqual(answered.exception.code, code)

    def test_h1_calls_sent_together_take_one_seat(self):
        key, _ = self.host.invite(["board"], until=T0 + 9)

        def attempt(_):
            try:
                return self.attach(key)
            except Answered as answered:
                self.assertEqual(answered.code, "SESSION_FULL")
        with ThreadPoolExecutor(4) as four:
            self.assertEqual(sum(t is not None for t in four.map(attempt, range(4))), 1)

    def test_h2_a_seat_comes_back_once(self):
        key, _, ticket = self.seated()
        self.refused(lambda: self.attach(key), "SESSION_FULL")
        self.assertTrue(detach_by_key(self.post, ticket.base, key, ticket.attachment))
        self.refused(lambda: detach_by_key(self.post, ticket.base, key, ticket.attachment))
        self.attach(key)
        self.refused(lambda: self.attach(key), "SESSION_FULL")

    def test_h4_a_seat_nobody_used_is_freed_early(self):
        key, _, unused = self.seated()
        self.time += 60
        used = self.attach(key)
        self.refused(lambda: self.ids(unused))
        self.ids(used)
        self.time += 600
        self.refused(lambda: self.attach(key), "SESSION_FULL")

    def test_h5_reading_does_not_erase_and_coming_back_does(self):
        _, _, ticket = self.seated()
        for n in (1, 2):
            self.said(n)
        first, cursor = self.ids(ticket)
        self.assertEqual((first, self.ids(ticket)[0]), (["m-1", "m-2"], ["m-1", "m-2"]))
        self.said(3)
        self.assertEqual(self.ids(ticket, cursor=cursor)[0], ["m-3"])
        self.assertEqual(self.ids(ticket, cursor=cursor)[0], ["m-3"], "the same cursor again")
        self.assertEqual(self.ids(ticket)[0], ["m-3"], "the others left the queue")

    def test_an_empty_page_gives_a_cursor_that_misses_nothing(self):
        _, _, ticket = self.seated()
        none, cursor = self.ids(ticket)
        self.said(1)
        self.assertEqual((none, self.ids(ticket, cursor=cursor)[0]), ([], ["m-1"]))

    def test_what_the_window_no_longer_keeps_is_said(self):
        _, _, ticket = self.seated()
        self.host._keep_s = 100
        _, cursor = self.ids(ticket)
        self.said(1)
        self.time += 100
        self.said(2)
        self.refused(lambda: self.ids(ticket, cursor=cursor), "READ_LAPSED")
        self.assertEqual(self.ids(ticket)[0], ["m-2"])

    def test_a_cursor_is_of_no_use_to_another_ticket(self):
        _, _, one = self.seated()
        _, _, other = self.seated()
        self.said(1)
        _, cursor = self.ids(one)
        self.refused(lambda: self.ids(other, cursor=cursor), "READ_LAPSED")

    def test_h7_a_space_covers_its_levels_and_not_its_look_alikes(self):
        self.assertTrue(covers("board.wall", "board.wall") and covers("board.wall", "board.wall:d-1"))
        self.assertFalse(covers("board.wall", "board.wallpaper") or covers("board.wall", "board"))
        _, _, ticket = self.seated()
        self.said(1, "boards")
        self.said(2, "board:d-1")
        self.assertEqual(self.ids(ticket)[0], ["m-2"])
        key, _ = self.host.invite(["board"], until=T0 + 9_000)
        self.refused(lambda: self.attach(key, ["elsewhere"]))

    def test_h8_a_failed_record_leaves_the_question_open(self):
        _, who, ticket = self.seated()
        self.question(who)
        self.ids(ticket)
        self.refusing, before = True, self.everything()
        self.refused(lambda: self.reply(ticket), "UNAVAILABLE")
        self.assertEqual(self.everything(), before, "all or nothing: not even the call is remembered")
        self.assertEqual(self.ids(ticket, "ab_ante")[0], ["q-1"])
        self.refusing = False
        self.assertEqual(self.reply(ticket), {"kept": 1})
        self.assertEqual(self.ids(ticket, "ab_ante")[0], [])

    def everything(self):
        with self.store.open() as kept:
            return {t: kept.all(t) for t in ("invitations", "participants", "tickets", "queues", "questions", "received",
                                             "seen")}

    def test_another_token_does_not_answer(self):
        _, who, ticket = self.seated()
        self.question(who)
        self.refused(lambda: self.reply(ticket, replace(YES, answer="another")))
        self.assertEqual(self.recorded, [])

    def test_h9_the_same_reply_again_and_after_coming_back(self):
        key, who, ticket = self.seated()
        self.question(who)
        self.assertEqual(self.reply(ticket), self.reply(ticket))
        detach_by_key(self.post, ticket.base, key, ticket.attachment)
        again = self.attach(key)
        self.assertEqual(self.reply(again), {"kept": 1})
        self.refused(lambda: self.reply(again, replace(YES, expected="no")))
        self.refused(lambda: self.reply(again, replace(YES, id="r-2")))
        self.assertEqual(len(self.recorded), 1)

    def test_h10_cancelling_decides_nothing_and_leaves_room_to_answer(self):
        _, who, ticket = self.seated()
        self.question(who)
        cancel = replace(YES, outcome="cancel", expected=None)
        for n in range(3):
            self.reply(ticket, replace(cancel, id=f"c-{n}"))
        self.assertEqual(self.ids(ticket, "ab_ante")[0], ["q-1"])
        self.assertEqual(self.reply(ticket)["kept"], 4)

    def test_answering_for_long_refuses_nobody_and_keeps_a_bounded_memory(self):
        _, who, ticket = self.seated()
        with mock.patch.object(host_module, "RECEIVED_MAX", 3):
            for n in range(1, 7):
                self.question(who, n)
                last = replace(YES, id=f"r-{n}", solicitation=f"q-{n}")
                self.assertEqual(self.reply(ticket, last), {"kept": n})
            self.assertEqual(self.reply(ticket, last), {"kept": 6})
            self.refused(lambda: self.reply(ticket))  # forgotten, and its question is closed: never twice
        self.assertEqual((len(self.recorded), len(self.everything()["received"])), (6, 3))
        self.host._keep_s = 0
        self.question(who, 7)
        self.reply(ticket, replace(YES, id="r-7", solicitation="q-7"))
        self.host.sweep()
        self.assertEqual([k["until"] > self.time for _, k in self.everything()["received"]], [True] * 3)

    def test_a_body_beyond_the_bound_is_refused_before_it_is_read(self):
        with mock.patch.object(host_module.json, "loads", side_effect=AssertionError("read")):
            self.assertEqual(self.host.handle("/key/detach", {}, " " * 32_001)[0], 400)
            self.assertEqual(self.host.handle("/key/detach", {}, "é" * 16_001)[0], 400)

    def test_recording_may_publish_while_a_read_is_held(self):
        _, who, ticket = self.seated()
        self.question(who)
        self.ids(ticket)
        with self.store.open() as kept:
            name = kept.all("tickets")[0][0]
        self.host._streams[name] = mine = object()
        stream = self.host._events(name, mine, "ad_hoc", None, self.time + 300)
        self.assertEqual(next(stream), ": \n")
        recording, got = threading.Event(), []

        def record(who, message, question):
            recording.set()
            threading.Event().wait(0.2)  # the stream asks for the store meanwhile
            self.said(9)
            return {}

        def held():
            recording.wait(5)
            self.host._tell()
            got.append(next(stream))
        self.host._record = record
        threads = [threading.Thread(target=held, daemon=True),
                   threading.Thread(target=lambda: self.reply(ticket), daemon=True)]
        for t in threads:
            t.start()
        for t in threads:
            t.join(5)
        self.assertFalse(any(t.is_alive() for t in threads), "each waits for the other")
        self.assertIn("m-9", got[0] if "m-9" in got[0] else next(stream))

    def test_h11_the_provenance_reaches_the_record(self):
        _, who, ticket = self.seated()
        self.question(who)
        self.reply(ticket)
        self.assertEqual(self.recorded, [(who, YES)])

    def test_the_token_is_the_question_s_and_any_ticket_of_the_participant_answers(self):
        key, who, _ = self.seated(seats=2)
        self.question(who)
        self.reply(self.attach(key))
        _, _, stranger = self.seated()
        self.refused(lambda: self.reply(stranger, replace(YES, id="r-9")))

    def test_h12_a_captured_call_does_not_pass_twice(self):
        _, _, ticket = self.seated()
        sent = []

        def post(*said):
            sent.append(said)
            return self.post(*said)
        read(post, ticket, "ad_hoc", None, self.time)
        for later in (0, 299):
            self.time = T0 + later
            self.assertEqual(self.post(*sent[0])[0], 400)

    def test_h13_h14_rights_are_read_when_it_leaves_and_silence_is_a_no(self):
        _, who, ticket = self.seated()
        self.said(1)
        self.question(who)

        def down(who, message):
            raise ConnectionError
        self.may = lambda who, message: False
        self.assertEqual(self.ids(ticket)[0], [])
        self.refused(lambda: self.reply(ticket))
        self.may = down
        self.refused(lambda: self.ids(ticket), "UNAVAILABLE")
        self.may = lambda who, message: True
        self.assertEqual(self.ids(ticket)[0], ["m-1"])

    def test_no_body_stops_the_host_and_none_changes_what_it_keeps(self):
        key, _, ticket = self.seated(seats=2)
        known = self.everything()
        for n, raw in enumerate(HOSTILE):
            signed = {"x-ab-ante-key": key, "x-ab-ante-attachment": ticket.attachment, "webhook-id": f"msg_{n}",
                      "webhook-timestamp": str(T0), "webhook-signature": sign(secret_from_text(ticket.secret), f"msg_{n}", T0, raw)}
            for headers in ({}, signed):
                for path in ("key/attach", "key/detach", "read", "reply", "ask", "observations"):
                    answer = self.host.handle(path, headers, raw)
                    self.assertEqual(answer, (400, '{"code":"ATTACHMENT_REFUSED"}'), (path, raw[:80]))
                self.assertEqual(self.host.hold(headers, raw)[0], 400)
        self.assertEqual(self.everything(), known)

    def test_what_another_language_could_not_read_is_never_kept(self):
        whole = T0 + 9
        for spaces, more in ((["a.\ud800"], {}), ([1], {}), ("board", {}), (["board"], {"until": whole + 0.5}),
                             (["board"], {"until": 2 ** 53}), (["board"], {"seats": 1.5}), (["board"], {"seats": True})):
            with self.assertRaises(ValueError):
                self.host.invite(spaces, **{"until": whole, **more})
        self.assertEqual(self.everything()["invitations"], [])
        _, who, ticket = self.seated()
        self.question(who)

        def nested(levels):
            return {} if levels == 1 else {"in": nested(levels - 1)}
        for answer in ({"a": "\ud800"}, {"\udc00": 1}, {"a": [2 ** 53]}, {"a": 1e300}, {"a": float("nan")}, {"a": object()}, nested(33)):
            self.host._record = lambda *_: answer
            self.refused(lambda: self.reply(ticket), "UNAVAILABLE")
        good = {"a": [2 ** 53 - 1, 0.5, "\U0001f600"], **nested(32)}
        self.host._record = lambda *_: good
        self.assertEqual(self.reply(ticket), good)
        self.host._hour = lambda: T0 + 0.9
        self.host.invite(["board"], until=whole, many=1)
        self.said(1)
        kept = repr({t: rows for t, rows in self.everything().items() if t != "received"})
        self.assertNotRegex(kept, r"\d\.\d|'many': 1")

    def test_from_inside_its_own_transaction_the_host_refuses(self):
        _, who, ticket = self.seated()
        self.question(who)
        said = []

        def attempt(*calls):
            for call in calls:
                try:
                    call()
                except Unavailable:
                    said.append(True)
        every = (lambda: self.host.revoke(who), self.host.sweep, self.host.participants,
                 lambda: self.host.invite(["board"], until=T0 + 9))
        self.may = lambda *_: attempt(*every, lambda: self.said(1)) or True
        self.host._record = lambda *_: attempt(*every) or {}
        self.reply(ticket)
        self.assertEqual(said, [True] * 9)
        self.assertEqual(self.host.participants(), [who])

    def test_a_question_waits_for_whoever_is_not_there_yet_and_lapses(self):
        key, who = self.host.invite(["board"], until=T0 + 9_000)
        self.question(who)
        ticket = self.attach(key)
        _, cursor = self.ids(ticket, "ab_ante")
        self.ids(ticket, "ab_ante", cursor)
        self.assertEqual(self.ids(ticket, "ab_ante")[0], ["q-1"], "read, and still to be answered")
        self.time = T0 + 5_000
        self.assertEqual(self.ids(ticket, "ab_ante")[0], [])
        self.refused(lambda: self.reply(ticket))

    def test_an_invitation_for_many_keeps_each_apart(self):
        key, _ = self.host.invite(["board"], until=T0 + 9_000, seats=2, many=True)
        one, two = self.attach(key), self.attach(key)
        first, second = self.host.participants()
        self.question(first)
        self.host.publish(Notice("n-1", "board", "f"))
        got = sorted(self.ids(t, "ab_ante")[0] for t in (one, two))
        self.assertEqual(got, [["n-1"], ["q-1", "n-1"]])
        self.host.revoke(second)
        self.assertEqual(self.host.participants(), [first])

    def test_the_end_is_told_to_the_genuine_key_and_everything_goes(self):
        key, who, ticket = self.seated()
        self.said(1)
        self.question(who)
        self.reply(ticket)
        self.time = T0 + 9_000
        self.refused(lambda: self.attach(key), "INVITATION_ENDED")
        self.refused(lambda: self.attach("room/dk_nobody"))
        self.refused(lambda: self.ids(ticket))
        self.host.sweep()
        self.time += 86_400
        self.host.sweep()
        left = self.everything()
        self.assertFalse(any(left.values()), left)

    def test_a210_no_key_ticket_or_identifier_is_kept(self):
        key, who, ticket = self.seated()
        self.question(who)
        self.reply(ticket)
        with self.store.open() as kept:
            state = repr([kept.all(t) for t in ("invitations", "participants", "tickets", "received", "seen")])
        for said in (key, ticket.attachment, "r-1", "q-1"):
            self.assertNotIn(said, state)

    def test_asks_and_observations_are_recorded_once(self):
        _, _, ticket = self.seated()
        for _ in range(2):
            ask(self.post, ticket, id="a-1", space="board", request="raised_hand", codes={}, now=self.time)
            observe(self.post, ticket, id="o-1", space="board", codes={"level": "3"}, provenance="generated", now=self.time)
        self.assertEqual([m.id for _, m in self.recorded], ["a-1", "o-1"])
        self.refused(lambda: ask(self.post, ticket, id="a-2", space="else", request="x", codes={}, now=self.time))

    def test_h6_a_held_read_picks_up_and_ends_with_its_ticket(self):
        key, _, ticket = self.seated()
        self.said(1)
        self.said(2)

        def opening(url, headers, body):
            status, pieces = self.host.hold(headers, body)
            return (status, iter([pieces])) if status != 200 else (200, pieces)
        events = read_held(opening, ticket, "ad_hoc", None, lambda: self.time, stop=lambda: False, sleep=lambda _: None)
        first = next(e for e in events if isinstance(e, HeldMessage))
        self.assertEqual(first.message.id, "m-1")
        again = read_held(opening, ticket, "ad_hoc", first.cursor, lambda: self.time, stop=lambda: False,
                          sleep=lambda _: None)
        self.assertEqual(next(e for e in again if isinstance(e, HeldMessage)).message.id, "m-2")
        name = next(iter(self.host._streams))
        mine = self.host._streams[name]
        stream = self.host._events(name, mine, "ad_hoc", None, self.time + 300)
        self.assertIn("m-1", next(stream))
        detach_by_key(self.post, ticket.base, key, ticket.attachment)
        self.assertEqual(list(stream), [])


class InMemory(Rules, unittest.TestCase):
    def new_store(self):
        return MemoryStore()


class InAFile(Rules, unittest.TestCase):
    def new_store(self):
        folder = tempfile.mkdtemp()
        self.path = os.path.join(folder, "host.db")
        store = SqliteStore(self.path)

        def clean():
            self.store.close()
            os.remove(self.path)
            os.rmdir(folder)
        self.addCleanup(clean)
        return store

    def other(self):
        """Another program that opened the same file."""
        self.store._db.execute("PRAGMA busy_timeout = 50")
        other = sqlite3.connect(self.path, isolation_level=None)
        self.addCleanup(other.close)
        return other

    def test_what_is_erased_is_no_longer_in_the_file(self):
        _, who, ticket = self.seated()
        self.host.publish(Statement("m-1", "s", "a", "a very private sentence " * 20, "board"))
        secret = self.everything()["tickets"][0][1]["secret"]
        self.host.revoke(who)
        self.host.sweep()
        with open(self.path, "rb") as file:
            left = file.read()
        self.assertNotIn(b"a very private sentence", left)
        self.assertNotIn(secret.encode(), left)

    def test_a_refused_commit_is_undone(self):
        self.host.invite(["board"], until=T0 + 9)
        before, other = self.everything(), self.other()
        other.execute("BEGIN")
        other.execute("SELECT * FROM kept").fetchone()
        with self.assertRaises(OSError):
            self.host.invite(["board"], until=T0 + 9)
        other.execute("COMMIT")
        self.assertEqual(self.everything(), before)
        self.host.invite(["board"], until=T0 + 9)

    def test_a_store_that_does_not_answer_is_said_by_its_name(self):
        _, _, ticket = self.seated()
        other = self.other()
        other.execute("BEGIN IMMEDIATE")
        self.refused(lambda: self.ids(ticket), "UNAVAILABLE")
        other.execute("ROLLBACK")
        self.assertEqual(self.ids(ticket)[0], [])

    def test_a_stop_loses_nothing_the_tickets_depend_on(self):
        _, who, ticket = self.seated()
        self.question(who)
        self.said(1)
        kept = self.reply(ticket)
        self.store.close()
        self.store = SqliteStore(self.path)
        self.host = self.new_host()
        self.assertEqual(self.reply(ticket), kept)
        self.assertEqual(self.ids(ticket)[0], ["m-1"])


if __name__ == "__main__":
    unittest.main()
