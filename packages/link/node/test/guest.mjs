// A guest in its own process, one JSON line in, one out: the other side of `packages/link/python/tests/test_steps.py`.
import { createInterface } from "node:readline";
import { Guest } from "../steps.js";

const lines = createInterface({ input: process.stdin })[Symbol.asyncIterator]();
const hear = async () => JSON.parse((await lines.next()).value);
const tell = (what) => process.stdout.write(`${JSON.stringify(what)}\n`);

const { invitation, now } = await hear();
const guest = new Guest(invitation, "guest", now + 100, { nature: "person", now });
tell({ envelope: guest.first() });
tell({ envelope: guest.receive((await hear()).envelope, { now }).envelope });
const { digits } = guest.receive((await hear()).envelope, { now });
tell({ digits, envelope: guest.confirm(true) });
guest.receive((await hear()).envelope, { now });
const me = guest.member();
tell({ envelope: me.seal(`Node a lu : ${me.open((await hear()).envelope, now)}`, now + 900) });
