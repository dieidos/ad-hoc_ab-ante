"""Run one local meeting from a checkout. No installed product or account needed."""
import argparse
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
for folder in ("examples/reference-server", "examples/reference-peer", "packages/http/python"):
    sys.path.insert(0, str(ROOT / folder))

from meeting_host import Room, serve
from meeting_peer import Peer
from ad_hoc_ab_ante_http.client import Answered

SCENARIOS = {
    "human-to-human": ("Alice", "David"),
    "human-to-agent": ("Alice", "Agent B"),
    "agent-to-human": ("Agent C", "David"),
    "agent-to-agent": ("Agent C", "Agent B"),
    "shared-blackboard": ("Alice", "Agent B", "Agent C", "David"),
}


def run(scenario, scripted=False, say=print):
    names = SCENARIOS[scenario]
    room = Room()
    with serve(room) as base:
        keys = [room.invite(name) for name in names]
        say(f"{', '.join(names[:-1])} and {names[-1]} answer one question, on this computer only.\n")
        say("1. The host gives each an invitation. It opens one seat, for five minutes, and shares one thing: the vote.")
        peers = [Peer(base, key, name) for key, name in zip(keys, names)]
        say(f"2. It asks: {next(iter(room.seats.values())).question.sentence}")
        expected, active = [], []
        for i, peer in enumerate(peers):
            human = not scripted and not peer.name.startswith("Agent ")
            vote = peer.vote("yes" if i % 2 == 0 else "no", human)
            if vote == "skip":
                say(f"   {peer.name} declines: nothing is published.")
            else:
                say(f"   {peer.name} answers {vote}, and signs it.")
                expected.append((peer.name, vote))
                active.append(peer)
        for peer in active:
            if peer.updates() != expected or peer.updates():
                raise RuntimeError("missing or repeated contribution")
        if active:
            said = ", ".join(f"{name}: {vote}" for name, vote in expected)
            say(f"3. Whoever answered reads every answer, once. They stay side by side: {said}.")
        else:
            say("3. Nobody answered: there is nothing to read.")
        for peer in peers:
            if not peer.close():
                raise RuntimeError("detach failed")
            try:
                peer.updates()
            except Answered as error:
                if error.code != "ATTACHMENT_REFUSED":
                    raise
            else:
                raise RuntimeError("detached peer still reads")
        if room.members or any(seat.taken for seat in room.seats.values()):
            raise RuntimeError("room not empty")
        say("4. Each leaves, then tries to read again: refused.\n")
        print(f"{scenario}: PASS")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("scenario", choices=list(SCENARIOS) + ["test"], default="agent-to-agent", nargs="?")
    args = parser.parse_args()
    if args.scenario == "test":
        for name in SCENARIOS:
            run(name, scripted=True, say=lambda line: None)
    else:
        run(args.scenario)
