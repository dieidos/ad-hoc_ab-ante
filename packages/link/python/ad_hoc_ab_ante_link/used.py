"""Invitations already used: one serves once. In this program's memory, or in a folder."""
from __future__ import annotations

import os
import re
import threading
from typing import Any, Dict, List, Optional, Union

from .agreed import INVITE, clock, whole
from .steps import Refused

#: How far ahead an invitation may end: its fifteen minutes, and two for clocks apart.
AHEAD = INVITE + 120
_OLD = 3_600  # how long a former floor stays, in seconds: another program may be reading the folder
_LINE, _FLOOR, _NUMBER = re.compile(r"[0-9a-f]{64}"), re.compile(r"floor-([0-9]{1,16})"), re.compile(rb"[0-9]{1,16}")


def _in_time(until: Any, floor: int) -> None:
    """Refuses an invitation that ended, by the clock or by the floor. **The floor** is the latest end among the lines erased: a clock set back does
    not bring an invitation to life again. Too far ahead, it says that the clock was wrong before, or is now."""
    now = clock()
    if not whole(until, 0, 2**53 - 1):
        raise Refused("Malformed")
    if floor > now + AHEAD:
        raise Refused("ClockWentBack")
    if until <= max(floor, now):
        raise Refused("InvitationEnded")


def _named(line: Any) -> None:
    """A line: 64 hexadecimal digits, and nothing else, since it may become the name of a file."""
    if not isinstance(line, str) or not _LINE.fullmatch(line):
        raise Refused("Malformed")


class UsedHere:
    """A store in this program's memory. It is the one used unless you give another, and it forgets with the program."""

    def __init__(self) -> None:
        self._lines: Dict[str, int] = {}
        self._floor = 0
        self._one = threading.Lock()

    def read(self, until: Optional[int] = None) -> str:
        """All that was kept, one a line. Refuses an invitation that ended."""
        with self._one:
            if until is not None:
                _in_time(until, self._floor)
            return "\n".join(self._lines)

    def add(self, line: str, until: int) -> bool:
        """Looks for this line and keeps it, in one go: True when it was not there yet."""
        _named(line)
        with self._one:
            _in_time(until, self._floor)
            self._sweep()
            if line in self._lines:
                return False
            self._lines[line] = until
            return True

    def sweep(self) -> None:
        """Erases the lines whose hour has come."""
        with self._one:
            self._sweep()

    def _sweep(self) -> None:
        now = clock()
        for line, until in list(self._lines.items()):
            if until <= now:
                self._floor = max(self._floor, until)
                del self._lines[line]

    def clock_checked(self) -> None:
        """After `ClockWentBack`, **once a person has checked the hour of this device**. Nothing already erased serves again, so an invitation must
        be new: one of fifteen minutes, made two minutes from now."""
        with self._one:
            self._floor = clock() + AHEAD


def _stored(path: str, flags: int, text: bytes = b"") -> None:
    file = os.open(path, flags | getattr(os, "O_BINARY", 0) | getattr(os, "O_CLOEXEC", 0), 0o600)
    try:
        if text:
            os.write(file, text)
        os.fsync(file)
    finally:
        os.close(file)


def _erase(path: str) -> None:
    try:
        os.unlink(path)
    except (FileNotFoundError, PermissionError):
        pass  # gone already, or held by another program, which Windows refuses: the next time erases it


def _ends(path: str) -> float:
    """When a line ends. Empty or unreadable, it stays, and refuses."""
    try:
        with open(path, "rb") as file:
            text = file.read(20)
    except OSError:
        return float("inf")
    return int(text) if _NUMBER.fullmatch(text) else float("inf")


class UsedFolder:
    """A store in this folder, made if needed: `connect(invite, send, confirm, used=UsedFolder("…/used"))`. The same words as in memory.

    No lock, so nothing stays locked when a program dies: one file for each invitation, which the system lets only one program create. The folder is on
    this device's own disk: neither a network, nor a folder kept the same elsewhere, nor a copy put back. Programs in Node and in Rust may share it.
    """

    def __init__(self, folder: Union[str, "os.PathLike[str]"]) -> None:
        self._folder = os.fspath(folder)
        os.makedirs(self._folder, mode=0o700, exist_ok=True)
        self.sweep()

    def _at(self, name: str) -> str:
        return os.path.join(self._folder, name)

    def _create(self, name: str, text: bytes = b"") -> bool:
        """Creates a file, or says that it was there. Once it returns, it is on the disk; on Windows, a power cut was not tried."""
        try:
            _stored(self._at(name), os.O_CREAT | os.O_EXCL | os.O_WRONLY, text)
        except FileExistsError:
            return False
        if os.name != "nt":
            _stored(self._folder, os.O_RDONLY)
        return True

    def _floors(self) -> List[int]:
        return [int(found[1]) for found in map(_FLOOR.fullmatch, os.listdir(self._folder)) if found]

    def _lines(self) -> List[str]:
        return [name for name in os.listdir(self._folder) if _LINE.fullmatch(name)]

    def _in_time(self, until: Any) -> None:
        _in_time(until, max([0, *self._floors()]))

    def read(self, until: Optional[int] = None) -> str:
        if until is not None:
            self._in_time(until)
        return "\n".join(self._lines())

    def add(self, line: str, until: int) -> bool:
        _named(line)
        self._in_time(until)
        if not self._create(line, str(until).encode()):
            return False
        # Another program may have erased this very line just before: its floor was written first, so it is seen now.
        self._in_time(until)
        self.sweep()
        return True

    def sweep(self) -> None:
        now = clock()
        over = [(self._at(n), until) for n, until in ((n, _ends(self._at(n))) for n in self._lines()) if until <= now]
        if not over:
            return
        top = int(max([0, *self._floors(), *(until for _, until in over)]))
        self._create(f"floor-{top}")
        for path, _ in over:
            _erase(path)
        for floor in self._floors():
            if floor < top - _OLD:
                _erase(self._at(f"floor-{floor}"))

    def clock_checked(self) -> None:
        top = clock() + AHEAD
        self._create(f"floor-{top}")
        for floor in self._floors():
            if floor > top:
                _erase(self._at(f"floor-{floor}"))
