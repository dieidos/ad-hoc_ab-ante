// Custom IML function. The exact string returned here is both signed and sent as raw JSON.
function protocolBody(kind, p) {
  function text(value) {
    if (typeof value !== "string" || !value.length) throw Error("required text");
    return value;
  }
  if (kind === "read") {
    if (p.half !== "ab_ante" && p.half !== "ad_hoc") throw Error("half");
    return JSON.stringify({half: p.half, cursor: p.cursor == null ? null : text(p.cursor)});
  }
  const reply = kind === "reply";
  const prefix = {spec: "ad-hoc-ab-ante-http/1", kind, id: text(p.id)};
  if (reply) {
    if (!["accept", "decline", "cancel"].includes(p.outcome)) throw Error("outcome");
    prefix.solicitation = text(p.solicitation);
    prefix.answer = text(p.answer);
    prefix.outcome = p.outcome;
    prefix.expected = p.outcome === "accept" ? text(p.expected) : null;
  } else {
    if (kind !== "observation" && kind !== "ask") throw Error("kind");
    prefix.space = text(p.space);
    if (kind === "ask") prefix.request = "raised_hand";
  }
  const pairs = reply && p.codes == null ? [] : p.codes;
  if (!Array.isArray(pairs)) throw Error("codes");
  const values = Object.create(null);
  for (const pair of pairs) {
    const key = text(pair.key), value = text(pair.value);
    if (!/^[a-zA-Z0-9][!-~]*$/.test(key) || key in values || (reply && !/^[!-~]+$/.test(value)))
      throw Error("codes");
    values[key] = value;
  }
  // Sorting serialized keys via an object would reorder integer-looking names.
  const entries = Object.keys(values).sort().map(k => JSON.stringify(k) + ":" + JSON.stringify(values[k]));
  const codes = reply && !entries.length ? "" : ',"codes":{' + entries.join(",") + "}";
  return JSON.stringify(prefix).slice(0, -1) + codes + (kind === "observation"
    ? ',"provenance":"generated"}' : ',"sentence":null,"provenance":"dictated"}');
}
