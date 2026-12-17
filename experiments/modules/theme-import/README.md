# Module B — AI-compatible theme import

> Prototype. A theme is **data, never code**: strict JSON design tokens
> that are validated before use and can never execute or inject markup,
> CSS, or script into a page.

## Pieces

- `schema/theme.schema.json` — JSON Schema (draft 2020-12),
  `additionalProperties: false` at every level. Colors are `#RRGGBB`
  only; typography/spacing/radius/shadows/animation/density are bounded
  numbers and enums; both `light` and `dark` variants are required.
- `validator.js` — dependency-free vanilla-JS validator (browser +
  Node). Mirrors the schema and adds what JSON Schema cannot express:
  - input size cap: 32 KiB, nesting depth cap, no arrays anywhere;
  - dangerous-string rejection in every string: script/markup tags,
    `javascript:`/`vbscript:`/`data:text/html`, `url()`, `expression()`,
    `@import`/`@font-face`, `on*=` event handlers, entity/percent-encoded
    markup, control characters;
  - unknown keys at every level, `__proto__`/`constructor`/`prototype`
    keys (prototype pollution), missing keys, wrong `schemaVersion`;
  - out-of-range values (radius, font size/weights, spacing, shadow
    geometry/alpha, animation duration), radius ordering `sm ≤ md ≤ lg`,
    enum checks (font family, easing, density — raw font stacks and raw
    CSS shadow strings are rejected by construction);
  - WCAG contrast floors per variant (text/muted/accent/onAccent/status
    pairs ≥ 4.5:1, focus ≥ 3:1), so an imported theme stays readable.
  - Returns `{ ok, errors: [{path, code, message}], theme? }`. It never
    evaluates, parses as HTML/CSS, or executes imported content, and it
    detaches the result from caller objects.
- `examples/ai-generated-theme.json` — a valid example theme as an
  external AI assistant might emit it.
- `examples/prompt-template.md` — copy-paste prompt that makes an
  external AI emit schema-valid JSON only.
- `tests/validator.test.js` — positive tests (example + all five Module A
  themes) and adversarial tests for every rejection class above.

## Use

```js
const { validateTheme } = require("./validator.js"); // or window.GGThemeValidator
const result = validateTheme(untrustedJsonText);
if (!result.ok) showErrors(result.errors); // never apply
else applyTokens(result.theme);            // tokens -> CSS variables only
```

The Module A renderer (`../themes/shared/renderer.js`) is the reference
consumer: validate first, then map validated tokens to CSS custom
properties, inserting all text with `textContent`.

## Tests

```sh
node --test experiments/modules/theme-import/tests/validator.test.js
```
Node stdlib only (`node:test`); no packages, no network.
