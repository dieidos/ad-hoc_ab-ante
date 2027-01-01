"""The HTTP binding of ad hoc & ab ante, in Python — the port of ``crates/ad-hoc-ab-ante-http`` (spec/12).

Both halves, both directions: what was prepared for someone (ab ante: notice, solicitation) and what is situated
(ad hoc: statement towards the receiver; reply, observation, ask from it). The same bytes as the crate, held by
``conformity/http-vectors.txt``. Standard library only. No clock (``now`` is given), no network, nothing kept.
"""

from __future__ import annotations

import base64
import hashlib
import hmac
import ipaddress
import json
import re
from dataclasses import dataclass, field
from typing import Optional, Union

SPEC = "ad-hoc-ab-ante-http/1"
TOLERANCE_S = 300
#: A221 — the longest message, page and held event on the wire, in UTF-8 bytes. A message written again inside an event,
#: where every quote and backslash doubles, still fits: what a pull serves, a held read serves.
MESSAGE_MAX = 32_000
PAGE_MAX = 4_194_304
EVENT_MAX = 65_536
#: A221 — the longest cursor a consumer may give.
CURSOR_MAX = 256
#: A221 — the largest integer on the wire, the last one every language of the ports holds exactly.
_INTEGER_MAX = 2 ** 53 - 1

__all__ = [
    "SPEC", "TOLERANCE_S", "Refused", "Notice", "Solicitation", "Statement", "Reply", "Observation", "Ask", "Page",
    "Mention", "LINKS", "MENTIONS_MAX", "fingerprint",
    "Piece", "Receipt", "Checked", "PIECES_MAX", "NAME_MAX", "SENTENCE_MAX",
    "half", "comes_in", "to_wire", "from_wire", "page_to_wire", "page_from_wire", "secret_from_text", "sign",
    "verify", "check_expected", "held_event", "destination_allowed",
]


class Refused(Exception):
    """A refusal that names what stopped — never the data it stopped on.

    ``refusal`` is one of Malformed, Unsigned, Stale, ReadLapsed, Unexpected, DestinationRefused; ``what`` names the
    field for Malformed."""

    def __init__(self, refusal: str, what: Optional[str] = None) -> None:
        super().__init__(refusal if what is None else f"{refusal} {what}")
        self.refusal = refusal
        self.what = what


def _malformed(what: str) -> Refused:
    return Refused("Malformed", what)


@dataclass(frozen=True)
class Mention:
    """One earlier message this one builds on (A222): it carries no content and opens no right."""
    id: str
    fingerprint: str  # that message's ``fingerprint``
    link: str  # one word of LINKS, written ``as`` on the wire
    unchecked: Optional[str] = None  # what was NOT checked, in its author's words: with ``verifies`` always, and no other

    def holds(self, m: "Message") -> bool:
        """Whether ``m`` is the message mentioned: the same id, and the same content for all who received it."""
        try:
            return m.id == self.id and fingerprint(m) == self.fingerprint
        except Refused:
            return False


@dataclass(frozen=True)
class Piece:
    """One thing a receipt names: a label, never a path, and the SHA-256 of its bytes. It carries none of them.

    That of a small file can be found by trying contents."""
    name: str
    fingerprint: str  # 64 lowercase hex

    @classmethod
    def of(cls, name: str, held: bytes) -> "Piece":
        """The piece these bytes are."""
        return cls(name, hashlib.sha256(held).hexdigest())


@dataclass(frozen=True)
class Checked:
    """What ``Receipt.check`` says, piece by piece, in the order of the receipt: ``(name, word)``. **It is not a verdict.**

    ``same``: the reader holds these very bytes. ``other``: others under that name. ``not_held``: none, and nothing was
    compared."""
    of: tuple
    used: tuple


@dataclass(frozen=True)
class Receipt:
    """What a result was measured on, how, and with what, **according to its author** (chapter 17).

    It proves neither that the result is right nor that anything was measured: it lets somebody else do it again, on the
    same things. ``how`` is to be shown as its author's words, neither a finding of the protocol nor an instruction to an
    agent. Nothing looks for a program of ``used``, nor runs it."""
    of: tuple  # of Piece
    how: str
    used: tuple  # of Piece: the programs, written ``with`` on the wire

    def check(self, held: Mapping[str, bytes]) -> Checked:
        """Compares each piece with the bytes the application gives under its name. It opens nothing and runs nothing. Doing
        the measure again, then saying ``verifies`` or ``contests``, belongs to the application."""
        def look(pieces):
            return tuple((p.name, "not_held" if p.name not in held else
                          "same" if Piece.of("", held[p.name]).fingerprint == p.fingerprint else "other") for p in pieces)
        return Checked(look(self.of), look(self.used))


@dataclass(frozen=True)
class Notice:
    id: str
    space: str
    fingerprint: str
    kind: str = field(default="notice", init=False)


@dataclass(frozen=True)
class Solicitation:
    id: str
    space: str
    recipient: tuple  # ("person" | "role", name)
    reason: str
    expected: tuple
    deadline: int
    lapse: str
    sentence: Optional[str]
    answer: Optional[str]
    follows: Optional[str]
    codes: tuple = ()  # A214 — sorted (key, longest value in bytes ≥ 1) pairs; empty, and absent on the wire
    salt: Optional[str] = None  # A222 — 64 lowercase hex; without it the message cannot be mentioned
    builds_on: tuple = ()  # A222 — of Mention; both absent on the wire when empty
    kind: str = field(default="solicitation", init=False)


@dataclass(frozen=True)
class Statement:
    id: str
    session_id: str
    author: str
    content: str
    space: str
    salt: Optional[str] = None  # A222 — 64 lowercase hex; without it the message cannot be mentioned
    builds_on: tuple = ()  # A222 — of Mention; both absent on the wire when empty
    receipt: Optional[Receipt] = None  # what a result it gives was measured on; absent on the wire when there is none
    kind: str = field(default="statement", init=False)


@dataclass(frozen=True)
class Reply:
    id: str
    solicitation: str
    answer: str
    outcome: str
    expected: Optional[str]
    sentence: Optional[str]
    provenance: str
    codes: tuple = ()  # A214 — sorted (key, value) pairs; empty, and absent on the wire (the reply of before)
    salt: Optional[str] = None  # A222 — 64 lowercase hex; without it the message cannot be mentioned
    builds_on: tuple = ()  # A222 — of Mention; both absent on the wire when empty
    kind: str = field(default="reply", init=False)


@dataclass(frozen=True)
class Observation:
    id: str
    space: str
    codes: tuple  # sorted (key, value) pairs
    provenance: str
    salt: Optional[str] = None  # A222 — 64 lowercase hex; without it the message cannot be mentioned
    builds_on: tuple = ()  # A222 — of Mention; both absent on the wire when empty
    kind: str = field(default="observation", init=False)


@dataclass(frozen=True)
class Ask:
    id: str
    space: str
    request: str
    codes: tuple  # sorted (key, value) pairs — A205: whose hand, by a code the consumer gave
    sentence: Optional[str]
    salt: Optional[str] = None  # A222 — 64 lowercase hex; without it the message cannot be mentioned
    builds_on: tuple = ()  # A222 — of Mention; both absent on the wire when empty
    kind: str = field(default="ask", init=False)


Message = Union[Notice, Solicitation, Statement, Reply, Observation, Ask]


@dataclass(frozen=True)
class Page:
    messages: tuple
    cursor: str


def half(m: Message) -> str:
    """``ab_ante`` for what was prepared, ``ad_hoc`` for what is situated."""
    return "ab_ante" if m.kind in ("notice", "solicitation") else "ad_hoc"


def comes_in(m: Message) -> bool:
    """True for what comes from the receiver."""
    return m.kind in ("reply", "observation", "ask")


def _js(s: str) -> str:
    text = json.dumps(s, ensure_ascii=False)
    try:
        text.encode()
    except UnicodeEncodeError:  # half of a surrogate pair is no text in UTF-8 (A221)
        raise _malformed("wire form") from None
    return text


def _opt(s: Optional[str]) -> str:
    return "null" if s is None else _js(s)


def _keys_held(codes: tuple) -> tuple:
    """A218 — one rule for the keys of every ``codes``, checked before anything is written: a key the rule refuses is
    ``Malformed("codes")``, never sent."""
    if not all(isinstance(k, str) and _CODE_KEY.fullmatch(k) for k, _ in codes):
        raise _malformed("codes")
    return codes


def _codes_if_any(codes: tuple, value) -> str:
    """A214 — ``"codes":{…},`` keys ascending when there are codes, nothing when there are none."""
    if not _keys_held(codes):
        return ""
    return '"codes":{' + ",".join(f"{_js(k)}:{value(v)}" for k, v in sorted(codes)) + "},"


def fingerprint(m: Message) -> str:
    """What a mention of this message carries (A222): SHA-256 of a label and of the message as written without its
    ``answer`` and its ``recipient``, the two fields that differ from one recipient to another."""
    to_wire(m)
    if getattr(m, "salt", None) is None:
        raise _malformed("salt")
    return hashlib.sha256(("ad-hoc-ab-ante message v1\n" + _written(m, shared=True)).encode()).hexdigest()


def to_wire(m: Message) -> str:
    """The message on the wire: one JSON object, keys in a fixed order — the crate's bytes. It refuses what its own
    reader refuses, by the same name, and writes nothing (A221): it reads back what it is about to give."""
    text = _written(m)
    from_wire(text)
    return text


def _thread(m: Message) -> str:
    """The two last keys of a message, each absent when empty (A222)."""
    text = "" if getattr(m, "salt", None) is None else f',"salt":{_js(m.salt)}'
    if getattr(m, "builds_on", ()):
        text += ',"builds_on":[' + ",".join(
            f'{{"id":{_js(b.id)},"fingerprint":{_js(b.fingerprint)},"as":{_js(b.link)}'
            + ("" if b.unchecked is None else f',"unchecked":{_js(b.unchecked)}') + "}" for b in m.builds_on) + "]"
    return text


def _receipt(r: Optional[Receipt]) -> str:
    if r is None:
        return ""
    of, used = (",".join(f'{{"name":{_js(p.name)},"fingerprint":{_js(p.fingerprint)}}}' for p in pieces)
                for pieces in (r.of, r.used))
    return f',"receipt":{{"of":[{of}],"how":{_js(r.how)},"with":[{used}]}}'


def _written(m: Message, shared: bool = False) -> str:
    head = f'{{"spec":"{SPEC}","kind":"{m.kind}","id":{_js(m.id)}'
    if isinstance(m, Notice):
        tail = f',"space":{_js(m.space)},"fingerprint":{_js(m.fingerprint)}'
    elif isinstance(m, Solicitation):
        who, name = m.recipient
        expected = ",".join(_js(e) for e in m.expected)
        tail = (
            f',"space":{_js(m.space)}'
            + ("" if shared else f',"recipient":{{"{who}":{_js(name)}}}') + f',"reason":{_js(m.reason)},'
            f'"expected":[{expected}],{_codes_if_any(m.codes, str)}"expiry":{{"deadline":{m.deadline},"lapse":"{m.lapse}"}},'
            f'"sentence":{_opt(m.sentence)}'
            + ("" if shared else f',"answer":{_opt(m.answer)}') + f',"follows":{_opt(m.follows)}'
        )
    elif isinstance(m, Statement):
        tail = (
            f',"session_id":{_js(m.session_id)},"author":{_js(m.author)},'
            f'"content":{_js(m.content)},"space":{_js(m.space)}{_receipt(m.receipt)}'
        )
    elif isinstance(m, Reply):
        tail = (
            f',"solicitation":{_js(m.solicitation)}'
            + ("" if shared else f',"answer":{_js(m.answer)}') + f',"outcome":"{m.outcome}",'
            f'"expected":{_opt(m.expected)},{_codes_if_any(m.codes, _js)}"sentence":{_opt(m.sentence)},'
            f'"provenance":"{m.provenance}"'
        )
    elif isinstance(m, Observation):
        codes = ",".join(f"{_js(k)}:{_js(v)}" for k, v in sorted(_keys_held(m.codes)))
        tail = f',"space":{_js(m.space)},"codes":{{{codes}}},"provenance":"{m.provenance}"'
    else:
        codes = ",".join(f"{_js(k)}:{_js(v)}" for k, v in sorted(_keys_held(m.codes)))
        tail = (f',"space":{_js(m.space)},"request":{_js(m.request)},"codes":{{{codes}}},'
                f'"sentence":{_opt(m.sentence)},"provenance":"dictated"')
    return head + tail + _thread(m) + "}"


_KEYS = {
    "notice": ("spec", "kind", "id", "space", "fingerprint"),
    "solicitation": ("spec", "kind", "id", "space", "recipient", "reason", "expected", "expiry", "sentence", "answer",
                     "follows"),
    "statement": ("spec", "kind", "id", "session_id", "author", "content", "space"),
    "reply": ("spec", "kind", "id", "solicitation", "answer", "outcome", "expected", "sentence", "provenance"),
    "observation": ("spec", "kind", "id", "space", "codes", "provenance"),
    "ask": ("spec", "kind", "id", "space", "request", "codes", "sentence", "provenance"),
}
#: A214 — the keys a kind may carry or leave out: ``codes`` is absent when empty.
#: A222 — ``salt`` and ``builds_on`` too, on every message but a notice.
_OPTIONAL = {
    "solicitation": ("codes", "salt", "builds_on"),
    "statement": ("receipt", "salt", "builds_on"),
    "reply": ("codes", "salt", "builds_on"),
    "observation": ("salt", "builds_on"),
    "ask": ("salt", "builds_on"),
}
#: A222 — how a message uses the one it mentions: a closed list.
LINKS = ("answers", "supports", "contests", "verifies", "continues", "outcome_of")
#: A222 — the most mentions one message carries.
MENTIONS_MAX = 16
_HEX32 = re.compile(r"[0-9a-f]{64}")
#: The most pieces in each list of a receipt; the longest name of one, and the longest sentence of ``how`` and of
#: ``unchecked``, in UTF-8 bytes.
PIECES_MAX, NAME_MAX, SENTENCE_MAX = 16, 128, 512
#: What would hide something from whoever reads: a control, a line break, a mark that turns the direction of writing or
#: leaves no trace. Two joiners, U+200C and U+200D, are not there: some scripts need them.
_HIDING = re.compile(
    "[\\u0000-\\u001f\\u007f-\\u009f\\u00ad\\u034f\\u061c\\u115f-\\u1160\\u17b4-\\u17b5\\u180b-\\u180f\\u200b\\u200e-\\u200f"
    "\\u2028-\\u202e\\u2060-\\u206f\\u2800\\u3164\\ufe00-\\ufe0f\\ufeff\\uffa0\\ufff0-\\ufffb\\U0001bca0-\\U0001bca3\\U0001d173-\\U0001d17a\\U000e0000-\\U000e0fff]")


def _plain(said: object, longest: int) -> bool:
    return (isinstance(said, str) and said != "" and len(said.encode("utf-8", "surrogatepass")) <= longest
            and not _HIDING.search(said))


def _receipt_of(o: dict) -> Optional[Receipt]:
    if "receipt" not in o:
        return None
    r, names = o["receipt"], set()
    if not isinstance(r, dict) or set(r) != {"of", "how", "with"}:
        raise _malformed("receipt")

    def pieces(said: object) -> tuple:
        if not isinstance(said, list) or not 1 <= len(said) <= PIECES_MAX:
            raise _malformed("receipt")
        read = []
        for p in said:
            if not (isinstance(p, dict) and set(p) == {"name", "fingerprint"} and _plain(p["name"], NAME_MAX)
                    and not re.search(r"[/\\:]", p["name"]) and p["name"] not in (".", "..") and p["name"] not in names
                    and isinstance(p["fingerprint"], str) and _HEX32.fullmatch(p["fingerprint"])):
                raise _malformed("receipt")
            names.add(p["name"])
            read.append(Piece(p["name"], p["fingerprint"]))
        return tuple(read)
    of, used = pieces(r["of"]), pieces(r["with"])
    if not _plain(r["how"], SENTENCE_MAX):
        raise _malformed("receipt")
    return Receipt(of, r["how"], used)


def _thread_of(o: dict) -> tuple:
    salt = o.get("salt")
    if "salt" in o and not (isinstance(salt, str) and _HEX32.fullmatch(salt)):
        raise _malformed("salt")
    if "builds_on" not in o:
        return salt, ()
    mentions = o["builds_on"]
    if not isinstance(mentions, list) or not 1 <= len(mentions) <= MENTIONS_MAX:
        raise _malformed("builds_on")
    read = []
    for b in mentions:
        # A check says where it stops, or it is read as covering everything.
        checks = isinstance(b, dict) and b.get("as") == "verifies"
        wanted = {"id", "fingerprint", "as"} | ({"unchecked"} if checks else set())
        if not (isinstance(b, dict) and set(b) == wanted and all(isinstance(x, str) for x in b.values())
                and (not checks or _plain(b["unchecked"], SENTENCE_MAX))
                and b["id"] and _HEX32.fullmatch(b["fingerprint"]) and b["as"] in LINKS):
            raise _malformed("builds_on")
        mention = Mention(b["id"], b["fingerprint"], b["as"], b.get("unchecked"))
        if any(r.id == mention.id and r.link == mention.link for r in read):
            raise _malformed("builds_on")
        read.append(mention)
    return salt, tuple(read)


def _keys(v: object, wanted, optional=()) -> dict:
    if not isinstance(v, dict):
        raise _malformed("wire")
    wanted = tuple(wanted) + tuple(k for k in optional if k in v)
    if len(v) != len(wanted) or set(v) != set(wanted):
        raise _malformed("wire keys")
    if v.get("spec") != SPEC:
        raise _malformed("spec")
    return v


def _str(o: dict, k: str) -> str:
    s = o[k]
    if not isinstance(s, str) or s == "":
        raise _malformed(k)
    return s


def _nullable(o: dict, k: str) -> Optional[str]:
    s = o[k]
    if s is None:
        return None
    if not isinstance(s, str) or s == "":
        raise _malformed(k)
    return s


def _origin(o: dict) -> str:
    p = o["provenance"]
    if p in ("dictated", "generated"):
        return p
    raise _malformed("provenance")


def _message_of(v: object) -> Message:
    kind = v.get("kind") if isinstance(v, dict) else None
    if not isinstance(kind, str) or kind not in _KEYS:
        raise _malformed("kind")
    o = _keys(v, _KEYS[kind], _OPTIONAL.get(kind, ()))
    mid = _str(o, "id")
    salt, builds_on = _thread_of(o)
    if kind == "notice":
        return Notice(mid, _str(o, "space"), _str(o, "fingerprint"))
    if kind == "solicitation":
        r = o["recipient"]
        if not isinstance(r, dict) or len(r) != 1:
            raise _malformed("recipient")
        (who, name), = r.items()
        if who not in ("person", "role") or not isinstance(name, str) or name == "":
            raise _malformed("recipient")
        ex = o["expected"]
        if not isinstance(ex, list) or not all(isinstance(e, str) and e for e in ex):
            raise _malformed("expected")
        e = o["expiry"]
        if not isinstance(e, dict) or len(e) != 2:
            raise _malformed("expiry")
        deadline = e.get("deadline")
        if not isinstance(deadline, int) or isinstance(deadline, bool) or not 0 <= deadline <= _INTEGER_MAX:
            raise _malformed("deadline")
        lapse = e.get("lapse")
        if lapse not in ("remind", "escalate", "proceed"):
            raise _malformed("lapse")
        return Solicitation(mid, _str(o, "space"), (who, name), _str(o, "reason"), tuple(ex), deadline, lapse,
                            _nullable(o, "sentence"), _nullable(o, "answer"), _nullable(o, "follows"), _bounds(o), salt, builds_on)
    if kind == "statement":
        return Statement(mid, _str(o, "session_id"), _str(o, "author"), _str(o, "content"), _str(o, "space"),
                         salt, builds_on, _receipt_of(o))
    if kind == "reply":
        outcome = o["outcome"]
        if outcome not in ("accept", "decline", "cancel"):
            raise _malformed("outcome")
        codes = _codes(o) if "codes" in o else ()
        if "codes" in o and (not codes or not all(_CODE_KEY.fullmatch(k) for k, _ in codes)):
            raise _malformed("codes")  # A214: an empty object is written by leaving the key out
        return Reply(mid, _str(o, "solicitation"), _str(o, "answer"), outcome, _nullable(o, "expected"),
                     _nullable(o, "sentence"), _origin(o), codes, salt, builds_on)
    if kind == "observation":
        return Observation(mid, _str(o, "space"), _codes(o), _origin(o), salt, builds_on)
    if _origin(o) != "dictated":
        raise _malformed("provenance")
    return Ask(mid, _str(o, "space"), _str(o, "request"), _codes(o), _nullable(o, "sentence"), salt, builds_on)


def _codes(o: dict) -> tuple:
    """The `codes` of an observation or an ask (A205): an object of non-empty strings, read strictly; each key under
    the rule of every ``codes`` (A218)."""
    c = o["codes"]
    if not isinstance(c, dict) or not all(
            isinstance(k, str) and _CODE_KEY.fullmatch(k) and isinstance(x, str) and x for k, x in c.items()):
        raise _malformed("codes")
    return tuple(sorted(c.items()))


#: A214, A218 — a key of any codes: an ASCII letter or digit, then printable ASCII without a space.
_CODE_KEY = re.compile(r"[A-Za-z0-9][\x21-\x7e]*")


def _bounds(o: dict) -> tuple:
    """A214 — a solicitation's ``codes``: absent, or a non-empty object of integers ≥ 1 (each key's longest value)."""
    if "codes" not in o:
        return ()
    c = o["codes"]
    if not isinstance(c, dict) or not c or not all(
            isinstance(k, str) and _CODE_KEY.fullmatch(k) and isinstance(x, int) and not isinstance(x, bool) and 1 <= x <= _INTEGER_MAX for k, x in c.items()):
        raise _malformed("codes")
    return tuple(sorted(c.items()))


def _size(text: str) -> int:
    try:
        return len(text.encode())
    except UnicodeEncodeError:
        raise _malformed("wire form") from None


def _parse(text: str, longest: int) -> object:
    """The JSON value of a text within its bound, the bound looked at before anything is parsed (A221). A nesting too
    deep, or a number too long, is a refusal like another: never a crash."""
    if len(text) > longest or _size(text) > longest:
        raise _malformed("size")
    try:
        return json.loads(text)
    except (ValueError, RecursionError):
        raise _malformed("wire") from None


def from_wire(text: str) -> Message:
    """Reads a message — strictly. Raises ``Refused`` naming what.

    One message has one text (A221): what was read is written again and compared. A key written twice, a number spelled
    otherwise, a space, another order, a needless escape are ``Malformed("wire form")``."""
    m = _message_of(_parse(text, MESSAGE_MAX))
    if _written(m) != text:
        raise _malformed("wire form")
    return m


def page_to_wire(p: Page) -> str:
    """The page on the wire, refused as its reader refuses it, and beyond ``PAGE_MAX``."""
    for m in p.messages:
        to_wire(m)
    text = _page_written(p)
    page_from_wire(text)
    return text


def _page_written(p: Page) -> str:
    messages = ",".join(_written(m) for m in p.messages)
    return f'{{"spec":"{SPEC}","messages":[{messages}],"cursor":{_js(p.cursor)}}}'


def page_from_wire(text: str) -> Page:
    o = _keys(_parse(text, PAGE_MAX), ("spec", "messages", "cursor"))
    if not isinstance(o["messages"], list):
        raise _malformed("messages")
    page = Page(tuple(_message_of(m) for m in o["messages"]), _cursor(_str(o, "cursor")))
    if any(_size(_written(m)) > MESSAGE_MAX for m in page.messages):
        raise _malformed("size")
    if _page_written(page) != text:
        raise _malformed("wire form")
    return page


#: A221 — base64 has one spelling too: padded, without a space, its last bits at zero.
_BASE64 = re.compile(r"(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/][AQgw]==|[A-Za-z0-9+/]{2}[AEIMQUYcgkosw048]=)?")


def _base64(text: str) -> bytes:
    if not _BASE64.fullmatch(text):
        raise _malformed("base64")
    return base64.b64decode(text)


def _bytes(text: str) -> bytes:
    """What is signed. Half of a surrogate pair is no text in UTF-8: refused, never a crash (A221)."""
    try:
        return text.encode()
    except UnicodeEncodeError:
        raise _malformed("wire form") from None


def secret_from_text(text: str) -> bytes:
    """The secret's bytes from ``whsec_<base64>``."""
    if not text.startswith("whsec_"):
        raise _malformed("secret")
    try:
        secret = _base64(text[len("whsec_"):])
    except Refused:
        raise _malformed("secret") from None
    # A215 — 24 to 64 bytes once decoded, the range of Standard Webhooks (its own example is 24).
    if not 24 <= len(secret) <= 64:
        raise _malformed("secret")
    return secret


#: A221 — a ``webhook-id`` is visible ASCII without a dot: with one, what is signed could be cut in two ways.
_SIGNED_ID = re.compile(r"[\x21-\x2d\x2f-\x7e]+")
#: A221 — a ``webhook-timestamp`` has one spelling: ``0``, or a digit from 1 to 9 followed by ASCII digits.
_TIMESTAMP = re.compile(r"0|[1-9][0-9]{0,15}")


def _signed_id(msg_id: str) -> None:
    if not isinstance(msg_id, str) or not _SIGNED_ID.fullmatch(msg_id):
        raise _malformed("id")


def _timestamp(text: str) -> int:
    """Checked on the text, before any number is made of it."""
    if not _TIMESTAMP.fullmatch(text) or int(text) > _INTEGER_MAX:
        raise _malformed("timestamp")
    return int(text)


def sign(secret: bytes, msg_id: str, timestamp: int, body: str) -> str:
    """The Standard Webhooks signature: ``v1,<base64(HMAC-SHA256(secret, "{id}.{timestamp}.{body}"))>``. It refuses
    what ``verify`` refuses (A221)."""
    _signed_id(msg_id)
    _timestamp(str(timestamp))
    mac = hmac.new(secret, _bytes(f"{msg_id}.{timestamp}.{body}"), hashlib.sha256).digest()
    return "v1," + base64.b64encode(mac).decode()


def verify(secret: bytes, msg_id: str, timestamp: str, signatures: str, body: str, now: int,
           tolerance_s: int = TOLERANCE_S) -> None:
    """Verifies a body as received: timestamp within the tolerance, one ``v1,`` signature matching, in constant
    time. Raises ``Refused``."""
    _signed_id(msg_id)
    ts = _timestamp(timestamp)
    if not abs(now - ts) <= tolerance_s:  # a clock that is no number is stale too
        raise Refused("Stale")
    expected = hmac.new(secret, _bytes(f"{msg_id}.{ts}.{body}"), hashlib.sha256).digest()
    for candidate in signatures.split(" "):
        if not candidate.startswith("v1,"):
            continue
        try:
            given = _base64(candidate[3:])
        except Refused:
            continue
        if hmac.compare_digest(given, expected):
            return
    raise Refused("Unsigned")


#: Printable ASCII without a space: what a code's value may be (A214).
_CODE_VALUE = re.compile(r"[\x21-\x7e]+")


def check_expected(reply: Reply, asked: Solicitation) -> None:
    """Reads a reply against the solicitation it answers: accept needs one of its expected values; decline and cancel
    carry none; and its codes (A214) only under keys the solicitation named, each value within its bound, in
    printable ASCII without a space. Anything else is ``Unexpected``."""
    ok = ((reply.outcome == "accept" and reply.expected is not None and reply.expected in asked.expected)
          or (reply.outcome != "accept" and reply.expected is None))
    if not ok:
        raise Refused("Unexpected")
    bounds = dict(asked.codes)
    for key, value in reply.codes:
        bound = bounds.get(key)
        if bound is None or not _CODE_VALUE.fullmatch(value) or len(value) > bound:
            raise Refused("Unexpected")


def _cursor(cursor: str) -> str:
    """A cursor travels in a header, in a line of a stream and in JSON: visible ASCII, ``CURSOR_MAX`` at most, so that
    each of the three gives it back as it was (A221)."""
    if not re.fullmatch(r"[\x21-\x7e]{1,%d}" % CURSOR_MAX, cursor):
        raise _malformed("cursor")
    return cursor


def held_event(secret: bytes, msg_id: str, timestamp: int, message: Message, cursor: str) -> str:
    """One event of the held read (A212, chapter 13): the message as a Server-Sent Event, signed exactly as its push,
    its SSE ``id`` the opaque cursor after it. A cursor or an id that is not one is refused — never
    cleaned."""
    _cursor(cursor)
    body = to_wire(message)
    data = (f'{{"webhook-id":{_js(msg_id)},"webhook-timestamp":"{timestamp}",'
            f'"webhook-signature":{_js(sign(secret, msg_id, timestamp, body))},"body":{_js(body)}}}')
    event = f"id: {cursor}\nevent: {message.kind}\ndata: {data}\n\n"
    if _size(event) > EVENT_MAX:
        raise _malformed("size")
    return event


# The refused IPv4 ranges, as octets and a prefix length — built, never written as addresses (A31).
_REFUSED = [ipaddress.IPv4Network((ipaddress.IPv4Address(bytes(octets)), bits)) for octets, bits in (
    ((0, 0, 0, 0), 8), ((10, 0, 0, 0), 8), ((100, 64, 0, 0), 10), ((127, 0, 0, 0), 8), ((169, 254, 0, 0), 16),
    ((172, 16, 0, 0), 12), ((192, 0, 0, 0), 24), ((192, 0, 2, 0), 24), ((192, 88, 99, 0), 24), ((192, 168, 0, 0), 16), ((198, 18, 0, 0), 15),
    ((198, 51, 100, 0), 24), ((203, 0, 113, 0), 24), ((224, 0, 0, 0), 4), ((240, 0, 0, 0), 4),
)]
# A221 — IPv6 is refused unless known to be public: global unicast, without the ranges the IANA special-purpose registry
# (read 2026-12-21) keeps from ordinary hosts, nor those that wrap an IPv4 address (Teredo in 2001::/23, 6to4).
_GLOBAL_V6 = ipaddress.ip_network("2000::/3")
_REFUSED += [ipaddress.ip_network(n) for n in ("2001::/23", "2001:db8::/32", "2002::/16", "3fff::/20")]


def destination_allowed(ip: str) -> bool:
    """True when a destination may be called: never private, loopback, link-local, shared, unspecified, multicast,
    documentation or unique-local — an IPv4 address mapped into IPv6 included."""
    if "%" in ip:  # an address with a zone means something on one machine only
        return False
    try:
        address = ipaddress.ip_address(ip)
    except ValueError:
        return False
    if isinstance(address, ipaddress.IPv6Address) and address.ipv4_mapped is not None:
        address = address.ipv4_mapped
    if address.version == 6 and address not in _GLOBAL_V6:
        return False
    return not any(address in n for n in _REFUSED if n.version == address.version)
