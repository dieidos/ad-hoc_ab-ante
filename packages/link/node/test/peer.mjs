// One side in its own process, a JSON line for each text: the Node half of `packages/link/python/tests/test_three_languages.py`.
import { createInterface } from "node:readline";
import { connect, listen, long, short, terms } from "../index.js";
import { usedFolder } from "../used-folder.js";

const tell = (what) => process.stdout.write(`${JSON.stringify(what)}\n`);
const refused = (e) => tell({ refused: e.reason, ...(e.over && { over: e.over }) });
const own = {
  sum: [(list) => list.map((n) => n * 2), { answers: true }],
  echo: [(data) => data, { answers: true }],
  fails: [() => { throw new Error("my own reason"); }, { answers: true }],
  heard: [(data) => tell({ heard: data })],
};
let link;
function ready() {
  link.oncode = (code) => tell({ code });
  link.onopen = async () => {
    tell({ open: true });
    if (link.terms.includes("sum")) tell({ sum: await link.call("sum", [1, 2, 3]) });
  };
  link.onclose = (ended) => tell({ closed: true, ended });
  link.onerror = (e) => e.reason && tell({ error: e.reason });
  for (const topic of link.terms) {
    try {
      if (own[topic]) link.subscribe(topic, ...own[topic]);
    } catch (e) {
      refused(e);
    }
  }
}
for await (const line of createInterface({ input: process.stdin })) {
  const { short: shorter, invite = shorter && long(shorter).invite, listen: topics, options: { from_host: fromHost, from_guest: fromGuest, ...options } = {}, person, text, yes, back, close, again, publish, call, used } = JSON.parse(line);
  if (used) tell({ added: usedFolder(used[0]).add(used[1], used[2]) });
  if (text !== undefined) link.receive(text);
  if (yes) link.confirm(true);
  if (back) link.back();
  if (close) link.close();
  if (publish) {
    try {
      link.publish(...publish);
    } catch (e) {
      refused(e);
    }
  }
  if (call) link.call(call[0], call[1], { timeout: call[2] }).then((answer) => tell({ answer }), refused);
  if (again) {
    link = link.reversible();
    tell({ invite: link.invite, says: terms(link.invite).says });
  }
  if (!invite && !topics) continue;
  const send = (t) => tell({ text: t });
  tell({ ...(invite && { says: terms(invite).says }) });
  link = topics ? listen({ send, terms: topics, fromHost, fromGuest, ...options }) : connect(invite, { send, person });
  if (topics) tell({ invite: link.invite, short: short(link.invite, "the way"), says: terms(link.invite).says });
  ready();
}
