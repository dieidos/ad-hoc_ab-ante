// The relay of `two-devices`, seen from a desk: it carries sealed envelopes and opens none. This computer only; no redirection is
// followed and no proxy is asked, since `node:http` does neither with an agent of its own.
import http from "node:http";

const ANSWER_MAX = 12_000_000;
const pause = (ms) => new Promise((done) => setTimeout(done, ms));

export function road(relay) {
  const agent = new http.Agent({ keepAlive: false });
  const call = (path, body) => new Promise((done, failed) => {
    const request = http.request({
      host: relay.hostname, port: relay.port || 80, path, agent, method: body === undefined ? "GET" : "POST", timeout: 10_000,
      headers: body === undefined ? {} : { "content-type": "application/json", "content-length": Buffer.byteLength(body) },
    }, (answer) => {
      const parts = [];
      let size = 0;
      answer.on("data", (d) => {
        size += d.length;
        if (size > ANSWER_MAX) return request.destroy(new Error("RELAY"));
        parts.push(d);
      });
      answer.on("error", failed);
      answer.on("end", () => {
        try {
          const said = JSON.parse(Buffer.concat(parts).toString("utf8"));
          if (answer.statusCode !== 200) throw new Error(["NO_ROOM", "FULL"].includes(said.code) ? said.code : "RELAY");
          done(said);
        } catch (e) {
          failed(e instanceof SyntaxError ? new Error("RELAY") : e);
        }
      });
    });
    request.on("timeout", () => request.destroy(new Error("RELAY")));
    request.on("error", failed);
    request.end(body);
  });
  return {
    open: async (invitation) => (await call("/room", invitation)).room,
    invitation: async (room) => (await call(`/room/${room}`)).invitation,
    send: (room, to, envelope) => call(`/room/${room}/${to}`, envelope),
    /** Each envelope once, in order. A failed read is not the end: it tries again. */
    async *read(room, side, stopped) {
      const seen = new Set();
      for (let after = 0; !stopped(); ) {
        let envelopes = [];
        try {
          ({ envelopes } = await call(`/room/${room}/${side}/${after}`));
          if (!Array.isArray(envelopes)) envelopes = [];
        } catch (e) {
          if (e.message === "NO_ROOM") throw e;
        }
        after += envelopes.length;
        for (const envelope of envelopes) {
          if (typeof envelope !== "string" || seen.has(envelope)) continue;
          seen.add(envelope);
          yield envelope;
        }
        if (envelopes.length === 0) await pause(200);
      }
    },
  };
}
