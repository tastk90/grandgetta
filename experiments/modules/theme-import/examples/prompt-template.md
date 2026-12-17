# Prompt template: ask an external AI assistant for a Grandgetta theme

Copy the block below into any AI assistant, replace the bracketed parts,
and save its reply as a `.json` file. Validate it before use — a theme is
data, never code, and anything outside the schema is rejected.

```text
Create a Grandgetta theme as a single JSON document. Output ONLY the JSON,
no markdown fences, no commentary, no HTML, no CSS, no JavaScript.

Mood / style: [e.g. calm forest at dawn, warm and readable]
Default variant: [light or dark]

Rules (a strict validator rejects anything else):
- Exact shape: {"schemaVersion": 1,
  "meta": {"name": "lowercase-slug", "displayName": "...",
           "description": "...", "author": "..."},
  "defaultVariant": "light" or "dark",
  "variants": {"light": VARIANT, "dark": VARIANT}}
  Both light and dark variants are required. No extra keys anywhere.
- VARIANT = {"colors": {...}, "typography": {...}, "spacing": {...},
  "radius": {...}, "shadows": {...}, "animation": {...}, "density": "..."}
- colors: exactly bg, surface, surfaceMuted, text, muted, accent,
  onAccent, border, success, warning, danger, focus — each a "#RRGGBB"
  hex value. No color names, no rgb(), no url().
- Contrast (WCAG, checked by the validator): text, muted, accent on bg
  and text, muted, success, warning, danger on surface, and onAccent on
  accent must each be at least 4.5:1; focus on bg/surface at least 3:1.
- typography: fontFamily one of "system-sans", "system-serif",
  "ui-monospace", "rounded-sans"; fontSizeBasePx 13-20; lineHeight
  1.2-1.9; headingWeight and bodyWeight 300-900 in steps of 100;
  letterSpacingEm -0.02 to 0.08.
- spacing: {"unitPx": 2-12}. density: "compact", "comfortable" or
  "spacious".
- radius: {"sm": n, "md": n, "lg": n}, each 0-40 and sm <= md <= lg.
- shadows: {"sm": SHADOW, "md": SHADOW} where SHADOW =
  {"xPx": -32..32, "yPx": -32..32, "blurPx": 0..64,
   "spreadPx": -16..32, "color": "#RRGGBB", "alpha": 0..0.6}.
  Never a raw CSS shadow string.
- animation: {"durationMs": integer 0-600, "easing": one of "linear",
  "ease", "ease-in", "ease-out", "ease-in-out"}.
- meta.name matches ^[a-z][a-z0-9-]{1,31}$; displayName up to 40 chars,
  description up to 160, author up to 40 — plain text only, no markup.
- Whole document under 32 KiB. No arrays anywhere.
```

A valid example of the expected output is `ai-generated-theme.json` next
to this file. Validate any AI output with the Module B validator
(`../validator.js`) before applying it; never paste AI output into a page
as HTML/CSS/JS.
