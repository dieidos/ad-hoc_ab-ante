"""An application adapter for a known local room."""
import secrets
import socket
import time
from http.client import HTTPConnection
from urllib.parse import urlsplit

from ad_hoc_ab_ante_http import Reply, Solicitation, from_wire
from ad_hoc_ab_ante_http.client import attach_by_key, checked_reply, detach_by_key, read

#: The machine itself, and nobody else.
LOOPBACK = socket.inet_ntoa(socket.INADDR_LOOPBACK.to_bytes(4, "big"))


def now():
    return int(time.time())


class Peer:
    def __init__(self, base, key, name):
        self.base, self.key, self.name = base, key, name
        self.ticket = attach_by_key(self.post, base, key, platform="webhook", endpoint=None,
                                    spaces=["review"], ab_ante="pull", ad_hoc="pull")
        self.cursor = None

    def post(self, url, headers, body):
        target = urlsplit(url)
        if self.base != f"http://{LOOPBACK}:{target.port}" or url != self.base + target.path:
            raise ValueError("local room only")
        conn = HTTPConnection(LOOPBACK, target.port, timeout=5)
        try:
            conn.request("POST", target.path, body.encode("utf-8"), headers)
            response = conn.getresponse()
            return response.status, response.read().decode()
        finally:
            conn.close()

    def vote(self, choice, human):
        question, = read(self.post, self.ticket, "ab_ante", None, now()).messages
        if (not isinstance(question, Solicitation) or question.recipient != ("role", self.name)
                or question.space != "review" or question.expected != ("yes", "no")
                or question.sentence != "Do you approve the result? Share only your vote with this room."):
            raise ValueError("outside the agreed task")
        if human:
            choice = input(f"{self.name}: {question.sentence} [yes/no/skip] ").strip().lower()
        if choice not in ("yes", "no", "skip"):
            raise ValueError("choose yes, no or skip")
        approved = Reply(secrets.token_hex(12), question.id, question.answer,
                         "decline" if choice == "skip" else "accept",
                         None if choice == "skip" else choice, None,
                         "dictated" if human else "generated")
        checked_reply(self.post, self.ticket, question, approved, clock=now,
                      authorize=lambda url, ticket, body: (
                          url == self.base + "/reply" and ticket == self.ticket.attachment
                          and from_wire(body) == approved))
        return choice

    def updates(self):
        page = read(self.post, self.ticket, "ad_hoc", self.cursor, now())
        self.cursor = page.cursor
        return [(item.author, item.content) for item in page.messages]

    def close(self):
        return detach_by_key(self.post, self.base, self.key, self.ticket.attachment)
