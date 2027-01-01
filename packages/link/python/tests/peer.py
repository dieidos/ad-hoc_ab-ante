"""One side in its own process, a JSON line for each text: the Python half of `test_three_languages.py`."""
import json
import sys
import threading
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from ad_hoc_ab_ante_link import Refused, UsedFolder, connect, listen, long, short, terms  # noqa: E402

sys.stdin.reconfigure(encoding="utf-8")
sys.stdout.reconfigure(encoding="utf-8")
one = threading.Lock()


def tell(**what):
    with one:
        print(json.dumps(what), flush=True)


def tried(run):
    try:
        run()
    except Refused as e:
        tell(refused=e.name, **({"over": e.over} if hasattr(e, "over") else {}))


def aside(run):
    threading.Thread(target=run).start()  # not in the thread that reads: the answer comes by it


def fails(_):
    raise ValueError("my own reason")


OWN = {
    "sum": (lambda numbers: [n * 2 for n in numbers], True),
    "echo": (lambda data: data, True),
    "fails": (fails, True),
    "heard": (lambda data: tell(heard=data), False),
}


def opened():
    tell(open=True)
    if "sum" in link.terms:
        aside(lambda: tell(sum=link.call("sum", [1, 2, 3]).result(20)))


link = None
for line in sys.stdin:
    order = json.loads(line)
    if "used" in order:
        folder, name, until = order["used"]
        tell(added=UsedFolder(folder).add(name, until))
    if "text" in order:
        link.receive(order["text"])
    if order.get("yes"):
        link.confirm(True)
    if order.get("back"):
        link.back()
    if order.get("close"):
        link.close()
    if "publish" in order:
        tried(lambda: link.publish(*order["publish"]))
    if "call" in order:
        topic, data, longest = order["call"]
        asked = []
        tried(lambda: asked.append(link.call(topic, data)))
        for answer in asked:
            aside(lambda answer=answer, longest=longest: tried(lambda: tell(answer=answer.result(longest / 1000))))
    if order.get("again"):
        link = link.reversible()
        tell(invite=link.invite, says=terms(link.invite)["says"])
    if "listen" in order:
        link = listen(lambda t: tell(text=t), terms=order["listen"], **order.get("options", {}))
        tell(invite=link.invite, short=short(link.invite, "the way"), says=terms(link.invite)["says"])
    elif "invite" in order or "short" in order:
        invite = order.get("invite") or long(order["short"])["invite"]
        tell(says=terms(invite)["says"])
        link = connect(invite, lambda t: tell(text=t), person=order.get("person", False))
    else:
        continue
    link.oncode = lambda code: tell(code=code)
    link.onopen = opened
    link.onclose = lambda why: tell(closed=True, ended=why)
    link.onerror = lambda e: isinstance(e, Refused) and tell(error=e.name)
    for name in set(link.terms) & set(OWN):
        tried(lambda name=name: link.subscribe(name, *OWN[name]))
