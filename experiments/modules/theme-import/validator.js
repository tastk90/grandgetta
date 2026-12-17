/*
 * Grandgetta theme-import validator (Module B prototype).
 *
 * A theme is DATA, never code. This validator accepts only a strict JSON
 * token document (see schema/theme.schema.json) and rejects anything that
 * could smuggle executable or styling code into a page: script markup,
 * url()/expression(), event-handler attributes, unknown keys, arrays,
 * prototype-pollution keys, out-of-range numbers and oversized input.
 * Nothing here evaluates, parses as HTML/CSS, or executes imported content.
 *
 * Works in the browser (window.GGThemeValidator) and Node (module.exports).
 * Vanilla JS, no dependencies, no network, no workers, no polling.
 */
"use strict";

const GGThemeValidator = (() => {
  const MAX_BYTES = 32768;
  const MAX_DEPTH = 8;
  const COLOR_RE = /^#[0-9a-fA-F]{6}$/;
  const NAME_RE = /^[a-z][a-z0-9-]{1,31}$/;
  const SAFE_TEXT_RE = /^[\p{L}\p{N}][\p{L}\p{N} .,'’\-–—:;!?()]*$/u;
  const DANGEROUS_RE =
    /(<\s*\/?\s*[a-z!]|<!--|javascript\s*:|vbscript\s*:|data\s*:\s*text\/html|url\s*\(|expression\s*\(|@import|@font-face|\bon[a-z]+\s*=|&#x?[0-9a-f]+;|\\3c|%3c)/i;
  const FORBIDDEN_KEYS = new Set(["__proto__", "constructor", "prototype"]);
  const FONT_FAMILIES = ["system-sans", "system-serif", "ui-monospace", "rounded-sans"];
  const EASINGS = ["linear", "ease", "ease-in", "ease-out", "ease-in-out"];
  const DENSITIES = ["compact", "comfortable", "spacious"];
  const COLOR_KEYS = [
    "bg", "surface", "surfaceMuted", "text", "muted", "accent", "onAccent",
    "border", "success", "warning", "danger", "focus",
  ];

  // Declarative shape: every level lists its exact allowed keys.
  const SHAPE = {
    root: ["schemaVersion", "meta", "defaultVariant", "variants"],
    meta: ["name", "displayName", "description", "author"],
    variants: ["light", "dark"],
    variant: ["colors", "typography", "spacing", "radius", "shadows", "animation", "density"],
    colors: COLOR_KEYS,
    typography: ["fontFamily", "fontSizeBasePx", "lineHeight", "headingWeight", "bodyWeight", "letterSpacingEm"],
    spacing: ["unitPx"],
    radius: ["sm", "md", "lg"],
    shadows: ["sm", "md"],
    shadow: ["xPx", "yPx", "blurPx", "spreadPx", "color", "alpha"],
    animation: ["durationMs", "easing"],
  };

  function luminance(hex) {
    const channel = (i) => {
      const c = parseInt(hex.slice(i, i + 2), 16) / 255;
      return c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4);
    };
    return 0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5);
  }

  function contrastRatio(a, b) {
    const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
    return (hi + 0.05) / (lo + 0.05);
  }

  function validateTheme(input) {
    const errors = [];
    const fail = (path, code, message) => errors.push({ path, code, message });

    let doc = input;
    if (typeof input === "string") {
      if (new TextEncoder().encode(input).length > MAX_BYTES) {
        fail("$", "oversized", `input exceeds ${MAX_BYTES} bytes`);
        return { ok: false, errors };
      }
      try {
        doc = JSON.parse(input);
      } catch {
        fail("$", "invalid-json", "input is not valid JSON");
        return { ok: false, errors };
      }
    } else if (input !== null && typeof input === "object") {
      let serialized;
      try {
        serialized = JSON.stringify(input);
      } catch {
        fail("$", "invalid-json", "input is not JSON-serializable");
        return { ok: false, errors };
      }
      if (serialized === undefined || new TextEncoder().encode(serialized).length > MAX_BYTES) {
        fail("$", "oversized", `input exceeds ${MAX_BYTES} bytes`);
        return { ok: false, errors };
      }
      doc = JSON.parse(serialized); // detach from caller objects/prototypes
    }

    // Generic walk: depth, arrays, forbidden keys, dangerous strings.
    (function walk(node, path, depth) {
      if (depth > MAX_DEPTH) return fail(path, "too-deep", `nesting deeper than ${MAX_DEPTH}`);
      if (Array.isArray(node)) return fail(path, "array-not-allowed", "arrays are not part of the theme schema");
      if (node !== null && typeof node === "object") {
        for (const [key, value] of Object.entries(node)) {
          if (FORBIDDEN_KEYS.has(key)) fail(`${path}.${key}`, "forbidden-key", `key "${key}" is forbidden`);
          walk(value, `${path}.${key}`, depth + 1);
        }
      } else if (typeof node === "string") {
        if (/[\u0000-\u001f\u007f]/.test(node)) fail(path, "control-char", "control characters are not allowed");
        if (DANGEROUS_RE.test(node)) fail(path, "dangerous-string", "string contains markup/code-like content");
      } else if (typeof node === "number" && !Number.isFinite(node)) {
        fail(path, "not-finite", "numbers must be finite");
      }
    })(doc, "$", 0);
    if (errors.length) return { ok: false, errors };

    const isObj = (v) => v !== null && typeof v === "object" && !Array.isArray(v);
    function exactKeys(obj, allowed, path, required = allowed) {
      if (!isObj(obj)) {
        fail(path, "not-object", "expected an object");
        return false;
      }
      for (const key of Object.keys(obj)) {
        if (!allowed.includes(key)) fail(`${path}.${key}`, "unknown-key", `unknown key "${key}"`);
      }
      for (const key of required) {
        if (!(key in obj)) fail(`${path}.${key}`, "missing-key", `missing required key "${key}"`);
      }
      return true;
    }
    function num(value, path, min, max, integer = false) {
      if (typeof value !== "number" || !Number.isFinite(value) || value < min || value > max ||
          (integer && !Number.isInteger(value))) {
        fail(path, "out-of-range", `expected ${integer ? "integer " : ""}number in [${min}, ${max}]`);
      }
    }
    function color(value, path) {
      if (typeof value !== "string" || !COLOR_RE.test(value)) {
        fail(path, "bad-color", "expected a #RRGGBB hex color (named/rgb()/url() colors are rejected)");
      }
    }
    function text(value, path, maxLen) {
      if (typeof value !== "string" || value.length < 1 || value.length > maxLen || !SAFE_TEXT_RE.test(value)) {
        fail(path, "bad-text", `expected 1-${maxLen} chars of plain text (no markup or code)`);
      }
    }
    function oneOf(value, allowed, path) {
      if (!allowed.includes(value)) fail(path, "bad-enum", `expected one of: ${allowed.join(", ")}`);
    }

    if (!exactKeys(doc, SHAPE.root, "$")) return { ok: false, errors };
    if (doc.schemaVersion !== 1) fail("$.schemaVersion", "bad-version", "schemaVersion must be 1");
    oneOf(doc.defaultVariant, ["light", "dark"], "$.defaultVariant");

    if (exactKeys(doc.meta, SHAPE.meta, "$.meta", ["name", "displayName"])) {
      if (typeof doc.meta.name !== "string" || !NAME_RE.test(doc.meta.name)) {
        fail("$.meta.name", "bad-name", "name must match ^[a-z][a-z0-9-]{1,31}$");
      }
      text(doc.meta.displayName, "$.meta.displayName", 40);
      if ("description" in doc.meta) text(doc.meta.description, "$.meta.description", 160);
      if ("author" in doc.meta) text(doc.meta.author, "$.meta.author", 40);
    }

    if (exactKeys(doc.variants, SHAPE.variants, "$.variants")) {
      for (const variantName of SHAPE.variants) {
        const v = doc.variants[variantName];
        const p = `$.variants.${variantName}`;
        if (!exactKeys(v, SHAPE.variant, p)) continue;

        if (exactKeys(v.colors, SHAPE.colors, `${p}.colors`)) {
          for (const key of COLOR_KEYS) color(v.colors[key], `${p}.colors.${key}`);
          // Accessibility floor: imported themes must stay readable.
          const pairs = [
            ["text", "bg", 4.5], ["text", "surface", 4.5],
            ["muted", "bg", 4.5], ["muted", "surface", 4.5],
            ["onAccent", "accent", 4.5], ["accent", "bg", 4.5],
            ["success", "surface", 4.5], ["warning", "surface", 4.5], ["danger", "surface", 4.5],
            ["focus", "bg", 3], ["focus", "surface", 3],
          ];
          for (const [fg, bg, min] of pairs) {
            if (COLOR_RE.test(v.colors[fg] ?? "") && COLOR_RE.test(v.colors[bg] ?? "")) {
              const ratio = contrastRatio(v.colors[fg], v.colors[bg]);
              if (ratio < min) {
                fail(`${p}.colors.${fg}`, "low-contrast",
                  `${fg} on ${bg} contrast ${ratio.toFixed(2)}:1 is below ${min}:1`);
              }
            }
          }
        }
        if (exactKeys(v.typography, SHAPE.typography, `${p}.typography`)) {
          const t = v.typography;
          oneOf(t.fontFamily, FONT_FAMILIES, `${p}.typography.fontFamily`);
          num(t.fontSizeBasePx, `${p}.typography.fontSizeBasePx`, 13, 20);
          num(t.lineHeight, `${p}.typography.lineHeight`, 1.2, 1.9);
          for (const k of ["headingWeight", "bodyWeight"]) {
            num(t[k], `${p}.typography.${k}`, 300, 900, true);
            if (Number.isInteger(t[k]) && t[k] % 100 !== 0) {
              fail(`${p}.typography.${k}`, "out-of-range", "font weight must be a multiple of 100");
            }
          }
          num(t.letterSpacingEm, `${p}.typography.letterSpacingEm`, -0.02, 0.08);
        }
        if (exactKeys(v.spacing, SHAPE.spacing, `${p}.spacing`)) {
          num(v.spacing.unitPx, `${p}.spacing.unitPx`, 2, 12);
        }
        if (exactKeys(v.radius, SHAPE.radius, `${p}.radius`)) {
          for (const k of SHAPE.radius) num(v.radius[k], `${p}.radius.${k}`, 0, 40);
          if (!(v.radius.sm <= v.radius.md && v.radius.md <= v.radius.lg)) {
            fail(`${p}.radius`, "out-of-range", "radius must satisfy sm <= md <= lg");
          }
        }
        if (exactKeys(v.shadows, SHAPE.shadows, `${p}.shadows`)) {
          for (const k of SHAPE.shadows) {
            const s = v.shadows[k];
            const sp = `${p}.shadows.${k}`;
            // Structured shadow only: a raw CSS shadow string is rejected
            // by exactKeys (not an object) and can never reach the page.
            if (!exactKeys(s, SHAPE.shadow, sp)) continue;
            num(s.xPx, `${sp}.xPx`, -32, 32);
            num(s.yPx, `${sp}.yPx`, -32, 32);
            num(s.blurPx, `${sp}.blurPx`, 0, 64);
            num(s.spreadPx, `${sp}.spreadPx`, -16, 32);
            color(s.color, `${sp}.color`);
            num(s.alpha, `${sp}.alpha`, 0, 0.6);
          }
        }
        if (exactKeys(v.animation, SHAPE.animation, `${p}.animation`)) {
          num(v.animation.durationMs, `${p}.animation.durationMs`, 0, 600, true);
          oneOf(v.animation.easing, EASINGS, `${p}.animation.easing`);
        }
        oneOf(v.density, DENSITIES, `${p}.density`);
      }
    }

    return errors.length ? { ok: false, errors } : { ok: true, errors: [], theme: doc };
  }

  return { validateTheme, contrastRatio, MAX_BYTES, COLOR_KEYS, FONT_FAMILIES, EASINGS, DENSITIES };
})();

if (typeof module !== "undefined" && module.exports) module.exports = GGThemeValidator;
if (typeof window !== "undefined") window.GGThemeValidator = GGThemeValidator;
