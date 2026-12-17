# Grandgetta Roadmap

Honest, short, and in priority order. **No dates promised, and nothing
below is a commitment.** This roadmap is provisional: it records the
maintainer's current intent so contributors can aim their work, and it
changes when evidence or capacity changes. Potential is not current
maturity — a listed item is a goal, not a claim that it exists.

Versioning follows [Semantic Versioning](https://semver.org) and
[RELEASE-POLICY.md](RELEASE-POLICY.md): PATCH for backward-compatible
fixes, MINOR for backward-compatible functionality, MAJOR for
incompatible changes. The public stable release is **v1.0.7**
(`STABLE_VERSION`). Development version **1.0.8 is experimental and
unreleased**; it becomes a release only when every release gate passes
and the maintainer explicitly approves promotion.

## Positioning

Grandgetta's differentiator is a smart, lightweight, AI-friendly
management layer for weak and no-root servers — rule-based automation
with honest limits, not an autonomous AI. The long-term goal is
managing other panels (3x-ui, Marzban, Hiddify) from one place, rather
than only competing as another panel. Fewer fully-stable protocols
beat many half-done ones. The Rust core is a means, not language
dogma: a component moves to another language when that is measurably
better for weak servers.

Philosophy: fully free forever, including commercial use. No paid
tier, no per-server fee, no user cap — ever. Voluntary, transparent
donations may be mentioned as a future option only; there are no
payment links and donating never unlocks features. Compatibility
reports, if ever added, are anonymous and only with explicit opt-in,
with no sensitive data. Community goals: more maintainers, a clear
contributor onboarding path, and review capacity before feature
growth. Governance today is a single maintainer; see
[GOVERNANCE.md](GOVERNANCE.md) and [MAINTAINERS.md](MAINTAINERS.md).

## Version plan (provisional)

### 1.0.8 — stabilization and security (in validation, NO-GO)

Hardening of what exists: fail-closed privacy, authenticated encrypted
backups, honest layered health, real-engine traffic accounting with
enforcement, installer/update safety, and the audit fixes recorded in
`AUDIT-v1.0.8.md`. **Status: experimental and unreleased, NO-GO for
release** until validation completes — including a continuous 24-hour
soak of the exact candidate binary (an interrupted soak is not a
passed soak) and the other release gates in
[RELEASE-POLICY.md](RELEASE-POLICY.md). Until promotion, every public
default points at stable 1.0.7 and 1.0.8 must not be described as
shipped.

Still open in this line, and not hidden by the release:

- **GG-59** — env-as-state in the Rust core; mitigated, root cause
  remains. Removal is a large refactor, deliberately not rushed.
- **GG-71** — Go core has no user management or traffic accounting;
  explicit 501s and honest health instead of silent half-parity.
- **GG-04** — Go core is experimental and panel-only; full parity and
  a two-core access-control test do not exist yet.

### 1.0.9 — install and recovery

Prove the paths a new operator actually walks, and make failure
recoverable:

- Clean-VM install matrix (Ubuntu/Debian, root and no-root) as recorded
  evidence, not assumption.
- Real in-place upgrade test from a populated 1.0.7 install, including
  rollback that never touches user data.
- Linux uninstall that removes what Grandgetta created and preserves
  user data by default.
- Transaction journal design (and implementation if the design holds)
  for multi-file state changes.
- Verification gaps closed or explicitly labelled: ARM64 on real
  hardware, Windows, full-stack 128 MB cgroup run, DNS packet-capture
  verification.
- Reboot/crash recovery proven on a test machine, checker handshakes
  extended where they can be real rather than claimed.

### 1.1.0 — storage and accounting proposals

Decided in the open, measured before adopted:

- The [SQLite ADR](docs/en/sqlite-adr.md) discussion: JSON status quo
  vs. rusqlite-bundled vs. system SQLite, settled by the reproducible
  benchmark in that document — including "keep JSON" if that is what
  the data says. Adopting a dependency ends the zero-dependency
  property and needs the migration/rollback work the ADR lists.
- Accounting robustness: fold behavior at larger user counts, counter
  edge cases, and enforcement evidence from real engines.
- GG-71 resolution in whichever direction the evidence supports: Go
  user-management/accounting parity, or a permanently narrowed and
  unambiguously documented Go scope.

### 1.2.0 — architecture

- Modularization of the largest Rust modules, one coherent module per
  change, behavior unchanged.
- GG-59 env-as-state removal, in tested steps.
- A standard, documented management API: resource model, scoped auth,
  versioning, error format, and approval/rollback rules for sensitive
  operations. Design document first, implementation after agreement.
- Signed releases (minisign/cosign) if the design proposal resolves key
  custody for a single-maintainer project.

### Future — community-driven, unscheduled

Larger directions that need contributors to build *and maintain* them,
not just a maintainer wish list. None has a version number promised;
numbering follows SemVer when and if they land:

- Managing other panels (3x-ui first, then Marzban/Hiddify), read-only
  first.
- Smart infrastructure assistance with admin approval and rollback
  guardrails; nothing sensitive applies without explicit approval.
- Plugin ecosystem.
- Unified multi-server management.
- History charts, admin roles, real screenshot sets, carrier
  measurements — as evidence and capacity allow.

Concrete open work behind each step lives in
[docs/en/community-issues.md](docs/en/community-issues.md) (drafts, not
yet published as GitHub issues) and its Persian counterpart.

## Website synchronization policy (permanent)

GitHub (tastk90/grandgetta) is the single source of truth. The public
site (grandgetta.xmx.lat) must be updated automatically from GitHub
evidence only: versions, documentation, changelog entries, test
results, and feature status shown on the site must each link back to
the commit, release, or CI run that proves them. The site must never
claim more than the linked evidence shows.

The structured data source for this synchronization is
`site/website-data.json`. Every result recorded there carries its test
time, commit hash, execution environment, status
(PASS/FAIL/SKIP/BLOCKED/INTERRUPTED/RUNNING/NOT VERIFIED — interrupted
and still-running checks, such as soaks, keep those exact words and
are never rendered as passes), and a link or path to the raw evidence.
The site is to render from that file instead of hand-written claims,
so a number without evidence cannot reach the page. Until that wiring
exists — as of 2026-12-16 the public site is hand-written HTML and does
not read this file — every claim on the site must be checked against
this file and its linked evidence before publishing.

Release-candidate / experimental results (RC artifacts, PR builds,
unreleased branches, soak tests still running) must never be presented
as features of a public release; in `website-data.json` they carry an
explicit `experimental: true` label and the exact commit/run they came
from, and the current public release is recorded separately. A feature
counts as shipped only when it is in a tagged public GitHub Release.
Until then it is described as in-progress or experimental, however
green its tests look. Experimental results are not published to the
public site from an unmerged branch; they reach the site only through
the normal reviewed merge of the data file.

## Website synchronization policy (permanent)

GitHub (tastk90/grandgetta) is the single source of truth. The public
site (grandgetta.xmx.lat) must be updated automatically from GitHub
evidence only: versions, documentation, changelog entries, test
results, and feature status shown on the site must each link back to
the commit, release, or CI run that proves them. The site must never
claim more than the linked evidence shows.

The structured data source for this synchronization is
`site/website-data.json`. Every result recorded there carries its test
time, commit hash, execution environment, status
(PASS/FAIL/SKIP/BLOCKED), and a link or path to the raw evidence.
The site is to render from that file instead of hand-written claims,
so a number without evidence cannot reach the page. Until that wiring
exists — as of 2026-12-16 the public site is hand-written HTML and does
not read this file — every claim on the site must be checked against
this file and its linked evidence before publishing.

Release-candidate / experimental results (RC artifacts, PR builds,
unreleased branches, soak tests still running) must never be presented
as features of a public release; in `website-data.json` they carry an
explicit `experimental: true` label and the exact commit/run they came
from, and the current public release is recorded separately. A feature
counts as shipped only when it is in a tagged public GitHub Release.
Until then it is described as in-progress or experimental, however
green its tests look. Experimental results are not published to the
public site from an unmerged branch; they reach the site only through
the normal reviewed merge of the data file.

## Never
- Paid tier, per-server fee, user cap, fake configs, fake residential labels
- Autonomous changes to sensitive settings without admin approval + rollback
- Telemetry or compatibility reports without explicit opt-in

## Community

- Publish the issue drafts from `docs/en/community-issues.md` as GitHub
  issues with their labels, once the maintainer chooses to; until then
  they are drafts and this file will not pretend otherwise.
- Answer issues and Discussions as capacity allows — this is a
  single-maintainer project, so honest slowness beats silent neglect.
- Recognize every contributor in the release notes (there is
  currently no contributors section in the English README); testing,
  documentation, translation, and review count the same as code.
- Recruit a second reviewer for the sensitive paths before growing
  feature surface. Review capacity first, features second.
