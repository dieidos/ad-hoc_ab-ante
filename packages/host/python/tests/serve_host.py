"""The host module behind a real door, for a participant in another language: `serve_host.py <port> <file>`.

One JSON object a line on the standard input: ``{"invite": true}``, ``{"say": id}``, ``{"ask": id, "to": participant}``.
One a line on the standard output: what was done, and each message recorded.
"""
import json
import sys
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

HERE = Path(__file__).resolve()
sys.path[:0] = [str(HERE.parents[1]), str(HERE.parents[3] / "http/python")]
from ad_hoc_ab_ante_http import MESSAGE_MAX, Solicitation, Statement  # noqa: E402
from ad_hoc_ab_ante_host import Host, SqliteStore  # noqa: E402


def tell(**said) -> None:
    print(json.dumps(said), flush=True)


def record(participant, message, question):
    tell(recorded=message.id, value=getattr(message, "expected", None))
    return {"kept": message.id}


host = Host(SqliteStore(sys.argv[2]), name="room", record=record, allowed=lambda participant, message: True)


class Door(BaseHTTPRequestHandler):
    timeout = 20

    def do_POST(self):
        size = int(self.headers["content-length"])
        if size > MESSAGE_MAX:
            self.close_connection = True
            return self._answer(400, "application/json", b"{}")
        raw, headers = self.rfile.read(size).decode(), dict(self.headers)
        if headers.get("accept") != "text/event-stream":
            status, body = host.handle(self.path, headers, raw)
            return self._answer(status, "application/json", body.encode())
        status, pieces = host.hold(headers, raw)
        if status != 200:
            return self._answer(status, "application/json", pieces.encode())
        self.send_response(200)
        self.send_header("content-type", "text/event-stream")
        self.send_header("cache-control", "no-store")
        self.end_headers()
        try:
            for piece in pieces:
                self.wfile.write(piece.encode())
                self.wfile.flush()
        except OSError:
            pass  # the reader left

    def _answer(self, status, kind, body):
        self.send_response(status)
        self.send_header("content-type", kind)
        self.send_header("content-length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_):
        pass


if __name__ == "__main__":
    server = ThreadingHTTPServer(("localhost", int(sys.argv[1])), Door)
    server.daemon_threads = True
    threading.Thread(target=server.serve_forever, daemon=True).start()
    tell(port=server.server_port)
    for line in sys.stdin:
        order = json.loads(line)
        if "invite" in order:
            key, participant = host.invite(["board"], until=int(time.time()) + 600)
            tell(key=key, participant=participant)
        elif "say" in order:
            host.publish(Statement(order["say"], "s", "host", f"said {order['say']}", "board"))
            tell(said=order["say"])
        else:
            host.address(order["to"], Solicitation(order["ask"], "board", ("role", "guest"), "check", ("yes", "no"),
                                                   int(time.time()) + 300, "remind", "Is it right?", "token", None))
            tell(asked=order["ask"])
