"""Two devices meet through this program (chapter 14). It passes sealed envelopes and can open none.

    python serve.py          this computer only: two windows
    python serve.py --lan    the devices of the same network

A trial, not a host: plain HTTP, everything in memory, gone when it stops. It hands the invitation over, so it holds the
invitation's key: this is the road nobody can trust, and the reason why the two persons compare six digits aloud.
"""
import json
import re
import secrets
import socket
import sys
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

HERE = Path(__file__).resolve().parent
FILES = {
    "/": ("index.html", "text/html; charset=utf-8"),
    "/page.js": ("page.js", "text/javascript"),
    "/meet.js": ("meet.js", "text/javascript"),
    "/keep.mjs": ("../keep-a-place/keep.mjs", "text/javascript"),
    "/pkg/ad_hoc_ab_ante_wasm.js": ("pkg/ad_hoc_ab_ante_wasm.js", "text/javascript"),
    "/pkg/ad_hoc_ab_ante_wasm_bg.wasm": ("pkg/ad_hoc_ab_ante_wasm_bg.wasm", "application/wasm"),
}
#: No letter or digit read as another.
LETTERS = "ABCDEFGHJKMNPQRSTUVWXYZ23456789"
BODY_MAX, ROOMS_MAX, WAITING_MAX, ROOM_S = 40_000, 16, 256, 3_900
#: A held read answers at once when an envelope comes, and empty after `HOLD_S`. At most `HELD_MAX` for each side of a room.
HOLD_S, HELD_MAX = 5, 2
ROOM = re.compile(r"/room/([A-Z0-9]{6})(?:/(host|guest)(?:/(\d{1,4})(/held)?)?)?")

rooms, lock = {}, threading.Condition()


def sweep() -> None:
    """Forgets every room whose time has passed, and all it held."""
    with lock:
        for code in [c for c, r in rooms.items() if time.monotonic() > r["until"]]:
            del rooms[code]


def answer(method: str, path: str, body: str):
    """The status and the JSON body of one call."""
    with lock:
        sweep()
        if (method, path) == ("POST", "/room"):
            if len(rooms) >= ROOMS_MAX:
                return 409, {"code": "FULL"}
            code = "".join(secrets.choice(LETTERS) for _ in range(6))
            rooms[code] = {"invitation": body, "host": [], "guest": [], "held": {"host": 0, "guest": 0},
                           "until": time.monotonic() + ROOM_S}
            return 200, {"room": code}
        asked = ROOM.fullmatch(path)
        room = rooms.get(asked[1]) if asked else None
        if room is None:
            return 404, {"code": "NO_ROOM"}
        side, after = asked[2], asked[3]
        if method == "GET" and side is None:
            return 200, {"invitation": room["invitation"]}
        if method == "GET" and after is not None:
            if asked[4] and room["held"][side] < HELD_MAX:
                room["held"][side] += 1
                try:
                    lock.wait_for(lambda: len(room[side]) > int(after), HOLD_S)
                finally:
                    room["held"][side] -= 1
            return 200, {"envelopes": room[side][int(after):]}
        if method == "POST" and side and after is None:
            if len(room[side]) >= WAITING_MAX:
                return 409, {"code": "FULL"}
            room[side].append(body)
            lock.notify_all()
            return 200, {}
        return 404, {"code": "NO_ROOM"}


class Relay(BaseHTTPRequestHandler):
    timeout = 20
    disable_nagle_algorithm = True
    protocol_version = "HTTP/1.1"  # one connection serves many calls: opening one costs more than a message

    def _send(self, status: int, kind: str, body: bytes) -> None:
        self.send_response(status)
        for name, value in (("content-type", kind), ("content-length", str(len(body))), ("cache-control", "no-store"),
                            ("x-content-type-options", "nosniff"), ("x-frame-options", "DENY"),
                            ("referrer-policy", "no-referrer")):
            self.send_header(name, value)
        if self.close_connection:
            self.send_header("connection", "close")
        self.end_headers()
        self.wfile.write(body)

    def _refuse(self) -> None:
        """Nothing says where the next call begins: this connection ends here, and the other side is told."""
        self.close_connection = True
        self._send(400, "application/json", b'{"code":"REFUSED"}')

    def _answer(self, method: str, body: str) -> None:
        status, said = answer(method, self.path, body)
        self._send(status, "application/json", json.dumps(said).encode())

    def do_GET(self):
        if self.headers.get("content-length", "0") != "0" or "transfer-encoding" in self.headers:
            return self._refuse()
        if self.path in FILES:
            name, kind = FILES[self.path]
            return self._send(200, kind, (HERE / name).read_bytes())
        self._answer("GET", "")

    def do_POST(self):
        size = self.headers.get("content-length", "")
        # Another site's page cannot send this type without asking first, and is never told yes.
        if (not size.isdecimal() or int(size) > BODY_MAX or "transfer-encoding" in self.headers
                or self.headers.get("content-type") != "application/json"):
            return self._refuse()
        try:
            body = self.rfile.read(int(size)).decode()
        except UnicodeDecodeError:
            return self._refuse()
        self._answer("POST", body)

    def log_message(self, *_):
        """Nothing: a path names a room."""


class Server(ThreadingHTTPServer):
    daemon_threads = True

    def service_actions(self):
        """Twice a second: a room is forgotten at its time, whether or not anybody calls again."""
        sweep()

    def handle_error(self, request, client_address):
        """A device that goes away is not an error, and its address is written nowhere."""
        if not isinstance(sys.exc_info()[1], (ConnectionError, TimeoutError)):
            super().handle_error(request, client_address)


def main() -> None:
    if not (HERE / FILES["/pkg/ad_hoc_ab_ante_wasm.js"][0]).exists():
        sys.exit("The browser module is not built. See README.md.")
    lan = "--lan" in sys.argv
    port = next((int(a) for a in sys.argv[1:] if a.isdecimal()), 8787)
    server = Server(("" if lan else "localhost", port), Relay)
    print(f"http://localhost:{server.server_port}", flush=True)
    if lan:
        for address in sorted({a[4][0] for a in socket.getaddrinfo(socket.gethostname(), None, socket.AF_INET)}):
            print(f"http://{address}:{server.server_port}", flush=True)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass


if __name__ == "__main__":
    main()
