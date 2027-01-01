"""The held read (A212, chapter 13), from the receiver's side — the port of ``packages/http/node/test/held.test.ts``: the
file's held events read back, every refusal by its name, then end to end over loopback (a cut and a resumption, a
lapsed cursor said, a reply with codes read against the solicitation the stream carried)."""

import codecs
import http.client
import json
import os
import sys
import threading
import time
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import urlsplit

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), os.pardir))

from ad_hoc_ab_ante_http import Refused, check_expected, from_wire, held_event, secret_from_text, verify  # noqa: E402
from ad_hoc_ab_ante_http.client import (  # noqa: E402
    HELD_PAUSES_S, HELD_PENDING_MAX, Answered, Attachment, HeldMessage, HeldReader, Lapsed, read_held, reply,
)

HERE = os.path.dirname(os.path.abspath(__file__))
VECTORS = {}
with open(os.path.join(HERE, os.pardir, os.pardir, os.pardir, os.pardir, "conformity", "http-vectors.txt"), encoding="utf-8") as f:
    for line in f.read().splitlines():
        if line.startswith("#") or not line.strip():
            continue
        k, _, val = line.partition("=")
        VECTORS[k] = val

SIGNING = VECTORS["sig.secret"]
TS = int(VECTORS["sig.timestamp"])
HELD = [json.loads(VECTORS[f"held.{k}"]) for k in ("notice", "solicitation", "statement")]


class Vectors(unittest.TestCase):
    def test_the_file_s_held_events_read_back_whatever_the_pieces_and_line_ends(self):
        stream = ": \n\n" + ": \n".join(HELD)
        for text in (stream, stream.replace("\n", "\r\n"), stream.replace("\n", "\r")):
            for size in (1, 7, len(text)):
                reader = HeldReader(SIGNING)
                got = []
                for i in range(0, len(text), size):
                    got += reader.feed(text[i:i + size], TS)
                self.assertEqual([(h.cursor, h.id, h.message.kind) for h in got],
                                 [("c-41", VECTORS["sig.id"], k) for k in ("notice", "solicitation", "statement")],
                                 f"{text[:6]!r} by {size}")

    def test_a_held_event_is_refused_by_its_name_never_cleaned(self):
        notice = HELD[0]
        cases = [
            (notice.replace('fingerprint\\":\\"3f2a9c', 'fingerprint\\":\\"3f2a9d'), TS, ("Unsigned", None)),
            (notice, TS + 301, ("Stale", None)),
            (notice.replace("event: notice", "event: statement"), TS, ("Malformed", "event")),
            (notice.replace("id: c-41", "id: " + json.loads(VECTORS["refuse.cursor_nul"])), TS, ("Malformed", "cursor")),
            (notice.replace("id: c-41\n", ""), TS, ("Malformed", "cursor")),
            (notice.replace("event: notice\n", "event: notice\nretry: 1\n"), TS, ("Malformed", "event")),
            (notice.replace('"body":', '"more":"x","body":'), TS, ("Malformed", "data")),
        ]
        for text, now, wanted in cases:
            with self.assertRaises(Refused, msg=text[:60]) as r:
                HeldReader(SIGNING).feed(text, now)
            self.assertEqual((r.exception.refusal, r.exception.what), wanted, text[:60])


def _consumer(messages, asked):
    """A consumer on loopback: the held read admitted by the signed headers, cut after its first event, resumed after
    ``Last-Event-ID``; an unknown cursor no longer kept; a reply read against the solicitation."""
    secret = secret_from_text(SIGNING)
    state = {"opened": [], "replies": [], "streams": 0}

    class Door(BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def _send(self, status, body):
            data = body.encode()
            self.send_response(status)
            self.send_header("content-type", "application/json")
            self.send_header("content-length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

        def do_POST(self):
            text = self.rfile.read(int(self.headers.get("content-length", "0"))).decode()
            try:
                if self.headers.get("x-ab-ante-attachment") != "cab/tk-1":
                    raise Refused("Unsigned")
                verify(secret, self.headers.get("webhook-id", ""), self.headers.get("webhook-timestamp", ""),
                       self.headers.get("webhook-signature", ""), text, int(time.time()))
            except Refused:
                return self._send(401, '{"code":"UNSIGNED"}')
            if self.path == "/base/reply":
                r = from_wire(text)
                try:
                    check_expected(r, asked)
                except Refused:
                    return self._send(422, '{"code":"UNEXPECTED"}')
                state["replies"].append(r)
                return self._send(200, '{"recorded":true}')
            if self.path != "/base/read" or self.headers.get("accept") != "text/event-stream":
                return self._send(404, "{}")
            last = self.headers.get("last-event-id")
            state["opened"].append((last, json.loads(text)["half"]))
            try:
                start = 0 if last is None else int(last.removeprefix("c-")) if last.startswith("c-") else -1
            except ValueError:
                start = -1
            if not 0 <= start <= len(messages):
                return self._send(410, '{"code":"READ_LAPSED"}')
            state["streams"] += 1
            first = state["streams"] == 1
            self.send_response(200)
            self.send_header("content-type", "text/event-stream")
            self.send_header("cache-control", "no-store")
            self.end_headers()
            self.wfile.write(b": \n\n")
            until = min(start + 1, len(messages)) if first else len(messages)
            for n in range(start, until):
                event = held_event(secret, f"w-{n}", int(time.time()), messages[n], f"c-{n + 1}")
                self.wfile.write(event.encode())
                self.wfile.flush()
            if first:
                self.close_connection = True
                return
            # Held open: a keep-alive line now and then, until the receiver closes.
            try:
                while True:
                    time.sleep(0.05)
                    self.wfile.write(b": \n\n")
                    self.wfile.flush()
            except OSError:
                self.close_connection = True

    server = ThreadingHTTPServer(("localhost", 0), Door)
    server.daemon_threads = True
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server, state


def _open_stream(url, headers, body):
    """Reads the answer as it arrives, as text pieces; closing the iterator closes the connection."""
    parts = urlsplit(url)
    conn = http.client.HTTPConnection(parts.hostname, parts.port, timeout=10)
    conn.request("POST", parts.path, body=body.encode(), headers=dict(headers))
    res = conn.getresponse()

    def pieces():
        decoder = codecs.getincrementaldecoder("utf-8")()
        try:
            while True:
                data = res.read1(4096)
                if not data:
                    return
                yield decoder.decode(data)
        finally:
            conn.close()

    if res.status != 200:
        text = res.read().decode()
        conn.close()
        return res.status, iter([text])
    return res.status, pieces()


def _post(url, headers, body):
    parts = urlsplit(url)
    conn = http.client.HTTPConnection(parts.hostname, parts.port, timeout=10)
    try:
        conn.request("POST", parts.path, body=body.encode(), headers=dict(headers))
        res = conn.getresponse()
        return res.status, res.read().decode()
    finally:
        conn.close()


class EndToEnd(unittest.TestCase):
    def test_held_read_cut_resumed_lapsed_said_and_a_reply_with_codes_recorded(self):
        asked = from_wire(VECTORS["wire.solicitation_codes"])
        server, state = _consumer([from_wire(VECTORS["wire.notice"]), asked], asked)
        try:
            # The address the server is bound to, as it says it: the client calls that one, never a name to resolve.
            host, port = server.server_address[:2]
            a = Attachment(f"http://{host}:{port}/base", "cab/tk-1", SIGNING)
            got = []
            done = lambda: sum(isinstance(h, HeldMessage) for h in got) >= 2  # noqa: E731
            paused = []
            for held in read_held(_open_stream, a, "ab_ante", "c-old", lambda: int(time.time()), stop=done,
                                  sleep=paused.append):
                got.append(held)
                if done():
                    break
            self.assertEqual([("lapsed",) if isinstance(h, Lapsed) else (h.cursor, h.id, h.message.kind) for h in got],
                             [("lapsed",), ("c-1", "w-0", "notice"), ("c-2", "w-1", "solicitation")])
            self.assertEqual(state["opened"], [("c-old", "ab_ante"), (None, "ab_ante"), ("c-1", "ab_ante")])
            self.assertEqual(paused, [HELD_PAUSES_S[0]])
            s = got[2].message
            codes = {k: "x" * n for k, n in s.codes}
            reply(_post, a, id="r-9", solicitation=s.id, answer=s.answer, outcome="accept", expected=s.expected[0],
                  now=int(time.time()), codes=codes)
            self.assertEqual([(r.id, dict(r.codes)) for r in state["replies"]], [("r-9", codes)])
            with self.assertRaises(Answered) as r:
                reply(_post, a, id="r-10", solicitation=s.id, answer=s.answer, outcome="accept",
                      expected=s.expected[0], now=int(time.time()), codes={k: v + "x" for k, v in codes.items()})
            self.assertEqual((r.exception.status, r.exception.code), (422, "UNEXPECTED"))
        finally:
            server.shutdown()
            server.server_close()



A = Attachment("https://consumer.example/base", "cab/tk-1", SIGNING)


class Bounds(unittest.TestCase):
    def test_l1_openings_that_give_nothing_verified_are_paused_longer_each_time(self):
        opened, paused = [], []
        stopping = lambda: len(paused) >= len(HELD_PAUSES_S) + 2  # noqa: E731

        def open_stream(url, headers, body):
            opened.append(headers.get("last-event-id"))
            return 200, iter([": \n\n"])

        self.assertEqual(list(read_held(open_stream, A, "ab_ante", None, lambda: TS, stop=stopping,
                                        sleep=paused.append)), [])
        self.assertEqual(paused, list(HELD_PAUSES_S) + [HELD_PAUSES_S[-1]] * 2)
        self.assertEqual(len(opened), len(HELD_PAUSES_S) + 2)  # each pause follows an opening; the last ends the read

    def test_l1_a_second_410_with_no_cursor_sent_ends_the_read_by_its_name(self):
        sent = []

        def open_stream(url, headers, body):
            sent.append(headers.get("last-event-id"))
            return 410, iter(['{"code":"READ_LAPSED"}'])

        got = []
        with self.assertRaises(Answered) as r:
            for held in read_held(open_stream, A, "ab_ante", "c-old", lambda: TS, sleep=lambda s: None):
                got.append(held)
        self.assertEqual((r.exception.status, r.exception.code), (410, "READ_LAPSED"))
        self.assertEqual([type(h) for h in got], [Lapsed])
        self.assertEqual(sent, ["c-old", None])

    def test_l2_what_waits_for_its_end_is_bounded(self):
        at = HELD_PENDING_MAX + 1
        with self.assertRaises(Refused) as r:
            HeldReader(SIGNING).feed("x" * at, TS)
        self.assertEqual((r.exception.refusal, r.exception.what), ("Malformed", "event"))
        reader = HeldReader(SIGNING)
        reader.feed("data: " + "x" * (at // 2 + 1) + "\n", TS)
        with self.assertRaises(Refused):
            reader.feed("id: " + "y" * (at // 2 + 1) + "\n", TS)
        self.assertEqual(HeldReader(SIGNING).feed("x" * HELD_PENDING_MAX, TS), [])
        pulled = []

        def endless():
            while True:
                pulled.append(4096)
                yield "y" * 4096

        with self.assertRaises(Answered) as r:
            list(read_held(lambda url, h, b: (500, endless()), A, "ab_ante", None, lambda: TS))
        self.assertEqual((r.exception.status, r.exception.code), (500, "refused"))
        self.assertLessEqual(sum(pulled), HELD_PENDING_MAX + 2 * 4096)


if __name__ == "__main__":
    unittest.main()
