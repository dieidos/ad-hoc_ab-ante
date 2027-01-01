"""A road that is cut and comes back, in an hour of its own (once `packages/build.py` has run)."""
import json
import sys
import threading
import time
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from test_link import Hour, Used  # noqa: E402
import ad_hoc_ab_ante_link  # noqa: E402
from ad_hoc_ab_ante_link import connect, listen  # noqa: E402


class Pair:
    """Two sides, and a road that carries, keeps in `held`, or loses. `left` counts what each gave it."""

    def __init__(self, hour, yes=True, slow=0, opens=True):
        self.hour, self.slow, self.mode, self.loses, self.fails = hour, slow, "carries", None, None
        self.way, self.held, self.left, self.texts = [], [], {"a": 0, "b": 0}, {"a": [], "b": []}
        self.got, self.back, self.told, self.asked, self.spent = [], [], {"a": [], "b": []}, [], 0
        self.free = 0.0
        pair = self

        class Counts(Used):
            def add(self, line, until):
                pair.spent += 1
                return super().add(line, until)
        self.a = listen(lambda t: self.road("a", "b", t), terms=["t"], lasts=100_000)
        self.b = connect(self.a.invite, lambda t: self.road("b", "a", t), used=Counts())
        for name, side, log in (("a", self.a, self.back), ("b", self.b, self.got)):
            side.oncode = lambda _, name=name, side=side: (self.asked.append(name), yes and side.confirm(True))
            side.onerror = lambda e, name=name: self.told[name].append(f"Lost {e.missing}" if str(e) == "Lost" else str(e))
            side.subscribe("t", lambda v, log=log: (log.append(v), v)[1], answers=True)
        if opens:
            self.carry()

    def road(self, one, to, text):
        self.left[one] += 1
        self.texts[one].append(text)
        if self.fails and self.fails(one):
            raise OSError("the road")
        if self.mode == "held":
            self.held.append((to, text))
        elif self.mode == "carries" and not (self.loses and self.loses(one)):
            self.free = max(self.free, self.hour.now) + self.slow
            self.way.append((self.free, to, text))

    def carry(self):
        while self.way and self.way[0][0] <= self.hour.now:
            _, to, text = self.way.pop(0)
            getattr(self, to).receive(text)

    def go(self, seconds):
        if not self.slow:
            return self.hour.go(seconds, self.carry)
        for _ in range(int(seconds)):
            self.hour.go(1, self.carry)
        return self.carry()

    def again(self):
        self.mode = "carries"
        self.a.back(), self.b.back()
        self.carry()

    def clear(self):
        self.left, self.texts = {"a": 0, "b": 0}, {"a": [], "b": []}

    def states(self):
        return self.a.state, self.b.state


NOTHING = {"a": [], "b": []}


class Cut(unittest.TestCase):
    def setUp(self):
        self.hour = Hour()
        self.hour.__enter__()
        self.addCleanup(self.hour.__exit__)

    def pair(self, **options):
        p = Pair(self.hour, **options)
        if not options:
            self.assertEqual(p.states(), ("open", "open"))
        return p

    def test_cut_after_each_letter_of_the_meeting_it_goes_on(self):
        for lost in range(1, 7):
            for only in ("ab", "a", "b"):
                with self.subTest(lost=lost, only=only):
                    p = self.pair(opens=False)
                    count = [len(p.texts["b"])]

                    def loses(_):
                        count[0] += 1
                        return count[0] >= lost
                    p.loses = loses
                    if lost == 1:
                        p.way.clear()
                    p.a.publish("t", "early")
                    p.go(3)
                    self.assertNotEqual(p.states(), ("open", "open"))
                    p.loses = None
                    for side in only:
                        getattr(p, side).back()
                    p.go(1.1)
                    for _ in range(3):  # when one side alone saw the cut; then for nothing
                        p.again(), p.again(), p.go(1.1)
                    self.assertEqual((p.states(), p.spent, sorted(p.asked), p.got, p.told), (("open", "open"), 1, ["a", "b"], ["early"], NOTHING))

    def test_the_letter_that_opens_is_lost(self):
        """Those that come before it are refused, and come again in their turn."""
        p = self.pair(yes=False)
        p.b.confirm(True)
        p.carry()
        p.loses = lambda one: one == "a"
        p.a.confirm(True)
        p.loses = None
        for v in range(6):
            p.a.publish("t", v)
        p.carry()
        self.assertEqual((p.states(), p.got, p.told), (("open", "connecting"), [], {"a": [], "b": ['Malformed("step")'] * 6}))
        p.a.back()
        p.go(6)
        self.assertEqual((p.states(), p.got, p.told["a"], set(p.told["b"])), (("open", "open"), list(range(6)), [], {'Malformed("step")'}))

    def test_cut_while_people_compare(self):
        p = self.pair(yes=False)
        codes, p.mode = (p.a.code, p.b.code), "cut"
        p.b.confirm(True)
        p.go(60)
        p.again()
        self.assertEqual((p.a.state, (p.a.code, p.b.code), p.asked), ("connecting", codes, ["a", "b"] if p.asked[0] == "a" else ["b", "a"]))
        p.a.confirm(True)
        p.carry()
        self.assertEqual((p.states(), p.spent), (("open", "open"), 1))
        late = self.pair(yes=False)
        late.mode = "cut"
        late.b.confirm(True), late.a.confirm(True)
        late.go(901)  # the hour of the invitation does not move
        late.again()
        self.assertEqual((late.a.ended, late.b.ended), ("unopened", "unopened"))

    def test_the_same_arrival_gets_its_welcome_and_another_is_refused(self):
        out, first, told = [], [], []
        a = listen(out.append)
        b = connect(a.invite, first.append, used=Used())
        connect(a.invite, first.append, used=Used())
        a.onerror = lambda e: told.append(str(e))
        for _ in range(1_001):
            a.receive(first[0])
        self.assertEqual(len(out), 2)
        a.receive(first[1])  # another one comes meanwhile
        self.hour.go(5)
        self.assertEqual((len(out), len(set(out))), (4, 2))
        b.receive(out[0])
        a.receive(first[2]), a.receive(first[1])
        self.assertEqual(told, ["Taken"])

    def test_cut_at_each_letter_and_each_piece_both_ways(self):
        long = "é\n" * 4_000
        for at in range(1, 13):
            with self.subTest(at=at):
                p = self.pair()
                p.clear()
                p.loses = lambda _, p=p, at=at: p.left["a"] + p.left["b"] >= at
                for side, all_ in ((p.a, (1, long, 2)), (p.b, (3, long, 4))):
                    for v in all_:
                        side.publish("t", v)
                asked = p.a.call("t", "asked")
                p.go(3)
                p.loses = None
                p.again()
                p.go(10)
                self.assertEqual((p.got, p.back, p.told, asked.result(0)), ([1, long, 2, "asked"], [3, long, 4], NOTHING, "asked"))

    def test_only_one_side_saw_the_cut(self):
        p = self.pair()
        p.mode = "cut"
        p.a.publish("t", 1), p.a.publish("t", 2)
        p.go(6)
        p.mode = "carries"
        p.b.back()
        p.go(0.1)
        self.assertEqual((p.got, p.told), ([1, 2], NOTHING))

    def test_twice_mixed_held_then_given_back(self):
        p = self.pair()
        p.mode, every = "held", list(range(1, 9))
        for v in every:
            p.a.publish("t", v)
        texts = [text for _, text in p.held]
        p.mode = "carries"
        for i in (0, 0, 2, 1, 3, 7, 5):
            p.b.receive(texts[i])
        self.assertEqual(p.got, [1, 2])
        p.go(20)
        self.assertEqual((p.got, p.told), (every, NOTHING))
        for text in texts:
            p.b.receive(text)
        p.go(20)
        self.assertEqual((p.got, p.told), (every, NOTHING))

    def test_thirteen_letters_that_nobody_reads(self):
        p = self.pair()
        p.clear()
        p.mode = "held"
        for v in range(12):
            p.a.publish("t", v)
        asked = p.a.call("t", 12)
        self.assertEqual(p.left["a"], 12)
        with self.assertRaises(ad_hoc_ab_ante_link.Refused) as e:
            asked.result(0.01)
        self.assertEqual(str(e.exception), "NotSent")  # it can still be taken back
        p.a.publish("t", 13)
        p.mode = "carries"
        for _, text in p.held:
            p.b.receive(text)
        p.go(3)
        self.assertEqual(p.got, [*range(12), 13])

    def test_the_first_word_that_says_read_is_lost(self):
        p = self.pair()
        p.a.publish("t", 1)
        p.carry(), p.clear()
        p.loses = lambda one: one == "b" and p.left["b"] == 1
        p.go(2.5)
        self.assertEqual(p.left, {"a": 0, "b": 1})
        p.loses = None
        p.go(3.5)
        self.assertEqual(p.left, {"a": 1, "b": 2})
        p.go(600)
        self.assertEqual((p.left, p.got), ({"a": 1, "b": 2}, [1]))  # then nothing more

    def test_ten_minutes_of_silence(self):
        p = self.pair()
        p.clear()
        p.go(600)
        self.assertEqual(p.left, {"a": 0, "b": 0})
        p.a.publish("t", 1), p.b.publish("t", 2)
        p.go(10)
        left = dict(p.left)
        p.go(600)
        self.assertEqual(p.left, left)
        self.assertLessEqual(sum(left.values()), 4)

    def test_one_side_alone_speaks(self):
        p = self.pair()
        p.clear()
        for v in range(1_000):
            p.a.publish("t", v)
        p.carry()
        self.assertEqual((len(p.got), p.left["a"]), (1_000, 1_000))
        self.assertLessEqual(p.left["b"], 1_000 / 6 + 1)
        p.a.publish("t", "x" * 80_000)
        p.carry()
        self.assertEqual(len(p.got[-1]), 80_000)

    def test_one_letter_a_second_and_one_is_lost(self):
        """The next ones do not come late for ever, nor twice."""
        p = self.pair()
        p.clear()
        p.loses = lambda one: one == "a" and p.left["a"] == 3
        for v in range(30):
            p.a.publish("t", v)
            p.go(1)
        self.assertEqual((p.got, p.told), (list(range(30)), NOTHING))
        self.assertLessEqual(p.left["a"], 30 + 10)

    def test_new_letters_mixed_with_old_ones(self):
        p = self.pair()
        p.clear()
        began = self.hour.now
        for _ in range(50):
            for v in range(6):
                p.a.publish("t", v)
            p.go(0.05)
            for text in p.texts["a"][-20:]:
                p.b.receive(text)
            p.go(0.05)
        self.assertEqual(len(p.got), 300)  # a word for six new ones at most, and one a second
        self.assertTrue(50 <= p.left["b"] <= 50 + self.hour.now - began + 1, p.left)

    def test_a_letter_too_far_shown_a_thousand_times(self):
        """It calls for one word a second at most."""
        p = self.pair()
        p.clear()
        p.loses = lambda one: one == "a" and p.left["a"] == 1
        p.a.publish("t", 1), p.a.publish("t", 2)
        for _ in range(1_000):
            p.b.receive(p.texts["a"][1])
            p.go(0.003)
        self.assertEqual(p.got, [])
        self.assertTrue(3 <= p.left["b"] <= 4, p.left)

    def test_asked_again_and_again_a_letter_does_not_leave_twice_in_less_than_five_seconds(self):
        p = self.pair()
        p.clear()
        p.loses = lambda one: one == "a" and p.left["a"] == 1
        p.a.publish("t", 1), p.a.publish("t", 2)
        one, two = p.texts["a"]
        for _ in range(49):
            p.b.receive(two)  # `far`
            p.b.back()  # `ask`
            p.go(0.1)
        self.assertGreaterEqual(p.left["b"], 4)
        self.assertEqual(([p.texts["a"].count(t) for t in (one, two)], p.got), ([1, 1], []))
        p.go(0.2)
        self.assertEqual(([p.texts["a"].count(t) for t in (one, two)], p.got, p.told), ([2, 2], [1, 2], NOTHING))

    def test_a_word_for_another_cause_just_after_the_one_that_six_letters_called(self):
        p = self.pair()
        p.clear()
        for v in range(6):
            p.a.publish("t", v)
        p.carry()
        self.assertEqual(p.left["b"], 1)
        p.b.receive(p.texts["a"][0])
        p.go(0.9)
        self.assertEqual(p.left["b"], 1)
        p.go(0.11)
        self.assertEqual(p.left["b"], 2)

    def test_nobody_reads_it_is_asked_less_and_less(self):
        p = self.pair()
        p.clear()
        p.mode = "cut"
        p.a.publish("t", 1)
        for seconds, count in ((4.9, 1), (0.2, 2), (9.8, 2), (0.3, 3), (20, 4), (40, 5), (60, 6), (60, 7)):
            p.go(seconds)
            self.assertEqual(p.left["a"], count)
        p.go(800)
        last = p.left["a"]
        p.go(600)
        self.assertEqual((p.left["a"], len(p.a._kept)), (last, 0))

    def test_words_that_cross_or_come_twice_stop_by_themselves(self):
        p = self.pair()
        p.clear()
        for _ in range(50):
            p.a.back(), p.b.back()
        p.carry()
        self.assertEqual(p.left, {"a": 2, "b": 1})  # the letter that opens the guest, and a word from each
        p.go(5)
        self.assertTrue(3 <= p.left["a"] <= 5 and 2 <= p.left["b"] <= 3, p.left)  # the second `back` was not lost: it waited
        left = dict(p.left)
        p.go(60)
        self.assertEqual(p.left, left)
        for text in p.texts["a"] * 500:
            p.b.receive(text)
        p.go(5)
        self.assertLessEqual(p.left["b"], 4)
        self.assertEqual(p.told, NOTHING)

    def test_an_old_letter_given_a_thousand_times(self):
        p = self.pair()
        p.a.publish("t", 1)
        old = p.texts["a"][-1]
        p.go(10)
        p.clear()
        for _ in range(1_000):
            p.b.receive(old)
            p.go(0.01)
        self.assertTrue(9 <= p.left["b"] <= 11, p.left)
        self.assertEqual((p.got, p.told["b"]), ([1], []))

    def test_a_letter_that_became_too_old_during_the_cut(self):
        p = self.pair()
        p.mode = "cut"
        p.a.publish("t", 1), p.a.publish("t", 2)
        p.go(600)
        p.a.publish("t", 3)
        p.go(301)
        for _ in range(2):  # told once
            p.again()
            p.go(10)
            self.assertEqual((p.got, p.told["b"]), ([3], ["Lost 2"]))

    def test_from_is_lost_then_another_letter_comes(self):
        p = self.pair()
        p.mode = "cut"
        p.a.publish("t", 1)
        p.go(901)
        p.a.back()
        p.go(2)
        p.mode = "carries"
        p.a.publish("t", 2)
        p.go(10)
        self.assertEqual((p.got, p.told["b"]), ([2], ["Lost 1"]))

    def test_a_long_message_survives_a_cut_and_not_a_loss(self):
        long = "w" * 9_000
        p = self.pair()
        p.clear()
        p.loses = lambda one: one == "a" and p.left["a"] > 3
        p.a.publish("t", long)
        p.go(1)
        self.assertEqual(p.got, [])
        p.loses = None
        p.again()
        p.go(3)
        self.assertEqual((p.got, p.told["b"]), ([long], []))
        q = self.pair()
        q.clear()
        q.loses = lambda one: one == "a" and q.left["a"] > 3
        q.a.publish("t", long)
        q.go(901)
        q.loses = None
        q.a.publish("t", "next")
        q.again()
        q.go(10)
        self.assertEqual((q.got, len(q.told["b"])), (["next"], 1))
        self.assertRegex(q.told["b"][0], r"^Lost \d$")

    def test_whoever_leaves_during_the_cut_gives_nothing_again(self):
        p = self.pair()
        p.mode = "cut"
        p.a.publish("t", 1)
        p.a.close()
        p.clear()
        p.again()
        p.go(100)
        self.assertEqual((p.left["a"], p.got, p.b.state, p.a.ended, len(p.a._kept)), (0, [], "open", "left", 0))

    def test_a_goodbye_after_a_hole_is_read_and_the_hole_told_first(self):
        p = self.pair()
        p.mode = "cut"
        p.a.publish("t", 1), p.a.publish("t", 2)
        p.mode = "carries"
        p.clear()
        p.a.close()
        p.go(10)
        self.assertEqual((p.got, p.told["b"], p.b.ended, p.left["b"]), ([], ["Lost 2"], "other", 0))

    def test_a_road_that_fails_on_a_letter_or_a_piece(self):
        for first, lost in ((lambda a: (a.publish("t", 1), a.publish("t", 2)), [1, "next"]), (lambda a: a.publish("t", "z" * 5_000), ["next"])):
            p = self.pair()
            p.clear()
            p.fails = lambda one, p=p: one == "a" and p.left["a"] == 2
            self.assertRaises(OSError, first, p.a)
            self.assertEqual(p.left["a"], 2)  # the next pieces stay
            p.a.publish("t", "next")
            p.go(10)
            self.assertEqual((p.got, p.told), (lost, {"a": [], "b": ["Lost 1"]}))

    def test_a_failure_of_a_letter_given_again_does_not_undo_it(self):
        p = self.pair()
        p.mode = "cut"
        p.a.publish("t", 1)
        p.fails = lambda one: one == "a"
        p.a.back()  # the road is not back yet
        self.assertEqual(set(p.told["a"]), {"the road"})
        p.fails = None
        p.go(2)
        p.again()
        p.go(2)
        self.assertEqual((p.got, p.told["b"]), ([1], []))

    def test_a_road_that_brings_back_read_while_it_carries_is_believed(self):
        sides, got, wrong = {}, [], []
        sides["a"] = listen(lambda t: sides["b"].receive(t), lambda _: True, terms=["t"])
        kept = []
        sides["b"] = connect(sides["a"].invite, lambda t: sides["a"].receive(t) if "b" in sides else kept.append(t), lambda _: True, used=Used())
        for side in sides.values():
            side.onerror = wrong.append
        sides["b"].subscribe("t", got.append)
        sides["a"].receive(kept[0])
        self.assertEqual(sides["b"].state, "open")
        for v in range(40):
            sides["a"].publish("t", v)
        self.hour.go(5)
        self.assertEqual((got, wrong), (list(range(40)), []))

    def test_a_slow_road_and_a_long_message(self):
        p = self.pair(slow=2)
        p.go(30)
        self.assertEqual(p.states(), ("open", "open"))
        p.clear()
        long = "w" * 30_000
        p.a.publish("t", long)
        p.go(300)
        self.assertEqual((p.got, p.told), ([long], NOTHING))
        self.assertEqual(len(p.texts["a"]), len(set(p.texts["a"])))  # none left twice
        self.assertTrue(p.left["a"] <= 30 and p.left["b"] <= p.left["a"], p.left)

    def test_a_guest_who_says_nothing_after_the_opening(self):
        p = self.pair(yes=False)
        p.a.confirm(True)
        p.loses = lambda one: one == "a"
        p.b.confirm(True)
        p.carry()
        self.assertEqual(p.states(), ("open", "connecting"))
        p.clear()
        p.go(100)
        self.assertEqual(p.left, {"a": 0, "b": 0})
        p.a.publish("t", 1)
        p.loses = None
        p.b.back()
        p.go(10)
        self.assertEqual((p.b.state, p.got, p.told), ("open", [1], NOTHING))

    def test_the_forms_of_what_says_where_the_other_is(self):
        p = self.pair()
        p.mode = "cut"
        a, b = p.a, p.b

        def give(said):
            b.receive(a._seal(said))

        def letter(no, heard, data):
            give({"no": no, "heard": heard, "message": a._statement("t", json.dumps({"data": data}), "host")})
        word = {"back": 1, "heard": 0, "from": 1, "far": False, "ask": False}
        wrong = [{"back": 0}, {"back": 1.5}, {"back": "1"}, {"back": True}, {"heard": -1}, {"heard": None}, {"from": 0}, {"from": 2**53}, {"far": 0}, {"ask": None}, {"more": 1}, {"no": 1}]
        for change in wrong:
            give({**word, **change})
        give({k: v for k, v in word.items() if k != "ask"})
        self.assertEqual(p.told["b"], ["Malformed"] * (len(wrong) + 1))
        p.told["b"].clear()
        b.publish("t", "x")
        give({**word, "heard": 2, "ask": True})
        letter(1, 2, 1)
        self.assertEqual((p.got, p.told["b"], len(b._kept)), ([], ["Malformed"] * 2, 1))  # nothing is forgotten
        p.told["b"].clear()
        letter(2, 1, 2), letter(3, 0, 3)  # an older one says nothing
        self.assertEqual((p.got, p.told["b"], len(b._kept)), ([2, 3], [], 0))
        give({**word, "from": 6})
        give({**word, "from": 9})  # the same number again says nothing
        letter(6, 0, 6)
        self.assertEqual((p.got, p.told["b"]), ([2, 3, 6], ["Lost 2"]))

    def test_the_bytes_given_again_are_the_same(self):
        p = self.pair()
        p.mode = "cut"
        p.a.publish("t", 1)
        first = p.texts["a"][-1]
        p.clear()
        p.a.back()
        self.assertIn(first, p.texts["a"])


class Threads(unittest.TestCase):
    def test_a_road_that_comes_back_while_many_speak(self):
        """The real clock: a cut in the middle of what six threads say, and another thread that calls `back`."""
        way, cut, got, told = [], threading.Event(), [], []
        lock = threading.Lock()

        def road(to):
            def send(text):
                if not cut.is_set():
                    with lock:
                        way.append((to, text))
            return send
        a = listen(road("b"), lambda _: True, terms=["t"])
        b = connect(a.invite, road("a"), lambda _: True, used=Used())
        b.subscribe("t", got.append)
        a.onerror = lambda e: told.append(str(e))
        # The cut may take the letter that opens this side: those that come before it are refused, and come again.
        b.onerror = lambda e: told.append(str(e)) if b.state == "open" or str(e) != 'Malformed("step")' else None
        stop = threading.Event()

        def carry():
            while not stop.is_set():
                with lock:
                    one = way.pop(0) if way else None
                if one:
                    (a if one[0] == "a" else b).receive(one[1])
                else:
                    time.sleep(0.001)
        carrier = threading.Thread(target=carry, daemon=True)
        carrier.start()
        speakers = [threading.Thread(target=lambda n=n: [(a.publish("t", [n, i]), time.sleep(0.002)) for i in range(40)]) for n in range(6)]
        [s.start() for s in speakers]
        time.sleep(0.03)
        cut.set()
        time.sleep(0.05)
        cut.clear()
        for _ in range(3):
            a.back(), b.back()
            time.sleep(0.01)
        [s.join() for s in speakers]
        end = time.time() + 20
        while len(got) < 240 and time.time() < end:
            time.sleep(0.01)
        stop.set()
        carrier.join()
        self.assertEqual((len(got), told), (240, []))
        for n in range(6):
            self.assertEqual([i for who, i in got if who == n], list(range(40)))  # once, in order
        a.close(), b.close()


if __name__ == "__main__":
    unittest.main()
