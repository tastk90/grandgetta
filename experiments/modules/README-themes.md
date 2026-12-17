# Grandgetta modular UX prototypes — Modules A + B

> **Prototypes / design-token exploration only, mock data throughout.**
> These themes do **not** replace the panel UI: Kasra's DLN Liquid Circle
> is the target panel UI verbatim once adopted; the currently shipped UI
> is the original Sanaei 3x-ui. No production code, `ui/`, or existing
> file is modified — everything here is new files under
> `experiments/modules/themes/` and `experiments/modules/theme-import/`.
> Vanilla JS/CSS only, no framework, no fetching/polling/workers.

## Module A — five themes (`themes/`)

Liquid, Terminal, Studio, Midnight, Editorial as static pages
(`themes/<name>.html`, open from `file://`) sharing one renderer
(`themes/shared/renderer.js`), one stylesheet (`themes/shared/base.css`),
one mock API (`themes/shared/mock-api.js`) and five token JSON files
(`themes/tokens/<name>.json`, the only per-theme difference; pages embed
them verbatim via `themes/tools/build_pages.py`, sync-checked by tests).
Contracts — mock API shapes mirroring `ui/panel.js` fields
(`/api/health`, `/api/system`, `/api/toggles`, `/api/configs15`,
`/api/login`), component contract, token system, accessibility, and the
shared auth/permissions model — are documented in `themes/CONTRACTS.md`.

## Module B — AI-compatible theme import (`theme-import/`)

Strict JSON schema (`theme-import/schema/theme.schema.json`) + vanilla-JS
validator (`theme-import/validator.js`) for colors/typography/spacing/
radius/shadows/animation/density with light+dark variants. Imported
themes are data, never code: script tags, `url()`, `expression()`, event
handlers, unknown keys, out-of-range values, oversized input (32 KiB
cap), prototype-pollution keys, raw CSS strings and low-contrast palettes
are all rejected — proven by adversarial tests. Includes an example
AI-generated theme and a prompt template for external AI assistants
(`theme-import/examples/`). Details: `theme-import/README.md`.

## Measurements (bytes, uncompressed)

Shared code loaded by every theme page: **28,343** total
(`base.css` 4,294 + `renderer.js` 10,231 + `mock-api.js` 2,799 +
`validator.js` 11,019). Per theme, the marginal cost after shared assets
are cached is just its page (tokens embedded):

| Theme | Tokens JSON | Page HTML | First load (page + shared) |
|---|---|---|---|
| Liquid | 2,228 | 2,744 | 31,087 |
| Terminal | 2,222 | 2,740 | 31,083 |
| Studio | 2,229 | 2,745 | 31,088 |
| Midnight | 2,242 | 2,760 | 31,103 |
| Editorial | 2,217 | 2,736 | 31,079 |

Adding a sixth theme costs ~2.2 KB of tokens (~2.7 KB as a page); zero
new logic. Reproduced by the measurements test below.

## Accessibility (computed)

WCAG contrast computed for 11 pairs × 2 variants × 5 themes; all pass.
Weakest observed ratios: text/bg 14.57:1, muted/bg 6.27:1,
onAccent/accent 6.62:1, accent/bg 6.02:1, focus/bg 6.02:1 (floors:
4.5:1 text pairs, 3:1 focus — enforced by the validator for any imported
theme too). `:focus-visible` outline always visible;
`prefers-reduced-motion` disables transitions. Full per-pair table is
printed by the contrast test and rendered live on each prototype page.

## Tests (Node stdlib only)

```sh
node --test experiments/modules/theme-import/tests/validator.test.js \
            experiments/modules/themes/tests/themes.test.js
python3 experiments/modules/themes/tools/build_pages.py  # regenerate pages
```

Result at time of writing: **41 tests, 41 pass, 0 fail** (Node v24) —
positive validation of the example + all five themes, 34 adversarial
rejection cases, embedded-token sync, no-inline-code/no-fetch/no-polling
guards, contrast report, and byte measurements.
