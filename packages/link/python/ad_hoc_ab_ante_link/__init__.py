"""ad hoc & ab ante: a private link between two programs, over any road that carries text.

    a = listen(send, confirm, terms=["chat"])     # a.invite: give it to the other side
    b = connect(invite, send, confirm)            # terms(invite) says what it allows
    a.subscribe("chat", print);  b.publish("chat", data);  a.close()
    a.subscribe("sum", sum, answers=True);  b.call("sum", [1, 2]).result(30)
    again = b.reversible()                        # over, and from the other end this time: again.invite

`send(text)` carries a text to the other side; give `receive(text)` what comes from it, in order. `confirm(digits)` asks the person
whether the other side reads the same six digits, and gives True or False.
A road that was cut and carries again calls `back()`: what the other side did not read is given again.
"""
from __future__ import annotations

import base64
import json
import os
import re
import threading
import time
import weakref
from collections import deque
from concurrent.futures import Future
from concurrent.futures import TimeoutError as _Late
from inspect import isawaitable, iscoroutinefunction
from typing import Any, Callable, Dict, Iterable, List, Optional

from .agreed import INVITE, Facts, Invitation, agreement, clock, compact, facts_of, invitation, long, short, terms, waits, whole
from .steps import Broken, Guest, Host, Member, Refused, View, agreement_cites, agreement_fingerprint
from .used import UsedFolder, UsedHere

__all__ = ["Broken", "Link", "Refused", "UsedFolder", "UsedHere", "connect", "listen", "long", "short", "terms"]
__version__ = "1.0.0"

_LETTER = 900  # how long a sealed text may take on the road
_MATTER = 2_048  # the longest text to seal, in bytes: all are filled up to it, so that no size says anything
_WAITING = 1_000  # the most texts that wait for the link to open
_MOST = 2**53 - 1  # the greatest number the three languages read alike
_DEEP = 100  # the most levels, one inside the other
_PIECES = 64  # the most letters one message may take
_UNREAD = 12  # the most letters given to the road that the other side has not read yet
_MANY = 6  # the letters read after which the other side is told so
# In seconds:
_SOON = 2  # after the last letter read, the other side is told so
_EVERY = 1  # the least time between two service words, unless so many letters were read, and between two answers of the meeting given again
_TWICE = 5  # the least time before the same letter is given again, unless the road came back
_ASKS = (5, 10, 20, 40, 60)  # how long what is not read waits before the other side is asked, then asked again

_now, _Timer = time.monotonic, threading.Timer


def _shape(text: Any) -> Dict[str, Any]:
    """What came from outside, as an object, or a refusal: nothing is read in it before its shape is known."""
    try:
        read = json.loads(text) if isinstance(text, str) else None
    except (ValueError, RecursionError):
        read = None
    if not isinstance(read, dict):
        raise Refused("Malformed")
    return read


def _common(value: Any) -> None:
    """What is given, as the three languages all read it, or a refusal: nothing is ever rounded on the way."""
    left = [(value, 0)]
    while left:
        v, deep = left.pop()
        if isinstance(v, str) and any("\ud800" <= c <= "\udfff" for c in v):
            raise Refused("Malformed")  # half a character
        if isinstance(v, (int, float)) and not abs(v) <= _MOST:
            raise Refused("BadNumber")
        if isinstance(v, (dict, list)):
            if deep == _DEEP:
                raise Refused("TooDeep")
            left += [(k, 0) for k in v] if isinstance(v, dict) else []
            left += [(x, deep + 1) for x in (v.values() if isinstance(v, dict) else v)]


def _written(content: Dict[str, Any]) -> str:
    """As text, once it is sure that the other side reads the same."""
    try:
        text = json.dumps(content, ensure_ascii=False, separators=(",", ":"))
        _common(json.loads(text).get("data"))
    except RecursionError:
        raise Refused("TooDeep") from None
    return text


def _formed(content: Dict[str, Any]) -> None:
    """One of the four forms of a content, and nothing between two of them. A name that says nothing here is left aside."""
    call, reply, error = ("call" in content), ("reply" in content), ("error" in content)
    if (call and (reply or error or not _is_id(content["call"]))) or (reply and not _is_id(content["reply"])) or (
            error and (not reply or "data" in content or content["error"] is not True)):
        raise Refused("Malformed")


def _is_piece(content: Dict[str, Any]) -> bool:
    v = content["piece"]
    return (isinstance(v, list) and len(v) == 2 and whole(v[1], 1, _PIECES) and whole(v[0], 1, v[1]) and isinstance(content.get("text"), str)
            and len(content) == 2)


def _lettered(data: bytes) -> str:
    """Bytes as letters that cost nothing once inside a text."""
    return base64.urlsafe_b64encode(data).decode().rstrip("=")


def _unlettered(text: str) -> bytes:
    """And back: one way to write each."""
    data = b""
    if re.fullmatch(r"[A-Za-z0-9_-]+", text) and len(text) % 4 != 1:
        data = base64.urlsafe_b64decode(text + "=" * (-len(text) % 4))
    if not data or _lettered(data) != text:
        raise Refused("Malformed")
    return data


def _beyond(message: str) -> int:
    """How many bytes too long a message is for one letter, whatever its number. Below zero, what is left."""
    return len(compact({"no": _MOST, "heard": _MOST, "message": message}).encode()) - _MATTER


def _is_id(v: Any) -> bool:
    return isinstance(v, str) and len(v) == 32 and all(c in "0123456789abcdef" for c in v)


_here = UsedHere()


def _look(held: "weakref.ref[Link]") -> None:
    """Looks at a link when something is due there, though nobody uses it: its hour, or what its other side may lack. The timer holds neither the link
    nor the program, and looks again at least every hour: a computer sleeps, and its clock may be set."""
    link = held()
    if link is None:
        return
    try:
        link._wake()
    except Exception as e:
        if link.onerror:
            link.onerror(e)


class _Answer(Future):  # type: ignore[type-arg]
    """The answer to a call. Waited for too long, or cancelled, the call is given up, and it does not leave if it had not left."""

    _given_up: Callable[[], Optional[str]] = staticmethod(lambda: "Timeout")
    _coming: Callable[[], None] = staticmethod(lambda: None)
    _ends = float("inf")  # when the wait ends: the link looks at it too, whatever the thread that waits is doing

    def _wait(self, wait: Callable[[Optional[float]], Any], timeout: Optional[float]) -> Any:
        if timeout is not None:
            self._ends = min(self._ends, time.monotonic() + timeout)
        try:
            return wait(timeout)
        except _Late:
            if not self.done():
                why = self._given_up()
                if why and self.set_running_or_notify_cancel():
                    self.set_exception(Refused(why))
                else:
                    self._coming()  # it came at this very moment: nothing is left to wait for
            return wait(None)

    def result(self, timeout: Optional[float] = None) -> Any:
        return self._wait(super().result, timeout)

    def exception(self, timeout: Optional[float] = None) -> Any:
        return self._wait(super().exception, timeout)

    def cancel(self) -> bool:
        # Taken back first: your own functions, hung on this `Future`, may run inside `super().cancel()`.
        if not self.done() and self._given_up() is None:
            self._coming()
        return super().cancel()


class _Text:
    """What leaves, in its turn: a text of the meeting, the letter that `opens` the other side, the goodbye (`bye`), a service `word`, or what you said, a
    `message` sealed as it leaves."""

    def __init__(self, text: Optional[str], failed: Any, *, message: str = "", call: Optional[str] = None, group: Any = None, lost: Optional[Exception] = None,
                 opens: bool = False, bye: bool = False, word: bool = False, at: Optional[int] = None) -> None:
        self.text, self.failed, self.message, self.call, self.group, self.lost, self.opens, self.bye = text, failed, message, call, group, lost, opens, bye
        self.word = word
        self.at = clock() if at is None else at
        self.no: Optional[int] = None  # its number, once it left
        self.tries = 0  # how many times it was given to the road, and when it last was
        self.given = 0.0
        self.again: Optional[str] = None  # to give again: `now`, or `soon`, once its time has passed
        self.gone = False  # the road did not carry it: it never will be


class _Mine:
    """Whom to tell when the road fails: who called, as long as they are there, then `later`."""

    def __init__(self, later: Callable[[Exception], None]) -> None:
        self._later, self._one = later, threading.Lock()
        self._now, self._error = True, None  # type: bool, Optional[Exception]

    def failed(self, e: Exception) -> None:
        with self._one:
            now = self._now
            if now:
                self._error = self._error or e
        try:
            if not now:
                self._later(e)
        finally:
            del e  # as below: an error that holds this step, held by it, would keep the link and its keys

    def over(self) -> Optional[Exception]:
        with self._one:
            self._now, error, self._error = False, self._error, None
        try:
            return error
        finally:
            del error


class Link:
    """One side. Its methods may be called from any thread. Your functions are called by the thread that calls `receive`; `onclose`, at the
    hour agreed, by a thread of its own."""

    def __init__(self, side: str, meeting: Any, text: str, send: Callable[[str], Any], ask: Any, used: Any, ends: int, person: bool = False) -> None:
        if not callable(send) or iscoroutinefunction(send):
            raise TypeError("send: a function that takes a text to carry to the other side, and not an `async` one")
        self._asking: Optional[str] = None  # the letter whose answer waits for the store of used invitations
        self._served = False  # the guest wrote that the invitation is used
        #: The six digits to compare by voice, once known.
        self.code: Optional[str] = None
        #: Without a `confirm` function: called with the six digits. Ask the person, then call `confirm(True)` or `confirm(False)`.
        self.oncode: Optional[Callable[[str], Any]] = None
        self.onopen: Optional[Callable[[], Any]] = None
        #: Called once it is over, with `ended`.
        self.onclose: Optional[Callable[[str], Any]] = None
        #: Why it is over: `left` (this side), `other` (the other side signed that it leaves), `hour` (the one both signed), `unopened` (the invitation
        #: ended first), `road` (the meeting could not go on, for a text did not leave) or `broken` (this side could not open, or go on). None while it lives.
        self.ended: Optional[str] = None
        #: What came and was refused, and what your own subscribed functions raised. The link goes on. Without it, both stay silent.
        self.onerror: Optional[Callable[[Exception], Any]] = None
        #: The other side, once open: `key`, and whether a `person` speaks there.
        self.peer: Optional[Dict[str, Any]] = None
        #: What the other side needs to `connect`; only from `listen`.
        self.invite: Optional[str] = None
        #: The text both sides sign. Keep it only to cite it later, and only if the person asked.
        self.agreement = text
        #: The topics both sides agreed on.
        self.terms = tuple(json.loads(text)["spaces"])
        self._side, self._meeting, self._text, self._send, self._used = side, meeting, text, send, used
        self._facts, self._invited = facts_of(text), ends
        self._ask = ask
        self._person = person
        self._waiting: List[Any] = []  # said before it opens: the topic, what was said, whom to tell if it cannot leave, and its letters
        self._steps: Any = deque()  # to send before all the rest: the letters of the meeting, and the goodbye
        self._out: Any = deque()  # to send, in order: what you said
        self._said = self._heard = 0  # the number of the last letter given to the road, and of the last one read here, with all those before it
        # A road may be cut, and come back. What the other side may not have is kept until it says so, in memory only.
        self._last: Optional[_Text] = None  # the last letter of the meeting that left
        self._opener: Optional[_Text] = None  # the one that opens the other side, until something comes from there
        self._met: Optional[str] = None  # the text that opened this side: it may come again
        self._shown: Optional[_Text] = None  # the answer that unveils this side's value
        self._echoes: Any = deque()  # letters of the meeting to give again, and not before
        self._echo_at = 0.0
        self._kept: Any = deque()  # the letters given, that the other side has not read
        self._from = 1  # nothing before this number will be given again
        self._told = 0  # the last number the other side says it read
        self._words = self._words_heard = 0  # the number of the last service word given, and of the last one that came
        self._due: Optional[set] = None  # a service word to give, and why; and not before
        self._word_at = 0.0
        self._unsaid, self._read_at = 0, 0.0  # letters read, that the other side does not know of, and when the last one was
        self._asks, self._ask_at = 0, 0.0
        self._part: Any = None  # a long message that is coming: its topic, how many pieces, and those that came
        self._skip = False  # the rest of one that was lost
        self._gone = False  # the other side left
        self._carrying = False
        self._answers: Any = deque()  # to tell before anything leaves, with nothing held: who waited, and what came
        self._after: Any = deque()  # to run once it left, with nothing held
        self._who: Optional[str] = None  # the guest this host is comparing digits with
        self._arrived: Dict[str, Any] = {}  # who came: their first text, and its answer
        self._yes = self._sure = self._over = False
        # A link nobody opened ends too.
        self._until = min(time.time() + INVITE, ends, json.loads(text)["ends"]["deadline"])  # `ends`: the invitation's own hour, the same on both sides
        self._member: Optional[Member] = None
        self._view: Optional[View] = None
        self._fns: Dict[str, Any] = {}
        self._calls: Dict[str, Any] = {}
        self._lock = threading.RLock()
        self._timer: Optional[threading.Timer] = None
        self._timer_at = 0.0
        with self._lock:
            self._arm()

    def _wake(self) -> None:
        with self._lock:
            self._timer = None
        try:
            self._do(lambda _: self._state() and None)
        finally:
            with self._lock:
                self._arm()  # another thread may be in the road for long

    def _arm(self) -> None:
        """With the link held: sets the timer for what comes first. One that is there already, and rings before, sets the next one."""
        if self._over:
            return
        now, hour = _now(), time.time()
        left = self._until - hour
        at = [now + (min(left + 0.02, 3600) if left > 0 else 1)]
        if not self._carrying:  # whoever is in the road looks at all this when they come back
            if self._echoes:
                at.append(self._echo_at)
            if self._due is not None:
                at.append(self._word_at)
            if self._unsaid:
                at.append(self._read_at + _SOON)
            if self._kept:
                at += [self._ask_at, now + self._kept[0].at + _LETTER - hour]
                at += [one.given + _TWICE for one in self._kept if one.again][:1]
        when = max(min(at), now + 0.01)
        if self._timer:
            if self._timer_at <= when:
                return
            self._timer.cancel()
        self._timer, self._timer_at = _Timer(when - now, _look, [weakref.ref(self)]), when
        self._timer.daemon = True
        self._timer.start()

    @property
    def state(self) -> str:
        """`connecting`, `open` or `closed`."""
        with self._lock:
            now = self._state()
        self._answer()
        self._settle()
        return now

    def _state(self) -> str:
        if not self._over and (self._view.holds()["closed"] if self._view else time.time() >= self._until):
            self._end("unopened" if not self._member else "other" if self._gone else "hour")
        return "closed" if self._over else "open" if self._member else "connecting"

    def _answer(self, only: Any = None) -> None:
        """Tells who waited what came, with nothing held: your own functions may be hung on the `Future`."""
        while True:
            with self._lock:
                one = next((a for a in self._answers if only is None or a[0] is only), None)
                if one is None:
                    return
                self._answers.remove(one)
            answer, refused, data = one
            if answer.set_running_or_notify_cancel():
                answer.set_exception(refused) if refused else answer.set_result(data)

    def _settle(self) -> None:
        """Runs what the end of the link calls, with nothing held."""
        while True:
            with self._lock:
                if not self._after:
                    return
                run = self._after.popleft()
            try:
                run()
            except Exception as e:
                if self.onerror:
                    self.onerror(e)

    def receive(self, text: str) -> None:
        """Give it every text that comes from the other side. What is not right is refused, told to `onerror`, and changes nothing."""
        def step(failed: Any) -> Any:
            if self._state() == "closed":
                return None
            if self._member:
                return self._hear(text, failed)
            return self._host(text, failed) if self._side == "host" else self._guest(text, failed)
        try:
            self._do(step)
        except Broken:
            raise
        except Exception as e:
            self._tell(e)

    def _tell(self, e: Exception) -> None:
        try:
            if self.onerror:
                self.onerror(e)
            elif not isinstance(e, Refused):
                raise e
        finally:
            del e

    def _do(self, step: Callable[[Any], Any], later: Optional[Callable[[Exception], None]] = None) -> None:
        """One step: first all of it here, then the answers that came, then what it sends, then your functions, all three with nothing held. So a road may
        deliver at once, and call this link again meanwhile, and one that is slow holds back no answer. What the road raises for this step is
        raised here; when this step's text leaves later, `later` is told. Only `used` is asked while the link is held."""
        held = weakref.ref(self)

        def tell(e: Exception) -> None:  # a letter is kept until it is read: it does not hold the link that keeps it
            link = held()
            if link:
                link._tell(e)
        mine = _Mine(later or tell)
        wrong: Optional[Exception] = None
        own: Optional[Exception] = None
        other: Optional[Exception] = None
        try:
            try:
                with self._lock:
                    then = step(mine.failed)
            except Exception as e:
                wrong = e  # what is due leaves all the same
            finally:
                self._answer()
            other = self._carry()
            own = mine.over()
            if wrong or own:
                raise wrong or own  # type: ignore[misc]
            if then:
                then()
            if other:
                raise other
        finally:
            wrong = own = other = None  # an error holds the steps it went through: held by one of them too, it would keep the link and its keys
            mine.over()
            self._settle()

    def _carry(self) -> Optional[Exception]:
        """Sends what may leave, in order, one sender at a time. A text that fails does not hold back the next ones."""
        thrown: Optional[Exception] = None
        wrong: Optional[Exception] = None
        try:
            while True:
                text, wrong, tried = "", None, 0
                with self._lock:
                    if self._carrying:
                        return thrown
                    one = self._next()
                    if one is None:
                        self._arm()
                        return thrown
                    asked = self._calls.get(one.call) if one.call and not one.no else None
                    late = bool(asked) and time.monotonic() >= asked[1]._ends
                    if late:
                        del self._calls[one.call]
                        self._answers.append((asked[1], Refused("NotSent"), None))
                        self._without(one)
                    else:
                        self._carrying = True
                        try:
                            text = self._ready(one)
                            one.tries += 1
                            tried, one.given = one.tries, _now()
                        except Exception as e:
                            wrong = e
                if late:
                    self._answer()
                    continue
                try:
                    if wrong:
                        raise wrong
                    sent = self._send(text)
                    if isawaitable(sent):  # nobody here will await it: it must not leave later, unseen
                        stop = getattr(sent, "close", None) or getattr(sent, "cancel", None)
                        if stop:
                            stop()
                        raise TypeError("send: it gave something to await, and nobody awaits it here")
                except Exception as e:
                    try:
                        self._failed(one, tried, e)
                    except Exception as e:
                        thrown = thrown or e
                finally:
                    with self._lock:
                        one.given = _now()
                        self._carrying = False
        finally:
            thrown = wrong = None  # as in `_do`

    def _next(self) -> Optional[_Text]:
        """With the link held: what leaves now. A step of the meeting, a service word, a letter to give again, then what you said."""
        if self._state() == "closed":  # the hour may have come while the road was busy
            self._steps = deque(one for one in self._steps if one.bye)
            return self._steps.popleft() if self._steps else None
        if self._steps:
            return self._steps.popleft()
        now = _now()
        if self._echoes and now >= self._echo_at:
            self._echo_at = now + _EVERY
            return self._echoes.popleft()
        if not self._member:
            return None
        hour = clock()
        while self._kept and (self._kept[0].gone or self._kept[0].at + _LETTER <= hour):
            self._from = self._kept.popleft().no + 1
        if self._unsaid >= _MANY or (self._unsaid and now >= self._read_at + _SOON):
            self._owe()
        if self._kept and now >= self._ask_at:
            self._owe("ask")
            self._asks = min(self._asks + 1, len(_ASKS) - 1)
            self._ask_at = now + _ASKS[self._asks]
        again = next((kept for kept in self._kept if kept.again), None)
        # Nothing new while one is to be given again: come too early, it would be given twice too, and so would the next ones, without end.
        one = self._out[0] if self._out and ((len(self._kept) < _UNREAD and not again) or self._out[0].lost) else None
        if self._due is not None and (now >= self._word_at or self._unsaid >= _MANY) and (self._due or one is None or one.lost):  # a letter that leaves says as much
            return _Text(None, None, word=True)
        if again and (again.again == "now" or now >= again.given + _TWICE):
            again.again = None
            return again
        return self._out.popleft() if one else None

    def _ready(self, one: _Text) -> str:
        """With the link held: the text to give to the road. It is noted as given before the road has it: a road may bring back at once that it was read."""
        if one.lost:
            raise one.lost
        if one.opens:
            self._opener = one
        elif one.text is not None and not one.bye and not one.no and not one.tries:
            self._last = one
        if one.text is not None:
            return one.text
        return self._word() if one.word else self._numbered(one)

    def _owe(self, *why: str) -> None:
        """A service word is to be given. It waits for its turn, and is never lost: it says what is so when it leaves."""
        self._due = (self._due or set()) | set(why)

    def _word(self) -> str:
        why, self._due = self._due or set(), None
        self._unsaid, self._word_at = 0, _now() + _EVERY
        self._words += 1
        return self._seal({"back": self._words, "heard": self._heard, "from": self._from, "far": "far" in why, "ask": "ask" in why})

    def _numbered(self, one: _Text) -> str:
        """Seals a letter as it leaves, so that what was thrown away before leaves no hole in the numbers. Its time counts from when it was said."""
        if one.at + _LETTER <= clock():
            raise Refused("NotSent")  # it waited too long: what it says may no longer be true
        text = self._seal({"no": self._said + 1, "heard": self._heard, "message": one.message}, one.at)
        self._said += 1
        one.no, one.text, one.message = self._said, text, ""
        if not self._kept:
            self._patient()
        self._kept.append(one)
        self._unsaid = 0
        self._due = self._due or None
        return text

    def _patient(self) -> None:
        """What is not read yet has its time again before the other side is asked."""
        self._asks, self._ask_at = 0, _now() + _ASKS[0]

    def _failed(self, one: _Text, tried: int, e: Exception) -> None:
        """The road did not carry a text. If it had been given before, it may arrive: it stays."""
        with self._lock:
            before = tried > 1 or one.word
            if not before:
                if self._last is one:
                    self._last = None
                if one.no:
                    one.gone, one.text, one.again = True, None, None  # its number is closed by the next `from`
                self._without(one)
        try:
            if not before:
                one.failed(e)
            elif self.onerror:
                self.onerror(e)
        finally:
            del e

    def _without(self, one: _Text) -> None:
        """What a piece that did not leave makes useless: the next ones."""
        if one.group:
            self._out = deque(other for other in self._out if other.group is not one.group)

    def back(self) -> None:
        """For your road: it was cut, and it carries again. What the other side may not have is given again, the same bytes, and the other side is asked
        where it is. Put the new connection in place first. Too soon, twice, or once it is over, it breaks nothing."""
        def step(_: Any) -> None:
            if self._state() == "closed":
                return
            one = self._opener if self._member else self._last
            if one:
                self._echo(one)
            if self._member:
                for kept in self._kept:
                    if not kept.gone:
                        kept.again = "now"
                self._patient()
                self._owe("ask")
        self._do(step)

    def _echo(self, one: _Text) -> None:
        """The other side may not have a letter of the meeting: the same again."""
        if not any(other is one for other in (*self._steps, *self._echoes)):
            self._echoes.append(one)

    def confirm(self, same: bool) -> None:
        """The person compared the six digits by voice: the same, or not."""
        def step(failed: Any) -> Any:
            if self.code is None or self._yes or self._over:
                raise Refused("NothingToConfirm")
            if same is not True:
                return self.close
            self._yes = True
            if self._side == "guest":
                self._steps.append(_Text(self._meeting.confirm(True), failed))
                return None
            self._meeting.confirm(self._who, True)
            return self._seat(failed)
        self._do(step)

    def publish(self, topic: str, data: Any = None) -> None:
        """Sends to who subscribed on the other side. Before the link is open, it waits."""
        self._do(lambda failed: self._say(topic, {"data": data}, failed))

    def call(self, topic: str, data: Any = None) -> "Future[Any]":
        """Asks the function subscribed to this topic on the other side, if it `answers`. `.result(30)` waits 30 seconds for its answer, from another
        thread than the one that calls `receive`; `asyncio.wrap_future` awaits it.

        Past these seconds, the call is given up, and `Refused` says: `NotSent`, it was not given to `send`, and never will be; or `Timeout`,
        it was, and nobody knows whether the function ran."""
        asked, answer = os.urandom(16).hex(), _Answer()
        held = weakref.ref(self)

        def given_up() -> Optional[str]:
            link = held()
            return link._forget(asked) if link else "Timeout"

        def lost(e: Exception) -> None:
            link = held()
            if not link:
                return
            with link._lock:
                mine = link._calls.pop(asked, None)
            if mine and answer.set_running_or_notify_cancel():
                answer.set_exception(e)
        def coming() -> None:
            link = held()
            if link:
                link._answer(answer)
        answer._given_up, answer._coming = given_up, coming

        def step(failed: Any) -> None:
            self._say(topic, {"call": asked, "data": data}, failed)
            self._calls[asked] = (topic, answer)
        try:
            self._do(step, lost)
        except BaseException:
            with self._lock:
                self._calls.pop(asked, None)
            raise
        return answer

    def _forget(self, asked: str) -> Optional[str]:
        """Gives up a call: `None` when its answer is just coming."""
        with self._lock:
            if self._calls.pop(asked, None) is None:
                return None
            before = len(self._waiting) + len(self._out)
            self._waiting = [one for one in self._waiting if one[1].get("call") != asked]
            self._out = deque(one for one in self._out if one.call != asked)
            return "Timeout" if len(self._waiting) + len(self._out) == before else "NotSent"

    def subscribe(self, topic: str, fn: Callable[[Any], Any], answers: bool = False) -> Callable[[], None]:
        """What to do with what comes on a topic. Gives what undoes it.

        `answers=True`: the other side may `call` it, and what it returns goes back to them. Without it, nothing does.
        """
        if topic not in self.terms:
            raise Refused("UnknownTopic")
        if not callable(fn):
            raise TypeError("subscribe: a function")
        if not self._facts.speaks("guest" if self._side == "host" else "host", topic) or (answers is True and topic not in self._facts.both):
            raise Refused("OneWay")
        held = self._fns[topic] = (fn, answers is True)

        def undo() -> None:
            if self._fns.get(topic) is held:
                del self._fns[topic]
        return undo

    def close(self) -> None:
        """Leaves. The link is over: what comes is no longer read, what was not given to `send` yet never is, and the module erases its keys. At the hour
        agreed, the link does so by itself."""
        self._do(lambda failed: self._leave("left", failed))

    def _leave(self, why: str, failed: Any) -> None:
        if self._state() == "closed":
            return
        last = None
        try:
            # If the letter that opens the other side is still here, it stays here, and there is nobody to say goodbye to.
            if self._member and not any(one.opens and not one.tries for one in self._steps):
                self._said += 1
                last = self._seal({"no": self._said, "gesture": self._member.withdraw(self._text)})
        finally:
            self._end(why)  # without a goodbye if need be, but it ends
        if last:
            self._steps.append(_Text(last, failed, bye=True))

    def reversible(self, **given: Any) -> "Link":
        """Begins again once it is over, **from either side**: a new `listen` with the same terms and the same functions, so a new
        invitation, a new agreement, new keys, and six digits compared again. When both signed `reversible` and the link did open, the new
        terms cite the old ones. Give it what changes: `send`, `confirm`, or anything `listen` takes.
        """
        if self.state != "closed":
            raise Refused("NotClosed")
        f = self._facts
        # Whoever begins again is the host: what was said of the guest is now said of the host, and the other way round.
        host, guest, keeps = f.host, f.guest, f.keeps
        if self._side == "guest":
            host, guest, keeps = guest, host, [{**k, "by": "host" if k["by"] == "guest" else "guest"} for k in keeps]
        same = {"send": self._send, "confirm": self._ask, "terms": f.both, "from_host": host, "from_guest": guest, "keeps": keeps, "people": f.people,
                "purpose": f.purpose, "lasts": f.lasts, "person": self._person, "reversible": f.again,
                "cites": self.agreement if f.again and self.peer else None}
        link = listen(**{**same, **given})
        for topic, (fn, answers) in list(self._fns.items()):
            if link._facts.speaks("guest", topic):
                link.subscribe(topic, fn, answers and topic in link._facts.both)
        for on in ("oncode", "onopen", "onclose", "onerror"):
            setattr(link, on, getattr(self, on))
        return link

    def __enter__(self) -> "Link":
        return self

    def __exit__(self, *_: Any) -> None:
        self.close()

    def _end(self, why: str) -> None:
        """With the link held. What it owes to your functions waits for `_answer` and `_settle`."""
        if self._over:
            return
        self._over = True
        self.ended = why
        self._part = None
        if self._timer:
            self._timer.cancel()
        for held in (self._meeting, self._member, self._view):
            if held:
                held.forget()
        self._waiting = []
        # What was not given to the road stays here, the letters of the meeting too, and nothing is given again.
        for texts in (self._steps, self._out, self._kept, self._echoes, self._arrived):
            texts.clear()
        self._last = self._opener = self._met = self._shown = self._due = None
        asked, self._calls = self._calls, {}
        self._answers.extend((answer, Refused("Closed"), None) for _, answer in asked.values())

        def closed() -> None:
            if self.onclose:
                self.onclose(why)
        self._after.append(closed)

    def _compare(self, digits: str) -> Optional[Callable[[], None]]:
        if self.code is not None:  # the same letter came again: a person is asked once
            return None
        self.code = digits

        def ask() -> None:
            if self.oncode:
                self.oncode(digits)
            if self._ask is None:
                return
            same = False  # no answer is a no
            try:
                same = self._ask(digits) is True
            finally:
                if self.state == "connecting" and not self._yes:
                    self.confirm(same)
        return ask

    def _host(self, text: str, failed: Any):
        who = _shape(text).get("sender")
        if not isinstance(who, str):
            raise Refused("Malformed")
        # One guest at a time: once digits are shown, they are those of this guest and of no other.
        if self._who is not None and who != self._who:
            raise Refused("Taken")
        if who not in self._arrived:
            step = self._meeting.arrive(text)
            welcome = _Text(step["envelope"], failed)
            self._arrived[who] = (text, welcome)
            self._steps.append(welcome)
            return None
        if self._arrived[who][0] == text:
            return self._echo(self._arrived[who][1])
        step = self._meeting.receive(text)
        if step["next"] == "compare":
            if self._shown:
                return self._echo(self._shown)
            self._who, self._shown = who, _Text(step["envelope"], failed)
            self._echoes.clear()
            self._steps.append(self._shown)
            return self._compare(step["digits"])
        if step["next"] == "confirmed":
            self._sure, self._met, self._last = True, text, None
            self._echoes.clear()
            return self._seat(failed)
        return None

    def _seat(self, failed: Any):
        if not (self._yes and self._sure):
            return None
        seated = self._meeting.seat(self._who)
        meeting, self._meeting = self._meeting, None

        held = weakref.ref(self)

        def alone(e: Exception) -> None:
            # Without this letter, the other side never opens: neither does this one.
            link = held()
            if link:
                with link._lock:
                    link._end("road")
            failed(e)
        self._steps.append(_Text(seated["envelope"], alone, opens=True))
        return self._open(lambda: meeting.member(seated["guest"]), seated)

    def _guest(self, text: str, failed: Any):
        # Until the store has answered, nothing is opened nor shown: the same letter has its answer coming, and any other is out of its turn.
        if self._asking is not None:
            if text == self._asking:
                return None
            raise Refused("Refused")
        step = self._meeting.receive(text, self._used.read(self._invited))
        if step["next"] == "spend" and self._served:  # the same letter again gets the same answer, and marks nothing more
            self._echo(self._shown)
        elif step["next"] == "spend":
            self._asking = text
            try:
                if self._used.add(step["spent"], self._invited) is not True:
                    raise Refused("Spent")
            except BaseException:  # kept before the answer leaves, or it does not leave, and this link is of no more use
                self._broken()
                raise
            self._asking, self._served = None, True
            self._shown = _Text(step["envelope"], failed)
            self._steps.append(self._shown)
        elif step["next"] == "compare":
            if self.code is not None:  # the same letter again: it does not have this side's yes, if there is one
                return self._echo(self._last) if self._last else None
            self._last = None  # it has what this side sent
            self._echoes.clear()
            return self._compare(step["digits"])
        elif step["next"] == "seated":
            meeting, self._meeting, self._met = self._meeting, None, text
            return self._open(meeting.member, step)
        return None

    def _broken(self) -> None:
        """This side cannot go on."""
        self._end("broken")

    def _open(self, enter: Callable[[], Member], seated: Dict[str, Any]):
        try:
            member = enter()
            view = View(self._text, member.key())
            for k in ("admit", "guest", "host"):
                view.receive(seated[k])
            other = next(m for m in view.holds()["members"] if m["key"] != member.key())
            self.peer = {"key": other["key"], "person": other["nature"] == "person"}
            self._member, self._view, self._last = member, view, None
            self._echoes.clear()
        except BaseException:
            self._broken()
            raise
        self._until = json.loads(self._text)["ends"]["deadline"]
        waiting, self._waiting = self._waiting, []
        for topic, content, failed, _, at in waiting:
            try:
                self._say(topic, content, failed, early=at)
            except Exception as e:
                self._out.append(_Text(None, failed, lost=e))  # told in its turn, and the next ones leave

        def opened() -> None:
            if self.onopen and self.state == "open":
                self.onopen()
        return opened

    def _seal(self, said: Dict[str, Any], at: Optional[int] = None) -> str:
        return self._member.seal(compact(said), (clock() if at is None else at) + _LETTER)

    def _statement(self, topic: str, content: str, author: str) -> str:
        return compact({
            "spec": "ad-hoc-ab-ante-http/1", "kind": "statement", "id": os.urandom(16).hex(), "session_id": self._facts.zone, "author": author, "content": content,
            "space": topic,
        })

    def _letters(self, topic: str, text: str) -> List[str]:
        """A content as the letters that carry it: one, or as many pieces as it takes, all full but the last. One piece may be enough
        for what a letter writes at length, such as many line ends."""
        message = self._statement(topic, text, self._side)
        if _beyond(message) <= 0:
            return [message]
        data, room = text.encode(), self._room(topic, self._side)
        over = len(data) - _PIECES * room
        if over > 0:
            refused = Refused("TooLong")
            refused.over = over  # type: ignore[attr-defined]
            raise refused
        of = -(-len(data) // room)
        return [self._statement(topic, compact({"piece": [i + 1, of], "text": _lettered(data[i * room:(i + 1) * room])}), self._side) for i in range(of)]

    def _room(self, topic: str, author: str) -> int:
        """How many bytes of a long content one piece holds, on this topic and from this side: the same number for who reads it."""
        return -_beyond(self._statement(topic, compact({"piece": [_PIECES, _PIECES], "text": ""}), author)) // 4 * 3

    def _say(self, topic: str, content: Dict[str, Any], failed: Any, early: Optional[int] = None) -> None:
        """Puts it among what leaves, or among what waits for the link to open. `failed` is told if it cannot leave. `early`: when it was said, if it waited."""
        state = self._state()
        if state == "closed":
            raise Refused("Closed")
        if topic not in self.terms:
            raise Refused("UnknownTopic")
        # An answer would go the other way: on a topic of one side only, nothing is asked.
        if not self._facts.speaks(self._side, topic) or ("call" in content and topic not in self._facts.both):
            raise Refused("OneWay")
        text = _written(content)
        letters = self._letters(topic, text)
        if state == "connecting":
            if sum(one[3] for one in self._waiting) + len(letters) > _WAITING:
                raise Refused("Full")
            self._waiting.append((topic, json.loads(text), failed, len(letters), clock()))  # as it is now, whatever becomes of it
            return
        if len(self._out) + len(letters) > _WAITING and early is None:
            raise Refused("Full")  # the road is slower than what is said
        for message in letters:
            self._view.allowed(self._member.key(), message, self.peer["key"])
        group = object() if len(letters) > 1 else None  # the pieces of one message
        self._out.extend([_Text(None, failed, message=m, call=content.get("call"), group=group, at=early) for m in letters])

    def _piece(self, topic: str, content: Dict[str, Any], part: Any) -> Optional[str]:
        """One piece of a long message. Gives the whole text once all came, and never a part of it."""
        rank, of = content["piece"]
        if rank == 1:
            part = (topic, of, [])
        elif not part and self._skip:
            return None  # what came before it was lost, and told
        if not part or part[:2] != (topic, of) or len(part[2]) != rank - 1:
            raise Refused("Malformed")
        self._skip = True  # until all is there
        data = _unlettered(content["text"])
        author = "guest" if self._side == "host" else "host"
        room = self._room(topic, author)
        if len(data) != room if rank < of else len(data) > room:
            raise Refused("Malformed")
        part[2].append(data)
        if rank < of:
            self._part = part
            return None
        self._skip = False
        try:
            text = b"".join(part[2]).decode()
        except UnicodeDecodeError:
            raise Refused("Malformed") from None
        if _beyond(self._statement(topic, text, author)) <= 0:
            raise Refused("Malformed")  # one letter was enough
        return text

    def _first(self, e: Refused, step: Callable[[], Any]) -> Callable[[], None]:
        """Tells this, with nothing held, and goes on whatever your `onerror` raises, if the link still lives."""
        def then() -> None:
            try:
                self._tell(e)
            finally:
                self._do(lambda _: None if self._state() == "closed" else step())
        return then

    def _hear(self, text: str, failed: Any):
        """One text of the other side, once the link is open: a letter, or a service word. The number of a letter that comes in its turn counts as soon as it
        opens, whatever becomes of what it says."""
        if text == self._met:
            # The road brings again what opened this side. Here at a host, its guest may not have the answer.
            if self._opener:
                self._echo(self._opener)
                self._again()
            return None
        said = _shape(self._member.hear(text))
        if "back" in said:
            return self._service(said)
        no, names = said.get("no"), set(said)
        leaves = names == {"no", "gesture"} and isinstance(said["gesture"], str)
        known = leaves or (names == {"no", "heard", "message"} and isinstance(said["message"], str) and whole(said["heard"], 0, _MOST))
        if "no" not in said:
            # A letter of the meeting opens too, when somebody sends it again: it is none of these.
            if names not in ({"message"}, {"gesture"}) or not isinstance(next(iter(said.values())), str):
                raise Refused("Malformed")
            self._leave("broken", failed)

            def other() -> None:
                raise Refused("OtherVersion")  # it numbers nothing: what it lost would not be seen
            return other
        if not whole(no, 1, _MOST):
            raise Refused("Malformed")
        self._opener = None  # the other side is open
        if no <= self._heard:
            return self._owe()  # it came again: the other side does not know that it was read
        missing = no - self._heard - 1
        if missing and not leaves:
            return self._owe("far")  # neither read nor counted: it will come again in its turn
        self._unsaid, self._read_at = self._unsaid + 1, _now()

        def read(part: Any) -> Any:
            if not known or (not leaves and said["heard"] > self._said):
                raise Refused("Malformed")
            if not leaves:
                self._knows(said["heard"])
            return self._read("gesture" if leaves else "message", said["gesture" if leaves else "message"], part)
        return self._up_to(no, missing, read)

    def _up_to(self, no: int, missing: int, then: Callable[[Any], Any]) -> Any:
        """Everything is read up to this number, but so many letters that never will be: told first."""
        self._heard = no
        part, self._part = self._part, None
        if part or missing:
            self._skip = True
        if not missing:
            return then(part)
        lost = Refused("Lost")
        lost.missing = missing  # type: ignore[attr-defined]
        return self._first(lost, lambda: then(None))

    def _service(self, said: Dict[str, Any]) -> Any:
        """A service word: where the other side is, and what it lacks."""
        if set(said) != {"back", "heard", "from", "far", "ask"} or not all(
                whole(said[name], least, _MOST) for name, least in (("back", 1), ("heard", 0), ("from", 1))) or not all(isinstance(said[name], bool) for name in ("far", "ask")):
            raise Refused("Malformed")
        self._opener = None
        if said["back"] <= self._words_heard:
            return None
        if said["heard"] > self._said:
            raise Refused("Malformed")  # it cannot have read what was not given: nothing is forgotten here
        self._words_heard = said["back"]
        self._knows(said["heard"])
        if said["far"] or said["ask"]:
            self._again()
        if said["ask"]:
            self._owe()
        if said["from"] > self._heard + 1:
            return self._up_to(said["from"] - 1, said["from"] - 1 - self._heard, lambda _: None)
        return None

    def _knows(self, heard: int) -> None:
        """The other side read everything up to this number. An older one says nothing."""
        if heard > self._told:
            self._told = heard
            while self._kept and self._kept[0].no <= heard:
                self._kept.popleft()
            self._patient()
        if self._told < self._from - 1:
            self._owe("from")  # it waits for what will not come

    def _again(self) -> None:
        """What is not read is to be given again, each letter once its time has passed."""
        for one in self._kept:
            if not one.gone:
                one.again = one.again or "soon"

    def _read(self, name: str, said: str, part: Any):
        if name == "gesture":
            self._view.receive(said)
            self._gone = time.time() < self._until
            self._state()  # the other left: this one ends too
            return None
        self._view.allowed(self.peer["key"], said, self._member.key())
        message = _shape(said)
        topic, content = message["space"], _shape(message.get("content"))
        piece = "piece" in content
        if piece and not _is_piece(content):
            raise Refused("Malformed")
        if part and (not piece or content["piece"][0] == 1):
            return self._first(Refused("GivenUp"), lambda: self._content(topic, content, None))
        return self._content(topic, content, part)

    def _content(self, topic: str, content: Dict[str, Any], part: Any):
        if "piece" in content:
            all_ = self._piece(topic, content, part)
            if all_ is None:
                return None
            content = _shape(all_)
            if "piece" in content:
                raise Refused("Malformed")
        else:
            self._skip = False
        _formed(content)
        if "call" in content and topic not in self._facts.both:
            raise Refused("OneWay")
        bad: Optional[Refused] = None
        try:
            _common(content.get("data"))
        except Refused as e:
            bad = e
        if "reply" in content:
            asked = self._calls.get(content["reply"])
            if asked is None or asked[0] != topic:
                raise Refused("NotAsked")
            del self._calls[content["reply"]]
            if time.monotonic() >= asked[1]._ends:
                self._answers.append((asked[1], Refused("Timeout"), None))
                raise Refused("NotAsked")
            refused = Refused("Failed") if "error" in content else bad
            self._answers.append((asked[1], refused, content.get("data")))
            return None
        if bad and content.get("call") is None:
            raise bad
        held, data, call = self._fns.get(topic), content.get("data"), content.get("call")

        def reply(**what: Any) -> None:
            if self.state == "open":
                self._do(lambda failed: self._say(topic, {"reply": call, **what}, failed))

        def run() -> None:
            # A failure goes to `onerror` here. The other side learns that it failed, never why.
            try:
                if call is None:
                    if held:
                        held[0](data)
                    return
                if not held:
                    raise Refused("NoSubscriber")
                if not held[1]:
                    raise Refused("AnswersNothing")
                if bad:
                    raise bad
                reply(data=held[0](data))
            except Exception as e:
                try:
                    if call is not None:
                        reply(error=True)
                except Exception:
                    pass  # nothing leaves any more: `onerror` learns the first reason
                if self.onerror:
                    self.onerror(e)
        return run


def listen(
    send: Callable[[str], Any], confirm: Optional[Callable[[str], bool]] = None, terms: Optional[Iterable[str]] = None, purpose: str = "Talk together.", lasts: int = 3600,
    person: bool = False, reversible: bool = False, cites: Optional[str] = None, *, from_host: Iterable[str] = (), from_guest: Iterable[str] = (), enter: Optional[int] = None,
    keeps: Iterable[Dict[str, Any]] = (), people: bool = False,
) -> Link:
    """Waits for one other side. Give it `invite`; compare the six digits by voice; then it is open.

    `terms`: the topics on which something may pass, in both directions, and nothing else. `from_host`: those on which only this side speaks: it
    publishes, and nobody calls. `from_guest`: those of the other side only. `lasts`: seconds, 31 days at most. `enter`: how long the invitation waits, 60 to 900
    seconds. `keeps`: what stays after the end, signed by both: `{"what", "by", "use", "until"}`, `by` being `"host"` or `"guest"`, and `until` an hour in
    seconds since 1970, not before the end, or None for no end date. Eight at most. It is a promise, not a proof. `person`: true only when a person speaks here,
    and not a program. `people`: True when a person is asked for on both sides, this one included. `reversible`: True when a later
    invitation may cite this agreement, once it is over; `terms(invite)` says so to the other side. `cites`: the text of an
    agreement that is over (`link.agreement`) and allowed it. Whoever saw that agreement, or the invitation that carried it, can
    then tell that the two go together: say it to the person before they choose it.
    """
    host, now = Host(), clock()
    facts = Facts(host.zone, host.key(), host.exchange(), purpose, lasts, now + lasts, terms, from_host, from_guest, keeps, people, reversible,
                  agreement_fingerprint(cites) if cites else None)
    if facts.people and person is not True:
        raise Refused("PersonNeeded")
    text = agreement(facts)
    if cites and not agreement_cites(text, cites):
        raise Refused("NotCitable")
    agreement_fingerprint(text)
    until = now + waits(enter, lasts)
    invite = invitation(text, until)
    link = Link("host", host, text, send, confirm, None, until, person)
    host.open(invite, now + lasts, "person" if person is True else "program")
    link.invite = invite
    return link


def connect(
    invite: str, send: Callable[[str], Any], confirm: Optional[Callable[[str], bool]] = None, used: Any = None, person: bool = False,
) -> Link:
    """Joins who gave this invitation. Calling it is the yes to `terms(invite)`. An invitation serves once.

    `used`: where used invitations are kept, an object with `read(until)` and `add(line, until)`: this program's memory unless given, `UsedFolder` to keep
    them beyond it. `add` looks for the line and keeps it in one go, and gives `True` when it was not there yet. Anything else, and the answer does not leave.
    `send` is called at once, before this returns.
    """
    read = Invitation(invite)
    if read.facts.people and person is not True:
        raise Refused("PersonNeeded")
    used = _here if used is None else used
    guest = Guest(invite, "guest", clock() + read.facts.lasts, "person" if person is True else "program", spent=used.read(read.until))
    link = Link("guest", guest, read.text, send, confirm, used, read.until, person)
    link._do(lambda failed: link._steps.append(_Text(guest.first(), failed)))
    return link
