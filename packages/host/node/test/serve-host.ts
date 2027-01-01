// The TypeScript host behind a real door, for a participant in another process: `serve-host.ts <port> <file>`. The same
// orders on the standard input, and the same lines on the standard output, as `python/tests/serve_host.py`.

import { createServer } from "node:http";
import { type AddressInfo } from "node:net";
import { createInterface } from "node:readline";
import { Host } from "../src/index.ts";
import { SqliteStore } from "../src/sqlite.ts";
import { MESSAGE_MAX } from "../../../http/node/src/index.ts";

const [port, file] = process.argv.slice(2);
const now = (): number => Math.floor(Date.now() / 1000);
const tell = (said: Record<string, unknown>): void => console.log(JSON.stringify(said));

const host = new Host(new SqliteStore(String(file), { waitMs: 10_000 }), {
  name: "room",
  allowed: () => true,
  record: (_, message) => {
    tell({ recorded: message.id, value: message.kind === "reply" ? message.expected : null });
    return { kept: message.id };
  },
});

const server = createServer(async (request, response) => {
  const parts: Buffer[] = [];
  let size = 0;
  for await (const part of request as AsyncIterable<Buffer>) {
    size += part.length;
    if (size > MESSAGE_MAX) return void response.writeHead(400, { connection: "close" }).end("{}");
    parts.push(part);
  }
  const raw = Buffer.concat(parts).toString();
  const json = (status: number, body: string): void => void response.writeHead(status, { "content-type": "application/json" }).end(body);
  if (request.headers.accept !== "text/event-stream") {
    const { status, body } = await host.handle(request.url ?? "/", request.headers, raw);
    return json(status, body);
  }
  const held = await host.hold(request.headers, raw);
  if (!("pieces" in held)) return json(held.status, held.body);
  response.on("close", () => void held.pieces.return());
  response.writeHead(200, { "content-type": "text/event-stream", "cache-control": "no-store" });
  for await (const piece of held.pieces) response.write(piece);
  response.end();
});

server.listen(Number(port), "localhost", () => tell({ port: (server.address() as AddressInfo).port }));
createInterface({ input: process.stdin }).on("line", (line) => {
  const order = JSON.parse(line) as { invite?: true; say?: string; ask?: string; to?: string };
  if (order.say !== undefined) {
    host.publish({ kind: "statement", id: order.say, session_id: "s", author: "host", content: `said ${order.say}`, space: "board" });
    tell({ said: order.say });
  } else if (order.ask !== undefined) {
    host.address(String(order.to), {
      kind: "solicitation", id: order.ask, space: "board", recipient: { role: "guest" }, reason: "check", expected: ["yes", "no"],
      codes: {}, expiry: { deadline: now() + 300, lapse: "remind" }, sentence: "Is it right?", answer: "token", follows: null,
    });
    tell({ asked: order.ask });
  } else {
    tell(host.invite(["board"], { until: now() + 600 }));
  }
});
