// The Zapier app of ad hoc & ab ante (Zapier Platform CLI). Private first (A198 — the consumer decides when it goes
// public). Two hook triggers subscribe on their own with the authority's key (REST Hooks: performSubscribe,
// performUnsubscribe), verify every push as received and emit it once; one polling trigger reads the statements; two
// actions bring in a reply and a request — always `dictated`: a tool relays a person's words, it never signs for them —
// and an observation, `generated`, sent where the consumer said at attachment (A204).

const crypto = require("crypto");

const SPEC = "ad-hoc-ab-ante-http/1";
const join = (base, path) => `${String(base).replace(/\/+$/, "")}/${path}`;

/** The secret's bytes from `whsec_<base64>`: strict base64, 24 to 64 bytes once decoded (A215). */
function secretOf(text) {
  const b64 = String(text).startsWith("whsec_") ? String(text).slice("whsec_".length) : "";
  if (!/^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/][AQgw]==|[A-Za-z0-9+/]{2}[AEIMQUYcgkosw048]=)?$/.test(b64)) throw new Error("malformed secret");
  const secret = Buffer.from(b64, "base64");
  if (secret.length < 24 || secret.length > 64) throw new Error("malformed secret");
  return secret;
}

/** A214, A218 — a key of any codes: an ASCII letter or digit, then printable ASCII without a space; a value: printable
 *  ASCII without a space. */
const CODE_KEY = /^[A-Za-z0-9][\x21-\x7e]*$/;
const CODE_VALUE = /^[\x21-\x7e]+$/;

/** A reply, as the crate writes it: its codes (A214) between `expected` and `sentence`, keys ascending, absent when
 *  there are none. A key or a value the protocol refuses is refused before anything is signed. */
/** A218 — one rule for the keys of every codes: a key the rule refuses is refused before anything is signed. */
function keysHeld(codes) {
  if (!Object.keys(codes).every((k) => CODE_KEY.test(k))) throw new Error("malformed codes");
  return codes;
}

/** An ask (A205): whose hand, by the codes the consumer gave; keys ascending, as the crate writes it. */
function askBody(d) {
  const codes = Object.keys(keysHeld(d.codes || {}))
    .sort()
    .map((k) => `${JSON.stringify(k)}:${JSON.stringify(String(d.codes[k]))}`)
    .join(",");
  return (
    `{"spec":"${SPEC}","kind":"ask","id":${JSON.stringify(d.id)},"space":${JSON.stringify(d.space)},` +
    `"request":"raised_hand","codes":{${codes}},"sentence":null,"provenance":"dictated"}`
  );
}

function replyBody(d) {
  const entries = Object.entries(d.codes || {}).map(([k, v]) => [k, String(v)]);
  for (const [k, v] of entries) if (!CODE_KEY.test(k) || !CODE_VALUE.test(v)) throw new Error("malformed codes");
  const codes = entries
    .sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))
    .map(([k, v]) => `${JSON.stringify(k)}:${JSON.stringify(v)}`)
    .join(",");
  return (
    `{"spec":"${SPEC}","kind":"reply","id":${JSON.stringify(d.id)},"solicitation":${JSON.stringify(d.solicitation)},` +
    `"answer":${JSON.stringify(d.answer)},"outcome":"${d.outcome}",` +
    `"expected":${d.outcome === "accept" ? JSON.stringify(d.expected) : "null"},` +
    (codes ? `"codes":{${codes}},` : "") +
    `"sentence":null,"provenance":"dictated"}`
  );
}

/** A221 — one spelling each: an id is visible ASCII without a dot, a timestamp has no sign, no leading zero, no point. */
const spelled = (id, ts) => /^[\x21-\x2d\x2f-\x7e]+$/.test(String(id)) &&
  /^(0|[1-9][0-9]{0,15})$/.test(String(ts)) && Number.isSafeInteger(Number(ts));

const sign = (secret, id, ts, body) =>
  "v1," + crypto.createHmac("sha256", secret).update(`${id}.${ts}.${body}`).digest("base64");

function verify(secret, id, ts, signatures, body, now) {
  if (!spelled(id, ts)) throw new Error("malformed");
  if (!(Math.abs(now - Number(ts)) <= 300)) throw new Error("stale");
  const expected = crypto.createHmac("sha256", secret).update(`${id}.${ts}.${body}`).digest();
  for (const c of String(signatures).split(" ")) {
    if (!c.startsWith("v1,")) continue;
    const given = Buffer.from(c.slice(3), "base64");
    if (given.toString("base64") === c.slice(3) && given.length === expected.length && crypto.timingSafeEqual(given, expected)) return;
  }
  throw new Error("unsigned");
}

function signedHeaders(attachment, secret, body) {
  const id = `msg_${crypto.randomBytes(12).toString("hex")}`;
  const now = Math.floor(Date.now() / 1000);
  return {
    "content-type": "application/json",
    "x-ab-ante-attachment": attachment,
    "webhook-id": id,
    "webhook-timestamp": String(now),
    "webhook-signature": sign(secretOf(secret), id, now, body),
  };
}

const authentication = {
  type: "custom",
  fields: [
    { key: "base", label: "Base URL", required: true, helpText: "The consumer's conventional door (spec/12)." },
    { key: "key", label: "Key", required: true, type: "password", helpText: "`<consumer>/dk_…`, issued by its authority." },
  ],
  test: async () => ({}),
};

function hookTrigger(key, noun, label, genre, half) {
  return {
    key,
    noun,
    display: { label, description: `Triggers when a consumer pushes ${label.toLowerCase()} (${half.replace("_", " ")}).` },
    operation: {
      type: "hook",
      performSubscribe: async (z, bundle) => {
        const r = await z.request({
          method: "POST",
          url: join(bundle.authData.base, "key/attach"),
          headers: { "x-ab-ante-key": bundle.authData.key },
          json: { platform: "zapier", endpoint: bundle.targetUrl, spaces: [genre], ab_ante: "push", ad_hoc: "push" },
        });
        return r.data;
      },
      performUnsubscribe: async (z, bundle) => {
        const ticket = String(bundle.subscribeData.attachment || "").split("/").slice(1).join("/");
        const r = await z.request({
          method: "POST",
          url: join(bundle.authData.base, "key/detach"),
          headers: { "x-ab-ante-key": bundle.authData.key },
          json: { ticket },
        });
        return r.data;
      },
      perform: async (z, bundle) => {
        const raw = bundle.rawRequest || {};
        const headers = raw.headers || {};
        const pick = (n) => headers[n] || headers[`Http-${n.replace(/(^|-)\w/g, (s) => s.toUpperCase())}`] || "";
        const body = typeof raw.content === "string" ? raw.content : JSON.stringify(bundle.cleanedRequest);
        verify(secretOf(bundle.subscribeData.secret), pick("webhook-id"), pick("webhook-timestamp"),
          pick("webhook-signature"), body, Math.floor(Date.now() / 1000));
        const message = JSON.parse(body);
        if (message.spec !== SPEC) throw new Error("another binding");
        return [{ ...message, id: pick("webhook-id") || message.id }];
      },
      performList: async () => [
        { spec: SPEC, kind: "notice", id: "msg-sample", space: `${genre}:sample`, fingerprint: "0000" },
      ],
      sample: { spec: SPEC, kind: "notice", id: "msg-sample", space: `${genre}:sample`, fingerprint: "0000" },
    },
  };
}

const statementsTrigger = {
  key: "statement",
  noun: "Statement",
  display: { label: "New Statement", description: "Reads what crossed to the consumer's collective (ad hoc, polled)." },
  operation: {
    perform: async (z, bundle) => {
      // A polling trigger keeps no state of its own: it attaches a pull ticket once, kept in the auth's fields by the
      // admin, or reads from the start; Zapier deduplicates on `id`.
      const attachment = bundle.authData.attachment;
      const secret = bundle.authData.secret;
      if (!attachment || !secret) return [];
      // The signed body names the half and the cursor, both always there; the ticket rides in the header alone.
      const body = JSON.stringify({ half: "ad_hoc", cursor: null });
      const r = await z.request({
        method: "POST",
        url: join(bundle.authData.base, "read"),
        headers: signedHeaders(attachment, secret, body),
        body,
      });
      const page = JSON.parse(r.data.page);
      return page.messages;
    },
    sample: { spec: SPEC, kind: "statement", id: "msg-sample", session_id: "s", author: "a", content: "verdict.sure", space: "board.effect:sample:i" },
  },
};

function bringIn(key, label, fields, build, urlOf = (bundle) => join(bundle.authData.base, key)) {
  return {
    key,
    noun: label,
    display: {
      label,
      description: key === "observe"
        ? `${label} — generated: what a tool did, as codes, for the person it acted for.`
        : `${label} — dictated: a tool relays a person's words, never signs for them.`,
    },
    operation: {
      inputFields: [
        { key: "attachment", label: "Attachment", required: true, helpText: "`<consumer>/<ticket>`" },
        { key: "secret", label: "Secret", required: true, helpText: "`whsec_…`, said once at attachment" },
        ...fields,
      ],
      perform: async (z, bundle) => {
        const body = build(bundle.inputData);
        const r = await z.request({
          method: "POST",
          url: urlOf(bundle),
          headers: signedHeaders(bundle.inputData.attachment, bundle.inputData.secret, body),
          body,
        });
        return r.data;
      },
    },
  };
}

const reply = bringIn(
  "reply",
  "Reply to a Solicitation",
  [
    { key: "id", label: "Your own id", required: true },
    { key: "solicitation", label: "Solicitation", required: true },
    { key: "answer", label: "Answer token", required: true },
    { key: "outcome", label: "Outcome", required: true, choices: ["accept", "decline", "cancel"] },
    { key: "expected", label: "Value (accept only)" },
    { key: "codes", label: "Codes", dict: true, helpText: "Only the keys the solicitation names, each within its bound (A214)" },
  ],
  replyBody,
);

const askAction = bringIn(
  "ask",
  "Raise a Hand",
  [
    { key: "id", label: "Your own id", required: true },
    { key: "space", label: "Space", required: true },
    { key: "codes", label: "Codes", dict: true, required: true, helpText: "Whose hand: the person's token or handle (A205)" },
  ],
  askBody,
);

/** An observation, codes in ascending key order, as the crate writes it. */
function observationBody(d) {
  const codes = Object.keys(keysHeld(d.codes || {}))
    .sort()
    .map((k) => `${JSON.stringify(k)}:${JSON.stringify(String(d.codes[k]))}`)
    .join(",");
  return (
    `{"spec":"${SPEC}","kind":"observation","id":${JSON.stringify(d.id)},"space":${JSON.stringify(d.space)},` +
    `"codes":{${codes}},"provenance":"generated"}`
  );
}

/** Where an observation goes (A204): the path the attachment named, resolved against the base. */
function observationUrl(base, path) {
  if (!path) throw new Error("NO_OBSERVATION_DOOR");
  return new URL(path, `${String(base).replace(/\/+$/, "")}/`).href;
}

const observeAction = bringIn(
  "observe",
  "Report an Observation",
  [
    { key: "observe", label: "Observation path", required: true, helpText: "As the consumer said at attachment (`observe`)" },
    { key: "id", label: "Your own id", required: true },
    { key: "space", label: "Space", required: true },
    { key: "codes", label: "Codes", dict: true, required: true, helpText: "Codes only, of the consumer's profile" },
  ],
  observationBody,
  (bundle) => observationUrl(bundle.authData.base, bundle.inputData.observe),
);

module.exports = {
  version: require("./package.json").version,
  platformVersion: require("zapier-platform-core").version,
  authentication,
  triggers: {
    solicitation: hookTrigger("solicitation", "Solicitation", "New Solicitation", "board.solicitation", "ab_ante"),
    membership: hookTrigger("membership", "Membership", "Membership Change", "board.membership", "ab_ante"),
    statement: statementsTrigger,
  },
  creates: { reply, ask: askAction, observe: observeAction },
  // Exposed for the trials only.
  _binding: { sign, verify, secretOf, replyBody, askBody, observationBody, observationUrl },
};
