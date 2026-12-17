# Website and docs structure plan

Preparation only. Nothing in this plan deploys, redesigns, or changes
the live site (`grandgetta.xmx.lat`); it defines the content and
navigation structure to build when the maintainer approves that work,
and the metadata contract that keeps the site honest against the
GitHub repository.

## Principles

1. **GitHub is the source of truth.** The website renders repository
   content; it never originates a claim. Any number on the site must
   trace to a committed evidence record (validation handbook /
   structured results data) with version, commit, scope, and status.
2. **Separate pages, not one long landing page.** A landing page
   orients; documentation lives on its own pages with stable URLs
   that issues, releases, and announcements can link to.
3. **Stable and experimental never mix.** Public stable (v1.0.7) is
   the default everywhere. Experimental material (v1.0.8, NO-GO) lives
   behind an explicit "experimental" label, visually distinct, never
   in the main install path, and never with a download presented as
   a release.
4. **Honest states render as-is.** PASS / FAIL / SKIP / BLOCKED /
   INTERRUPTED / RUNNING / NOT VERIFIED are shown with those words.
   The site must not collapse them into green checkmarks.
5. **Languages are separate trees** (`/en/`, `/fa/` with RTL, `/ru/`
   when it exists), mirroring the repo layout. A missing translation
   shows an honest notice and links to the source language — never a
   silently machine-translated page presented as reviewed.
   Current state: see [translation-status.md](translation-status.md).

## Proposed navigation

```
Home (orientation only: what it is, who it is for, stable version,
      install link, honest-limits summary, links onward)
├─ Install
│  ├─ Quick install (stable v1.0.7)
│  ├─ Weak / no-root / shared hosting
│  ├─ Free servers
│  └─ Windows (experimental — labelled)
├─ Concepts
│  ├─ Profiles and intake
│  ├─ Protocols and transports
│  ├─ Privacy model (fail-closed, DNS, multilayer/Tor, IP shield)
│  ├─ Panel and toggles
│  └─ Rust core vs Go fallback (Go = experimental, panel-only)
├─ Validation
│  ├─ Validation handbook (evidence record)
│  ├─ Benchmark (how to reproduce)
│  ├─ Test matrix
│  └─ Audit status (open findings GG-04/GG-59/GG-71, NO-GO rationale)
├─ Community
│  ├─ Contributing / good first issues
│  ├─ Community issues (open validation tasks with acceptance criteria)
│  ├─ Discussions / support routes
│  └─ Translation status and how to help
├─ Project
│  ├─ Brand and philosophy (Control the chaos…)
│  ├─ Roadmap (future labelled future; manage-other-panels goal)
│  ├─ Releases (stable) and experimental channel (separate, labelled)
│  └─ Licence (GPL-3.0-or-later) and non-affiliation notice
└─ Language switcher (EN / FA / RU-notice)
```

Each docs page maps to exactly one repository file (e.g. Validation →
handbook maps to `docs/en/validation-handbook.md`), so a correction is
made once, in git, and the site follows. Pages that exist only in FA
today (see translation status) appear in the FA tree and are listed
as missing — not faked — in the EN tree.

## Structured metadata proposal (GitHub sync)

`site/website-data.json` already exists on the experimental branch
with the right instinct: every result carries time, commit,
environment, status, and evidence, and experimental results are
labelled. Proposal: formalise it as the single sync contract, extend
it, and have the site render from it instead of hand-written HTML
claims. Until that wiring exists, site claims must be checked against
the data file and its evidence before publishing (as the file's own
policy note already says).

Proposed top-level shape:

```json
{
  "schema": 2,
  "source_of_truth": "https://github.com/tastk90/grandgetta",
  "generated_at": "<ISO-8601 UTC>",
  "public_release": {
    "version": "1.0.7",
    "channel": "stable",
    "experimental": false,
    "evidence": "<release URL>",
    "released_at": "<ISO-8601 UTC>"
  },
  "experimental": {
    "version": "1.0.8",
    "channel": "experimental",
    "verdict": "NO-GO",
    "candidate_commit": "a934f6c…",
    "open_findings": ["GG-04", "GG-59", "GG-71"],
    "note": "No tag, no GitHub Release. Not for production."
  },
  "results": [ { "…": "see per-result fields below" } ],
  "docs": [ { "…": "see per-doc fields below" } ]
}
```

Per-result fields (extending the current file, not replacing its
history — superseded results stay, with `superseded_by`):

- `id`, `title`, `status` (PASS/FAIL/SKIP/BLOCKED/INTERRUPTED/
  RUNNING/NOT_VERIFIED), `scope` (panel/engine/full-stack/repo),
  `version`, `commit`, `binary_sha256` where a binary was measured,
  `environment` (OS/arch/CPU/RAM), `workload` (users, requests,
  duration), `tested_at`, `evidence` (repo path or CI run URL),
  `detail`, `experimental` (bool), `superseded_by` (optional).

Per-doc fields, generated from the repo tree so translation status
cannot drift from reality:

- `slug`, `source_path`, `languages` (subset of en/fa/ru actually
  present), `checked_against_commit` per language,
  `status` (current / needs-review / outdated / missing).

Sync rules:

1. The data file is updated in the same commit as the evidence it
   records. A result whose raw evidence is not in the repo (local-only
   output) must say so in `evidence` — as current entries honestly
   do — and the site renders that caveat.
2. The site build fails (or renders a visible stale banner) if
   `generated_at` is older than the latest release, if
   `public_release.version` disagrees with the repo `STABLE_VERSION`
   file (currently **1.0.7** — the public stable pin; `VERSION`
   holds the experimental development version 1.0.8 and must never
   be the comparison target, or this check would fail permanently),
   or if any rendered claim lacks a `results` entry.
3. RUNNING results render with their planned end time and the words
   "no result yet". When a soak finishes, the entry is updated with
   the verified log outcome — PASS, FAIL, or INTERRUPTED — never
   silently flipped to PASS.
4. Experimental results render only inside the experimental section,
   with the NO-GO verdict attached, until a release actually ships.

## Content rules for every page

- Slogans with their precise meanings (see [BRAND.md](BRAND.md));
  no superlatives, no download counts, no star-begging.
- Every measurement shows scope. Panel numbers never pose as
  full-stack numbers; no full-stack 128 MB claim anywhere.
- Honest limits on the home page itself, not buried: no independent
  security audit yet, ARM64/Windows not verified, DNS packet capture
  blocked, clean-VM install blocked, carrier behaviour unmeasured
  from outside, AI-assisted development disclosed.
- Mascot as-is; non-affiliation notice in the footer; no emoji UI;
  Vazirmatn + correct RTL for FA.

## Migration order (when approved — not started)

1. Freeze current hand-written site content against
   `website-data.json`; fix or remove any claim without evidence.
2. Generate `docs` metadata from the repo tree; publish translation
   status page.
3. Split landing page into the navigation above, rendering docs from
   repo files; keep old URLs redirecting.
4. Wire results rendering from structured data with the sync rules
   and stale-banner check.
5. Add FA tree mirroring repo FA docs; RU only as the outdated-notice
   page until a reviewed translation exists.
