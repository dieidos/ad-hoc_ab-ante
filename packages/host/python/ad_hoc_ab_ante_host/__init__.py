"""What stands behind the door (``spec/18-hosting.md``): seats, queues, open questions, and what was already seen.

It knows no web framework: give ``Host.handle`` the path, the headers and the raw body of a ``POST``, and send back the
status and the body it returns. It calls nobody, so it offers ``pull`` and held reads, and no ``push``. It serves no
TLS and counts nothing per network address: what stands in front of it does (H3, H15).

Everything a call checks and changes is one transaction of a ``Store``. Nothing is kept of a key, a ticket or an
identifier but its fingerprint (A210).

**Whoever reads the store can speak for every participant, and read what waits**: the attachments' secrets and the
messages are in it as they are. Let its owner alone read it, and keep it out of backups and synchronised folders. It is
not encrypted here: the key would lie beside it.

One process at a time: a held read hears what this process receives, and not what another writes in the same file.
The TypeScript and Rust hosts write the same file: what one kept, another goes on with, once the first has stopped. The
application is asked inside the transaction, so **a slow ``allowed`` or ``record`` holds everybody up**: let them read
and write near by, and never wait for a network.
"""
import base64
import hashlib
import hmac
import json
import secrets
import sqlite3
import threading
import time
from contextlib import contextmanager
from threading import local as a_thread_of_its_own
from typing import Callable, Iterator, Mapping, Optional, Sequence, Tuple

from ad_hoc_ab_ante_http import (
    MESSAGE_MAX, TOLERANCE_S, Ask, Message, Notice, Observation, Page, Refused, Reply, Solicitation, Statement, check_expected,
    from_wire, held_event, page_to_wire, to_wire, verify,
)

__all__ = ["Host", "MemoryStore", "SqliteStore", "Unavailable", "covers"]

#: A held read says it is alive more often than the shortest idle limit on its path.
KEEP_ALIVE_S = 15
#: The most messages of one page: with the longest ones, a page stays under its bound.
PAGE_MESSAGES = 100
#: What one participant may make the host keep. Beyond ``RECEIVED_MAX`` the oldest answer is forgotten, and nobody refused.
CALLS_MAX, RECEIVED_MAX, QUEUE_MAX = 2_000, 256, 1_000
#: An invitation that ended is still known for a day, to say so to whoever shows its key.
ENDED_KNOWN_S = 86_400


#: What a language of the three could not read back is never kept: a larger integer, or an answer nested deeper.
INTEGER_MAX, DEEPEST = 2 ** 53 - 1, 32


class _Named(Exception):
    """A refusal said by its name, to whoever has proven something: a valid ticket, or a genuine key."""

    def __init__(self, status: int, code: str):
        super().__init__(code)
        self.status, self.code = status, code


class Unavailable(Exception):
    """What the application answers for did not answer: nothing was recorded, and nothing leaves (H8, H13)."""


# ── The store ───────────────────────────────────────────────────────────────────────────────────────────────────────


class MemoryStore:
    """Keeps nothing across a stop. A store gives ``open()``: a transaction nobody else enters meanwhile, that keeps
    everything or nothing, with ``get``, ``put``, ``drop`` and ``all``. Keys are texts, values are JSON values. Opened
    again by the thread that holds it, it goes on inside the same transaction. One that cannot answer raises ``OSError``."""

    def __init__(self):
        self._lock = threading.RLock()
        self._kept = {}

    @contextmanager
    def open(self):
        with self._lock:
            before = dict(self._kept)
            try:
                yield self
            except BaseException:
                self._kept = before
                raise

    def get(self, table: str, key: str):
        found = self._kept.get((table, key))
        return None if found is None else json.loads(found)

    def put(self, table: str, key: str, value) -> None:
        self._kept[table, key] = json.dumps(value)

    def drop(self, table: str, key: str) -> None:
        self._kept.pop((table, key), None)

    def all(self, table: str, start: str = "") -> list:
        """The keys that begin with ``start``, ascending, and their values."""
        return [(k, json.loads(v)) for (t, k), v in sorted(self._kept.items()) if t == table and k.startswith(start)]


class SqliteStore:
    """One file. What it holds survives a stop, and with it the tickets. What is erased is overwritten in it. Make the
    file's folder readable by its owner alone: this does not do it."""

    def __init__(self, path: str):
        self._lock, self._depth = threading.RLock(), 0
        self._db = sqlite3.connect(path, isolation_level=None, check_same_thread=False, timeout=10)
        self._db.execute("PRAGMA secure_delete = ON")
        self._db.execute("CREATE TABLE IF NOT EXISTS kept (t TEXT, k TEXT, v TEXT NOT NULL, PRIMARY KEY (t, k))")

    def close(self) -> None:
        self._db.close()

    @contextmanager
    def open(self):
        with self._lock:
            inner = self._depth > 0
            try:
                self._db.execute("SAVEPOINT inner" if inner else "BEGIN IMMEDIATE")
                self._depth += 1
                try:
                    yield self
                    self._db.execute("RELEASE inner" if inner else "COMMIT")
                except BaseException:
                    # A refused COMMIT leaves the transaction open: it is undone like any other failure.
                    if inner:
                        self._db.execute("ROLLBACK TO inner")
                        self._db.execute("RELEASE inner")
                    elif self._db.in_transaction:
                        self._db.execute("ROLLBACK")
                    raise
                finally:
                    self._depth -= 1
            except sqlite3.Error as failure:
                raise OSError("the store did not answer") from failure

    def get(self, table: str, key: str):
        found = self._db.execute("SELECT v FROM kept WHERE t = ? AND k = ?", (table, key)).fetchone()
        return None if found is None else json.loads(found[0])

    def put(self, table: str, key: str, value) -> None:
        self._db.execute("INSERT OR REPLACE INTO kept VALUES (?, ?, ?)", (table, key, json.dumps(value)))

    def drop(self, table: str, key: str) -> None:
        self._db.execute("DELETE FROM kept WHERE t = ? AND k = ?", (table, key))

    def all(self, table: str, start: str = "") -> list:
        rows = self._db.execute("SELECT k, v FROM kept WHERE t = ? AND k >= ? AND k < ? ORDER BY k",
                                (table, start, start + "\U0010ffff"))
        return [(k, json.loads(v)) for k, v in rows]


# ── The rules ───────────────────────────────────────────────────────────────────────────────────────────────────────


def covers(space: str, asked: str) -> bool:
    """A space covers itself and its own levels, never its look-alikes (H7)."""
    return asked == space or asked.startswith((space + ".", space + ":"))


def _print(*parts: str) -> str:
    """The fingerprint of an identifier or a key (A210). Each part is preceded by its length."""
    said = [p.encode() for p in parts]
    return hashlib.sha256(b"".join(len(p).to_bytes(4, "big") + p for p in said)).hexdigest()


def _is_text(said) -> bool:
    """A text that UTF-8 can write: half of a surrogate pair is none, and Rust could not read the row that holds it."""
    return isinstance(said, str) and not any("\ud800" <= c <= "\udfff" for c in said)


def _is_whole(said, least: int) -> bool:
    return type(said) is int and least <= said <= INTEGER_MAX


def _fits(said, deep: int = 0) -> bool:
    """Whether the three languages read this JSON value back as it is."""
    if isinstance(said, str):
        return _is_text(said)
    if type(said) is int:
        return abs(said) <= INTEGER_MAX
    if isinstance(said, float):
        return not said.is_integer() or abs(said) <= INTEGER_MAX
    if isinstance(said, dict):
        return deep < DEEPEST and all(_is_text(k) and _fits(v, deep + 1) for k, v in said.items())
    if isinstance(said, list):
        return deep < DEEPEST and all(_fits(v, deep + 1) for v in said)
    return True


def _object(raw: str, *keys: str) -> dict:
    said = json.loads(raw)
    if not isinstance(said, dict) or set(said) != set(keys):
        raise ValueError
    return said


class Host:
    """``record(participant, message, question)`` is the application's: it keeps a reply (with its question), an ask or an
    observation, and answers a JSON object, or raises. It is called inside the transaction. If the process stops
    between it and the end of the transaction the same message comes again: **recognise it by its ``id``**. An answer the
    other languages could not read is refused as no answer: an integer beyond 2^53 - 1, half a character, more than 32
    levels. It may ``publish`` and ``address``, and nothing else.

    ``allowed(participant, message)`` says whether this message may still pass, at the instant it leaves or is received
    (H14): a withdrawal, an agreement. If it raises, nothing passes (H13). It asks nothing of the host: called from there,
    the host refuses."""

    def __init__(self, store, *, name: str, record: Callable[[str, Message, Optional[Solicitation]], Mapping],
                 allowed: Callable[[str, Message], bool], keep_s: int = 86_400, unused_s: int = 60,
                 observations: bool = False, clock: Callable[[], int] = lambda: int(time.time())):
        if not _is_text(name) or not _is_whole(keep_s, 0) or not _is_whole(unused_s, 0):
            raise ValueError("options")
        self._store, self._name, self._hour = store, name, clock
        self._asking = a_thread_of_its_own()  # what the application is answering, inside this thread's transaction
        self._record, self._allowed = record, allowed
        self._keep_s, self._unused_s, self._observations = keep_s, unused_s, observations
        self._news, self._count = threading.Condition(), 0
        self._streams = {}

    def _clock(self) -> int:
        """The hour, in whole seconds. A clock that gives none does not answer."""
        try:
            now = int(self._hour())
        except (TypeError, ValueError, OverflowError) as failure:
            raise Unavailable from failure
        if not _is_whole(now, 0):
            raise Unavailable
        return now

    def _open(self, from_record: bool = False):
        """One transaction, for the application or for a call. From inside its own, the host refuses, but ``publish`` and
        ``address`` from ``record``: what a seat or a right became there would be undone, or written over, by what follows."""
        asking = getattr(self._asking, "what", None)
        if asking is not None and not (from_record and asking == "record"):
            raise Unavailable("called from inside its own transaction")
        return self._store.open()

    # — What the application does —

    def invite(self, spaces: Sequence[str], *, until: int, seats: int = 1, many: bool = False) -> Tuple[str, str]:
        """An invitation: its key, shown once, and the participant it is for.

        One participant may hold several seats, one per tool they use: what they were asked, and what they answered,
        belongs to them and not to a ticket. With ``many``, each seat is somebody else, known once it attaches."""
        if (isinstance(spaces, str) or not spaces or not all(map(_is_text, spaces)) or not _is_whole(seats, 1)
                or not _is_whole(until, self._clock() + 1)):
            raise ValueError("invitation")
        key = f"{self._name}/dk_{secrets.token_hex(24)}"
        name = _print(key)
        with self._open() as kept:
            kept.put("invitations", name, {"spaces": list(spaces), "seats": seats, "many": bool(many), "until": until})
            if not many:
                kept.put("participants", name, self._participant(spaces, until))
        return key, name

    def revoke(self, participant: str) -> None:
        """Ends an invitation, everything it attached, and what waited."""
        with self._open() as kept:
            for name, ticket in kept.all("tickets"):
                if participant in (ticket["invitation"], ticket["participant"]):
                    self._release(kept, name, ticket)
            self._forget(kept, participant)
            kept.drop("invitations", participant)
        self._tell()

    def participants(self) -> list:
        with self._open() as kept:
            return [name for name, _ in kept.all("participants")]

    def address(self, participant: str, question: Solicitation) -> None:
        """A question to one participant. It waits for them, attached or not, until it is answered or lapses."""
        wire = to_wire(question)
        with self._open(from_record=True) as kept:
            who = kept.get("participants", participant)
            place = f"{participant}/{_print(question.id)}"
            if who is None or question.deadline <= self._clock() or kept.get("questions", place):
                raise ValueError("question")
            kept.put("questions", place, {"wire": wire, "until": question.deadline, "closed": False})
            self._queue(kept, participant, who, "ab_ante", wire, place)
        self._tell()

    def publish(self, message: Message) -> None:
        """A notice, or a statement, to everybody whose invitation covers its space, from now on."""
        if not isinstance(message, (Notice, Statement)):
            raise ValueError("message")
        half, wire = ("ab_ante" if isinstance(message, Notice) else "ad_hoc"), to_wire(message)
        with self._open(from_record=True) as kept:
            for name, who in kept.all("participants"):
                if any(covers(s, message.space) for s in who["spaces"]):
                    self._queue(kept, name, who, half, wire, None)
        self._tell()

    def sweep(self) -> None:
        """Erases what has ended. Called now and then: every reading judges by itself what has lapsed."""
        with self._open() as kept:
            now = self._clock()
            for name, ticket in kept.all("tickets"):
                if not self._holds(ticket, now):
                    self._release(kept, name, ticket)
            for name, who in kept.all("participants"):
                if now >= who["until"]:
                    self._forget(kept, name)
                else:
                    self._trim(kept, name, now)
            for table in ("seen", "questions", "received"):
                for name, one in kept.all(table):
                    if now >= one["until"]:
                        kept.drop(table, name)
            for name, one in kept.all("invitations"):
                if now >= one["until"] + ENDED_KNOWN_S:
                    kept.drop("invitations", name)

    # — The door —

    def handle(self, path: str, headers: Mapping[str, str], raw: str) -> Tuple[int, str]:
        """Answers one ``POST``: the path under the base address, and the body as received."""
        said = {k.lower(): v for k, v in headers.items()}
        name = path.lstrip("/")
        doors = {"key/attach": self._attach, "key/detach": self._detach, "read": self._read, "reply": self._reply,
                 "ask": lambda k, h, r, n: self._incoming(k, h, r, n, Ask)}
        if self._observations:
            doors["observations"] = lambda k, h, r, n: self._incoming(k, h, r, n, Observation)
        status, answer = self._guarded(lambda: self._within(doors[name], said, raw))
        if status == 200 and name != "read":
            self._tell()
        return status, json.dumps(answer, ensure_ascii=False, separators=(",", ":"))

    def hold(self, headers: Mapping[str, str], raw: str) -> Tuple[int, object]:
        """A ``read`` kept open (``accept: text/event-stream``): 200 and the pieces to send as they come, each flushed; or
        a refusal's status and its body."""
        said = {k.lower(): v for k, v in headers.items()}

        def opening(kept, headers, raw, now):
            half = _object(raw, "half")["half"]
            name, ticket = self._admit(kept, headers, raw, now)
            cursor = headers.get("last-event-id")
            self._waiting(kept, ticket, half, cursor, now)  # refused, or lapsed, before anything is answered
            return name, half, cursor, now
        status, answer = self._guarded(lambda: self._within(opening, said, raw))
        if status != 200:
            return status, json.dumps(answer)
        name, half, cursor, now = answer
        self._streams[name] = mine = object()  # one stream per ticket: this one takes the other's place (H6)
        self._tell()
        return 200, self._events(name, mine, half, cursor, now + TOLERANCE_S)

    def _events(self, name: str, mine: object, half: str, cursor: Optional[str], end: int) -> Iterator[str]:
        try:
            while True:
                try:
                    # The count is read before the store, and the two locks are never held together: whoever holds the
                    # store may tell the news.
                    heard = self._count
                    with self._open() as kept:
                        # Asked again at every event and every line: a stream never outlives what admitted it (D24).
                        now, ticket = self._clock(), kept.get("tickets", name)
                        if now >= end or self._streams.get(name) is not mine or not self._holds(ticket, now):
                            return
                        waiting = self._waiting(kept, ticket, half, cursor, now)
                        piece = ": \n"
                        if waiting:
                            cursor, wire = waiting[0]
                            message = from_wire(wire)
                            known = "msg_" + _print(name, message.kind, message.id)[:24]  # the same, written again
                            secret = base64.b64decode(ticket["secret"])
                            piece = held_event(secret, known, now, message, cursor)
                except (_Named, Unavailable, OSError):
                    return  # the next opening says why
                yield piece
                if not waiting:
                    with self._news:
                        self._news.wait_for(lambda: self._count != heard, KEEP_ALIVE_S)
        finally:
            if self._streams.get(name) is mine:
                del self._streams[name]

    def _tell(self) -> None:
        with self._news:
            self._count += 1
            self._news.notify_all()

    def _within(self, door, headers, raw):
        # Looked at before anything is read. What stands in front should refuse it sooner, before receiving it all.
        if len(raw) > MESSAGE_MAX or len(raw.encode()) > MESSAGE_MAX:
            raise ValueError
        with self._open() as kept:
            return door(kept, headers, raw, self._clock())

    @staticmethod
    def _guarded(call) -> Tuple[int, object]:
        try:
            return 200, call()
        except _Named as refusal:
            return refusal.status, {"code": refusal.code}
        except (Unavailable, OSError):
            return 503, {"code": "UNAVAILABLE"}
        except (Refused, KeyError, ValueError, TypeError, AttributeError, RecursionError):
            return 400, {"code": "ATTACHMENT_REFUSED"}  # one refusal, the same for every cause (A211)

    def _ask_application(self, asking: str, call, *said):
        self._asking.what = asking
        try:
            return call(*said)
        except Exception as failure:
            raise Unavailable from failure
        finally:
            self._asking.what = None

    # — Seats —

    @staticmethod
    def _participant(spaces, until: int) -> dict:
        return {"spaces": list(spaces), "until": until, "next": {"ab_ante": 1, "ad_hoc": 1},
                "lost": {"ab_ante": 0, "ad_hoc": 0}}

    def _holds(self, ticket: Optional[dict], now: int) -> bool:
        """A ticket nobody has used within a short time lapses, and its seat with it (H4)."""
        return ticket is not None and now < ticket["until"] and (ticket["used"] or now < ticket["since"] + self._unused_s)

    def _attach(self, kept, headers, raw, now) -> dict:
        name = _print(headers["x-ab-ante-key"])
        invitation = kept.get("invitations", name)
        if invitation is None:
            raise ValueError
        said = _object(raw, "platform", "endpoint", "spaces", "ab_ante", "ad_hoc")
        if now >= invitation["until"]:
            raise _Named(410, "INVITATION_ENDED")
        asked = said["spaces"]
        if (said["platform"] not in ("webhook", "n8n", "zapier", "make") or said["endpoint"] is not None
                or (said["ab_ante"], said["ad_hoc"]) != ("pull", "pull") or not isinstance(asked, list)
                or not all(map(_is_text, asked))):
            raise ValueError
        spaces = [s for s in asked if any(covers(given, s) for given in invitation["spaces"])]
        if not spaces:
            raise ValueError
        # The seats are counted from the tickets that hold, in the transaction that adds one: none is taken twice (H1),
        # and none stays taken by nobody (H2).
        mine = [(n, t) for n, t in kept.all("tickets") if t["invitation"] == name]
        for n, t in mine:
            if not self._holds(t, now):
                self._release(kept, n, t)
        if sum(self._holds(t, now) for _, t in mine) >= invitation["seats"]:
            raise _Named(409, "SESSION_FULL")
        ticket = secrets.token_hex(16)
        attachment, secret = f"{self._name}/{ticket}", secrets.token_bytes(32)
        held = _print(attachment)
        participant = held if invitation["many"] else name
        if invitation["many"]:
            kept.put("participants", held, self._participant(invitation["spaces"], invitation["until"]))
        kept.put("tickets", held, {
            "invitation": name, "participant": participant, "spaces": spaces, "secret": base64.b64encode(secret).decode(),
            "until": invitation["until"], "since": now, "used": False, "tag": secrets.token_hex(8),
            "past": {"ab_ante": 0, "ad_hoc": 0},
        })
        answer = {"attachment": attachment, "secret": "whsec_" + base64.b64encode(secret).decode()}
        return {**answer, "observe": "observations"} if self._observations else answer

    def _detach(self, kept, headers, raw, now) -> dict:
        said = _object(raw, "ticket")["ticket"]
        if not _is_text(said):
            raise ValueError
        name = _print(f"{self._name}/{said}")
        ticket = kept.get("tickets", name)
        if ticket["invitation"] != _print(headers["x-ab-ante-key"]) or not self._holds(ticket, now):
            raise ValueError
        self._release(kept, name, ticket)
        return {"detached": True}

    def _release(self, kept, name: str, ticket: dict) -> None:
        kept.drop("tickets", name)
        for call, _ in kept.all("seen", name + "/"):
            kept.drop("seen", call)
        if ticket["participant"] == name:
            self._forget(kept, name)

    @staticmethod
    def _forget(kept, participant: str) -> None:
        kept.drop("participants", participant)
        for table in ("queues", "questions", "received"):
            for name, _ in kept.all(table, participant + "/"):
                kept.drop(table, name)

    def _admit(self, kept, headers, raw, now) -> Tuple[str, dict]:
        """A signed call, accepted once (H12): remembered for twice the tolerance, its time being good before and after."""
        name = _print(headers["x-ab-ante-attachment"])
        ticket = kept.get("tickets", name)
        if not self._holds(ticket, now):
            raise ValueError
        call = headers["webhook-id"]
        verify(base64.b64decode(ticket["secret"]), call, headers["webhook-timestamp"], headers["webhook-signature"], raw, now)
        for known, seen in kept.all("seen", name + "/"):
            if now >= seen["until"]:
                kept.drop("seen", known)
        place = f"{name}/{_print(call)}"
        if kept.get("seen", place) or len(kept.all("seen", name + "/")) >= CALLS_MAX:
            raise ValueError
        kept.put("seen", place, {"until": now + 2 * TOLERANCE_S})
        if not ticket["used"]:
            ticket["used"] = True
            kept.put("tickets", name, ticket)
        return name, ticket

    # — Queues —

    def _queue(self, kept, participant: str, who: dict, half: str, wire: str, question: Optional[str]) -> None:
        rank = who["next"][half]
        who["next"][half] = rank + 1
        kept.put("participants", participant, who)
        kept.put("queues", f"{participant}/{half}/{rank:016d}",
                 {"wire": wire, "until": self._clock() + self._keep_s, "question": question})
        self._trim(kept, participant, self._clock())

    def _trim(self, kept, participant: str, now: int) -> None:
        """Drops what everybody read, and what the window no longer keeps: the second is a loss, and is said."""
        who = kept.get("participants", participant)
        tickets = [t for _, t in kept.all("tickets") if t["participant"] == participant and self._holds(t, now)]
        for half in ("ab_ante", "ad_hoc"):
            past = min((t["past"][half] for t in tickets), default=0)
            entries = kept.all("queues", f"{participant}/{half}/")
            for n, (name, entry) in enumerate(entries):
                rank = int(name.rsplit("/", 1)[1])
                if entry["question"]:
                    question = kept.get("questions", entry["question"])
                    done = question is None or question["closed"] or now >= question["until"]  # it waits for its answer
                    lost = False
                else:
                    done = rank <= past
                    lost = not done and (now >= entry["until"] or n < len(entries) - QUEUE_MAX)
                if done or lost:
                    kept.drop("queues", name)
                if lost:
                    who["lost"][half] = max(who["lost"][half], rank)
        kept.put("participants", participant, who)

    def _waiting(self, kept, ticket: dict, half: str, cursor: Optional[str], now: int) -> list:
        """What follows a cursor: ``(cursor, text)``. The cursor is this ticket's, and of no use to another."""
        if half not in ("ab_ante", "ad_hoc"):
            raise ValueError
        participant = ticket["participant"]
        self._trim(kept, participant, now)
        who = kept.get("participants", participant)
        after = 0
        if cursor is not None:
            tag, _, rank = str(cursor).partition("-")
            known = tag == ticket["tag"] and rank.isascii() and rank.isdigit() and len(rank) <= 16
            after = int(rank) if known else -1
            if not who["lost"][half] <= after < who["next"][half]:
                raise _Named(410, "READ_LAPSED")
        out = []
        for name, entry in kept.all("queues", f"{participant}/{half}/"):
            rank = int(name.rsplit("/", 1)[1])
            if rank <= after:
                continue
            message = from_wire(entry["wire"])
            # Judged now, and not when it was queued (H14).
            if any(covers(s, message.space) for s in ticket["spaces"]) and self._ask_application(
                    "allowed", self._allowed, participant, message) is True:
                out.append((f"{ticket['tag']}-{rank}", entry["wire"]))
                if len(out) == PAGE_MESSAGES:
                    break
        return out

    def _read(self, kept, headers, raw, now) -> dict:
        said = _object(raw, "half", "cursor")
        name, ticket = self._admit(kept, headers, raw, now)
        half, cursor = said["half"], said["cursor"]
        if cursor is not None and not _is_text(cursor):
            raise ValueError
        waiting = self._waiting(kept, ticket, half, cursor, now)
        if cursor is not None:  # coming back with it says that what came before was applied (H5)
            ticket["past"][half] = max(ticket["past"][half], int(cursor.partition("-")[2]))
            kept.put("tickets", name, ticket)
        last = waiting[-1][0] if waiting else cursor or f"{ticket['tag']}-{self._oldest(kept, ticket, half)}"
        return {"page": page_to_wire(Page(tuple(from_wire(w) for _, w in waiting), last))}

    @staticmethod
    def _oldest(kept, ticket: dict, half: str) -> int:
        return kept.get("participants", ticket["participant"])["lost"][half]

    # — What comes in —

    def _known(self, kept, participant: str, message, raw: str):
        """The same message again, or the place to keep it. It is known by its own ``id``, within its participant (H9)."""
        place = f"{participant}/{_print(message.kind, message.id)}"
        before = kept.get("received", place)
        if before is not None:
            if not hmac.compare_digest(before["same"], _print(raw)):
                raise ValueError
            return place, before["answer"]
        return place, None

    def _keep(self, kept, place: str, participant: str, message, raw: str, question) -> dict:
        if self._ask_application("allowed", self._allowed, participant, message) is not True:
            raise ValueError
        answer = self._ask_application("record", self._recorded, participant, message, question)
        now, former = self._clock(), sorted(kept.all("received", participant + "/"), key=lambda one: one[1]["rank"])
        for n, (name, one) in enumerate(former):
            if now >= one["until"] or n <= len(former) - RECEIVED_MAX:
                kept.drop("received", name)
        kept.put("received", place, {"same": _print(raw), "answer": answer, "until": now + self._keep_s,
                                     "rank": former[-1][1]["rank"] + 1 if former else 1})
        return answer

    def _recorded(self, participant: str, message, question) -> dict:
        answer = json.loads(json.dumps(dict(self._record(participant, message, question)), allow_nan=False))
        if not _fits(answer):
            raise ValueError("record gives a JSON object that the three languages read")
        return answer

    def _reply(self, kept, headers, raw, now) -> dict:
        _, ticket = self._admit(kept, headers, raw, now)
        reply = from_wire(raw)
        if not isinstance(reply, Reply):
            raise ValueError
        participant = ticket["participant"]
        place, answer = self._known(kept, participant, reply, raw)
        if answer is not None:
            return answer
        name = f"{participant}/{_print(reply.solicitation)}"
        asked = kept.get("questions", name)
        question = from_wire(asked["wire"])
        if (asked["closed"] or now >= asked["until"]
                or not hmac.compare_digest(reply.answer.encode(), question.answer.encode())):
            raise ValueError
        check_expected(reply, question)
        answer = self._keep(kept, place, participant, reply, raw, question)
        if reply.outcome != "cancel":  # cancelling decides nothing (H10)
            kept.put("questions", name, {**asked, "closed": True})  # after the record, in the same transaction (H8)
        return answer

    def _incoming(self, kept, headers, raw, now, kind) -> dict:
        _, ticket = self._admit(kept, headers, raw, now)
        message = from_wire(raw)
        if not isinstance(message, kind) or not any(covers(s, message.space) for s in ticket["spaces"]):
            raise ValueError
        place, answer = self._known(kept, ticket["participant"], message, raw)
        return answer if answer is not None else self._keep(kept, place, ticket["participant"], message, raw, None)
