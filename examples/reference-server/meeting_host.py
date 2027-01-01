"""One ephemeral invitation per participant. Loopback only, no production identity service."""
import base64
import hashlib
import hmac
import json
import secrets
import socket
import threading
import time
from contextlib import contextmanager
from dataclasses import dataclass, field
from functools import wraps
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from ad_hoc_ab_ante_http import (
    TOLERANCE_S, Page, Refused, Reply, Solicitation, Statement, check_expected, from_wire, held_event, page_to_wire,
    verify,
)

#: The machine itself, and nobody else.
LOOPBACK = socket.inet_ntoa(socket.INADDR_LOOPBACK.to_bytes(4, "big"))

#: A held read says it is alive more often than the shortest idle limit on its path.
KEEP_ALIVE_S = 15
#: What one seat may make the host keep: cancelling costs nothing to whoever sends, and each reply is remembered.
REPLIES_MAX = 32
CALLS_MAX = 2_000


def while_open(operation):
    @wraps(operation)
    def checked(self, *args, **kwargs):
        with self.lock:
            if self.closed or self.clock() >= self.deadline:
                self.close()
                raise ValueError("room closed")
            return operation(self, *args, **kwargs)
    return checked


def fingerprint(*parts):
    """What the host keeps of an identifier or a key (A210). Each part is preceded by its length."""
    return hashlib.sha256(b"".join(len(p.encode()).to_bytes(4, "big") + p.encode() for p in parts)).digest()


class Named(Exception):
    """A refusal said by its name, to whoever has proven something: a valid ticket, or a genuine key."""

    def __init__(self, status, code):
        super().__init__(code)
        self.status, self.code = status, code


@dataclass
class Seat:
    """One invitation, and what belongs to the person rather than to one of their tickets: leaving and coming back
    neither asks the question twice nor lets anybody answer it twice."""
    name: str
    expires: int
    start_at: int
    question: Solicitation
    taken: bool = False
    closed: bool = False
    calls: int = 0  # over all its tickets: coming back does not start the count again
    replies: dict = field(default_factory=dict)  # fingerprint of a reply's id: (fingerprint of its bytes, the answer)


@dataclass
class Ticket:
    seat: Seat
    key: bytes
    secret: bytes
    stream: object = None  # the one held read of this ticket: another takes its place


@dataclass(frozen=True)
class Kept:
    """What the board keeps: the statement, and by whose hand its reply came (H11). The wire's statement has no field
    for the second; the record does."""
    statement: Statement
    provenance: str


class Room:
    """The rules H1, H2, H5, H6 and H8 to H11 of ``spec/18-hosting.md``, on one machine and in memory. Every gesture is
    made whole under one lock: nothing is awaited between a check and what it allows."""

    def __init__(self, *, lifetime=300, clock=lambda: int(time.time())):
        self.lock = threading.Condition(threading.RLock())
        self.clock = clock
        self.deadline = clock() + lifetime
        self.closed = False
        self.zone = secrets.token_hex(16)
        self.seats = {}
        self.members = {}
        self.board = []
        self.seen = set()

    def close(self):
        """No retention in this example. Closing never transfers rights to another run."""
        with self.lock:
            self.closed = True
            self.seats.clear()
            self.members.clear()
            self.board.clear()
            self.seen.clear()
            self.lock.notify_all()

    @while_open
    def invite(self, name, *, history=False):
        key = "room/dk_" + secrets.token_hex(24)
        question = Solicitation(secrets.token_hex(12), "review", ("role", name), "your_turn",
                                ("yes", "no"), self.deadline, "remind",
                                "Do you approve the result? Share only your vote with this room.",
                                secrets.token_hex(16), None)
        self.seats[fingerprint(key)] = Seat(name, self.deadline, 0 if history else len(self.board), question)
        return key

    @while_open
    def handle(self, path, headers, raw):
        if path == "/key/attach":
            return self._attach(fingerprint(headers["x-ab-ante-key"]), json.loads(raw))
        if path == "/key/detach":
            return self._detach(fingerprint(headers["x-ab-ante-key"]), json.loads(raw))
        member = self._admit(headers, raw)
        if path == "/read":
            return self._read(member.seat, json.loads(raw))
        if path == "/reply":
            return self._reply(member.seat, raw)
        raise ValueError

    @while_open
    def hold(self, headers, raw):
        """A read kept open (``spec/13-held-read.md``): what it writes, piece by piece."""
        member = self._admit(headers, raw)
        data = json.loads(raw)
        if set(data) != {"half"}:
            raise ValueError
        cursor = headers.get("last-event-id")
        self._after(member.seat, data["half"], cursor)  # refused, or lapsed, before anything is answered
        member.stream = stream = object()
        self.lock.notify_all()
        return self._events(member, stream, data["half"], cursor)

    def _events(self, member, stream, half, cursor):
        end = min(self.clock() + TOLERANCE_S, self.deadline)

        def admitted():
            return (not self.closed and self.clock() < end and member.stream is stream
                    and any(other is member for other in self.members.values()))
        while True:
            with self.lock:
                # Asked again at every event and every line: a stream never outlives what admitted it.
                if not admitted():
                    return
                waiting, _ = self._after(member.seat, half, cursor)
                piece = ": \n"
                if waiting:
                    message, cursor = waiting[0], waiting[0].id
                    known = "msg_" + fingerprint(message.kind, message.id).hex()[:24]  # the same when written again
                    piece = held_event(member.secret, known, self.clock(), message, cursor)
            yield piece
            with self.lock:
                if admitted() and not self._after(member.seat, half, cursor)[0]:
                    self.lock.wait(KEEP_ALIVE_S)

    def _admit(self, headers, raw):
        ticket = headers["x-ab-ante-attachment"]
        member = self.members[fingerprint(ticket)]
        mid = headers["webhook-id"]
        verify(member.secret, mid, headers["webhook-timestamp"], headers["webhook-signature"], raw, self.clock())
        call = fingerprint(ticket, mid)
        if call in self.seen or member.seat.calls >= CALLS_MAX:
            raise ValueError
        self.seen.add(call)
        member.seat.calls += 1
        return member

    def _attach(self, key, data):
        if data != dict(platform="webhook", spaces=["review"], endpoint=None, ab_ante="pull", ad_hoc="pull"):
            raise ValueError
        seat = self.seats[key]
        if seat.taken:
            raise Named(409, "SESSION_FULL")
        seat.taken = True  # H1: checked and marked in one gesture
        ticket, secret = secrets.token_hex(16), secrets.token_bytes(32)
        self.members[fingerprint("room/" + ticket)] = Ticket(seat, key, secret)
        return dict(ticket=ticket, attachment="room/" + ticket, secret="whsec_" + base64.b64encode(secret).decode())

    def _detach(self, key, data):
        if set(data) != {"ticket"}:
            raise ValueError
        ticket = fingerprint("room/" + data["ticket"])
        if self.members[ticket].key != key:
            raise ValueError
        self.members.pop(ticket).seat.taken = False  # H2: once, since the ticket is gone
        self.lock.notify_all()
        return {"detached": True}

    def _read(self, seat, data):
        if set(data) != {"half", "cursor"}:
            raise ValueError
        waiting, cursor = self._after(seat, data["half"], data["cursor"])
        return {"page": page_to_wire(Page(tuple(waiting), cursor))}

    def _after(self, seat, half, cursor):
        """What follows a cursor in one half, and the cursor after it."""
        if half == "ab_ante":
            items = [seat.question]
        elif half == "ad_hoc":
            items = [kept.statement for kept in self.board[seat.start_at:]]
        else:
            raise ValueError
        cursors = [None] + [item.id for item in items]
        if cursor not in cursors + ["empty"]:
            raise Named(410, "READ_LAPSED")
        start = 0 if cursor == "empty" else cursors.index(cursor)
        waiting = [item for item in items[start:] if not (item is seat.question and seat.closed)]
        return waiting, cursors[-1] or "empty"

    def _reply(self, seat, raw):
        msg = from_wire(raw)
        if not isinstance(msg, Reply):
            raise ValueError
        known, same = fingerprint(msg.id), fingerprint(raw)
        if known in seat.replies:  # H9: the same bytes get the same answer, other bytes are refused
            before, answer = seat.replies[known]
            if before != same:
                raise ValueError
            return answer
        question = seat.question
        if (seat.closed or len(seat.replies) >= REPLIES_MAX or msg.solicitation != question.id or msg.sentence is not None
                or not hmac.compare_digest(msg.answer.encode(), question.answer.encode())):
            raise ValueError
        check_expected(msg, question)
        answer = {"ok": True}
        if msg.outcome == "accept":
            self.board.append(Kept(Statement(question.id, self.zone, seat.name, msg.expected, "review"),
                                   msg.provenance))
        seat.replies[known] = (same, answer)
        seat.closed = msg.outcome != "cancel"  # H8: after the record; H10: cancelling decides nothing
        self.lock.notify_all()
        return answer


@contextmanager
def serve(room):
    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_POST(self):
            self.connection.settimeout(4)
            try:
                size = int(self.headers["Content-Length"])
                if not 0 < size <= 8192:
                    raise ValueError
                raw = self.rfile.read(size).decode()
                if self.path == "/read" and self.headers.get("accept") == "text/event-stream":
                    return self.stream(room.hold(self.headers, raw))
                result = room.handle(self.path, self.headers, raw)
                status = 200
            except Named as refusal:
                status, result = refusal.status, {"code": refusal.code}
            except (Refused, KeyError, ValueError, TypeError, AttributeError, RecursionError):
                status, result = 400, {"code": "ATTACHMENT_REFUSED"}
            body = json.dumps(result).encode()
            self.send_response(status)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def stream(self, pieces):
            self.send_response(200)
            self.send_header("Content-Type", "text/event-stream")
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            try:
                for piece in pieces:
                    self.wfile.write(piece.encode())
                    self.wfile.flush()
            except OSError:
                pass  # the receiver left; its ticket and what waits for it stay

    with ThreadingHTTPServer((LOOPBACK, 0), Handler) as server:
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        # The deadline erases by itself: it does not wait for somebody to call.
        end = threading.Timer(max(0, room.deadline - room.clock()), room.close)
        end.daemon = True
        end.start()
        try:
            yield "http://%s:%d" % server.server_address
        finally:
            end.cancel()
            room.close()
            server.shutdown()
            thread.join()
