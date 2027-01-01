"""A221 — one message has one text; a writer refuses what its reader refuses; the door's bodies are the file's."""
import json
import unittest
from pathlib import Path

from ad_hoc_ab_ante_http import (
    EVENT_MAX, MESSAGE_MAX, PAGE_MAX, SPEC, Observation, Page, Refused, Reply, Statement, from_wire, destination_allowed,
    held_event, page_from_wire, page_to_wire, secret_from_text, sign, to_wire, verify,
)
from ad_hoc_ab_ante_http import client

V = dict(line.split("=", 1) for line in
         (Path(__file__).parents[4] / "conformity" / "http-vectors.txt").read_text(encoding="utf-8").splitlines()
         if line and not line.startswith("#"))
NOW = 1_614_265_330


def statement(content):
    return Statement("s", "s", "a", content, "s.x")


class OneText(unittest.TestCase):
    def malformed(self, call, *args, what=None):
        with self.assertRaises(Refused) as refused:
            call(*args)
        self.assertEqual(str(refused.exception).split()[0], "Malformed")
        if what:
            self.assertIn(what, str(refused.exception))

    def test_every_form_of_the_file_is_refused_alone_and_in_a_page(self):
        forms = {k: t for k, t in V.items()
                 if k.startswith("form.") and not t.startswith("[")}
        self.assertGreaterEqual(len(forms), 15)
        for key, text in forms.items():
            with self.subTest(key):
                self.malformed(from_wire, text)
                self.malformed(page_from_wire, f'{{"spec":"{SPEC}","messages":[{text}],"cursor":"c"}}')
        self.assertEqual(to_wire(from_wire(V["text.escapes"])), V["text.escapes"])
        self.assertEqual(len(from_wire(V["text.escapes"]).content), 41)
        self.assertIn("\u2028\u2029", to_wire(statement("\u2028\u2029")))
        self.malformed(from_wire, "[" * 10_000)
        self.malformed(page_from_wire, "[" * 1_000_000)

    def test_a_writer_refuses_what_its_reader_refuses_and_the_bounds_hold(self):
        self.malformed(to_wire, statement(""), what="content")
        self.malformed(to_wire, statement("\ud800"))
        self.malformed(to_wire, Observation("o", "s.x", (("a", "1"), ("a", "2")), "generated"))
        room = MESSAGE_MAX - len(to_wire(statement("x"))) + 1
        self.assertEqual(len(to_wire(statement("x" * room))), MESSAGE_MAX)
        self.malformed(to_wire, statement("x" * (room + 1)), what="size")
        self.malformed(to_wire, statement("\u00e9" * room), what="size")
        quotes = statement('"' * (room // 2))
        page_to_wire(Page((quotes,), "c"))
        self.assertLessEqual(len(held_event(b"1" * 32, "i" * 64, 1, quotes, "c" * 256)), EVENT_MAX)
        self.malformed(page_to_wire, Page((statement("x" * room),) * (PAGE_MAX // MESSAGE_MAX + 1), "c"), what="size")

    def test_a_timestamp_and_an_id_have_one_spelling(self):
        for text in json.loads(V["form.timestamps"]) + ["9" * 5000, "1614265330\n"]:
            self.malformed(verify, b"k" * 32, "m", text, "v1,x", "b", NOW, what="timestamp")
        for msg_id in json.loads(V["form.webhook_ids"]):
            self.malformed(sign, b"k" * 32, msg_id, 1, "b", what="id")
            self.malformed(verify, b"k" * 32, msg_id, "1", "v1,x", "b", 1, what="id")
        self.malformed(sign, b"k" * 32, "m", 2 ** 53, "b")
        verify(b"k" * 32, "m", "0", sign(b"k" * 32, "m", 0, "b"), "b", 0)

    def test_a_cursor_and_a_secret_have_one_spelling(self):
        for cursor in json.loads(V["form.cursors"]) + ["\ud800"]:
            self.malformed(held_event, b"k" * 32, "m", 1, statement("x"), cursor)
            self.malformed(page_to_wire, Page((), cursor))
        for text in json.loads(V["form.secrets"]):
            self.malformed(secret_from_text, text, what="secret")
        good = sign(b"k" * 32, "m", 1, "b")
        for odd in (good.rstrip("="), good[:-2] + chr(ord(good[-2]) + 1) + "=", good[:9] + "\n" + good[9:]):
            with self.assertRaises(Refused):
                verify(b"k" * 32, "m", "1", odd, "b", 1)

    def test_half_a_pair_is_refused_and_a_clock_that_is_no_number_is_stale(self):
        self.malformed(sign, b"k" * 32, "m", 1, "\ud800")
        self.malformed(verify, b"k" * 32, "m", "1", "v1,x", "\ud800", 1)
        reader = client.HeldReader(V["sig.secret"])
        data = json.dumps({"webhook-id": "m", "webhook-timestamp": "1", "webhook-signature": "v1,x", "body": "\ud800"})
        self.malformed(lambda: list(reader.feed(f"id: c\nevent: notice\ndata: {data}\n\n", 1)))
        with self.assertRaises(Refused) as stale:
            verify(b"k" * 32, "m", "1", sign(b"k" * 32, "m", 1, "b"), "b", float("nan"))
        self.assertIn("Stale", str(stale.exception))

    def test_checked_reply_takes_codes_in_any_order(self):
        asked = from_wire(V["wire.solicitation_codes"])
        proposed = Reply("r", asked.id, asked.answer, "accept", asked.expected[0], None, "dictated",
                         tuple(sorted(((k, "1") for k, _ in asked.codes), reverse=True)))
        a = client.Attachment(base="https://host.example", attachment="room/t", secret=V["sig.secret"], observe=None)
        self.assertEqual(client.checked_reply(lambda *_: (200, "{}"), a, asked, proposed,
                                              authorize=lambda *_: True, clock=lambda: 1), {})

    def test_ipv6_is_refused_unless_known_to_be_public(self):
        for ip in V["dest.refused_ipv6"].split(",") + V["dest.refused_text"].split(","):
            self.assertFalse(destination_allowed(ip.replace("-", ".")), ip)

    def test_the_door_has_the_bytes_of_the_file(self):
        sent = []

        def post(answer):
            def call(url, headers, body):
                sent.append((url.rsplit("/", 2)[-2:], headers, body))
                return answer
            return call
        base = "https://host.example/door"
        a = client.attach_by_key(post((200, V["door.attached"])), base, "room/dk_1", platform="webhook", endpoint=None,
                                 spaces=["review"], ab_ante="pull", ad_hoc="pull")
        self.assertEqual(sent[-1][2], V["door.attach"])
        self.assertEqual((a.attachment, a.observe), ("room/tk-1", "observations"))
        page = client.read(post((200, V["door.read_answer"])), a, "ab_ante", None, NOW)
        self.assertEqual(sent[-1][2], V["door.read"])
        self.assertEqual(page_to_wire(page), V["wire.page"])
        with self.assertRaises(client.Answered) as lapsed:
            client.read(post((410, V["door.lapsed"])), a, "ab_ante", "c-41", NOW)
        self.assertEqual(sent[-1][2], V["door.read_from"])
        self.assertIn("READ_LAPSED", str(lapsed.exception))
        self.assertTrue(client.detach_by_key(post((200, V["door.detached"])), base, "room/dk_1", a.attachment))
        self.assertEqual(sent[-1][2], V["door.detach"])

    def test_a_quiet_stream_closed_cleanly_reopens_at_once(self):
        a = client.Attachment(base="https://host.example", attachment="room/t", secret=V["sig.secret"], observe=None)
        clock, pauses, openings = [NOW], [], []

        def open_stream(lived):
            def opening(url, headers, body):
                openings.append(clock[0])

                def pieces():
                    clock[0] += lived
                    yield ": \n"
                return 200, pieces()
            return opening
        for lived, paused in ((client.HELD_QUIET_S, []), (client.HELD_QUIET_S - 1, [1, 2])):
            openings.clear()
            pauses.clear()
            list(client.read_held(open_stream(lived), a, "ab_ante", None, lambda: clock[0],
                                  stop=lambda: len(openings) >= 3, sleep=pauses.append))
            self.assertEqual(pauses, paused, lived)


if __name__ == "__main__":
    unittest.main()
