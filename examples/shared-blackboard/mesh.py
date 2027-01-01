"""Independent loopback hosts, automatic reads and a late join. No central message router."""
import sys
import threading
from contextlib import ExitStack
from pathlib import Path
from queue import Queue

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "quickstart"))
from run import Peer, Room, serve
from ad_hoc_ab_ante_http.client import Answered


class Link:
    def __init__(self, source, reader, history):
        self.peer = Peer(source.base, source.room.invite(reader.name, history=history), reader.name)
        self.received = Queue()
        self.stop = threading.Event()
        self.worker = threading.Thread(target=self.follow, daemon=True)
        self.worker.start()

    def follow(self):
        try:
            while not self.stop.is_set():
                for update in self.peer.updates():
                    self.received.put(update)
                self.stop.wait(0.2)
        except Exception as error:
            self.received.put(error)

    def expect(self, author, vote):
        item = self.received.get(timeout=8)
        if isinstance(item, Exception):
            raise item
        if item != (author, vote):
            raise RuntimeError("unapproved history or wrong update")

    def close(self):
        self.stop.set()
        self.worker.join(timeout=6)
        if self.worker.is_alive() or not self.peer.close():
            raise RuntimeError("link still active")


class Participant:
    def __init__(self, name):
        self.name = name
        self.room = Room()
        self.host = ExitStack()
        self.base = self.host.enter_context(serve(self.room))
        self.links = {}

    def follow(self, other, *, history=False):
        self.links[other] = Link(other, self, history)

    def leave(self, other):
        self.links.pop(other).close()

    def publish(self, vote):
        author = Peer(self.base, self.room.invite(self.name), self.name)
        try:
            author.vote(vote, human=False)
        finally:
            author.close()

    def close(self):
        for other in list(self.links):
            self.leave(other)
        self.host.close()


def main():
    with ExitStack() as cleanup:
        def join(name):
            person = Participant(name)
            cleanup.callback(person.host.close)
            return person

        a, b, c = [join(name) for name in "ABC"]
        participants = [a, b, c]
        try:
            for reader in participants:
                for source in participants:
                    if source is not reader:
                        reader.follow(source)
            a.publish("yes")
            b.links[a].expect("A", "yes")
            c.links[a].expect("A", "yes")
            b.publish("no")
            a.links[b].expect("B", "no")
            c.links[b].expect("B", "no")
            print("A, B and C received updates through independent subscriptions")
            b.leave(a)
            c.leave(a)
            a.close()
            c.publish("yes")
            b.links[c].expect("C", "yes")
            print("A offline, B still receives C")
            d = join("D")
            participants.append(d)
            d.follow(b, history=False)
            d.follow(c, history=True)
            old = c.links[b].peer
            c.leave(b)
            d.links[c].expect("C", "yes")
            b.publish("yes")
            d.links[b].expect("B", "yes")
            try:
                old.updates()
            except Answered as error:
                if error.code != "ATTACHMENT_REFUSED":
                    raise
            else:
                raise RuntimeError("withdrawn ticket still reads B")
            b.follow(d)
            d.publish("no")
            b.links[d].expect("D", "no")
            print("D saw permitted history from C, only new votes from B, and published back")
        finally:
            for reader in participants:
                for source in list(reader.links):
                    reader.leave(source)
        if any(p.room.members for p in participants):
            raise RuntimeError("unexpected active membership")
        print("PASS: all tickets detached")


if __name__ == "__main__":
    main()
