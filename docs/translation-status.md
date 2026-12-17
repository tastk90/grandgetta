# Translation status

Honest state of the documentation in English (EN), Persian (FA), and
Russian (RU). Incomplete is labelled incomplete; nothing here pretends
a missing or stale translation is current. Public stable is v1.0.7;
v1.0.8 is experimental, unreleased, and NO-GO (open GG-04/GG-59/GG-71,
24-hour soak still running, not passed).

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
- Counts below are for tracked files in `docs/en/` and `docs/fa/` at
  the time of this update. Untracked drafts in a working tree are not
  counted until they are committed.

## Summary

- `docs/en/`: 29 tracked files. `docs/fa/`: 39 tracked files.
  27 topics exist in both, 2 EN-only
  (`agent-modifier.md`, `validation-handbook.md`), 12 FA-only.
  This includes the `architecture-handbook.md`,
  `developer-onboarding.md`, and `sqlite-adr.md` pairs, which an
  earlier version of this page omitted.
- Russian: one file only, `README.ru_RU.md`, and it is **outdated**
  (see below). There is no `docs/ru/` tree.
- EN-only maintainer-facing documents outside `docs/en/`:
  `docs/translation-status.md` (this file), `docs/website-docs-plan.md`,
  and `docs/launch-kit.md`, not yet translated. The former
  `docs/announcements-drafts.md` has been deleted (stale drafts with
  superseded claims); do not resurrect it as a translation source.

## Per-document table (`docs/en` vs `docs/fa`)

| Document | EN lines | FA lines | RU | Status |
|---|---:|---:|---|---|
| `docs/en/agent-guide.md` / `docs/fa/agent-guide.md` | 15 | 15 | — | Both present |
| `docs/en/agent-install.md` / `docs/fa/agent-install.md` | 334 | 161 | — | **Both present, size diverges — needs content review** |
| `docs/en/agent-modifier.md` | 127 | — missing | — | **EN only; FA translation missing** |
| `docs/fa/agent-prompts.md` | — missing | 56 | — | **FA only; no EN counterpart** |
| `docs/en/architecture-handbook.md` / `docs/fa/architecture-handbook.md` | 586 | 279 | — | **Both present, size diverges — needs content review** |
| `docs/fa/beginner-full.md` | — missing | 98 | — | **FA only; no EN counterpart** |
| `docs/en/benchmark.md` / `docs/fa/benchmark.md` | 123 | 122 | — | Both present |
| `docs/fa/carriers-full.md` | — missing | 94 | — | **FA only; no EN counterpart** |
| `docs/en/community-issues.md` / `docs/fa/community-issues.md` | 509 | 397 | — | Both present |
| `docs/en/configs-15.md` / `docs/fa/configs-15.md` | 93 | 91 | — | Both present |
| `docs/fa/configuration.md` | — missing | 160 | — | **FA only; no EN counterpart** |
| `docs/en/developer-onboarding.md` / `docs/fa/developer-onboarding.md` | 264 | 254 | — | Both present |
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
| `docs/en/sqlite-adr.md` / `docs/fa/sqlite-adr.md` | 243 | 237 | — | Both present |
| `docs/en/test-matrix.md` / `docs/fa/test-matrix.md` | 60 | 61 | — | Both present |
| `docs/en/toggles.md` / `docs/fa/toggles.md` | 14 | 11 | — | Both present |
| `docs/en/tor.md` / `docs/fa/tor.md` | 29 | 26 | — | Both present |
| `docs/en/troubleshooting.md` / `docs/fa/troubleshooting.md` | 13 | 13 | — | Both present |
| `docs/en/validation-handbook.md` | 208 | — missing | — | **EN only; FA translation missing** |
| `docs/en/windows.md` / `docs/fa/windows.md` | 77 | 78 | — | Both present |

## Known divergence needing review

- `architecture-handbook.md`: the FA file is an explicitly labelled
  shorter summary of the EN handbook, not a full translation. Treat
  EN as source.
- `agent-install.md`: EN is roughly twice the FA length — the FA file
  is very likely missing newer sections. Treat EN as source until
  reviewed.
- `profiles.md`: FA is roughly a third of the EN length — likely a
  summary rather than a translation. Treat EN as source.
- `agent-modifier.md` and `validation-handbook.md`: EN only; no FA
  translation exists.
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
| README | `README.md`, `README.en.md` (mirrors; keep in sync) | `README.fa_IR.md` | `README.ru_RU.md` | EN current for v1.0.7 stable / v1.0.8 experimental NO-GO. FA partially updated (41 toggles, star requests removed, stable-v1.0.7 pinned install, current Sanaei 3x-ui panel UI vs DLN Liquid Circle target) but **not full parity** with EN: it is shorter, feature descriptions predate the latest audit rounds, and its 805 KB / ~2.4 MB figures are historical (2026-12-14, older build) — needs bilingual content review, not "current" without qualification. RU outdated (below) |
| Brand | `docs/BRAND.md` | `docs/BRAND.fa.md` | — (short section inside RU README only) | EN/FA section order and content aligned (including the `0600` secret-file rule); RU brand section is a summary, not a translation of the current brand doc |
| Docs index | `docs/README.md` | `docs/README.fa.md` | — | No RU index |
| Benchmark | `docs/en/benchmark.md` | `docs/fa/benchmark.md` | — | Updated together (CLI-only memory-cap scope); both point to the EN validation handbook |
| Validation handbook | `docs/en/validation-handbook.md` | — missing | — | **EN only; FA translation is a wanted contribution.** FA benchmark links to the EN handbook and says so. |
| Architecture handbook | `docs/en/architecture-handbook.md` | `docs/fa/architecture-handbook.md` (labelled summary) | — | Both present; FA is a summary, EN is source |
| Developer onboarding | `docs/en/developer-onboarding.md` | `docs/fa/developer-onboarding.md` | — | Both present |
| SQLite ADR | `docs/en/sqlite-adr.md` | `docs/fa/sqlite-adr.md` | — | Both present; updated together with the storage-experiment results |

## Russian: exactly what is outdated

`README.ru_RU.md` carries an outdated-translation banner at the top.
It was not machine-rewritten — a stale translation with an honest
banner is better than a rewritten one nobody reviewed. The banner,
title, current-version statement, star requests, and install pin
have been corrected (stable v1.0.7 pinned install; v1.0.8
experimental NO-GO; no star request; current panel UI is the
original Sanaei 3x-ui UI with DLN Liquid Circle as the target
design). What remains stale, identified by review against the
current EN README/brand:

- Rust-core measurements are from **v1.0.1** (406 KB binary, ~2.2 MB
  RAM, ~10,200 req/s), now labelled historical in the file. They
  must not be quoted as current; current evidence is in the
  [validation handbook](en/validation-handbook.md).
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
2. FA catch-up for `agent-install.md` and `profiles.md`, FA full
   translation of `architecture-handbook.md` (currently a summary),
   FA translation of `agent-modifier.md`, and bilingual review of
   `README.fa_IR.md` against the EN README.
3. EN counterparts (or explicit "FA-only by design" decisions) for
   the 12 FA-only files, starting with `faq.md` and `risks.md`.
4. RU README refresh to v1.0.7 by a Russian-speaking reviewer; until
   then the banner stays.

When you update a translation, update this file in the same change:
status, and the version/commit the translation was checked against.
