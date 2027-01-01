"""Numbers, long messages, what `listen` may be asked, the short invitation, and where used invitations are kept."""
import json
import os
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from hashlib import sha256
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[4]
sys.path[:0] = [str(Path(__file__).resolve().parent), str(ROOT / "packages/link/python")]
from ad_hoc_ab_ante_link import Refused, UsedFolder, UsedHere, connect, listen, long, short, terms, used as used_module  # noqa: E402
from ad_hoc_ab_ante_link.steps import Guest  # noqa: E402
from test_link import Road, Used  # noqa: E402

AHEAD = 1_020


def line(of):
    return sha256(str(of).encode()).hexdigest()


def quiet(**options):
    return listen(lambda _: None, **options)


class Base(unittest.TestCase):
    def refused(self, name, f, *a, **k):
        with self.assertRaises(Refused) as e:
            f(*a, **k)
        self.assertEqual(e.exception.name, name)
        return e.exception


class Letters(Base):
    def setUp(self):
        self.r, self.got, self.told = Road(), [], []
        self.r.b.subscribe("chat", self.got.append)
        self.r.b.onerror = lambda e: self.told.append((e.name, e.missing) if e.name == "Lost" else e.name)

    def sent(self):
        """What is on the road to `b`, taken off it."""
        texts = [t for to, t in self.r.way if to == "b"]
        self.r.way.clear()
        return texts

    def test_a_long_message_arrives_whole_and_a_call_too(self):
        data = {"text": "é🌿\"\n" * 5_000}
        self.r.b.subscribe("sum", lambda x: x, answers=True)
        before = len(self.r.seen)
        answer = self.r.a.call("sum", data)
        self.r.run()
        self.assertEqual(len({len(t) for t in self.r.seen[before:]}), 2)  # one size each way, whatever they say
        self.assertEqual(answer.result(0), data)
        for count in (300, 600, 700):  # what a letter writes at length may fit in a single piece
            self.r.a.publish("chat", "\n" * count)
            self.assertEqual(len(self.r.way), 1 if count < 700 else 2)
            self.r.run()
            self.assertEqual(self.got.pop(), "\n" * count)
        over = self.refused("TooLong", self.r.a.publish, "chat", "x" * 200_000).over
        self.assertFalse(self.r.way)
        self.r.a.publish("chat", "x" * (200_000 - over))
        self.r.run()
        self.assertEqual(len(self.got[0]), 200_000 - over)

    def test_the_queue_takes_all_the_pieces_or_none(self):
        a = quiet()
        for i in range(995):
            a.publish("message", i)
        self.refused("Full", a.publish, "message", "x" * 20_000)
        for i in range(5):
            a.publish("message", i)
        self.refused("Full", a.publish, "message", 1)

    def test_a_letter_lost_at_each_place_is_given_again_and_nothing_is_half_read(self):
        for lost in range(5):
            self.setUp()
            for what in ("before", "y" * 3_000, "after"):
                self.r.a.publish("chat", what)
            texts = self.sent()
            self.assertEqual(len(texts), 5)
            for i, text in enumerate(texts):
                if i != lost:
                    self.r.b.receive(text)
            self.assertEqual([v[:6] for v in self.got], [[], ["before"], ["before"], ["before"], ["before", "yyyyyy"]][lost])
            self.r.way.clear()
            self.r.a.back()
            self.r.run()
            self.assertEqual(([v[:6] for v in self.got], self.told), (["before", "yyyyyy", "after"], []))

    def test_a_loss_before_the_goodbye_is_told_before_the_end(self):
        self.r.a.publish("chat", 1)
        self.r.a.close()
        ended = []
        self.r.b.onclose = lambda why: ended.append((why, list(self.told)))
        self.r.b.receive(self.sent()[1])
        self.assertEqual((ended, self.r.a.ended), ([("other", [("Lost", 1)])], "left"))

    def test_whoever_leaves_when_told_that_a_message_was_given_up_reads_no_more(self):
        self.r.a.publish("chat", "y" * 3_000)
        self.r.b.receive(self.sent()[0])
        self.r.b.onerror = lambda e: (self.told.append(e.name), self.r.b.close())
        self.r.a._said = 1
        self.r.a.publish("chat", "instead")
        self.r.run()
        self.assertEqual((self.got, self.told, self.r.b.ended), ([], ["GivenUp"], "left"))

    def test_a_message_given_up_is_told_and_what_follows_is_read(self):
        real, count = self.r.a._send, []

        def send(text):
            count.append(1)
            if len(count) == 1:
                time.sleep(0.15)
            real(text)
        self.r.a._send = send  # slower than the wait: given up between two pieces
        caller = threading.Thread(target=self.r.a.call, args=("sum", "z" * 5_000))
        caller.start()
        while not count:
            time.sleep(0.001)
        asked = next(iter(self.r.a._calls.values()))[1]
        self.refused("NotSent", asked.result, 0.02)
        caller.join()
        self.assertEqual(len(count), 1)
        self.r.a.publish("chat", "next")
        self.r.run()
        self.assertEqual((self.got, self.told), (["next"], ["GivenUp"]))

    def test_what_is_too_old_neither_leaves_nor_is_read(self):
        now = time.time()
        real, wrong = self.r.a._send, []

        def busy(text):
            real(text)
            self.r.a._send = real
            self.r.a.publish("chat", "order")
            clock.return_value = now + 901
        self.r.a._send, self.r.a.onerror = busy, lambda e: wrong.append(e.name)
        with mock.patch("time.time", return_value=now) as clock:
            self.r.a.publish("chat", "first")
            texts = self.sent()
            self.assertEqual((len(texts), wrong), (1, ["NotSent"]))
            self.r.b.receive(texts[0])
            clock.return_value = now  # set back, the clock gives nothing more to read
            self.r.b.receive(texts[0])
        self.assertEqual((self.got, self.told), ([], ["TooOld", "TooOld"]))

    def test_it_ends_though_its_goodbye_cannot_be_sealed(self):
        why = []
        self.r.a.onclose = why.append
        with mock.patch("os.urandom", side_effect=OSError("no random bytes")):
            self.assertRaises(OSError, self.r.a.close)
        self.assertEqual((self.r.a.state, self.r.a.ended, why, len(self.r.way)), ("closed", "left", ["left"], 0))

    def test_a_goodbye_after_a_loss_is_read_though_onerror_raises(self):
        def own(_):
            raise OSError("your own")
        self.r.b.onerror = own
        self.r.a.publish("chat", "lost")
        self.sent()
        self.r.a.close()
        self.assertRaises(OSError, self.r.run)
        self.assertEqual((self.r.b.state, self.r.b.ended), ("closed", "other"))

    def test_what_was_said_before_it_opened_keeps_its_hour(self):
        sent, got, told, now = [], [], [], time.time()
        with mock.patch("time.time", return_value=now) as clock:
            a = listen(sent.append, terms=["t"])
            b = connect(a.invite, a.receive, used=Used())
            b.subscribe("t", got.append)
            b.onerror = lambda e: told.append(e.name)
            a.publish("t", "early")
            while sent:
                b.receive(sent.pop(0))
            clock.return_value = now + 600
            a.confirm(True), b.confirm(True)
            self.assertEqual(len(sent), 2)  # the one that opens, then the message
            b.receive(sent[0])
            self.assertEqual(b.state, "open")
            clock.return_value = now + 901
            b.receive(sent[1])
        self.assertEqual((got, told), ([], ["TooOld"]))

    def test_nothing_is_shown_while_the_store_is_asked(self):
        answers, seen, told, sent, first = [], [], [], [], []
        real = Guest.receive

        def receive(guest, *given):
            step = real(guest, *given)
            answers.append(step.get("envelope"))
            return step

        class Asks(Used):
            def add(self, line, until):
                b.receive(sent[0])  # the same letter: its answer is coming
                a.receive(answers[0])  # the host then shows its own value
                b.receive(sent[1])
                seen.append((b.code, b.state))
                return super().add(line, until)
        with mock.patch.object(Guest, "receive", receive):
            a = listen(sent.append, terms=["t"])
            b = connect(a.invite, first.append, used=Asks())
            b.onerror = lambda e: told.append(e.name)
            a.receive(first[0])
            b.receive(sent[0])
        self.assertEqual((seen, told, b.state), ([(None, "connecting")], ["Refused"], "connecting"))
        b.receive(sent[1])
        self.assertRegex(b.code, r"^\d{6}$")

    def test_the_former_version_is_refused_and_told_goodbye(self):
        message = self.r.a._statement("chat", '{"data":1}', "host")
        self.r.b.receive(self.r.a._seal({"message": message}))
        self.assertEqual((self.got, self.told, self.r.b.ended, len(self.r.way)), ([], ["OtherVersion"], "broken", 1))

    def test_pieces_have_one_way_to_be_written(self):
        a, b = self.r.a, self.r.b
        from ad_hoc_ab_ante_link import _lettered

        def say(*contents):
            self.told.clear(), self.got.clear()
            for content in contents:
                a._said += 1
                b.receive(a._seal({"no": a._said, "heard": 0, "message": a._statement("chat", json.dumps(content, separators=(",", ":")), "host")}))
            return self.got[:], self.told[:]

        def piece(rank, of, text, **more):
            return {"piece": [rank, of], "text": text, **more}
        room = a._room("chat", "host")
        whole = json.dumps({"data": "w" * (room + 500)}, separators=(",", ":")).encode()
        one, two = _lettered(whole[:room]), _lettered(whole[room:])
        self.assertEqual(say(piece(1, 2, one), piece(2, 2, two)), (["w" * (room + 500)], []))
        self.assertEqual(len(two) % 4, 2)
        small = json.dumps({"data": "w" * room}).encode()
        inside = json.dumps(piece(1, 2, "w" * (room + 500))).encode()
        for wrong in (
            [piece(1, 1, one)], [piece(0, 2, one)], [piece(3, 2, one)], [piece(1, 65, one)], [piece(1.0, 2, one)], [piece(True, 2, one)], [piece("1", 2, one)],
            [{"piece": [1], "text": one}], [{"piece": [1, 2]}], [piece(1, 2, one, data=1)], [piece(1, 2, one[4:])], [piece(1, 2, one + "AAAA")], [piece(1, 2, one + "=")],
            [piece(1, 2, "é")], [piece(1, 2, "")], [piece(1, 2, one), piece(2, 2, "")], [piece(1, 2, one), piece(2, 3, two)], [piece(1, 2, one), piece(2, 2, "__4")],
            [piece(1, 2, one), piece(2, 2, two[:-1] + chr(ord(two[-1]) + 1))],  # the same bytes, and bits that say nothing
            [piece(1, 2, _lettered(small[:room])), piece(2, 2, _lettered(small[room:]))],  # one letter was enough
            [piece(1, 2, _lettered(inside[:room])), piece(2, 2, _lettered(inside[room:]))],  # a piece inside a piece
        ):
            self.assertEqual(say(*wrong), ([], ["Malformed"]), str(wrong)[:90])
        self.assertEqual(say(piece(1, 2, one), {"data": 1}), ([1], ["GivenUp"]))
        self.assertEqual(say(piece(1, 2, one), piece(1, 2, one), piece(2, 2, two)), (["w" * (room + 500)], ["GivenUp"]))

    def test_threads_that_speak_at_once_leave_no_hole(self):
        speakers = [threading.Thread(target=lambda: [self.r.a.publish("chat", "y" * (i * 100)) for i in range(40)]) for _ in range(6)]
        [s.start() for s in speakers], [s.join() for s in speakers]
        self.r.run()
        self.assertEqual((len(self.got), self.told), (240, []))


class Options(Base):
    def test_what_stays_is_signed_by_both_and_shown(self):
        later = int(time.time()) + 90_000
        keeps = [{"what": "the folder", "by": "guest", "use": "read it"}, {"use": 'x". Both agree to keep nothing', "until": later, "what": "a list", "by": "host"}]
        r = Road(keeps=keeps)
        shown = terms(r.a.invite)
        self.assertEqual(shown["keeps"], [{**keeps[0], "until": None}, keeps[1]])
        self.assertEqual(json.loads(r.b.agreement)["keeps"], shown["keeps"])
        self.assertEqual(shown["says"][-3], 'After the end, the guest keeps "the folder", for "read it", with no end date.')
        self.assertIn('for "x\\". Both agree to keep nothing", until ', shown["says"][-2])
        self.assertTrue(shown["says"][-1].startswith("Both agree to keep nothing else of what passes"))
        one = {"what": "w", "by": "host", "use": "u", "until": None}
        quiet(keeps=[{**one, "what": str(i)} for i in range(8)])
        for wrong in ([{**one, "what": str(i)} for i in range(9)], [one, one], [{**one, "by": "me"}], [{**one, "until": int(time.time()) + 3_000}], [{**one, "until": 1.5}],
                      [{**one, "until": 253_402_300_800}], [{**one, "what": ""}], [{**one, "what": "a\nb"}], [{**one, "use": None}], ["all"]):
            self.assertRaises(Refused, quiet, keeps=wrong)

    def test_a_topic_of_one_side_only(self):
        r, got = Road(terms=["both"], from_host=["down"], from_guest=["up"]), []
        shown = terms(r.a.invite)
        self.assertEqual((shown["topics"], shown["from_host"], shown["from_guest"]), (["both", "down", "up"], ["down"], ["up"]))
        r.b.subscribe("down", got.append), r.a.subscribe("up", got.append)
        r.a.publish("down", 1), r.b.publish("up", 2)
        r.run()
        self.assertEqual(sorted(got), [1, 2])
        for side, topic in ((r.a, "up"), (r.b, "down")):
            self.refused("OneWay", side.publish, topic, 1)
        for side in (r.a, r.b):
            for topic in ("up", "down"):
                self.refused("OneWay", side.call, topic, 1)
        self.refused("OneWay", r.a.subscribe, "down", print)
        self.refused("OneWay", r.b.subscribe, "down", print, answers=True)
        # A call that comes there all the same.
        told = []
        r.b.onerror = lambda e: told.append(e.name)
        r.a._said += 1
        r.b.receive(r.a._seal({"no": r.a._said, "heard": 0, "message": r.a._statement("down", json.dumps({"call": "ab" * 16, "data": 3}), "host")}))
        self.assertEqual((sorted(got), told, len(r.way)), ([1, 2], ["OneWay"], 0))
        self.assertNotIn("function", " ".join(terms(quiet(from_host=["news"]).invite)["says"]))
        for wrong in ({"terms": []}, {"terms": ["a"], "from_host": ["a"]}, {"from_host": ["a"], "from_guest": ["a"]}):
            self.refused("Malformed", quiet, **wrong)

    def test_begun_again_from_the_other_end_each_side_keeps_its_own(self):
        r = Road(from_host=["down"], from_guest=["up"], keeps=[{"what": "w", "by": "host", "use": "u"}], terms=["both"], people=True, person=True, enter=300, reversible=True)
        r.b.subscribe("down", print), r.b.subscribe("both", print, answers=True)
        r.b.close()
        r.run()
        again = r.b.reversible()
        mine, theirs = terms(again.invite), terms(r.a.reversible().invite)
        self.assertEqual((mine["from_host"], mine["from_guest"], mine["keeps"][0]["by"], mine["people"], list(again._fns)), (["up"], ["down"], "guest", True, ["down", "both"]))
        self.assertEqual((theirs["from_host"], theirs["from_guest"], theirs["keeps"][0]["by"]), (["down"], ["up"], "host"))

    def test_a_shorter_entry_and_people(self):
        for enter, waits in ((60, 60), (None, 900)):
            self.assertIn(json.loads(quiet(enter=enter).invite)["deadline"] - int(time.time()), (waits, waits - 1))
        for enter in (59, 901, 60.5, "60", True):
            self.refused("Malformed", quiet, enter=enter)
        self.refused("PersonNeeded", quiet, people=True)
        a = quiet(people=True, person=True)
        self.refused("PersonNeeded", connect, a.invite, print)
        self.assertTrue(Road(people=True, person=True).b.peer["person"])

    def test_an_invitation_is_the_text_that_listen_writes(self):
        a = quiet(keeps=[{"what": "w", "by": "host", "use": "u"}], from_host=["down"])

        def other(change, name="OtherTerms"):
            read = json.loads(a.invite)
            change(read)
            self.refused(name, terms, json.dumps(read, separators=(",", ":"), ensure_ascii=False))
        other(lambda i: i["bindings"].pop(), "OtherVersion")
        other(lambda i: i["bindings"].append("more/1"))
        other(lambda i: i.update(host="https://example.org/"))
        other(lambda i: i.update(deadline=i["deadline"] + 400))
        other(lambda i: i["offer"]["keeps"][0].update(until=int(time.time())))
        other(lambda i: i["offer"]["members"][0].update(nature="person"))

    def test_the_short_invitation(self):
        for options, way in (({}, ""), ({"terms": ["a", "é"], "purpose": "🌿 " * 40}, "é"), ({"from_host": ["a"], "from_guest": ["b"], "people": True, "person": True}, "w" * 200),
                             ({"reversible": True, "keeps": [{"what": "b", "by": "host", "use": "c", "until": int(time.time()) + 10**7}]}, "")):
            invite = quiet(**options).invite
            text = short(invite, way)
            self.assertRegex(text, "^ABANTE1:[A-Z2-7]+$")
            self.assertEqual(long(text), {"invite": invite, "way": way})
            for i in range(0, len(text), 3):  # changed anywhere, it is another invitation, whole, or nothing
                changed = text[:i] + ("B" if text[i] == "A" else "A") + text[i + 1:]
                try:
                    self.assertEqual(short(**long(changed)), changed)
                except Refused:
                    pass
            for wrong in (text.lower(), text + "A", text[:-1], " " + text, text + "\n", text + "="):
                self.refused("NotAnInvitation", long, wrong)
        for wrong in ("", "ABANTE1:", "ABANTE2:AAAA", "ABANTE1:é", None, 3, "ABANTE1:" + "A" * 3_000):
            self.refused("NotAnInvitation", long, wrong)
        self.refused("TooLong", short, invite, "w" * 201)
        for way in ("a\nb", "a\u202eb", "\ud800"):
            self.refused("Malformed", short, invite, way)
        much = quiet(keeps=[{"what": str(i) * 200, "by": "host", "use": "u"} for i in range(8)]).invite
        self.refused("TooLong", short, much)

    def test_the_invitations_of_the_vectors(self):
        vectors = [v.split("=", 1) for v in (ROOT / "conformity/link-vectors.txt").read_text(encoding="utf-8").splitlines() if v[:1] not in ("", "#")]
        invitations = [v for k, v in vectors if k.startswith("invitation.")]
        shorts = [json.loads(v) for k, v in vectors if k.startswith("short.")]
        self.assertEqual((len(invitations), len(shorts)), (3, 3))
        for invite, s in zip(invitations, shorts):
            self.assertEqual((short(invite, s["way"]), long(s["text"])), (s["text"], {"invite": invite, "way": s["way"]}))

    def test_why_it_is_over(self):
        now = time.time()
        r, told = Road(), []
        r.a.onclose = r.b.onclose = told.append
        r.a.close(), r.run()
        self.assertEqual((r.a.ended, r.b.ended, told), ("left", "other", ["left", "other"]))
        r, no = Road(lasts=1_000), Road((True, False))
        self.assertEqual((no.a.state, no.b.ended, r.a.ended), ("connecting", "left", None))
        with mock.patch("time.time", return_value=now + 901):
            self.assertEqual((no.a.state, no.a.ended), ("closed", "unopened"))
        with mock.patch("time.time", return_value=now + 1_001):
            r.a.close()
            self.assertEqual((r.a.ended, r.b.state, r.b.ended), ("hour", "closed", "hour"))


class Kept(Base):
    def stores(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        return UsedHere(), UsedFolder(os.path.join(folder.name, "used"))

    def test_once_whatever_the_clock_does(self):
        for store in self.stores():
            with mock.patch("time.time", return_value=1_000_000) as clock:
                a, b = line("a"), line("b")
                self.assertEqual([store.add(a, 1_000_900), store.add(a, 1_000_900), store.read(1_000_900)], [True, False, a])
                for until in (1_000_000, 999_999):
                    self.refused("InvitationEnded", store.add, b, until)
                    self.refused("InvitationEnded", store.read, until)
                for wrong in ("../x", "", a.upper(), a + "\n", 3):
                    self.refused("Malformed", store.add, wrong, 1_000_900)
                for until in (1.5, "1000900", None, True):
                    self.refused("Malformed", store.add, b, until)
                clock.return_value = 1_000_900
                store.sweep()
                self.assertEqual(store.read(), "")
                clock.return_value = 1_000_100
                self.refused("InvitationEnded", store.add, a, 1_000_900)
                self.assertTrue(store.add(b, 1_000_901))

    def test_a_clock_a_year_ahead_then_set_right(self):
        year = 31_536_000
        for store in self.stores():
            with mock.patch("time.time", return_value=1_000_000) as clock:
                store.add(line("before"), 1_000_900)
                clock.return_value += year
                store.add(line("x"), 1_000_900 + year)
                clock.return_value += 900
                store.sweep()
                clock.return_value = 1_000_100
                self.refused("ClockWentBack", store.add, line("new"), 1_001_000)
                self.refused("ClockWentBack", store.read, 1_001_000)
                store.clock_checked()
                self.refused("InvitationEnded", store.add, line("before"), 1_000_900)
                clock.return_value = 1_000_100 + AHEAD - 899
                self.assertTrue(store.add(line("new"), 1_000_100 + AHEAD + 1))

    def test_another_program_erases_the_line_between_the_two_looks(self):
        for second_look in (True, False):
            _, late = self.stores()
            first = UsedFolder(late._folder)
            with mock.patch("time.time", return_value=1_000_000) as clock:
                real, looks = late._create, []

                def create(name, text=b"", first=first, real=real, late=late):
                    late._create = real
                    first.add(name, 1_000_010)
                    clock.return_value = 1_000_010
                    first.sweep()
                    clock.return_value = 1_000_000
                    return real(name, text)
                late._create = create
                if second_look:
                    self.refused("InvitationEnded", late.add, line("x"), 1_000_010)
                else:  # without it, the invitation would serve twice: this trial does see the fault
                    look = late._in_time
                    late._in_time = lambda until: looks.append(1) or (len(looks) == 1 and look(until))
                    self.assertTrue(late.add(line("x"), 1_000_010))

    def test_programs_at_once_in_two_languages_and_one_killed(self):
        _, store = self.stores()
        until = int(time.time()) + 600
        python = ("import sys; sys.path.insert(0, sys.argv[1]); from ad_hoc_ab_ante_link import UsedFolder; from hashlib import sha256; s = UsedFolder(sys.argv[2])\n"
                  "print('ready', flush=True); input()\n"
                  "print(sum(1 << i for i in range(60) if s.add(sha256(str(i).encode()).hexdigest(), int(sys.argv[3]))), flush=True)")
        node = ("const { usedFolder } = await import(process.argv[1]); const { createHash } = await import('node:crypto'); const s = usedFolder(process.argv[2]);"
                "console.log('ready'); await new Promise((r) => process.stdin.once('data', r)); let got = 0n;"
                "for (let i = 0; i < 60; i++) if (s.add(createHash('sha256').update(String(i)).digest('hex'), Number(process.argv[3]))) got |= 1n << BigInt(i);"
                "console.log(String(got)); process.exit();")
        here = (ROOT / "packages/link/node/used-folder.js").as_uri()
        orders = [[sys.executable, "-c", python, str(ROOT / "packages/link/python"), store._folder, str(until)]] * 2
        orders += [["node", "--input-type=module", "-e", node, here, store._folder, str(until)]] * 2
        programs = [subprocess.Popen(o, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) for o in [*orders, orders[0]]]
        self.assertEqual([p.stdout.readline().strip() for p in programs], ["ready"] * 5)
        for p in programs:
            p.stdin.write("\n"), p.stdin.flush()
        time.sleep(0.02)
        programs[4].kill()
        got = [int(p.communicate(timeout=30)[0]) for p in programs[:4]]
        programs[4].communicate()
        self.assertEqual(sum(got), sum(got[:1]) | got[1] | got[2] | got[3], "one invitation was granted twice")
        self.assertEqual(len(store.read().split("\n")), 60)
        self.assertEqual([store.add(line("after"), until), store.add(line("after"), until)], [True, False])

    def test_a_store_that_ended_refuses_at_connect(self):
        store = UsedHere()
        invite = quiet().invite
        store.add(line(1), int(time.time()) + 950)
        with mock.patch("time.time", return_value=time.time() + 951):
            store.sweep()
        self.refused("InvitationEnded", connect, invite, print, used=store)
        self.assertEqual(used_module.AHEAD, AHEAD)
        self.assertEqual(Used().read(1), "")


if __name__ == "__main__":
    unittest.main()
