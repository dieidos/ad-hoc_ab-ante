// Outside any barrier by construction (A198): the demonstration's page connects to nothing but itself. Guarded, not
// only said — its security policy is read here, and so is every script it loads.

const { test } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");

const html = fs.readFileSync(path.join(__dirname, "index.html"), "utf8");
const app = fs.readFileSync(path.join(__dirname, "app.js"), "utf8");

test("the page's policy allows no connection outside itself", () => {
  const policy = /http-equiv="Content-Security-Policy" content="([^"]+)"/.exec(html);
  assert.ok(policy, "a Content-Security-Policy");
  const directives = Object.fromEntries(policy[1].split(";").map((d) => d.trim().split(/\s+/)).map(([k, ...v]) => [k, v]));
  assert.deepEqual(directives["connect-src"], ["'self'"]);
  assert.deepEqual(directives["default-src"], ["'self'"]);
  for (const sources of Object.values(directives)) {
    assert.ok(sources.every((s) => !/^https?:/.test(s)), "no origin of any server");
  }
});

test("the page calls no server", () => {
  for (const text of [html, app]) {
    assert.ok(!/\bfetch\(|XMLHttpRequest|WebSocket|EventSource|sendBeacon/.test(text), "no network call");
    assert.ok(!/https?:\/\//.test(text.replace(/<!--[\s\S]*?-->/g, "")), "no absolute address");
  }
});
