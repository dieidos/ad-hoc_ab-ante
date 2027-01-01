"""Close one collaboration, preserve an unrelated one, start afresh."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "quickstart"))
from run import Peer, Room, serve
from ad_hoc_ab_ante_http.client import Answered


def refused(action):
    try:
        action()
    except Answered as error:
        if error.code == "ATTACHMENT_REFUSED":
            return
        raise
    raise RuntimeError("an old right was accepted")


def exercise():
    first, parallel, later = Room(), Room(), Room()
    with serve(first) as a, serve(parallel) as b, serve(later) as c:
        unused = first.invite("late")
        old = Peer(a, first.invite("reviewer"), "reviewer")
        other = Peer(b, parallel.invite("reviewer"), "reviewer")
        old.vote("yes", False)
        if old.updates() != [("reviewer", "yes")]:
            raise RuntimeError("missing initial contribution")
        first.close()
        first.close()
        refused(old.updates)
        refused(lambda: Peer(a, unused, "late"))
        if first.board or first.seats or first.members or first.seen:
            raise RuntimeError("closed session retained state")
        other.vote("no", False)
        if other.updates() != [("reviewer", "no")]:
            raise RuntimeError("unrelated session interrupted")
        refused(lambda: Peer(c, unused, "late"))
        new = Peer(c, later.invite("reviewer"), "reviewer")
        if new.updates() or later.zone == first.zone:
            raise RuntimeError("new session inherited history")
        new.vote("yes", False)
        if new.updates() != [("reviewer", "yes")]:
            raise RuntimeError("new contribution unavailable")
        new.close()
        other.close()
    print("PASS: closure, independent session, new invitation, no inherited access")


if __name__ == "__main__":
    exercise()
