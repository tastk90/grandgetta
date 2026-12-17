# Architecture changelog draft — possible 1.1.0-alpha.1

> **DRAFT — NOT RELEASED.** This document describes a *possible*
> `1.1.0-alpha.1` for discussion. No such version has been published,
> tagged, or approved. Public stable remains **v1.0.7**; **v1.0.8 is
> experimental, unreleased, and NO-GO** (CI green on the frozen
> candidate `a934f6c`, 11 checks successful with `attest-rc` skipped
> by design; GG-48..GG-70, GG-02, GG-05 fixed; **GG-59, GG-71, and
> GG-04 remain open/mitigated**; two 24-hour soaks running, neither
> passed). Nothing here is a release announcement, and no date is
> promised. Persian summary:
> [docs/fa/alpha-1.1.0-architecture-changelog.md](../fa/alpha-1.1.0-architecture-changelog.md).
> Integration rules: [alpha-integration-plan.md](alpha-integration-plan.md).

## Why an alpha line is being discussed at all

The 1.0.x line is a stabilization line: it must stay small, verified,
and boring. Several architecture questions do not fit inside it
without rushing — storage abstraction, the GG-59 env-as-state
removal, Go-core scope (GG-71/GG-04), and signed releases. An
explicitly experimental alpha line would let those be explored in the
open, with artifacts people can test, **without** letting any of it
leak into stable installs by accident. If the maintainer does not
approve the alpha line, this document is simply discarded; stable
development is unaffected either way.

## What would change (proposed, not implemented)

These are proposals for the alpha line, in rough priority order. None
is implemented in the shipped core today unless explicitly stated.

1. **Storage abstraction, JSON still the default.** Introduce a
   storage interface behind the existing JSON file state
   (`users.json` with hashed tokens, quotas, expiry, folded counters;
   atomic temp-file + rename writes under locks; 0600 settings).
   **JSON remains the default and the production backend.** This is
   the direct consequence of the isolated SQLite research experiment,
   whose recommendation was **A: keep JSON as the main backend**, keep
   the abstraction ready, and revisit SQLite only as an opt-in if
   real deployments pass roughly 1,000 users or accounting write
   rates make the O(N) full-file rewrite cost real in practice.
2. **SQLite: opt-in proposal only — NOT integrated.** SQLite is not
   in the shipped core, not behind a flag, and not assumed superior.
   The research numbers (shared x86_64 VM, synthetic data, medians of
   3): at 10,000 users SQLite-WAL counter updates ~187× faster than
   JSON (29 µs vs 5,411 µs p50) and 10-client concurrent throughput
   ~144× (20,363 vs 141 updates/s); below ~100 users the update
   difference was negligible and in-memory JSON lookup stayed faster
   up to ~5,000 users; bundled SQLite grew the experimental binary by
   ~1.09 MB (+247%), roughly doubling a ~1.21 MB panel binary;
   system-library SQLite was not recommended because rootless and
   shared-hosting installs cannot assume `libsqlite3` exists.
   ARM64/musl/Windows were NOT VERIFIED. Any future opt-in would need
   explicit architecture approval, migration tooling, and a tested
   export-back-to-JSON rollback *before* it could ship even in alpha
   (see the integration plan). Background:
   [sqlite-adr.md](sqlite-adr.md), community draft 15 in
   [community-issues.md](community-issues.md).
3. **GG-59 staged removal (design first).** Inventory every place the
   Rust core reads process environment as state (vs legitimate
   one-time startup configuration), propose a typed config/state
   replacement, and land small behavior-preserving steps behind
   tests. GG-59 stays open until the inventory is empty; alpha is
   where the larger steps could be tried without destabilizing 1.0.x.
4. **Go-core scope decision (GG-71 / GG-04).** Either implement user
   management and traffic accounting in Go with proven parity, or
   permanently narrow and document its scope. Current truth, for the
   record: the Go core is experimental and panel-only; users/me,
   accounting, `/api/configs15`, and `/api/carrier` return explicit
   501, and `/api/configs` is a static stub note, not config
   management. Half-parity that looks complete is not acceptable in
   any line, alpha included.
5. **Transaction journal design for multi-file state changes.**
   Individual writes are atomic; a crash between files can still
   half-apply an operation. The journal design (community draft 10)
   interacts with the storage abstraction and must not assume the
   SQLite outcome.
6. **Signed releases design.** Minisign vs cosign, key custody for a
   single-maintainer project, and fail-closed installer/updater
   behavior — including how signing composes with existing
   `SHA256SUMS.txt`, GitHub provenance attestations, the explicit
   `GAK_ALLOW_UNVERIFIED=1` escape, and attestation checks that only
   warn when `gh` is absent/unauthenticated.

## What remains experimental / unsuitable for production

- **The alpha line itself is unsuitable for production.** Anyone
  running an alpha build is testing, on a machine they can afford to
  lose, with backups they have verified. Alpha builds may change
  on-disk formats, drop features, or be withdrawn without a migration
  path.
- **Stable installers and updaters must never select an alpha.**
  No stable install, update check, or "latest" resolution may resolve
  to an alpha artifact, tag, or branch. Alpha artifacts, if ever
  published, must be named and versioned so they cannot be mistaken
  for stable (explicit `-alpha.N` suffix), and opting in must require
  an explicit, documented action by the operator — never a default,
  never a silent fallback (the GG-04 lesson applies to versions too).
- The Go core remains experimental and panel-only until GG-71/GG-04
  close with parity evidence.
- SQLite remains a proposal. There is no supported way to run
  Grandgetta on SQLite today, in any line.
- Panel UI: the UI currently shipped is the original Sanaei 3x-ui UI,
  unchanged, until the final Grandgetta UI is designed; DLN Liquid
  Circle is the target design. An alpha must not claim otherwise.
  Grandgetta is not affiliated with or endorsed by Sanaei/3x-ui,
  Marzban, Hiddify, or any other panel project.
- Memory claims stay scoped: CI memory-cap checks are CLI-only
  (`version`/`toggles --json` under 128/256/512 MB caps, not
  `serve`); no full-stack (panel + engine + Tor) 128 MB claim exists
  until measured as such.

## Migration, backup, and rollback pointers

- Before testing any alpha build: take a backup with the stable
  version's own backup tooling and verify it restores on a disposable
  machine. An untested backup is not a backup.
- Alpha state must be separable from stable state: test in a
  disposable VM/container or a separate data directory, never by
  pointing an alpha binary at a production data directory.
- Rollback from alpha means returning to the last stable binary and
  the pre-alpha backup. If an alpha changed on-disk state, assume the
  stable binary cannot read it unless the alpha's notes explicitly
  prove otherwise with a tested downgrade path.
- Any future storage migration (e.g. a hypothetical JSON→SQLite
  opt-in) must ship with: source left untouched, full validation
  before writing, dry-run, idempotency, record-by-record destination
  verification, and a tested export-back-to-JSON path. The research
  experiment demonstrated these properties in isolation; that does not
  make them shipped features.
- Upgrade/rollback evidence standards are the same as community
  draft 2: before/after state checks (redacted), exact versions and
  SHA256 of both binaries, no production server used as the test bed.

## Known limitations carried into any alpha

- **GG-04** (open/mitigated): cross-core access-control parity is not
  yet demonstrated by a two-core test harness; the Go core is
  opt-in-only in the installer (`GAK_ALLOW_GO_CORE=1`) and labelled
  experimental/panel-only.
- **GG-59** (open): env-as-state in the Rust core; mitigations reduce
  risk, root cause not yet removed.
- **GG-71** (open/mitigated): Go user management/accounting absent
  (explicit 501; `/api/configs` stub only).
- v1.0.8 itself is still NO-GO with two soaks running and neither
  passed; an alpha line does not bypass that gate or inherit a pass.
- ARM64 hardware and Windows remain NOT VERIFIED; DNS packet capture
  and clean-VM install remain blocked/unverified in the maintainer's
  environment; no independent security audit has happened.
- Development is AI-assisted; the maintainer reviews, decides, and
  answers for the result. That applies to alpha work exactly as to
  stable.

## How developers can contribute

- Start with the prioritized first batch in
  [community-issues.md](community-issues.md) (FA/EN parity, Russian
  translation, ARM64 verification, clean-VM install testing, SQLite
  benchmark/architecture discussion, signed-release design, GG-59
  architecture proposal), respecting the duplication notes there —
  several already exist as GitHub issues.
- Architecture proposals (GG-59, storage, signing, transaction
  journal) are design-first: open the discussion, get maintainer
  review, then code in small steps behind tests. Measured numbers
  only, machine and commit named; unrun tests reported as not run.
- Alpha-targeted code, if the line is approved, goes to the separate
  experimental branch described in
  [alpha-integration-plan.md](alpha-integration-plan.md) — never
  directly to the stable line, and never merged, tagged, or published
  without explicit final approval.
- Security vulnerabilities go through
  [SECURITY.md](../../SECURITY.md), never a public issue — alpha or
  otherwise. No secrets, real server IPs, or live subscription links
  in any report.
