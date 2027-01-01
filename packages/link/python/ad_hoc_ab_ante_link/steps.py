"""The whole protocol, for who needs more than `listen` and `connect`: several members, precise terms, a place kept.

The rules and the keys live in one WebAssembly file, the same Rust code as in the browser. This module gives it the hour and the
random bytes, and nothing else: it opens no connection and writes no file. Carrying the texts is your program's part.

Every refusal raises `Refused`, whose `name` is the protocol's. Hours are whole seconds; `now` is this computer's clock unless given.
"""
from __future__ import annotations

import json
import os
import threading
import time
from collections import deque
from pathlib import Path
from typing import Any, Dict, Iterable, Optional

import wasmtime

__all__ = [
    "Broken", "Host", "Guest", "Member", "Refused", "Resumed", "Signer", "View",
    "agreement_cites", "agreement_fingerprint", "connection_of", "exchange_public", "invitation_terms",
    "open_envelope", "seal_envelope", "signing_public", "verify_envelope",
]


class Refused(Exception):
    """The protocol says no. `name` says why: `Closed`, `Double`, `NotAllowed("solicitation")`…"""

    def __init__(self, name: str) -> None:
        super().__init__(name)
        self.name = name


class Broken(RuntimeError):
    """The module stopped. What it held is lost, and every later call raises this: start the program again."""


class _Module:
    def __init__(self) -> None:
        engine = wasmtime.Engine()
        self._store = wasmtime.Store(engine)
        code = (Path(__file__).parent / "ad_hoc_ab_ante.wasm").read_bytes()
        out = wasmtime.Instance(self._store, wasmtime.Module(engine, code), []).exports(self._store)
        self._memory, self._take, self._call, self._give = (out[n] for n in ("memory", "take", "call", "give"))
        self._lock = threading.Lock()
        self._pid = os.getpid()
        self._broken = False
        # Objects Python no longer uses, forgotten at the next call: a finalizer may run anywhere, so it takes no lock.
        self.gone: "deque[int]" = deque()

    def _one(self, asked: Dict[str, Any]) -> Dict[str, Any]:
        text = json.dumps(asked).encode()
        store = self._store
        at = self._take(store, len(text)) & 0xFFFFFFFF
        if not at:
            raise ValueError("a text too long")
        self._memory.write(store, text, at)
        both = self._call(store, at, len(text)) & 0xFFFFFFFFFFFFFFFF
        at, n = both >> 32, both & 0xFFFFFFFF
        said = bytes(self._memory.read(store, at, at + n))
        self._give(store, at, n)
        return json.loads(said)

    def ask(self, what: str, on: Optional[int], given: Iterable[Any]) -> Any:
        asked = {"do": what, "with": [bytes(g).hex() if isinstance(g, (bytes, bytearray)) else g for g in given]}
        if on is not None:
            asked["on"] = on
        with self._lock:
            # A forked process would hold the same keys and the same numbers as its parent.
            if self._broken or self._pid != os.getpid():
                raise Broken("the module stopped, or this process was forked")
            try:
                while self.gone:
                    self._one({"do": "drop", "on": self.gone.popleft(), "with": []})
                said = self._one(asked)
            except (wasmtime.Trap, wasmtime.WasmtimeError) as e:
                self._broken = True
                raise Broken("the module stopped") from e
        if "refused" in said:
            raise Refused(said["refused"])
        return said["ok"]


_module: Optional[_Module] = None
_making = threading.Lock()


def _ask(what: str, on: Optional[int], *given: Any) -> Any:
    global _module
    if _module is None:
        with _making:
            _module = _module or _Module()
    return _module.ask(what, on, given)


def _now(now: Optional[int]) -> int:
    return int(time.time()) if now is None else now


class _Object:
    """Something the module holds, keys included. `forget()` zeroes it now; `with` does so at the end of the block."""

    _id: Optional[int] = None

    def __init__(self) -> None:
        raise TypeError("given by another object")

    @classmethod
    def _of(cls, at: int):
        made = cls.__new__(cls)
        made._id = at
        return made

    def _on(self) -> int:
        if self._id is None:
            raise Refused("Closed")
        return self._id

    def _ask(self, what: str, *given: Any) -> Any:
        return _ask(what, self._on(), *given)

    def forget(self) -> None:
        if self._id is not None:
            at, self._id = self._id, None
            _ask("drop", at)

    def __enter__(self):
        return self

    def __exit__(self, *_: Any) -> None:
        self.forget()

    def __del__(self) -> None:
        if self._id is not None and _module is not None:
            _module.gone.append(self._id)

    def __reduce__(self):
        raise TypeError("keys do not leave the module")


class View(_Object):
    """The zone as this device judges it: from the signatures it received, never from the host's word."""

    def __init__(self, terms: str, own: str) -> None:
        self._id = _ask("ZoneView", None, terms, own)

    @classmethod
    def restored(cls, state: str) -> "View":
        return cls._of(_ask("ZoneView.restored", None, state))

    def state(self) -> str:
        return self._ask("ZoneView.state")

    def learn(self, terms: str, now: Optional[int] = None) -> None:
        """Takes in a revision of the terms."""
        self._ask("ZoneView.learn", terms, _now(now))

    def receive(self, gesture: str, now: Optional[int] = None) -> bool:
        """Takes in a signed gesture. False: it was known."""
        return self._ask("ZoneView.receive", gesture, _now(now))

    def widens(self, terms: str) -> str:
        return self._ask("ZoneView.widens", terms)

    def regained(self, terms: str, role: str) -> str:
        return self._ask("ZoneView.regained", terms, role)

    def holds(self, now: Optional[int] = None) -> Dict[str, Any]:
        """What stands at this hour."""
        return json.loads(self._ask("ZoneView.holds", _now(now)))

    def allowed(self, sender: str, message: str, recipients: str, answered: Optional[str] = None, now: Optional[int] = None) -> None:
        """Raises `Refused` when this message is not allowed. Ask it before using a message."""
        self._ask("ZoneView.allowed", sender, message, answered, recipients, _now(now))


class _Hand(_Object):
    """What a host at its door and a member both do."""

    def seal_to(self, view: View, to: str, text: str, deadline: int, answered: Optional[str] = None, now: Optional[int] = None) -> str:
        """Seals a gesture, terms or a message for one member."""
        return self._ask("seal_to", view._on(), to, text, answered, deadline, _now(now), os.urandom(56))

    def open_from(self, view: View, sender: str, envelope: str, now: Optional[int] = None) -> str:
        """Opens what one member sealed, once. Ask `view.allowed` before using a message."""
        return self._ask("open_from", view._on(), sender, envelope, _now(now))

    def renew(self, terms: str, rights: str, until: int, now: Optional[int] = None) -> str:
        return self._ask("renew", terms, rights, until, _now(now))

    def withdraw(self, terms: str, rights: str = "", now: Optional[int] = None) -> str:
        """Gives up every right but those listed; none listed leaves the zone. Gives the signed gesture, to send."""
        return self._ask("withdraw", terms, rights, _now(now))

    def close(self, terms: str, now: Optional[int] = None) -> str:
        """Says that the zone may close. Gives the signed gesture, to send."""
        return self._ask("close", terms, _now(now))

    def ask_return(self, connection: str, now: Optional[int] = None) -> str:
        return self._ask("ask_return", connection, _now(now), os.urandom(32))

    def came_back(self, view: View, answer: str, now: Optional[int] = None) -> Dict[str, Any]:
        return json.loads(self._ask("came_back", view._on(), answer, _now(now)))


class Member(_Hand):
    """One side of a zone of two, after the meeting."""

    def key(self) -> str:
        return self._ask("Member.key")

    def seal(self, text: str, deadline: int) -> str:
        """Seals a text for the other side."""
        return self._ask("Member.seal", text, deadline, os.urandom(56))

    def open(self, envelope: str, now: Optional[int] = None) -> str:
        """Opens what the other side sealed, once."""
        return self._ask("Member.open", envelope, _now(now))

    def hear(self, envelope: str, now: Optional[int] = None) -> str:
        """The same, when what you seal carries a number of its own: nothing is listed, and only the hour is judged. Past it, `TooOld`."""
        return self._ask("Member.hear", envelope, _now(now))

    def keep(self, view: View, wrap: bytes, count: int, beside: str = "", now: Optional[int] = None) -> str:
        """The sealed text to store so that this place can be taken again, only if the person asked. `wrap`: 32 secret bytes,
        another each time. Finish storing before you send what was signed."""
        return self._ask("Member.keep", view._on(), wrap, count, beside, _now(now), os.urandom(24))

    def come_back(self, view: View, question: str, connection: str, now: Optional[int] = None) -> str:
        """`connection`: `connection_of` the ticket this device uses, never a value that came with the question."""
        return self._ask("Member.come_back", view._on(), question, connection, _now(now))


class Guest(_Object):
    """The invited side of a meeting. Whoever it speaks for has read the terms and said yes. `nature`: `person` only for a person."""

    def __init__(
        self, invitation: str, role: str, until: int, nature: str = "program", acts_for: Optional[str] = None,
        spent: str = "", now: Optional[int] = None,
    ) -> None:
        self._id = _ask("MeetingGuest", None, invitation, spent, role, nature, acts_for, until, _now(now), os.urandom(152))

    def first(self) -> str:
        """The first step, to send."""
        return self._ask("MeetingGuest.first")

    def receive(self, envelope: str, spent: str = "", now: Optional[int] = None) -> Dict[str, Any]:
        """Reads a step of the host. `next` is `spend` (store `spent`, then send `envelope`), `compare` (show `digits`) or `seated`."""
        return json.loads(self._ask("MeetingGuest.receive", envelope, spent, _now(now), os.urandom(56)))

    def confirm(self, same: bool) -> str:
        """The person's answer to the six digits. Gives the step to send."""
        return self._ask("MeetingGuest.confirm", same, os.urandom(56))

    def member(self) -> Member:
        """The member this guest became. This object ends here."""
        at, self._id = self._on(), None
        return Member._of(_ask("MeetingGuest.member", at))


class Host(_Hand):
    """The side that invites. Its keys come first, for the terms name them; then the door, with the invitation."""

    def __init__(self, zone: Optional[str] = None) -> None:
        self.zone = os.urandom(16).hex() if zone is None else zone
        self._id = _ask("MeetingHost", None, self.zone, os.urandom(64))

    def key(self) -> str:
        return self._ask("MeetingHost.key")

    def exchange(self) -> str:
        return self._ask("MeetingHost.exchange")

    def open(self, invitation: str, until: int, nature: str = "program", now: Optional[int] = None) -> str:
        """Accepts its own terms and opens the door."""
        return self._ask("MeetingHost.open", invitation, nature, until, _now(now))

    def arrive(self, envelope: str, now: Optional[int] = None) -> Dict[str, Any]:
        """Reads a guest's first step."""
        return json.loads(self._ask("MeetingHost.arrive", envelope, _now(now), os.urandom(88)))

    def receive(self, envelope: str, now: Optional[int] = None) -> Dict[str, Any]:
        """Reads a later step. `next` is `compare` (send `envelope`, show `digits`) or `confirmed`."""
        return json.loads(self._ask("MeetingHost.receive", envelope, _now(now), os.urandom(56)))

    def confirm(self, guest: str, same: bool) -> None:
        """This side's person answers to the six digits: always asked."""
        self._ask("MeetingHost.confirm", guest, same)

    def seat(self, guest: str, ticket: Optional[str] = None, secret: Optional[str] = None, now: Optional[int] = None) -> Dict[str, Any]:
        """Gives the seat, once both said yes."""
        return json.loads(self._ask("MeetingHost.seat", guest, ticket, secret, _now(now), os.urandom(56)))

    def member(self, accept: str) -> Member:
        """This host towards the guest it seated, in a zone of two. The door closes, and this object ends."""
        at, self._id = self._on(), None
        return Member._of(_ask("MeetingHost.member", at, accept))


class Resumed(_Object):
    """A place taken again, from what `Member.keep` gave. `seen`: the last count this device remembers."""

    def __init__(self, kept: str, wrap: bytes, seen: int, now: Optional[int] = None) -> None:
        self._id = _ask("Resumed", None, kept, wrap, seen, _now(now))

    def member(self) -> Optional[Member]:
        """The member, once."""
        at = self._ask("Resumed.member")
        return None if at is None else Member._of(at)

    def view(self) -> Optional[View]:
        """Its view, once."""
        at = self._ask("Resumed.view")
        return None if at is None else View._of(at)

    def beside(self) -> str:
        return self._ask("Resumed.beside")

    def count(self) -> int:
        return self._ask("Resumed.count")


class Signer(_Object):
    """One attachment's secret, for signing and checking HTTP calls. It never comes out."""

    def __init__(self, secret_text: str) -> None:
        self._id = _ask("Signer", None, secret_text)

    def sign(self, id: str, timestamp: int, body: str) -> str:
        return self._ask("Signer.sign", id, timestamp, body)

    def verify(self, id: str, timestamp: str, signatures: str, body: str, now: Optional[int] = None) -> None:
        self._ask("Signer.verify", id, timestamp, signatures, body, _now(now))


def invitation_terms(invitation: str) -> Optional[str]:
    """What a person must see before their yes. None: the terms are read elsewhere."""
    return _ask("invitation_terms", None, invitation)


def agreement_fingerprint(terms: str) -> str:
    return _ask("agreement_fingerprint", None, terms)


def agreement_cites(next: str, former: str) -> bool:
    """Whether `next` cites `former`, and `former` allowed it. It proves nothing about who invites."""
    return _ask("agreement_cites", None, next, former)


def connection_of(ticket: str) -> str:
    return _ask("connection_of", None, ticket)


def signing_public(seed: bytes) -> bytes:
    return bytes.fromhex(_ask("signing_public", None, seed))


def exchange_public(secret: bytes) -> bytes:
    return bytes.fromhex(_ask("exchange_public", None, secret))


def seal_envelope(matter: bytes, recipient: str, deadline: int, lapse: str, recipient_public: bytes, sender_seed: bytes) -> str:
    """Seals bytes for a device whose key is known, outside any meeting."""
    return _ask("seal", None, matter, recipient, deadline, lapse, recipient_public, sender_seed, os.urandom(32), os.urandom(24))


def open_envelope(wire: str, recipient_secret: bytes, sender: bytes, recipient: str, now: Optional[int] = None) -> bytes:
    """`sender` comes from the meeting or the agreement, never from the envelope."""
    return bytes.fromhex(_ask("open", None, wire, recipient_secret, sender, recipient, _now(now)))


def verify_envelope(wire: str) -> None:
    """Whether the signature holds: what a relay checks, opening nothing."""
    _ask("verify", None, wire)
