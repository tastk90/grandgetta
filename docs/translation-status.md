# Translation status

Honest state of the documentation in English (EN), Persian (FA), and
Russian (RU). Incomplete is labelled incomplete; nothing here pretends
a missing or stale translation is current. Public stable is v1.0.7;
v1.0.8 is experimental and NO-GO.

## How to read this

- Line counts are a divergence signal, not proof of equivalence. Two
  files with similar length can still disagree, and a shorter file is
  not automatically wrong — it is flagged for content review, not
  convicted.
- "Both present" means a file exists in each language. It does **not**
  certify that the two say the same thing; only a bilingual review
  does that, and most pairs have not had one against the current
  candidate.
- Languages stay in separate files, never mixed (see
  [BRAND.md](BRAND.md)). The one deliberate exception is a short
  outdated-translation notice pointing at the current source.

## Summary

- `docs/en/`: 26 files. `docs/fa/`: 36 files.
  24 topics exist in both, 2 EN-only,
  12 FA-only.
- Russian: one file only, `README.ru_RU.md`, and it is **outdated**
  (see below). There is no `docs/ru/` tree.
- New in this round, EN-only for now and honestly labelled as such:
  `docs/en/validation-handbook.md`, plus the planning/launch
  documents `docs/translation-status.md` (this file),
  `docs/website-docs-plan.md`, and `docs/launch-kit.md`, which are
  maintainer-facing and not yet translated.

## Per-document table (`docs/en` vs `docs/fa`)

| Document | EN lines | FA lines | RU | Status |
|---|---:|---:|---|---|
| `docs/en/agent-guide.md` / `docs/fa/agent-guide.md` | 15 | 15 | — | Both present |
| `docs/en/agent-install.md` / `docs/fa/agent-install.md` | 334 | 161 | — | **Both present, size diverges — needs content review** |
| `docs/en/agent-modifier.md` | 127 | — missing | — | **EN only; FA translation missing** |
| `docs/fa/agent-prompts.md` | — missing | 56 | — | **FA only; no EN counterpart** |
| `docs/fa/beginner-full.md` | — missing | 98 | — | **FA only; no EN counterpart** |
| `docs/en/benchmark.md` / `docs/fa/benchmark.md` | 115 | 117 | — | Both present |
| `docs/fa/carriers-full.md` | — missing | 94 | — | **FA only; no EN counterpart** |
| `docs/en/community-issues.md` / `docs/fa/community-issues.md` | 212 | 207 | — | Both present |
| `docs/en/configs-15.md` / `docs/fa/configs-15.md` | 93 | 91 | — | Both present |
| `docs/fa/configuration.md` | — missing | 160 | — | **FA only; no EN counterpart** |
| `docs/fa/dns-proxy-checker.md` | — missing | 84 | — | **FA only; no EN counterpart** |
| `docs/fa/faq.md` | — missing | 19 | — | **FA only; no EN counterpart** |
| `docs/fa/free-domains.md` | — missing | 46 | — | **FA only; no EN counterpart** |
| `docs/fa/free-servers-full.md` | — missing | 121 | — | **FA only; no EN counterpart** |
| `docs/en/free-servers.md` / `docs/fa/free-servers.md` | 46 | 43 | — | Both present |
| `docs/en/install.md` / `docs/fa/install.md` | 65 | 66 | — | Both present |
| `docs/en/ip-shield.md` / `docs/fa/ip-shield.md` | 13 | 12 | — | Both present |
| `docs/en/ipv4-tunnel.md` / `docs/fa/ipv4-tunnel.md` | 76 | 74 | — | Both present |
| `docs/en/ipv6-tunnel.md` / `docs/fa/ipv6-tunnel.md` | 83 | 80 | — | Both present |
| `docs/fa/methods-matrix.md` | — missing | 76 | — | **FA only; no EN counterpart** |
| `docs/en/multilayer.md` / `docs/fa/multilayer.md` | 12 | 11 | — | Both present |
| `docs/en/panel.md` / `docs/fa/panel.md` | 49 | 46 | — | Both present |
| `docs/fa/privacy-full.md` | — missing | 77 | — | **FA only; no EN counterpart** |
| `docs/en/privacy.md` / `docs/fa/privacy.md` | 13 | 13 | — | Both present |
| `docs/en/pro.md` / `docs/fa/pro.md` | 12 | 12 | — | Both present |
| `docs/en/profiles.md` / `docs/fa/profiles.md` | 41 | 15 | — | **Both present, size diverges — needs content review** |
| `docs/fa/protocols-hardest.md` | — missing | 60 | — | **FA only; no EN counterpart** |
| `docs/en/protocols.md` / `docs/fa/protocols.md` | 20 | 19 | — | Both present |
| `docs/fa/risks.md` | — missing | 37 | — | **FA only; no EN counterpart** |
| `docs/en/rust-vs-go.md` / `docs/fa/rust-vs-go.md` | 47 | 39 | — | Both present |
| `docs/en/shared-hosting.md` / `docs/fa/shared-hosting.md` | 28 | 28 | — | Both present |
| `docs/en/simple.md` / `docs/fa/simple.md` | 13 | 13 | — | Both present |
| `docs/en/test-matrix.md` / `docs/fa/test-matrix.md` | 60 | 61 | — | Both present |
| `docs/en/toggles.md` / `docs/fa/toggles.md` | 14 | 11 | — | Both present |
| `docs/en/tor.md` / `docs/fa/tor.md` | 29 | 26 | — | Both present |
| `docs/en/troubleshooting.md` / `docs/fa/troubleshooting.md` | 13 | 13 | — | Both present |
| `docs/en/validation-handbook.md` | 196 | — missing | — | **EN only; FA translation missing** |
| `docs/en/windows.md` / `docs/fa/windows.md` | 77 | 78 | — | Both present |

## Known divergence needing review

- `agent-install.md`: EN is roughly twice the FA length — the FA file
  is very likely missing newer sections. Treat EN as source until
  reviewed.
- `profiles.md`: FA is roughly a third of the EN length — likely a
  summary rather than a translation. Treat EN as source.
- `agent-modifier.md`: EN only; no FA translation exists.
- The 12 FA-only files (`agent-prompts`, `beginner-full`,
  `carriers-full`, `configuration`, `dns-proxy-checker`, `faq`,
  `free-domains`, `free-servers-full`, `methods-matrix`,
  `privacy-full`, `protocols-hardest`, `risks`) are real Persian
  documentation with no English counterpart. English readers do not
  have access to that content; that gap is stated, not hidden. Some
  FA-only files are the fuller version of a shorter EN/FA pair
  (e.g. `privacy-full.md` vs `privacy.md`), so "FA only" does not
  mean "less important".

## Root and top-level documents

| Document | EN | FA | RU | Status |
|---|---|---|---|---|
| README | `README.md`, `README.en.md` | `README.fa_IR.md` | `README.ru_RU.md` | RU outdated (below); EN/FA current for v1.0.7 stable |
| Brand | `docs/BRAND.md` | `docs/BRAND.fa.md` | — (short section inside RU README only) | EN/FA updated together; RU brand section is a summary, not a translation of the current brand doc |
| Docs index | `docs/README.md` | `docs/README.fa.md` | — | No RU index |
| Benchmark | `docs/en/benchmark.md` | `docs/fa/benchmark.md` | — | Updated together; both point to the EN validation handbook |
| Validation handbook | `docs/en/validation-handbook.md` | — missing | — | **EN only; FA translation is a wanted contribution.** FA benchmark links to the EN handbook and says so. |

## Russian: exactly what is outdated

`README.ru_RU.md` now carries an outdated-translation notice at the
top. It was not rewritten — a stale translation with an honest banner
is better than a machine-rewritten one nobody reviewed. Known stale
parts, identified by review against the current EN README/brand:

- Title and body say **v1.0.6** / "current version v1.0.6"; public
  stable is **v1.0.7**, and v1.0.8 is experimental NO-GO (unmentioned).
- Rust-core measurements are from **v1.0.1** (406 KB binary, ~2.2 MB
  RAM, ~10,200 req/s). Current measured figures are in the
  [validation handbook](en/validation-handbook.md) and differ; the
  old numbers must not be quoted as current.
- It asks readers to star the project prominently. Current project
  voice attracts developers with engineering problems and open
  issues, not star requests (see [BRAND.md](BRAND.md)).
- Feature/protocol/security descriptions predate the v1.0.7/v1.0.8
  audit rounds (fail-closed fixes, Go-core experimental labelling,
  honest health states, GG-04/GG-59/GG-71 open findings) and have not
  been re-verified line by line; treat them as historical.
- The brand section is a short summary; it does not include the
  current slogans' precise meanings, the seven principles as now
  written, or the AI-assisted-development disclosure.

## Priorities for translators

1. FA translation of `docs/en/validation-handbook.md` (evidence record;
   Persian readers currently get the summary via FA benchmark only).
2. FA catch-up for `agent-install.md` and `profiles.md`; FA
   translation of `agent-modifier.md`.
3. EN counterparts (or explicit "FA-only by design" decisions) for
   the 12 FA-only files, starting with `faq.md` and `risks.md`.
4. RU README refresh to v1.0.7 by a Russian-speaking reviewer; until
   then the banner stays.

When you update a translation, update this file in the same change:
status, and the version/commit the translation was checked against.
