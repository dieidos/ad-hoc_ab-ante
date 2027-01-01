"""The simple words from Python: listen, connect, publish, subscribe, call, close (once `packages/build.py` has run)."""
import gc
import json
import os
import subprocess
import sys
import threading
import time
import unittest
from unittest import mock
import weakref
from collections import deque
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "packages/link/python"))
import ad_hoc_ab_ante_link  # noqa: E402
from ad_hoc_ab_ante_link import Refused, connect, listen, terms  # noqa: E402
from ad_hoc_ab_ante_link.steps import Host  # noqa: E402


class Used:
    def __init__(self):
        self.all = ""

    def read(self, until=None):
        return self.all

    def add(self, line, until):
        new = line not in self.all
        self.all += line + "\n"
        return new


class Hour:
    """An hour of its own: inside `with`, the clocks and the timers of the links move only when `go` says so."""

    def __enter__(self):
        self.now, self.timers, start, hour = 0.0, [], time.time(), self

        class Timer:
            def __init__(self, wait, run, args=()):
                self.at, self.run, self.args = hour.now + wait, run, args

            def start(self):
                hour.timers.append(self)

            def cancel(self):
                if self in hour.timers:
                    hour.timers.remove(self)
        self.held = [mock.patch.object(ad_hoc_ab_ante_link, "_now", lambda: self.now), mock.patch.object(ad_hoc_ab_ante_link, "_Timer", Timer),
                     mock.patch("time.time", lambda: start + self.now)]
        [h.start() for h in self.held]
        return self

    def __exit__(self, *_):
        [h.stop() for h in self.held]

    def go(self, seconds, carry=lambda: None):
        """So many seconds pass, and what was to happen meanwhile happens in its order; `carry` is the road."""
        end = self.now + seconds
        while True:
            carry()
            one = min(self.timers, key=lambda t: t.at, default=None)
            if one is None or one.at > end:
                break
            self.timers.remove(one)
            self.now = max(self.now, one.at)
            one.run(*one.args)
        self.now = end


class Road:
    """Two sides, and the texts between them, carried when `run` says so."""

    def __init__(self, yes=(True, True), **options):
        self.way, self.seen, self.codes = deque(), [], []
        self.a = listen(lambda t: self.way.append(("b", t)), **{"terms": ["chat", "sum"], **options})
        self.b = connect(self.a.invite, lambda t: self.way.append(("a", t)), used=Used(), person=True)
        for side, says in ((self.a, yes[0]), (self.b, yes[1])):
            side.oncode = lambda c, side=side, says=says: (self.codes.append(c), side.confirm(says))
        self.run()

    def run(self):
        while self.way:
            to, text = self.way.popleft()
            self.seen.append(text)
            getattr(self, to).receive(text)


class Simple(unittest.TestCase):
    def refused(self, name, f, *a):
        with self.assertRaises(Refused) as e:
            f(*a)
        if name:
            self.assertEqual(e.exception.name, name)

    def test_the_whole_of_it(self):
        r = Road(purpose="Try it.")
        self.assertEqual((r.a.state, r.b.state), ("open", "open"))
        self.assertEqual(r.codes[0], r.codes[1])
        self.assertEqual({k: terms(r.a.invite)[k] for k in ("purpose", "topics")}, {"purpose": "Try it.", "topics": ["chat", "sum"]})
        self.assertEqual((r.a.peer["person"], r.b.peer["person"]), (True, False))
        heard = []
        r.b.subscribe("chat", heard.append)
        r.a.subscribe("sum", sum, answers=True)
        r.a.publish("chat", {"text": "héllo", "n": [1, None]})
        answer = r.b.call("sum", [1, 2, 3])
        r.run()
        self.assertEqual((heard, answer.result(0)), ([{"text": "héllo", "n": [1, None]}], 6))
        self.assertNotIn("héllo", "".join(r.seen))
        ended = []
        r.a.onclose = r.b.onclose = lambda why: ended.append(1)
        waits = r.a.call("sum", 1)
        r.b.close()
        r.run()
        self.assertEqual((r.a.state, r.b.state, len(ended)), ("closed", "closed", 2))
        self.refused("Closed", waits.result, 0)
        self.refused("Closed", r.a.publish, "chat", 1)

    def test_an_onclose_that_raises_does_not_keep_the_goodbye_from_leaving(self):
        r, told = Road(), []
        r.a.onerror = r.b.onerror = lambda e: told.append(type(e).__name__)
        r.a.onclose = r.b.onclose = lambda why: 1 / 0
        r.b.close()
        r.run()
        self.assertEqual((r.a.state, r.b.state, told), ("closed", "closed", ["ZeroDivisionError"] * 2))
        r = Road()
        r.b.onclose, r.b.onerror = (lambda why: 1 / 0), (lambda e: [][0])
        self.assertRaises(IndexError, r.b.close)
        r.run()
        self.assertEqual(r.a.state, "closed")

    def test_a_failure_says_nothing_of_why(self):
        r, told = Road(), []
        r.b.onerror = lambda e: told.append(str(e))
        for wrong in (lambda _: 1 / 0, lambda _: object(), lambda _: "x" * 90_000, None):
            undo = r.b.subscribe("sum", wrong, answers=True) if wrong else undo()
            answer = r.a.call("sum", 1)
            r.run()
            self.refused("Failed", answer.result, 0)
        self.assertEqual(len(told), 4)
        self.assertNotIn("division", "".join(r.seen))
        self.assertEqual(r.a.state, "open")

    def test_a_function_answers_only_when_its_author_said_so(self):
        r, kept, told = Road(), [], []
        r.a.onerror = lambda e: told.append(str(e))
        r.a.subscribe("chat", lambda d: kept.append(d) or kept)
        r.b.publish("chat", "mine")
        answer = r.b.call("chat", "x")
        r.run()
        self.refused("Failed", answer.result, 0)
        self.assertEqual((kept, told), (["mine"], ["AnswersNothing"]))
        self.assertIn("each may also run a function that the other has opened there", "\n".join(terms(r.a.invite)["says"]))

    def test_nothing_the_other_side_writes_stops_this_program(self):
        """A side that speaks the protocol well, and puts anything inside."""
        for told in (None, []):
            host, out = Host(), []
            model = listen(out.append)
            m = json.loads(model.agreement)
            text = model.agreement.replace(m["zone"], host.zone).replace(m["host"]["key"], host.key())
            offer = json.loads(text.replace(m["host"]["exchange"], host.exchange()))
            invite = json.dumps({**json.loads(model.invite), "offer": offer}, separators=(",", ":"), ensure_ascii=False)
            host.open(invite, offer["ends"]["deadline"])
            b = connect(invite, out.append, lambda _: True, used=Used())
            b.receive(host.arrive(out.pop(0))["envelope"])
            compare = host.receive(out.pop(0))
            b.receive(compare["envelope"])
            host.receive(out.pop(0))
            host.confirm(compare["guest"], True)
            seat = host.seat(compare["guest"])
            bad = host.member(seat["guest"])
            b.receive(seat["envelope"])
            self.assertEqual(b.state, "open")
            b.onerror = None if told is None else told.append
            b.subscribe("message", lambda _: 1 / 0)

            def seal(t):
                return bad.seal(t, int(time.time()) + 100)

            no = iter(range(1, 1_000))

            def says(content):
                return seal(json.dumps({"no": next(no), "heard": 0, "message": json.dumps({
                    "spec": "ad-hoc-ab-ante-http/1", "kind": "statement", "id": os.urandom(16).hex(), "session_id": host.zone,
                    "author": "host", "content": content, "space": "message"}, separators=(",", ":"))}))
            me = "ab" * 16
            wrong = [seal(t) for t in (
                "null", "3", "[]", "x", '""', "{}", '{"gesture":3}', '{"message":[]}', '{"no":0,"message":""}', '{"no":"1","message":""}',
                '{"no":1.5,"message":""}', '{"no":true,"message":""}')]
            wrong += [seal('{"no":%d,%s}' % (next(no), t)) for t in (
                '"gesture":3', '"gesture":null', '"heard":0,"message":[]', '"heard":0,"message":"null"', '"message":"{}"', '"heard":false,"message":"{}"',
                '"heard":0,"message":"{}","more":1', '"more":"x"', '"message":"{}","gesture":"{}"')]
            wrong += [says(t) for t in (
                "null", "3", "[]", '"x"', "x", "", '{"reply":[1]}', '{"reply":null}', '{"reply":"%s"}' % me, '{"call":3}',
                '{"call":null}', '{"call":"%s"}' % ("a" * 1_500), "[" * 1_500, "9" * 1_500)]
            for t in wrong:
                b.receive(t)
            if told is not None:
                self.assertEqual([type(e) for e in told], [Refused] * len(wrong))
            b.receive(says('{"data":1}'))
            b.receive(says('{"call":"%s"}' % me))
            if told is not None:
                self.assertEqual([str(e) for e in told[len(wrong):]], ["division by zero", "AnswersNothing"])
            self.assertEqual(b.state, "open")

    def test_an_agreement_cited_is_shown_for_what_it_is(self):
        old = Road(reversible=True, purpose="The first.").a.agreement
        stranger = listen(print, cites=old)  # it only saw the old agreement
        known, unknown = terms(stranger.invite, kept=[stranger.agreement, old]), terms(stranger.invite)
        self.assertIn('kept here, "The first."', known["says"][-2])
        self.assertIn("not known here", unknown["says"][-2])
        for t in (known, unknown):
            self.assertIn("does not prove who invites", t["says"][-1])
        self.refused("NotCitable", lambda: listen(print, cites=stranger.agreement))

    def test_reversible_begins_again_from_the_other_end(self):
        r, way, codes = Road(reversible=True, purpose="Again and again."), deque(), []
        r.b.subscribe("sum", len, answers=True)
        self.refused("NotClosed", r.b.reversible)
        r.a.close()
        r.run()
        r.b.oncode = None

        def yes(digits):
            codes.append(digits)
            return True
        host = r.b.reversible(send=lambda t: way.append(("g", t)), confirm=yes)
        said = terms(host.invite, kept=[r.a.agreement])
        self.assertEqual((said["purpose"], said["topics"], said["reversible"]), ("Again and again.", ["chat", "sum"], True))
        self.assertIn('kept here, "Again and again."', said["says"][-2])
        self.assertEqual(host.state, "connecting")  # nothing of the old yes serves again
        guest = connect(host.invite, lambda t: way.append(("h", t)), yes, used=Used())

        def carry():
            while way:
                to, text = way.popleft()
                (guest if to == "g" else host).receive(text)
        carry()
        answer = guest.call("sum", [1, 2, 3])
        carry()
        self.assertEqual((host.state, len(codes), codes[0], answer.result(0)), ("open", 2, codes[1], 3))
        never = Road(reversible=True, yes=(False, False))  # nobody concluded it, so nobody cites it
        for side in (never.a, never.b):
            self.assertEqual((side.state, side.peer), ("closed", None))
            self.assertIsNone(terms(side.reversible().invite)["cites"])
        plain = Road().a
        plain.close()
        self.assertIsNone(terms(plain.reversible().invite)["cites"])

    def pair_in_one_thread(self, at_once, breaks=()):
        """A road that gives each text inside `send`, or keeps it until `carry`. Neither side said yes. `breaks` gives the texts of `b` that fail."""
        way, sides, sent = deque(), {}, []

        def road(to):
            def send(text):
                if to == "a":
                    sent.append(text)
                    if len(sent) in breaks:
                        raise OSError("the road")
                if at_once and len(sides) == 2:
                    sides[to].receive(text)
                else:
                    way.append((to, text))
            return send

        def carry():
            while way:
                to, text = way.popleft()
                sides[to].receive(text)
        a = sides["a"] = listen(road("b"), terms=["t"])
        b = connect(a.invite, road("a"), used=Used())
        sides["b"] = b
        carry()
        return a, b, carry

    def test_a_road_that_gives_each_letter_twice_changes_nothing(self):
        class Counted(Used):
            added = 0

            def add(self, line, until):
                self.added += 1
                return super().add(line, until)
        for later in (False, True):  # at once, and once more after the next one
            with self.subTest(later=later):
                way, sides, asked, used = deque(), {}, [], Counted()

                def road(to):
                    def send(text):
                        way.extend([(to, text)] * 2)
                    return send

                def ask(side):
                    return lambda digits: (asked.append((side, digits)), True)[1]
                a = sides["a"] = listen(road("b"), terms=["t"], confirm=ask("a"))
                b = sides["b"] = connect(a.invite, road("a"), used=used, confirm=ask("b"))
                a.onerror = b.onerror = lambda e: None
                before = []
                while way:
                    to, text = way.popleft()
                    sides[to].receive(text)
                    if later:
                        before.append((to, text))
                        sides[before[0][0]].receive(before[0][1])
                        before = before[-1:]
                self.assertEqual((a.state, b.state, used.added), ("open", "open", 1))
                self.assertEqual(sorted(side for side, _ in asked), ["a", "b"])
                got = []
                b.subscribe("t", got.append)
                a.publish("t", 1)
                while way:
                    to, text = way.popleft()
                    sides[to].receive(text)
                self.assertEqual(got, [1])

    def test_what_was_said_early_arrives_in_order_whether_the_road_delivers_at_once_or_later(self):
        for at_once in (True, False):
            with self.subTest(at_once=at_once):
                a, b, carry = self.pair_in_one_thread(at_once)
                at_a, at_b, wrong = [], [], []
                a.onerror = b.onerror = wrong.append
                a.subscribe("t", at_a.append), b.subscribe("t", at_b.append)
                for n in (1, 2, 3):
                    a.publish("t", n), b.publish("t", n)
                a.confirm(True), b.confirm(True), carry()
                b.publish("t", 4), carry()
                self.assertEqual((at_a, at_b, wrong), ([1, 2, 3, 4], [1, 2, 3], []))

    def test_a_call_given_up_before_the_opening_never_leaves(self):
        a, b, carry = self.pair_in_one_thread(False)
        ran = []
        b.subscribe("t", ran.append, answers=True)
        self.refused("NotSent", a.call("t", 1).result, 0.01)
        self.assertTrue(a.call("t", 2).cancel())
        kept, wrong = a.call("t", 3), []
        a.confirm(True), b.confirm(True), carry()
        self.assertEqual((kept.result(1), ran), (None, [3]))
        a.onerror = wrong.append
        late = a.call("t", 4)
        self.refused("Timeout", late.result, 0.01)  # it left: nobody knows whether it ran
        carry()
        self.assertEqual((ran, [e.name for e in wrong]), ([3, 4], ["NotAsked"]))
        self.refused("Timeout", late.result)

    def test_a_road_that_breaks_at_the_opening_does_not_hold_back_the_next_texts(self):
        with Hour() as hour:
            self.breaks_at_the_opening(hour)

    def breaks_at_the_opening(self, hour):
        a, b, carry = self.pair_in_one_thread(False, breaks=(4, 6))  # after the three steps of the meeting
        got, wrong, opened = [], [], []
        a.subscribe("t", got.append, answers=True)
        b.onerror, b.onopen = wrong.append, lambda: opened.append(b.state)
        b.publish("t", 1), b.publish("t", 2)
        lost, kept = b.call("t", 3), b.call("t", 4)
        a.confirm(True), b.confirm(True), hour.go(10, carry)
        self.assertEqual((got, [str(e) for e in wrong], opened, kept.result(1)), ([2, 4], ["the road"], ["open"], None))
        self.assertRaises(OSError, lost.result, 1)

    def test_a_host_whose_last_letter_is_lost_does_not_believe_it_is_open(self):
        out, codes, ended = [], [], []

        def send(text):
            if len(out) == 2:
                raise OSError("the road")
            out.append(text)
        a = listen(send, terms=["t"])
        b = connect(a.invite, lambda t: a.receive(t), used=Used())
        a.oncode, a.onclose = codes.append, lambda why: ended.append(1)
        waits = a.call("t", 1)
        b.receive(out[0]), b.receive(out[1])
        b.confirm(True)
        self.assertRaises(OSError, a.confirm, True)
        self.assertEqual((a.state, len(codes), ended), ("closed", 1, [1]))
        self.refused("Closed", waits.result, 1)

    def test_two_threads_that_send_to_each_other_at_once_never_block(self):
        a, b, carry = self.pair_in_one_thread(True)
        got = {"a": [], "b": []}
        a.subscribe("t", got["a"].append), b.subscribe("t", got["b"].append)
        a.confirm(True), b.confirm(True), carry()
        many = [threading.Thread(target=lambda side=side: [side.publish("t", n) for n in range(100)], daemon=True) for side in (a, b)]
        [t.start() for t in many], [t.join(30) for t in many]
        self.assertFalse(any(t.is_alive() for t in many))
        end = time.monotonic() + 5
        while time.monotonic() < end and not len(got["a"]) == len(got["b"]) == 100:
            time.sleep(0.01)
        self.assertEqual(got, {"a": list(range(100)), "b": list(range(100))})

    def slow(self, link):
        """The road of this link, held until the event is set, and a thread that is sending on it."""
        go, real, begun = threading.Event(), link._send, threading.Event()

        def send(text):
            begun.set()
            go.wait(20)
            real(text)
        link._send = send
        sender = threading.Thread(target=lambda: link.publish("t", "slow"), daemon=True)
        sender.start()
        self.assertTrue(begun.wait(5))
        self.addCleanup(go.set)
        return go, sender

    def test_an_answer_that_came_is_told_before_a_slow_road_is_waited_for(self):
        a, b, carry = self.pair_in_one_thread(False)
        a.subscribe("t", lambda n: n, answers=True)
        a.confirm(True), b.confirm(True), carry()
        answer, texts = b.call("t", 7), []
        a._send = texts.append
        carry()
        go = threading.Event()
        b._send = lambda text: go.wait(20)
        self.addCleanup(go.set)
        with b._lock:  # as another thread that said something, and did not send it yet
            b._say("t", {"data": 1}, lambda e: None)
        threading.Thread(target=lambda: b.receive(texts[0]), daemon=True).start()
        began = time.monotonic()
        self.assertEqual(answer.result(5), 7)
        self.assertLess(time.monotonic() - began, 3)

    def test_what_waits_behind_a_slow_road_is_counted_and_the_goodbye_leaves_all_the_same(self):
        a, b, carry = self.pair_in_one_thread(False)
        a.confirm(True), b.confirm(True), carry()
        got = []
        a.subscribe("t", got.append)
        go, sender = self.slow(b)
        for n in range(1_000):
            b.publish("t", n)
        self.refused("Full", b.publish, "t", 1_000)
        b.close()
        go.set(), sender.join(20)
        carry()
        self.assertEqual((got, a.state), (["slow"], "closed"))  # what was not given to the road when you leave never is

    def test_what_was_not_given_to_the_road_at_the_hour_agreed_never_is(self):
        a, b, carry = self.pair_in_one_thread(False)
        a.confirm(True), b.confirm(True), carry()
        got, now = [], time.time()
        a.subscribe("t", got.append)
        go, sender = self.slow(b)
        b.publish("t", 1)
        with mock.patch("time.time", lambda: now + 3_700):
            self.assertEqual(b.state, "closed")
        go.set(), sender.join(20)
        carry()
        self.assertEqual(got, ["slow"])

    def test_a_call_given_up_while_the_road_is_taken_never_leaves(self):
        a, b, carry = self.pair_in_one_thread(False)
        a.confirm(True), b.confirm(True), carry()
        got = []
        a.subscribe("t", got.append, answers=True)
        go, sender = self.slow(b)
        self.refused("NotSent", b.call("t", 1).result, 0.05)
        self.assertTrue(b.call("t", 2).cancel())
        go.set(), sender.join(20)
        carry()
        self.assertEqual(got, ["slow"])

    def test_a_cancelled_call_never_leaves_whatever_your_own_function_does_then(self):
        a, b, carry = self.pair_in_one_thread(True)
        got = []
        a.subscribe("t", got.append, answers=True)
        call = b.call("t", 1)
        call.add_done_callback(lambda _: (a.confirm(True), b.confirm(True)))
        self.assertTrue(call.cancel())
        carry()
        self.assertEqual((got, a.state, b.state), ([], "open", "open"))

    def test_an_async_road_is_refused_at_once(self):
        async def send(text):
            pass
        with self.assertRaises(TypeError):
            listen(send)

    def test_a_road_that_gives_something_to_await_fails_and_says_so(self):
        left = []

        async def later(text):
            left.append(text)
        with self.assertRaises(TypeError):
            connect(listen(lambda t: None).invite, lambda t: later(t), used=Used())
        a, b, carry = self.pair_in_one_thread(False)
        a.confirm(True), b.confirm(True), carry()
        b._send = lambda t: later(t)
        with self.assertRaises(TypeError):
            b.publish("t", 1)
        self.assertEqual((left, b.state), ([], "open"))

    def test_the_hour_agreed_wins_over_a_road_that_was_busy(self):
        a, b, carry = self.pair_in_one_thread(True)
        a.confirm(True), b.confirm(True), carry()
        got, ended, now = [], [], time.time()
        b.onclose = lambda why: ended.append(1)
        with mock.patch("time.time", lambda: now):  # given back at the end

            def busy(n):
                got.append(n)
                b.publish("t", 2)
                calls.append(b.call("t", 3))
                time.time = lambda: now + 3_700  # and nobody looks at the state of `b`
            calls = []
            a.subscribe("t", busy)
            b.publish("t", 1)
        self.assertEqual((got, ended), ([1], [1]))
        self.refused("Closed", calls[0].result, 1)

    def test_whoever_leaves_during_the_meeting_sends_nothing_more_not_even_the_yes(self):
        for who in ("guest", "host"):
            with self.subTest(who=who):
                a, b, carry = self.pair_in_one_thread(False)
                one, other = (b, a) if who == "guest" else (a, b)
                other.confirm(True), carry()
                sent, real, wrong = [], one._send, []
                other.onerror = wrong.append

                def send(text):
                    sent.append(text)
                    if len(sent) == 1:  # the road is busy: what follows waits behind
                        one.confirm(True)
                        one.close()
                    real(text)
                one._send = send
                one._steps.append(ad_hoc_ab_ante_link._Text("{}", one._tell))
                one._carry(), carry()
                self.assertEqual((sent, one.state, other.state), (["{}"], "closed", "connecting"))

    def late(self, call):
        """The thread that waits for this call is late: it sees that the time is over only when the event is set."""
        seen, real = threading.Event(), call._given_up
        call._given_up = lambda: (seen.wait(20), real())[1]
        got = []

        def wait():
            try:
                got.append(call.result(0.02))
            except Refused as e:
                got.append(str(e))
        waiter = threading.Thread(target=wait, daemon=True)
        waiter.start()
        time.sleep(0.1)
        self.addCleanup(seen.set)
        return lambda: (seen.set(), waiter.join(20), got)[2]

    def test_a_call_never_leaves_after_its_time_though_who_waits_is_late(self):
        a, b, carry = self.pair_in_one_thread(False)
        a.confirm(True), b.confirm(True), carry()
        ran = []
        a.subscribe("t", ran.append, answers=True)
        go, sender = self.slow(b)
        got = self.late(b.call("t", 1))
        go.set(), sender.join(20), carry()
        self.assertEqual((got(), ran), (["NotSent"], ["slow"]))

    def test_an_answer_after_the_time_is_refused_though_who_waits_is_late(self):
        a, b, carry = self.pair_in_one_thread(False)
        a.confirm(True), b.confirm(True), carry()
        wrong = []
        b.onerror = lambda e: wrong.append(str(e))
        a.subscribe("t", lambda n: n, answers=True)
        got = self.late(b.call("t", 1))
        carry()
        self.assertEqual((got(), wrong), (["Timeout"], ["NotAsked"]))

    def test_both_sides_stop_waiting_at_the_hour_of_the_invitation(self):
        now = time.time()
        a = listen(lambda t: None, terms=["t"])
        with mock.patch("time.time", lambda: now + 300):
            b = connect(a.invite, lambda t: None, used=Used())
        for after, state in ((890, "connecting"), (902, "closed")):
            with mock.patch("time.time", lambda: now + after):
                self.assertEqual((a.state, b.state), (state, state))

    def test_two_links_that_end_at_once_and_look_at_each_other_never_block(self):
        a, b, carry = self.pair_in_one_thread(False)
        a.confirm(True), b.confirm(True), carry()
        both, seen = threading.Barrier(2), []

        def look(other):
            def told(*_):
                both.wait(5)
                seen.append(other.state)
            return told
        a.onclose, b.onclose = look(b), look(a)
        a.call("t", 1).add_done_callback(look(b)), b.call("t", 1).add_done_callback(look(a))
        enders = [threading.Thread(target=side.close, daemon=True) for side in (a, b)]
        [t.start() for t in enders], [t.join(8) for t in enders]
        self.assertEqual(seen, ["closed"] * 4)

    def test_what_the_other_languages_would_not_read_alike_is_refused(self):
        a, b, _ = self.pair_in_one_thread(True)
        deep = 1
        for _ in range(100):
            deep = [deep]
        for name, data in (("BadNumber", 2**53), ("BadNumber", [{"id": -(2**53) - 1}]), ("BadNumber", 1e300), ("BadNumber", float("nan")),
                           ("BadNumber", float("inf")), ("Malformed", "\ud800"), ("Malformed", {"\ud800": 1}), ("TooDeep", [deep])):
            self.refused(name, a.publish, "t", data)
        a.publish("t", [2**53 - 1, True, deep[0]])
        with self.assertRaises(Refused) as e:
            a.publish("t", "x" * 100_000)
        a.publish("t", "x" * (100_000 - e.exception.over))

    def test_only_the_topics_agreed_pass(self):
        r = Road()
        for f, a in ((r.a.publish, ("other", 1)), (r.a.call, ("other", 1)), (r.a.subscribe, ("other", print))):
            self.refused("UnknownTopic", f, *a)
        self.refused("TooLong", r.a.publish, "chat", "x" * 90_000)
        self.refused("TooLong", listen(print).publish, "message", "é" * 45_000)  # said before it opens too
        r.a.publish("chat", "é" * 800)
        self.assertEqual(r.a.state, "open")

    def test_digits_that_differ_end_it(self):
        for yes in ((False, True), (True, False)):
            r = Road(yes)
            self.assertIn("closed", (r.a.state, r.b.state))
            self.assertNotIn("open", (r.a.state, r.b.state))

    def test_what_is_thrown_or_played_again_changes_nothing(self):
        r, wrong, heard = Road(), [], []
        r.b.onerror = wrong.append
        r.b.subscribe("chat", heard.append)
        r.a.publish("chat", 1)
        r.run()
        bad = ["", "{}", "null", "é", 3, "\ud800", *r.seen]
        for text in bad:
            r.b.receive(text)
        # The one that opened it, and the one it read, may come again: nothing is said.
        self.assertEqual((heard, len(wrong), r.b.state), ([1], len(bad) - 2, "open"))
        a = listen(lambda t: None)
        for text in ("", "null", "3", '{"sender":[]}', "[" * 100_000):
            a.receive(text)
        self.assertEqual(a.state, "connecting")
        self.refused("NothingToConfirm", a.confirm, True)

    def test_the_answer_leaves_only_when_the_invitation_is_kept_for_the_first_time(self):
        for told in (False, None, 1, "True"):
            way, sent, refused, used = deque(), [], [], Used()
            used.read, used.add = (lambda until: ""), (lambda _, until, told=told: told)
            a = listen(way.append)
            b = connect(a.invite, sent.append, used=used)
            b.onerror = lambda e: refused.append(str(e))
            a.receive(sent[0])
            b.receive(way.popleft())
            self.assertEqual((refused, len(sent), b.state, b.ended), (["Spent"], 1, "closed", "broken"))  # it is of no more use
            a.close()

    def test_of_all_who_ask_at_once_one_alone_uses_the_invitation(self):
        memory, go, told = ad_hoc_ab_ante_link.UsedHere(), threading.Barrier(8), []

        def ask():
            go.wait()
            told.append(memory.add("ab" * 32, int(time.time()) + 900))
        askers = [threading.Thread(target=ask) for _ in range(8)]
        [t.start() for t in askers], [t.join() for t in askers]
        self.assertEqual((told.count(True), told.count(False)), (1, 7))
        self.assertEqual(memory.read(), "ab" * 32)

    def test_an_invitation_serves_once_and_says_what_it_is(self):
        way, used = deque(), Used()
        a = listen(lambda t: way.append(t))
        b = connect(a.invite, lambda t: way.append(t), used=used)
        a.receive(way.popleft())
        b.receive(way.popleft())
        self.refused(None, connect, a.invite, way.append, None, used)
        wider = json.loads(a.invite)
        wider["offer"]["onward"] = ["my cousin"]
        self.refused("OtherTerms", terms, json.dumps(wider, separators=(",", ":")))
        self.refused(None, connect, "", way.append)

    def test_a_function_for_the_digits_and_what_is_said_early_waits(self):
        def nobody(_):
            raise OSError("nobody there")
        for one, two in ((True, True), (True, False), ("yes", True), (True, None)):
            way, heard, read = deque(), [], []
            says = [(lambda d, x=x: (read.append(d), x)[1]) if x is not None else nobody for x in (one, two)]
            a = listen(lambda t: way.append(("b", t)), says[0])
            b = connect(a.invite, lambda t: way.append(("a", t)), says[1], used=Used())
            b.onerror = read.append
            a.subscribe("message", heard.append)
            early = {"n": 1}
            b.publish("message", early)
            early["n"] = 2
            while way:
                to, text = way.popleft()
                (a if to == "a" else b).receive(text)
            both = one is True and two is True
            self.assertEqual(heard, [{"n": 1}] if both else [])
            self.assertEqual(a.state == b.state == "open", both)

    def test_it_ends_at_the_hour_both_signed(self):
        r, ended = Road(lasts=2), []
        alone = listen(lambda t: None, lasts=2)  # nobody comes
        for name, link in (("a", r.a), ("b", r.b), ("alone", alone)):
            link.onclose = lambda why, name=name: ended.append(name)
        waiting = r.b.call("sum", 1)  # never carried
        time.sleep(3.3)  # and nobody touches the links meanwhile
        self.assertEqual(sorted(ended), ["a", "alone", "b"])
        self.assertIsInstance(waiting.exception(0), Refused)
        self.assertEqual((r.a.state, r.b.state, alone.state), ("closed", "closed", "closed"))

    def test_an_open_link_stops_no_program_and_one_nobody_holds_is_forgotten(self):
        code = f"import sys; sys.path.insert(0, {str(ROOT / 'packages/link/python')!r}); from ad_hoc_ab_ante_link import listen; a = listen(lambda t: None); print('done')"
        ran = subprocess.run([sys.executable, "-c", code], capture_output=True, text=True, timeout=20)
        self.assertEqual((ran.returncode, ran.stdout.strip(), ran.stderr), (0, "done", ""))
        before = threading.active_count()
        held = weakref.ref(listen(lambda t: None, lasts=2))
        gc.collect()
        self.assertIsNone(held())
        time.sleep(2.5)
        self.assertLessEqual(threading.active_count(), before)

    def test_from_several_threads(self):
        r = Road()
        r.b.subscribe("sum", sum, answers=True)
        stop = threading.Event()

        def carry():
            while not stop.is_set():
                r.run()
                time.sleep(0.001)
        road = threading.Thread(target=carry)
        road.start()
        out = []
        many = [threading.Thread(target=lambda n=n: out.append(r.a.call("sum", [n, 1]).result(20) - n)) for n in range(12)]
        [t.start() for t in many]
        [t.join() for t in many]
        stop.set()
        road.join()
        self.assertEqual(out, [1] * 12)

    def test_python_and_node(self):
        """The same words on both sides, one in each language, each in its process, and each calling the other's function."""
        order = ["node", str(ROOT / "packages/link/node/test/peer.mjs")]
        with subprocess.Popen(order, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, encoding="utf-8") as node:
            def tell(**what):
                node.stdin.write(json.dumps(what) + "\n")
                node.stdin.flush()
            a = listen(lambda t: tell(text=t), terms=["été 🌿", "sum"])
            a.subscribe("sum", sum, answers=True)
            tell(invite=a.invite)
            told, doubled = {}, None
            while "closed" not in told:
                said = json.loads(node.stdout.readline())
                if "text" in said:
                    a.receive(said["text"])
                    if doubled and doubled.done() and a.state == "open":
                        a.close()
                    continue
                told.update(said)
                if "code" in said:
                    self.assertEqual(a.code, said["code"])
                    a.confirm(True)
                    tell(yes=True)
                if "sum" in said:
                    doubled = a.call("sum", [4, 5])
            self.assertEqual((told["sum"], doubled.result(0)), (6, [8, 10]))
            node.stdin.close()
            self.assertEqual(node.wait(20), 0)


if __name__ == "__main__":
    unittest.main()
