// A215. Return the encoded key only after checking its decoded length.
function protocolKey(secret) {
  if (typeof secret !== "string" || !secret.startsWith("whsec_")) throw Error("missing signing key");
  const key = secret.slice(6);
  if (!/^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/][AQgw]==|[A-Za-z0-9+/]{2}[AEIMQUYcgkosw048]=)?$/.test(key)) throw Error("bad signing key");
  const bytes = key.length / 4 * 3 - (key.endsWith("==") ? 2 : key.endsWith("=") ? 1 : 0);
  if (bytes < 24 || bytes > 64) throw Error("bad signing key length");
  return key;
}
