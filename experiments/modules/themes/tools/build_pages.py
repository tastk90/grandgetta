#!/usr/bin/env python3
"""Generate the five static prototype pages from tokens/*.json (stdlib only).

Each page embeds its token JSON verbatim in a
<script type="application/json"> block so the page works from file://
without fetch/CORS, and loads only the shared base.css, the Module B
validator, the mock API data and the one shared renderer. The embedded
copy is checked against tokens/*.json by tests/themes.test.js, so the
JSON files stay the single source of truth. Run: python3 tools/build_pages.py
"""
import json
import pathlib

HERE = pathlib.Path(__file__).resolve().parent
THEMES = HERE.parent
NAMES = ["liquid", "terminal", "studio", "midnight", "editorial"]

TEMPLATE = """<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{display} — Grandgetta theme prototype (mock data)</title>
<link rel="stylesheet" href="shared/base.css">
</head>
<body>
<div id="app">Loading prototype…</div>
<script type="application/json" data-theme-tokens>
{tokens}</script>
<script src="../theme-import/validator.js"></script>
<script src="shared/mock-api.js"></script>
<script src="shared/renderer.js"></script>
</body>
</html>
"""


def main() -> None:
    for name in NAMES:
        raw = (THEMES / "tokens" / f"{name}.json").read_text(encoding="utf-8")
        display = json.loads(raw)["meta"]["displayName"]
        page = TEMPLATE.format(display=display, tokens=raw)
        out = THEMES / f"{name}.html"
        out.write_text(page, encoding="utf-8")
        print(f"wrote {out.name} ({len(page.encode('utf-8'))} bytes)")


if __name__ == "__main__":
    main()
