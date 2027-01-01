"""What both sides sign, and the invitation that carries it: written from a few facts, read back into them, and no other text is accepted."""
from __future__ import annotations

import base64
import json
import os
import time
import unicodedata
from typing import Any, Dict, Iterable, List, Optional

from .steps import Refused, agreement_cites, invitation_terms

INVITE = 900  # how long an invitation waits, at most
_SOONEST = 60  # and at least, when you say how long
_CLOCKS = 120  # how far apart the clocks of the two sides may be
_KEEPS = 8  # the most lines about what stays
_LATEST = 253_402_300_799  # the last second of the year 9999: a later one has no date to show
_MARK = "ABANTE1:"  # what a short invitation begins with
_SHORT = 2_000  # its longest text
_WAY = 200  # the longest way, in bytes
_BINDINGS = ["ad-hoc-ab-ante-http/1", "ad-hoc-ab-ante-link/1"]  # without the second, the other side numbers nothing
_SIDES = ("host", "guest")


def clock() -> int:
    return int(time.time())


def compact(what: Any) -> str:
    return json.dumps(what, ensure_ascii=False, separators=(",", ":"), allow_nan=False)


def whole(n: Any, least: int, most: int) -> bool:
    return isinstance(n, int) and not isinstance(n, bool) and least <= n <= most


def _hides(text: str) -> bool:
    return any(
        unicodedata.category(c) in ("Cc", "Cs") or c in "\u061c\u200b\u200e\u200f\ufeff" or "\u2028" <= c <= "\u202e" or "\u2060" <= c <= "\u206f"
        or "\U000e0000" <= c <= "\U000e007f" for c in text
    )


class Facts:
    """The facts of an agreement: each topic in one list only, each line about what stays with its hour, or a refusal."""

    def __init__(
        self, zone: str, key: str, exchange: str, purpose: str, lasts: int, ends: int, terms: Optional[Iterable[str]] = None, from_host: Iterable[str] = (),
        from_guest: Iterable[str] = (), keeps: Iterable[Dict[str, Any]] = (), people: bool = False, again: bool = False, cites: Optional[str] = None,
    ) -> None:
        self.zone, self.key, self.exchange, self.purpose, self.lasts, self.ends = zone, key, exchange, purpose, lasts, ends
        self.host, self.guest = sorted(set(from_host)), sorted(set(from_guest))
        self.both = sorted(set(terms if terms is not None else () if self.host or self.guest else ("message",)))
        self.all = sorted({*self.both, *self.host, *self.guest})
        if not self.all or len(self.all) != len(self.both) + len(self.host) + len(self.guest):
            raise Refused("Malformed")
        self.keeps: List[Dict[str, Any]] = []
        for line in keeps:
            if not isinstance(line, dict):
                raise Refused("Malformed")
            by, until = line.get("by"), line.get("until")
            if by not in _SIDES or not (until is None or whole(until, ends, _LATEST)):
                raise Refused("Malformed")
            self.keeps.append({"what": line.get("what"), "by": by, "use": line.get("use"), "until": until})
        if len(self.keeps) > _KEEPS:
            raise Refused("Malformed")
        self.people, self.again, self.cites = people is True, again is True, cites

    def speaks(self, side: str, topic: str) -> bool:
        return topic in self.both or topic in (self.host if side == "host" else self.guest)


def agreement(f: Facts) -> str:
    """What both sides sign: two places, what each may say, an end, what stays, nobody else."""
    def may(a: str, b: str, own: List[str]) -> Dict[str, Any]:
        return {"from": a, "to": [b], "kind": "statement", "spaces": sorted(f.both + own), "codes": [], "mentions": []}
    places = [{"role": r, "places": 1, "nature": "person" if f.people else "any", "needed": True} for r in ("guest", "host")]
    return compact({
        "spec": "ad-hoc-ab-ante-zone/1", "zone": f.zone, "revision": 1, "follows": None, "purpose": f.purpose,
        "host": {"key": f.key, "exchange": f.exchange, "role": "host", "successor": None},
        "members": places, "spaces": f.all, "passes": [p for p in (may("host", "guest", f.host), may("guest", "host", f.guest)) if p["spaces"]],
        "onward": [], "reads": "after", "renewal": f.lasts, "ends": {"deadline": f.ends, "event": None, "closed_by": "any"},
        "ends_without": ["guest", "host"], "keeps": f.keeps, "clear": "everything",
        **({"again": True} if f.again else {}), **({"cites": f.cites} if f.cites else {}),
    })


def invitation(text: str, until: int, secret: Optional[str] = None) -> str:
    """An invitation, whole. `secret`: 64 hexadecimal digits, drawn unless given."""
    return (
        '{"spec":"ad-hoc-ab-ante-meeting/1","host":"http://localhost/","offer":' + text + ',"offer_at":null,"bindings":' + compact(_BINDINGS)
        + f',"deadline":{until},"key":"{secret or os.urandom(32).hex()}"' + "}"
    )


def facts_of(text: str) -> Facts:
    """The facts a text of an agreement is made of. They say nothing until the text they give is the same."""
    t = json.loads(text)
    host, guest = (next((p["spaces"] for p in t["passes"] if p["from"] == side), []) for side in _SIDES)
    return Facts(
        t["zone"], t["host"]["key"], t["host"]["exchange"], t["purpose"], t["renewal"], t["ends"]["deadline"], [s for s in host if s in guest],
        [s for s in host if s not in guest], [s for s in guest if s not in host], t["keeps"], t["members"][0]["nature"] == "person", t.get("again", False), t.get("cites"),
    )


class Invitation:
    """An invitation, or a refusal: what is shown must be all there is, so the whole text must be the one written from these few facts."""

    def __init__(self, invite: str) -> None:
        text = invitation_terms(invite)
        read = json.loads(invite)
        if _BINDINGS[1] not in read["bindings"]:
            raise Refused("OtherVersion")
        if text is None:
            raise Refused("OtherTerms")
        self.text: str = text
        self.until, self.secret = read["deadline"], read["key"]
        try:
            self.facts = facts_of(text)
        except Exception:
            raise Refused("OtherTerms") from None
        if text != agreement(self.facts) or invite != invitation(text, self.until, self.secret):
            raise Refused("OtherTerms")
        now, ends = clock(), self.facts.ends
        if ends - self.facts.lasts > now + _CLOCKS or self.until > min(ends, now + INVITE + _CLOCKS):
            raise Refused("OtherTerms")


def _hour(seconds: int) -> str:
    y, mo, d, h, mi, s = time.gmtime(seconds)[:6]
    return f"{y:04}-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}Z"


def terms(invite: str, kept: Iterable[str] = ()) -> Dict[str, Any]:
    """What an invitation allows. Show it before `connect`, which is the yes: `says` is the whole of it in sentences. The other names are the same, to
    say it your own way: `purpose`, `topics`, `from_host` and `from_guest` (those of one side only), `people`, `ends`, `keeps`, `reversible`, `cites`.

    `kept`: the texts of agreements that are over (`link.agreement`), if some were kept: `cites` is then looked for among them.
    """
    read = Invitation(invite)
    f = read.facts
    says = [f"Purpose: {f.purpose}", "Two sides, and nobody else."]
    if f.both:
        says[1] += f" Each may send to the other on: {compact(f.both)}."
        says.append("On these topics, each may also run a function that the other has opened there, and get its answer.")
    if f.host:
        says.append(f"Only the host, who invites, speaks on: {compact(f.host)}.")
    if f.guest:
        says.append(f"Only the guest, who joins, speaks on: {compact(f.guest)}.")
    if f.people:
        says.append("A person says yes on each side. Each program declares it: nothing proves it.")
    says.append(f"It ends at {_hour(f.ends)} at the latest. Either side may leave before.")
    for k in f.keeps:
        until = "with no end date" if k["until"] is None else f"until {_hour(k['until'])}"
        says.append(f"After the end, the {k['by']} keeps {compact(k['what'])}, for {compact(k['use'])}, {until}.")
    says.append(
        f"Both agree to keep nothing {'else ' if f.keeps else ''}of what passes, once it ends. That is a promise: nobody can make the other side erase.")
    if f.again:
        says.append("Reversible: once it is over, a later invitation may cite it. Whoever saw this one can then tell that the two go together.")
    if f.cites:
        old = next((json.loads(k) for k in kept if agreement_cites(read.text, k)), None)
        says.append(
            f'It cites an agreement kept here, "{old["purpose"]}", that ended at {_hour(old["ends"]["deadline"])} at the latest.'
            if old else "It cites an agreement that is not known here."
        )
        says.append("That does not prove who invites: compare the six digits.")
    return {"purpose": f.purpose, "topics": f.all, "from_host": f.host, "from_guest": f.guest, "people": f.people, "ends": f.ends, "keeps": f.keeps,
            "reversible": f.again, "cites": f.cites, "says": says}


def waits(enter: Optional[int], lasts: int) -> int:
    """How long the invitation waits, from what you asked."""
    if enter is not None and not whole(enter, _SOONEST, INVITE):
        raise Refused("Malformed")
    return min(INVITE if enter is None else enter, lasts)


# The short form, for a QR code: what changes from one invitation to another, and nothing that the protocol always writes alike.

def _word(text: str) -> bytes:
    """A text of 1 to 256 bytes: its length less one, then itself."""
    return bytes([len(text.encode()) - 1]) + text.encode()


def short(invite: str, way: str = "") -> str:
    """An invitation as a short text, for a QR code. **Whoever sees it has the whole invitation.**

    `way`: what your program needs to reach you, 200 bytes at most: the link neither reads it nor signs it."""
    read = Invitation(invite)
    f = read.facts
    if _hides(way):
        raise Refused("Malformed")
    on = way.encode()
    if len(on) > _WAY:
        raise Refused("TooLong")
    held = bytes([1, f.again + 2 * bool(f.cites) + 4 * f.people]) + bytes.fromhex(f.zone + f.key + f.exchange + read.secret + (f.cites or ""))
    held += read.until.to_bytes(6, "big") + f.ends.to_bytes(6, "big") + f.lasts.to_bytes(4, "big") + _word(f.purpose)
    for topics in (f.both, f.host, f.guest):
        held += bytes([len(topics)]) + b"".join(map(_word, topics))
    held += bytes([len(f.keeps)])
    for k in f.keeps:
        held += bytes([_SIDES.index(k["by"])]) + (k["until"] or 0).to_bytes(6, "big") + _word(k["what"]) + _word(k["use"])
    text = _MARK + base64.b32encode(held + bytes([len(on)]) + on).decode().rstrip("=")
    if len(text) > _SHORT:
        raise Refused("TooLong")
    return text


def long(text: str) -> Dict[str, str]:
    """What `short` wrote: `invite` and `way`. Anything else is refused, `NotAnInvitation`. **The way comes from a stranger**: follow it only when it is
    one your program already knows, never an address as it stands."""
    if not isinstance(text, str) or len(text) > _SHORT or not text.startswith(_MARK):
        raise Refused("NotAnInvitation")
    try:
        held = base64.b32decode(text[len(_MARK):] + "=" * (-len(text[len(_MARK):]) % 8))
        at = 0

        def take(n: int) -> bytes:
            nonlocal at
            if at + n > len(held):
                raise ValueError
            at += n
            return held[at - n:at]

        def count(n: int) -> int:
            return int.from_bytes(take(n), "big")

        def word() -> str:
            return take(count(1) + 1).decode()

        version, flags = take(2)
        if version != 1 or flags > 7:
            raise ValueError
        zone, key, exchange, secret = (take(n).hex() for n in (16, 32, 32, 32))
        cites = take(32).hex() if flags & 2 else None
        until, ends, lasts, purpose = count(6), count(6), count(4), word()
        both, host, guest = ([word() for _ in range(count(1))] for _ in range(3))
        keeps = [{"by": _SIDES[count(1)], "until": count(6) or None, "what": word(), "use": word()} for _ in range(count(1))]
        way = take(count(1)).decode()
        if at != len(held) or _hides(way):
            raise ValueError
        invite = invitation(agreement(Facts(zone, key, exchange, purpose, lasts, ends, both, host, guest, keeps, bool(flags & 4), bool(flags & 1), cites)), until, secret)
        if short(invite, way) != text:  # one way to write each
            raise ValueError
    except (Refused, ValueError, IndexError) as e:
        if isinstance(e, Refused) and e.name in ("OtherTerms", "InvitationEnded"):
            raise  # an hour that does not hold: that, and not its shape
        raise Refused("NotAnInvitation") from None
    return {"invite": invite, "way": way}
