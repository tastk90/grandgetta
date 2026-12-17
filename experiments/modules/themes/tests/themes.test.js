"use strict";
/* Module A prototype tests — node:test, stdlib only.
   Run: node --test experiments/modules/themes/tests/themes.test.js
   Prints the computed contrast report and byte measurements. */
const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { validateTheme, contrastRatio } = require("../../theme-import/validator.js");

const THEMES = path.join(__dirname, "..");
const NAMES = ["liquid", "terminal", "studio", "midnight", "editorial"];
const read = (...p) => fs.readFileSync(path.join(THEMES, ...p), "utf8");
const bytes = (...p) => fs.statSync(path.join(THEMES, ...p)).size;

test("each page embeds exactly its token JSON and only shared assets", () => {
  for (const name of NAMES) {
    const html = read(`${name}.html`);
    const match = html.match(/<script type="application\/json" data-theme-tokens>\n([\s\S]*?)<\/script>/);
    assert.ok(match, `${name}: embedded tokens present`);
    assert.deepEqual(JSON.parse(match[1]), JSON.parse(read("tokens", `${name}.json`)),
      `${name}: embedded tokens == tokens/${name}.json`);
    for (const src of ["shared/base.css", "../theme-import/validator.js", "shared/mock-api.js", "shared/renderer.js"]) {
      assert.ok(html.includes(src), `${name}: loads ${src}`);
    }
    const scripts = [...html.matchAll(/<script([^>]*)>/g)].map((m) => m[1]);
    assert.equal(scripts.length, 4, `${name}: 1 JSON block + 3 shared scripts, no inline code`);
    assert.ok(scripts.every((a) => a.includes("application/json") || a.includes("src=")),
      `${name}: no inline executable script`);
    assert.ok(html.includes("mock data"), `${name}: labelled prototype/mock`);
  }
});

test("shared code: no innerHTML/eval/fetch/timers/workers, reduced-motion + focus in CSS", () => {
  const renderer = read("shared", "renderer.js");
  const mock = read("shared", "mock-api.js");
  const css = read("shared", "base.css");
  for (const [label, src] of [["renderer", renderer], ["mock-api", mock]]) {
    for (const banned of ["innerHTML", "eval(", "fetch(", "setInterval", "setTimeout", "Worker("]) {
      assert.ok(!src.includes(banned), `${label} must not contain ${banned}`);
    }
  }
  assert.ok(css.includes("prefers-reduced-motion"), "reduced-motion honored");
  assert.ok(css.includes(":focus-visible"), "visible focus state");
  assert.ok(!/url\s*\(/.test(css), "no external assets in CSS");
});

test("contrast report: every theme/variant pair meets its minimum", (t) => {
  const pairs = [
    ["text", "bg", 4.5], ["text", "surface", 4.5], ["muted", "bg", 4.5],
    ["muted", "surface", 4.5], ["onAccent", "accent", 4.5], ["accent", "bg", 4.5],
    ["success", "surface", 4.5], ["warning", "surface", 4.5], ["danger", "surface", 4.5],
    ["focus", "bg", 3], ["focus", "surface", 3],
  ];
  for (const name of NAMES) {
    const theme = JSON.parse(read("tokens", `${name}.json`));
    assert.equal(validateTheme(theme).ok, true, name);
    for (const variantName of ["light", "dark"]) {
      const c = theme.variants[variantName].colors;
      const line = pairs.map(([fg, bg, min]) => {
        const ratio = contrastRatio(c[fg], c[bg]);
        assert.ok(ratio >= min, `${name}/${variantName} ${fg}/${bg} ${ratio.toFixed(2)} < ${min}`);
        return `${fg}/${bg}=${ratio.toFixed(2)}`;
      }).join(" ");
      t.diagnostic(`contrast ${name}/${variantName}: ${line}`);
    }
  }
});

test("measurements: shared vs per-theme bytes", (t) => {
  const shared = bytes("shared", "base.css") + bytes("shared", "renderer.js") +
    bytes("shared", "mock-api.js") +
    fs.statSync(path.join(THEMES, "..", "theme-import", "validator.js")).size;
  t.diagnostic(`shared bytes (base.css+renderer.js+mock-api.js+validator.js): ${shared}`);
  for (const name of NAMES) {
    const tokenBytes = bytes("tokens", `${name}.json`);
    const pageBytes = bytes(`${name}.html`);
    t.diagnostic(`theme ${name}: tokens=${tokenBytes} page=${pageBytes} ` +
      `first-load(page+shared)=${pageBytes + shared} marginal-after-shared=${pageBytes}`);
    assert.ok(tokenBytes < 4096, `${name} tokens stay lightweight`);
  }
});
