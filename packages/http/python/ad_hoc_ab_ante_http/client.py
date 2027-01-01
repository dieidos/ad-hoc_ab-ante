"""The two sides a receiver needs, over the conventional door of spec/12 — the port of ``packages/http/node/src/client.ts``.

- calling a consumer: subscribe and unsubscribe with the authority's key (``key/attach``, ``key/detach``), read
  (``read``), reply (``reply``) and ask (``ask``) with a ticket, every call signed in the Standard Webhooks shape;
- observing at the path the attachment named (A204), signed the same way;
- receiving a push: the headers and the body as received, verified, deduplicated by the caller, read strictly.

``post`` and the clock are given, so that nothing here depends on a platform or a network library:
``post(url, headers, body) -> (status, text)``.
"""

from __future__ import annotations

import json
import re
import secrets
import time
from urllib.parse import urljoin
from dataclasses import dataclass, replace
from typing import Callable, Iterable, Iterator, List, Mapping, Optional, Sequence, Tuple, Union

from . import (
    EVENT_MAX, TOLERANCE_S, Ask, Message, Observation, Page, Refused, Reply, from_wire, half, page_from_wire, secret_from_text,
    sign, to_wire, verify, check_expected, Solicitation,
)

Post = Callable[[str, Mapping[str, str], str], Tuple[int, str]]
#: ``open_stream(url, headers, body) -> (status, chunks)``: the answer read as it arrives, as text pieces; closing the
#: iterator (``close()``, when it has one) closes the connection.
OpenStream = Callable[[str, Mapping[str, str], str], Tuple[int, Iterable[str]]]

__all__ = ["Post", "OpenStream", "Attachment", "Answered", "attach_by_key", "detach_by_key", "read", "reply", "checked_reply", "ask",
           "observe", "receive", "HeldMessage", "Lapsed", "HeldReader", "read_held", "HELD_PENDING_MAX", "HELD_PAUSES_S"]


@dataclass(frozen=True)
class Attachment:
    base: str  # the consumer's base address
    attachment: str  # ``<consumer>/<ticket>``, as the consumer gave it
    secret: str  # ``whsec_<base64>``, said once at attachment
    observe: Optional[str] = None  # where the consumer takes observations, relative to the base (A204); None: it takes none


class Answered(Exception):
    """The consumer refused: its status and the refusal's name, never the data."""

    def __init__(self, status: int, code: str) -> None:
        super().__init__(f"{status} {code}")
        self.status = status
        self.code = code


_GOES = re.compile(r"(?:https://[^/?#@]+|http://(?:localhost|127\.0\.0\.1|\[::1\])(?::[0-9]*)?)(?:[/?#]|\Z)", re.ASCII | re.IGNORECASE)


def _allowed(url: str) -> str:
    """Where a call may go: HTTPS, or this same computer. Elsewhere in clear, whoever is on the way reads the key and the secret, and
    changes a page read. The text itself is judged, the same in the three languages (``conformity/addresses.txt``)."""
    if re.search(r"[\x00-\x20\x7f\\]", url) or not _GOES.match(url):
        raise Refused("Malformed", "address")
    return url


def _join(base: str, path: str) -> str:
    return _allowed(f"{base.rstrip('/')}/{path}")


def _answer(status: int, text: str) -> dict:
    try:
        body = json.loads(text) if text else {}
    except (ValueError, RecursionError):
        body = {}
    if not isinstance(body, dict):
        body = {}
    if status < 200 or status >= 300:
        raise Answered(status, str(body.get("code") or body.get("error") or "refused"))
    return body


def attach_by_key(post: Post, base: str, credential: str, *, platform: str, endpoint: Optional[str],
                  spaces: Sequence[str], ab_ante: str, ad_hoc: str) -> Attachment:
    """Subscribes with the authority's key (``<consumer>/<dk_…>``): returns the attachment and its secret, said
    once."""
    if platform not in ("n8n", "zapier", "make", "webhook"):
        raise ValueError("platform")
    if ab_ante not in ("push", "pull") or ad_hoc not in ("push", "pull"):
        raise ValueError("movement")
    wanted = {"platform": platform, "endpoint": endpoint, "spaces": list(spaces), "ab_ante": ab_ante, "ad_hoc": ad_hoc}
    body = _answer(*post(_join(base, "key/attach"),
                         {"content-type": "application/json", "x-ab-ante-key": credential},
                         json.dumps(wanted, ensure_ascii=False, separators=(",", ":"))))
    observe_path = body.get("observe")
    return Attachment(base=base, attachment=str(body.get("attachment")), secret=str(body.get("secret")),
                      observe=observe_path if isinstance(observe_path, str) and observe_path else None)


def detach_by_key(post: Post, base: str, credential: str, attachment: str) -> bool:
    """Unsubscribes what the key attached."""
    ticket = "/".join(attachment.split("/")[1:])
    body = _answer(*post(_join(base, "key/detach"),
                         {"content-type": "application/json", "x-ab-ante-key": credential},
                         json.dumps({"ticket": ticket}, ensure_ascii=False, separators=(",", ":"))))
    return body.get("detached") is True


def _signed(post: Post, a: Attachment, path: str, body: str, now: int, *, url: Optional[str] = None) -> dict:
    msg_id = "msg_" + secrets.token_hex(12)
    headers = {
        "content-type": "application/json",
        "x-ab-ante-attachment": a.attachment,
        "webhook-id": msg_id,
        "webhook-timestamp": str(now),
        "webhook-signature": sign(secret_from_text(a.secret), msg_id, now, body),
    }
    return _answer(*post(url or _join(a.base, path), headers, body))


def read(post: Post, a: Attachment, half_: str, cursor: Optional[str], now: int) -> Page:
    """Reads what the ticket keeps of one half since ``cursor`` (pull). The signed body is ``{"half","cursor"}``, both
    always there, the ticket in the header alone. A lapsed cursor answers 410 READ_LAPSED: start again from None."""
    if half_ not in ("ab_ante", "ad_hoc"):
        raise ValueError("half")
    body = _signed(post, a, "read", json.dumps({"half": half_, "cursor": cursor}, ensure_ascii=False, separators=(",", ":")), now)
    return page_from_wire(str(body.get("page")))


def checked_reply(post: Post, a: Attachment, asked: Solicitation, proposed: Reply, *,
                  authorize: Callable[[str, str, str], bool], clock: Callable[[], int]) -> dict:
    """Submit a reply to an authenticated solicitation, only after local approval.

    The trusted policy receives the final URL, attachment and exact wire body (sensitive).
    Bind the original solicitation to this peer in your application. Never follow redirects.
    """
    if not isinstance(asked, Solicitation) or not isinstance(proposed, Reply):
        raise Refused("Unexpected")
    if not asked.answer or proposed.solicitation != asked.id or proposed.answer != asked.answer:
        raise Refused("Unexpected")
    body = to_wire(proposed)
    parsed = from_wire(body)
    if parsed != replace(proposed, codes=tuple(sorted(proposed.codes))):
        raise Refused("Unexpected")
    check_expected(parsed, asked)
    url = _join(a.base, "reply")
    if clock() >= asked.deadline or authorize(url, a.attachment, body) is not True:
        raise Refused("Unexpected")
    now = clock()
    if now >= asked.deadline:
        raise Refused("Unexpected")
    return _signed(post, a, "reply", body, now, url=url)


def reply(post: Post, a: Attachment, *, id: str, solicitation: str, answer: str, outcome: str,
          expected: Optional[str], now: int, codes: Optional[Mapping[str, str]] = None) -> dict:
    """Replies to a solicitation, with the token it carried. The value must be one of its expected list; the codes
    (A214) only under the keys and bounds the solicitation named — none by default, and then absent on the wire."""
    if outcome not in ("accept", "decline", "cancel"):
        raise ValueError("outcome")
    body = to_wire(Reply(id=id, solicitation=solicitation, answer=answer, outcome=outcome, expected=expected,
                         sentence=None, provenance="dictated", codes=tuple(sorted((codes or {}).items()))))
    return _signed(post, a, "reply", body, now)


def ask(post: Post, a: Attachment, *, id: str, space: str, request: str, codes: Mapping[str, str], now: int) -> dict:
    """A person asks from their tool (``raised_hand``): nothing opens until they confirm it in the consumer. The codes
    name whose hand it is (A205), by the token or handle the consumer gave — never a name."""
    body = to_wire(Ask(id=id, space=space, request=request, codes=tuple(sorted(codes.items())), sentence=None))
    return _signed(post, a, "ask", body, now)


def observe(post: Post, a: Attachment, *, id: str, space: str, codes: Mapping[str, str], provenance: str,
            now: int) -> dict:
    """Observes (A204): at the path the attachment named, resolved against the base; codes only, never by hand."""
    if not a.observe:
        raise Answered(0, "NO_OBSERVATION_DOOR")
    if provenance not in ("dictated", "generated"):
        raise ValueError("provenance")
    body = to_wire(Observation(id=id, space=space, codes=tuple(sorted(codes.items())), provenance=provenance))
    return _signed(post, a, "observe", body, now, url=_allowed(urljoin(a.base.rstrip("/") + "/", a.observe)))


def receive(headers: Mapping[str, str], raw_body: str, secret: str, now: int) -> Tuple[str, Message]:
    """Receives a push: verified as received, then read strictly. The caller deduplicates on ``webhook-id``."""
    lower = {k.lower(): v for k, v in headers.items()}
    msg_id = lower.get("webhook-id", "")
    verify(secret_from_text(secret), msg_id, lower.get("webhook-timestamp", ""), lower.get("webhook-signature", ""),
           raw_body, now)
    return msg_id, from_wire(raw_body)


# ── The held read (A212, chapter 13) ────────────────────────────────────────────────────────────────────────────────
#
# A receiver that can hold a connection reads by a ``read`` kept open (``text/event-stream``). Each event is verified as
# a push; the order of the events is the order this stream wrote them, never an order between messages.

@dataclass(frozen=True)
class HeldMessage:
    """One event of the held read, verified: the cursor after it, its ``webhook-id`` (the caller deduplicates on
    it), the message."""
    cursor: str
    id: str
    message: Message


@dataclass(frozen=True)
class Lapsed:
    """What followed the cursor is no longer kept — said, never skipped in silence; the read starts again from none."""


_DATA_KEYS = ("webhook-id", "webhook-timestamp", "webhook-signature", "body")

#: L-2 — what a held read keeps waiting, before any verification: the text of one event not yet closed, and the body of
#: a refusal read whole. No writer gives a longer event (``EVENT_MAX``, A221); a stream that never ends a line stops here.
HELD_PENDING_MAX = EVENT_MAX

#: L-1 — the pause before opening again after an opening that gave nothing verified, in seconds: doubling from the
#: first, held at the last. A stream the receiver closed itself at the end of its life is not such an opening.
HELD_PAUSES_S = (1, 2, 4, 8, 16, 30)

#: A221 — an opening that lived this long and was closed cleanly was quiet, not failing: the next one opens at once. It
#: is the longest pause, so that no loop of openings goes faster than the pauses allow.
HELD_QUIET_S = HELD_PAUSES_S[-1]


class HeldReader:
    """Reads a held stream's text as it arrives, in pieces of any size, and gives each event verified. A comment line
    (the keep-alive) is skipped; an event that is not one signed ``Message`` of its ``event`` kind is refused, by its
    name, and never cleaned. Lines end in CRLF, LF or CR, as SSE has them. What waits for its end — a line, an event
    — is bounded by ``HELD_PENDING_MAX``; beyond it, ``Malformed("event")``."""

    def __init__(self, secret: str) -> None:
        self._secret = secret_from_text(secret)
        self._pending = ""
        self._after_cr = False
        self._fields: dict = {}
        self._held = 0

    def feed(self, text: str, now: int) -> List[HeldMessage]:
        self._pending += text
        out: List[HeldMessage] = []
        while True:
            # A CR ends its line at once; an LF right after it, even in the next piece, is the rest of a CRLF.
            if self._after_cr and self._pending.startswith("\n"):
                self._pending = self._pending[1:]
            if self._pending:
                self._after_cr = False
            ends = [i for i in (self._pending.find("\r"), self._pending.find("\n")) if i >= 0]
            if not ends:
                break
            i = min(ends)
            line, sep = self._pending[:i], self._pending[i]
            width = 2 if self._pending[i:i + 2] == "\r\n" else 1
            self._pending = self._pending[i + width:]
            self._after_cr = sep == "\r" and width == 1
            if line == "":
                if self._fields:
                    out.append(self._event(now))
                self._fields = {}
                self._held = 0
                continue
            if line.startswith(":"):
                continue  # the keep-alive comment
            name, colon, value = line.partition(":")
            if colon and value.startswith(" "):
                value = value[1:]
            if name not in ("id", "event", "data") or name in self._fields:
                raise Refused("Malformed", "event")
            self._held += len(line)
            if self._held > HELD_PENDING_MAX:
                raise Refused("Malformed", "event")
            self._fields[name] = value
        if self._held + len(self._pending) > HELD_PENDING_MAX:
            raise Refused("Malformed", "event")
        return out

    def _event(self, now: int) -> HeldMessage:
        cursor = self._fields.get("id")
        kind, data = self._fields.get("event"), self._fields.get("data")
        if not cursor or "\0" in cursor:
            raise Refused("Malformed", "cursor")
        if kind is None or data is None:
            raise Refused("Malformed", "event")
        try:
            fields = json.loads(data)
        except (ValueError, RecursionError):
            raise Refused("Malformed", "data") from None
        if not isinstance(fields, dict) or set(fields) != set(_DATA_KEYS) or not all(
                isinstance(fields[k], str) for k in _DATA_KEYS):
            raise Refused("Malformed", "data")
        verify(self._secret, fields["webhook-id"], fields["webhook-timestamp"], fields["webhook-signature"],
               fields["body"], now)
        message = from_wire(fields["body"])
        if message.kind != kind:
            raise Refused("Malformed", "event")
        return HeldMessage(cursor, fields["webhook-id"], message)


def _refusal(status: int, chunks: Iterable[str]) -> None:
    """L-2 — a refusal's body, read up to ``HELD_PENDING_MAX`` and no further, then named as ``_answer`` names it."""
    text = ""
    try:
        for piece in chunks:
            text += piece
            if len(text) > HELD_PENDING_MAX:
                text = ""  # what is past the bound is never read: the status names it
                break
    finally:
        _close(chunks)
    _answer(status, text)
    raise Answered(status, "refused")


def read_held(open_stream: OpenStream, a: Attachment, half_: str, cursor: Optional[str], clock: Callable[[], int], *,
              max_s: int = TOLERANCE_S, stop: Callable[[], bool] = lambda: False,
              sleep: Callable[[float], None] = time.sleep) -> Iterator[Union[HeldMessage, Lapsed]]:
    """Holds the read of one half open, and gives what comes, verified, in the order the stream wrote it.

    - Each opening is signed anew: the stream is opened again once ``max_s`` (at most ``TOLERANCE_S``) has passed, as
      soon as a piece arrives — the consumer's keep-alive brings one.
    - A stream the consumer closes cleanly is opened again with ``Last-Event-ID`` the last cursor read. A connection
      that fails — before the headers, or during the stream (an iterator that raises) — ends the read by that error:
      the caller decides whether to start it again.
    - L-1: an opening that gave nothing verified and lived less than ``HELD_QUIET_S`` — an empty stream, a proxy that
      cuts, a lapsed cursor — is followed by a pause before the next (``HELD_PAUSES_S``, ``sleep`` given for trials);
      every reconnection counts against the consumer's bound of reads.
    - A cursor no longer kept (410 ``READ_LAPSED``) is said by ``Lapsed``, then the read starts again from none; a 410
      again with no cursor sent ends the read by its name. Every other refusal ends it, by its name.
    - ``stop`` ends it from outside. Deduplicating on ``id`` is the caller's."""
    max_s = min(max_s, TOLERANCE_S)
    last = cursor
    url = _join(a.base, "read")
    idle = 0  # the openings in a row that gave nothing verified
    while not stop():
        if idle:
            sleep(HELD_PAUSES_S[min(idle, len(HELD_PAUSES_S)) - 1])
            if stop():
                return
        reader = HeldReader(a.secret)  # a part of an event left by a cut is dropped
        opened = clock()
        msg_id = f"msg_{secrets.token_hex(12)}"
        body = json.dumps({"half": half_}, ensure_ascii=False, separators=(",", ":"))
        headers = {"content-type": "application/json", "accept": "text/event-stream",
                   "x-ab-ante-attachment": a.attachment, "webhook-id": msg_id, "webhook-timestamp": str(opened),
                   "webhook-signature": sign(secret_from_text(a.secret), msg_id, opened, body)}
        sent = last
        if sent is not None:
            headers["last-event-id"] = sent
        status, chunks = open_stream(url, headers, body)
        if status == 410:
            _close(chunks)
            if sent is None:
                raise Answered(410, "READ_LAPSED")  # lapsed with no cursor: nothing to start again from
            last = None
            idle += 1
            yield Lapsed()
            continue
        if status < 200 or status >= 300:
            _refusal(status, chunks)
        verified = ended = False
        try:
            for piece in chunks:
                for held in reader.feed(piece, clock()):
                    if half(held.message) != half_:
                        raise Refused("Malformed", "half")
                    last = held.cursor
                    verified = True
                    yield held
                if stop():
                    return
                if clock() - opened >= max_s:
                    ended = True
                    break
        finally:
            _close(chunks)
        quiet = clock() - opened >= HELD_QUIET_S
        idle = 0 if verified or ended or quiet else idle + 1


def _close(chunks: Iterable[str]) -> None:
    close = getattr(chunks, "close", None)
    if callable(close):
        close()
