// The destination guard of the HTTP binding (spec/12) — for a relay that calls out, on Node.
//
// Apart from `index.ts` since A213: the message, its wire and its signature run on WebCrypto, in a page as in Node;
// this guard needs `node:net` and is a relay's business, never a page's.

import { BlockList, isIP } from "node:net";

// The refused IPv4 ranges, as octets and a prefix length — built, never written as addresses (A31).
const refused = new BlockList();
for (const [octets, bits] of [
  [[0, 0, 0, 0], 8], [[10, 0, 0, 0], 8], [[100, 64, 0, 0], 10], [[127, 0, 0, 0], 8], [[169, 254, 0, 0], 16],
  [[172, 16, 0, 0], 12], [[192, 0, 0, 0], 24], [[192, 0, 2, 0], 24], [[192, 88, 99, 0], 24], [[192, 168, 0, 0], 16], [[198, 18, 0, 0], 15],
  [[198, 51, 100, 0], 24], [[203, 0, 113, 0], 24], [[224, 0, 0, 0], 4], [[240, 0, 0, 0], 4],
] as const) refused.addSubnet(octets.join("."), bits, "ipv4");
for (const [net, bits] of [
  ["2001::", 23], ["2001:db8::", 32], ["2002::", 16], ["3fff::", 20],
] as const) refused.addSubnet(net, bits, "ipv6");
// A221 — IPv6 is refused unless known to be public: global unicast, without the ranges the IANA special-purpose
// registry (read 2026-12-21) keeps from ordinary hosts, nor those that wrap an IPv4 address (Teredo, 6to4).
const globalV6 = new BlockList();
globalV6.addSubnet("2000::", 3, "ipv6");

/** True when a destination may be called: never private, loopback, link-local, shared, unspecified, multicast,
 *  documentation or unique-local — an IPv4 address mapped into IPv6 included. */
export function destinationAllowed(ip: string): boolean {
  // An address with a zone means something on one machine only.
  if (ip.includes("%")) return false;
  // One spelling per IPv6 address, so that a mapped one is seen however it is written.
  if (isIP(ip) === 6) ip = new URL(`http://[${ip}]`).hostname.slice(1, -1);
  // An IPv4 address mapped into IPv6, in dotted or in hexadecimal form, is judged as the IPv4 address it is.
  const dotted = /^::ffff:(\d+\.\d+\.\d+\.\d+)$/i.exec(ip);
  const hexa = /^::ffff:([0-9a-f]{1,4}):([0-9a-f]{1,4})$/i.exec(ip);
  let address = ip;
  if (dotted) address = dotted[1] as string;
  else if (hexa) {
    const hi = parseInt(hexa[1] as string, 16);
    const lo = parseInt(hexa[2] as string, 16);
    address = [hi >> 8, hi & 255, lo >> 8, lo & 255].join(".");
  }
  const family = isIP(address);
  if (family === 0) return false;
  if (family === 6 && !globalV6.check(address, "ipv6")) return false;
  return !refused.check(address, family === 4 ? "ipv4" : "ipv6");
}
