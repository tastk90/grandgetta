"use strict";
/* Module B validator tests — node:test, stdlib only.
   Run: node --test experiments/modules/theme-import/tests/validator.test.js */
const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { validateTheme, contrastRatio, MAX_BYTES } = require("../validator.js");

const examplePath = path.join(__dirname, "..", "examples", "ai-generated-theme.json");
const exampleRaw = fs.readFileSync(examplePath, "utf8");
const fresh = () => JSON.parse(exampleRaw);
const codes = (r) => r.errors.map((e) => e.code);

test("positive: example AI-generated theme validates (string and object)", () => {
  assert.equal(validateTheme(exampleRaw).ok, true);
  assert.equal(validateTheme(fresh()).ok, true);
});

test("positive: all five Module A token sets validate", () => {
  for (const name of ["liquid", "terminal", "studio", "midnight", "editorial"]) {
    const raw = fs.readFileSync(path.join(__dirname, "..", "..", "themes", "tokens", `${name}.json`), "utf8");
    const r = validateTheme(raw);
    assert.equal(r.ok, true, `${name}: ${JSON.stringify(r.errors)}`);
  }
});

test("contrastRatio sanity: black/white is 21, same color is 1", () => {
  assert.ok(Math.abs(contrastRatio("#000000", "#ffffff") - 21) < 0.01);
  assert.ok(Math.abs(contrastRatio("#123456", "#123456") - 1) < 0.001);
});

const adversarial = [
  ["script tag in description", (d) => { d.meta.description = "<script>alert(1)</script>"; }, "dangerous-string"],
  ["img onerror handler", (d) => { d.meta.author = "<img src=x onerror=alert(1)>"; }, "dangerous-string"],
  ["event handler text", (d) => { d.meta.displayName = "x onclick=alert(1)"; }, "dangerous-string"],
  ["url() in color", (d) => { d.variants.light.colors.bg = "url(https://evil.example/x)"; }, "dangerous-string"],
  ["expression() in color", (d) => { d.variants.dark.colors.text = "expression(alert(1))"; }, "dangerous-string"],
  ["javascript: URI", (d) => { d.meta.description = "javascript:alert(1)"; }, "dangerous-string"],
  ["@import in text", (d) => { d.meta.description = "@import evil"; }, "dangerous-string"],
  ["entity-encoded markup", (d) => { d.meta.description = "&#x3c;script&#x3e;"; }, "dangerous-string"],
  ["unknown top-level key", (d) => { d.customCss = "body{display:none}"; }, "unknown-key"],
  ["unknown nested key", (d) => { d.variants.light.colors.glow = "#ffffff"; }, "unknown-key"],
  ["unknown variant", (d) => { d.variants.sepia = d.variants.light; }, "unknown-key"],
  ["missing dark variant", (d) => { delete d.variants.dark; }, "missing-key"],
  ["raw CSS shadow string", (d) => { d.variants.light.shadows.sm = "0 2px 8px red"; }, "not-object"],
  ["raw font stack", (d) => { d.variants.light.typography.fontFamily = "Arial; } body{display:none"; }, "bad-enum"],
  ["named color", (d) => { d.variants.light.colors.accent = "red"; }, "bad-color"],
  ["short hex color", (d) => { d.variants.light.colors.accent = "#fff"; }, "bad-color"],
  ["rgb() color", (d) => { d.variants.light.colors.accent = "rgb(1,2,3)"; }, "bad-color"],
  ["radius out of range", (d) => { d.variants.light.radius.lg = 999; }, "out-of-range"],
  ["radius order violated", (d) => { d.variants.light.radius.sm = 30; d.variants.light.radius.md = 4; }, "out-of-range"],
  ["font size out of range", (d) => { d.variants.light.typography.fontSizeBasePx = 200; }, "out-of-range"],
  ["duration out of range", (d) => { d.variants.light.animation.durationMs = 60000; }, "out-of-range"],
  ["shadow alpha out of range", (d) => { d.variants.light.shadows.md.alpha = 1; }, "out-of-range"],
  ["weight not multiple of 100", (d) => { d.variants.light.typography.bodyWeight = 450; }, "out-of-range"],
  ["number as string", (d) => { d.variants.light.spacing.unitPx = "4"; }, "out-of-range"],
  ["array value", (d) => { d.meta.author = ["a", "b"]; }, "array-not-allowed"],
  ["low contrast text", (d) => { d.variants.light.colors.text = d.variants.light.colors.bg; }, "low-contrast"],
  ["bad density enum", (d) => { d.variants.light.density = "huge"; }, "bad-enum"],
  ["bad name slug", (d) => { d.meta.name = "Evil Theme!"; }, "bad-name"],
  ["wrong schemaVersion", (d) => { d.schemaVersion = 2; }, "bad-version"],
  ["control character", (d) => { d.meta.displayName = "a\u0007b"; }, "control-char"],
];

for (const [label, mutate, code] of adversarial) {
  test(`adversarial rejected: ${label}`, () => {
    const doc = fresh();
    mutate(doc);
    const r = validateTheme(JSON.stringify(doc));
    assert.equal(r.ok, false, label);
    assert.ok(codes(r).includes(code), `${label}: expected ${code}, got ${codes(r).join(",")}`);
  });
}

test("adversarial rejected: __proto__ key (prototype pollution)", () => {
  const raw = exampleRaw.replace('"schemaVersion": 1',
    '"schemaVersion": 1, "__proto__": {"polluted": true}');
  const r = validateTheme(raw);
  assert.equal(r.ok, false);
  assert.ok(codes(r).includes("forbidden-key"));
  assert.equal({}.polluted, undefined);
});

test("adversarial rejected: oversized input", () => {
  const doc = fresh();
  doc.meta.description = "a".repeat(MAX_BYTES);
  const r = validateTheme(JSON.stringify(doc));
  assert.equal(r.ok, false);
  assert.ok(codes(r).includes("oversized"));
});

test("adversarial rejected: non-JSON, HTML document, null, bare string", () => {
  for (const input of ["<html><script>alert(1)</script></html>", "not json", "null", '"theme"', "42"]) {
    assert.equal(validateTheme(input).ok, false, input);
  }
  assert.equal(validateTheme(null).ok, false);
  assert.equal(validateTheme(undefined).ok, false);
});

test("validator never mutates or trusts caller object identity", () => {
  const doc = fresh();
  const r = validateTheme(doc);
  assert.equal(r.ok, true);
  assert.notEqual(r.theme, doc);
});
