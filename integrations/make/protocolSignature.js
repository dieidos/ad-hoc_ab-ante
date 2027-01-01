// Custom IML function. Compare complete v1 tokens, including during secret rotation.
function protocolSignature(id, stamp, signatures, expected, now, body) {
  if (typeof body !== "string" || !body.length) return false;
  if (!/^[!-\-/-~]+$/.test(String(id)) || !/^(0|[1-9][0-9]{0,15})$/.test(String(stamp)) || Number(stamp) > 9007199254740991 || !Number.isFinite(Number(now)) ||
      Math.abs(Number(now) - Number(stamp)) > 300 || typeof signatures !== "string" ||
      !/^[A-Za-z0-9+/]{43}=$/.test(expected)) return false;
  const target = "v1," + expected;
  return signatures.split(" ").some(token => {
    if (token.length !== target.length) return false;
    let difference = 0;
    for (let i = 0; i < target.length; i++) difference |= token.charCodeAt(i) ^ target.charCodeAt(i);
    return difference === 0;
  });
}
