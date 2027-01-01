// A stand-in for the browser target's `Signer` (A213) in the trials: the same shape as `ad-hoc-ab-ante-wasm` exposes
// (its `u64` as `bigint`, its refusals thrown by their names), signing by Node's own HMAC so that it never borrows the
// port's WebCrypto. The vectors hold it byte for byte; the port is never given its secret.

import { createHmac, timingSafeEqual } from "node:crypto";
import type { Signer } from "../src/client.ts";
import { TOLERANCE_S } from "../src/index.ts";

export function fakeSigner(secretText: string): Signer & { signed: number; verified: number } {
  const secret = Buffer.from(secretText.replace(/^whsec_/, ""), "base64");
  const mac = (id: string, ts: string, body: string): Buffer =>
    createHmac("sha256", secret).update(`${id}.${ts}.${body}`).digest();
  return {
    signed: 0,
    verified: 0,
    sign(id, timestamp, body) {
      this.signed++;
      return `v1,${mac(id, String(timestamp), body).toString("base64")}`;
    },
    verify(id, timestamp, signatures, body, now) {
      this.verified++;
      if (!/^\d+$/.test(timestamp)) throw new Error("Malformed(\"timestamp\")");
      const ts = BigInt(timestamp);
      if ((now > ts ? now - ts : ts - now) > BigInt(TOLERANCE_S)) throw new Error("Stale");
      const want = mac(id, timestamp, body);
      for (const c of signatures.split(" ")) {
        if (!c.startsWith("v1,")) continue;
        const given = Buffer.from(c.slice(3), "base64");
        if (given.length === want.length && timingSafeEqual(given, want)) return;
      }
      throw new Error("Unsigned");
    },
  };
}
