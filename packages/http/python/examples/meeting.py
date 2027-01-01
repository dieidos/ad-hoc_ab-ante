"""Two roles on one machine. Run with the installed Python library."""
import base64
import json
import secrets
import socket
import threading
import time
from dataclasses import replace
from http.client import HTTPConnection
from http.server import BaseHTTPRequestHandler, HTTPServer
from urllib.parse import urlsplit

from ad_hoc_ab_ante_http import (
    Page, Refused, Reply, Solicitation, check_expected, from_wire, page_to_wire, verify,
)
from ad_hoc_ab_ante_http.client import Attachment, checked_reply, read

#: The machine itself, and nobody else.
LOOPBACK = socket.inet_ntoa(socket.INADDR_LOOPBACK.to_bytes(4, "big"))


def clock():
    return int(time.time())


def meeting():
    key = secrets.token_bytes(32)
    ticket = "example/" + secrets.token_hex(16)
    question = Solicitation("q1", "review", ("role", "reviewer"), "your_turn",
                            ("yes", "no"), clock() + 60, "remind",
                            "Can you review this result?", secrets.token_hex(16), None)
    seen = set()
    answers = []

    class Host(BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_POST(self):
            self.connection.settimeout(3)
            try:
                size = int(self.headers["Content-Length"])
                if not 0 < size <= 8192 or self.headers.get("x-ab-ante-attachment") != ticket:
                    raise ValueError
                body = self.rfile.read(size).decode()
                mid = self.headers["webhook-id"]
                verify(key, mid, self.headers["webhook-timestamp"],
                       self.headers["webhook-signature"], body, clock())
                if mid in seen or clock() >= question.deadline:
                    raise ValueError
                seen.add(mid)
                if self.path == "/read" and json.loads(body) == {"half": "ab_ante", "cursor": None}:
                    result = {"page": page_to_wire(Page((question,), "c-1"))}
                elif self.path == "/reply":
                    answer = from_wire(body)
                    if (answers or not isinstance(answer, Reply) or answer.solicitation != question.id
                            or answer.answer != question.answer or answer.sentence is not None):
                        raise ValueError
                    check_expected(answer, question)
                    answers.append(answer)
                    result = {"ok": True}
                else:
                    raise ValueError
            except (Refused, ValueError, TypeError, KeyError):
                self.send_error(400)
                return
            data = json.dumps(result).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

    with HTTPServer((LOOPBACK, 0), Host) as server:
        server.timeout = 3
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        base = "http://%s:%d" % server.server_address
        peer = Attachment(base, ticket, "whsec_" + base64.b64encode(key).decode())
        sent = []

        def post(url, headers, body):
            if url not in (base + "/read", base + "/reply"):
                raise ValueError("unapproved endpoint")
            conn = HTTPConnection(*server.server_address, timeout=4)
            try:
                sent.append(urlsplit(url).path)
                conn.request("POST", sent[-1], body.encode("utf-8"), headers)
                response = conn.getresponse()
                return response.status, response.read().decode()
            finally:
                conn.close()

        try:
            ask, = read(post, peer, "ab_ante", None, clock()).messages
            if not isinstance(ask, Solicitation) or ask.recipient != ("role", "reviewer"):
                raise ValueError("wrong invitation")
            choice = Reply("r1", ask.id, ask.answer, "accept", "yes", None, "generated")

            def allowed(url, attachment, body):
                return (url == base + "/reply" and attachment == ticket
                        and from_wire(body) == choice)

            try:
                checked_reply(post, peer, ask, replace(choice, sentence="private note"),
                              authorize=allowed, clock=clock)
            except Refused:
                if sent != ["/read"]:
                    raise RuntimeError("unexpected transmission")
            else:
                raise RuntimeError("unexpected approval")
            checked_reply(post, peer, ask, choice, authorize=allowed, clock=clock)
            if answers != [choice] or sent != ["/read", "/reply"]:
                raise RuntimeError("exchange failed")
            print("PASS: signed read, private note withheld, one signed reply accepted")
        finally:
            server.shutdown()
            thread.join()


if __name__ == "__main__":
    meeting()
