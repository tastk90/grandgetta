# Community issue drafts

These are genuine open work items for Grandgetta, written so a contributor
can pick one up without prior context. They are grounded in the current
state of the project: **v1.0.7 is the public stable release; v1.0.8 is
experimental, unreleased, and NO-GO** until its validation (including a
continuous 24-hour soak of the exact candidate binary) and the remaining
release gates in [RELEASE-POLICY.md](../../RELEASE-POLICY.md) pass.
Open audit items **GG-04, GG-59, and GG-71** are still open and appear
below as drafts 7–9.

> **Status: drafts only — not published.** Nothing in this file has been
> created as a GitHub issue yet, and no label below exists on GitHub
> until the maintainer creates it. To claim an item, open an issue with
> its exact title, copy the relevant section into it, and say you are
> taking it. If the maintainer later publishes these as issues, this
> file will link to them instead.

Labels used: `good first issue`, `help wanted`, `documentation`,
`testing`, `security`, `performance`, `architecture`. Difficulty is a
rough guide for a first-time contributor to this codebase, not a promise
about total effort. There is no bounty or payment promise attached to
any item; contributors are credited in the README and release notes
(see [CONTRIBUTING.md](../../CONTRIBUTING.md)).

General rules for every item: no secrets, real server IPs, or live
subscription links in reports; measured numbers only, with the machine
described — an unrun test is reported as not run, never as passed;
fa/en/ru documentation stays in separate files, never mixed; the exact
DLN Liquid Circle UI is not redesigned; the Rust and Go cores stay
zero-dependency unless an issue with measured justification is approved
first. Security vulnerabilities found along the way go through
[SECURITY.md](../../SECURITY.md), never a public issue.

---

## 1. Clean-VM install matrix: Ubuntu/Debian, root and no-root

- **Labels:** `testing`, `help wanted` · **Difficulty:** medium
- **Context:** Installer behavior is largely verified by local acceptance
  tests and code reading. A from-scratch install on a clean virtual
  machine — the thing a new user actually does — has not been run as a
  recorded matrix, and the audit lists clean-VM install/upgrade testing
  as unverified.
- **Scope:** Install the latest stable (1.0.7) from scratch on clean
  Ubuntu 22.04/24.04 and Debian 11/12 images, root mode and no-root user
  mode, weakest size available (ideally 512 MB RAM / 1 core). Record
  every prompt, failure, and manual step; check panel login, user
  creation, checker run, and reboot survival where the VM allows it.
  Fix installer bugs found, or file them as separate bug reports.
- **Repro:** Not a bug repro — the deliverable is the run itself. Start
  from a freshly created VM snapshot per cell; do not reuse a machine
  that already has Grandgetta state.
- **Acceptance:** A results table (OS × mode × pass/fail) in the
  test-matrix doc with exact commands and panel health output per cell;
  every failure fixed in a PR or filed as a linked bug; no cell claimed
  passing without a run behind it; VM size and image named per cell.

## 2. Real upgrade test: v1.0.7 install upgraded in place

- **Labels:** `testing`, `help wanted` · **Difficulty:** medium
- **Context:** The updater has unit/acceptance coverage and rollback
  logic, but an upgrade of a real, populated 1.0.7 install — existing
  users, settings, generated configs, backups — to a newer build has
  not been demonstrated end to end. Losing user state on upgrade is the
  failure mode users cannot forgive.
- **Scope:** On a disposable VM: install stable 1.0.7, create several
  users with quotas/expiry, change settings, generate configs, take a
  backup. Then upgrade in place (updater path and installer re-run
  path) to the current development build, explicitly labelled
  experimental. Verify users, tokens (hashed, still valid), settings,
  configs, and accounting counters survive; verify rollback restores
  the previous binary without touching user data.
- **Repro:** Steps above are the repro harness; record exact versions
  and commit of both binaries, with SHA256 of each.
- **Acceptance:** A written report with before/after state checks
  (redacted), upgrade and rollback both demonstrated or bugs filed with
  evidence; no production server used; result recorded as experimental
  evidence, not as a 1.0.8 release claim.

## 3. ARM64 verification on real hardware

- **Labels:** `testing`, `help wanted` · **Difficulty:** easy–medium
  (needs hardware access)
- **Context:** ARM64 release assets are built and selected by the
  installer, but a run on real ARM64 hardware is still listed as
  unverified. Emulation does not count.
- **Scope:** On a real ARM64 VPS or board: install stable, panel login,
  user creation, checker run, backup create/restore, update check.
  Record CPU model, RAM, OS, and `tests/benchmark.sh` output (binary
  size, idle/peak RSS).
- **Acceptance:** Report with machine details and each step passing, or
  bug reports for whatever fails; ARM64 benchmark row added from
  measured output only.

## 4. Windows verification

- **Labels:** `testing`, `help wanted` · **Difficulty:** medium
  (needs a Windows machine)
- **Context:** A Windows service mode exists in the docs and install
  modes, but current verification on a real Windows install is missing
  from the audit evidence. Unverified platform support is a claim the
  project does not want to make by accident.
- **Scope:** On a clean Windows install (name the version): install as
  documented, start the service, panel login, user creation, restart
  survival, uninstall/removal behavior, and what happens on reboot.
  Note every step where the docs and reality disagree.
- **Acceptance:** Dated report with Windows version and exact commands;
  docs corrected where they were wrong (en, with fa/ru follow-ups
  listed), or the Windows mode explicitly marked unverified/experimental
  in the docs if it cannot be made to work.

## 5. Full-stack test under a 128 MB cgroup limit

- **Labels:** `performance`, `testing`, `help wanted` ·
  **Difficulty:** medium
- **Context:** Grandgetta targets weak servers, and the release policy
  states a 128 MB compatibility claim requires full-stack testing under
  an enforced memory limit. Panel-only RSS numbers do not prove the
  panel plus engine plus checker survive 128 MB together.
- **Scope:** Run panel + engine (Xray or sing-box) + periodic checker
  under `MemoryMax=128M` (systemd) or an equivalent cgroup limit, with
  synthetic user traffic, for at least a few hours. Track peak memory,
  OOM kills, restarts, and whether accounting/enforcement still work.
  Compare 128 MB, 256 MB, and 512 MB if time allows.
- **Repro:** Provide the exact unit/cgroup settings used so anyone can
  repeat the run; a limit that is not enforced proves nothing.
- **Acceptance:** Measured report (peak/average memory, OOM count,
  failures) with machine and versions named; the 128 MB claim either
  backed by this evidence or explicitly not made in docs/site.

## 6. DNS behavior verification by packet capture

- **Labels:** `security`, `testing`, `help wanted` ·
  **Difficulty:** hard
- **Context:** Privacy defaults are fail-closed by design and code
  review, but the audit lists DNS packet-capture verification as not
  done: nobody has captured traffic and proven that generated configs
  do not leak DNS outside the intended path.
- **Scope:** On an isolated test setup you own: generate configs from a
  local panel, connect a real client, capture packets (`tcpdump`/
  Wireshark) on the client side, and check where DNS queries actually
  go for each config type tested — including failure cases (engine
  down, config rejected). No third-party traffic, no real user data.
- **Repro:** Document the capture setup (interfaces, filters, config
  types, engine versions) so the result is repeatable; redact IPs in
  anything published.
- **Acceptance:** A report per config type tested: expected DNS path,
  observed DNS path, capture evidence summarized (not raw dumps with
  real addresses); any leak filed privately per SECURITY.md first if it
  is a vulnerability, then fixed with a regression test where feasible;
  untested config types listed as untested.

## 7. GG-59: remove env-as-state from the Rust core (design + first step)

- **Labels:** `architecture`, `help wanted` · **Difficulty:** hard
- **Context:** Open audit item GG-59: process environment is still used
  as a state channel in parts of the Rust core. Current mitigations
  (snapshots taken under lock) reduce the risk but do not remove the
  root cause; a full removal is a large refactor that was deliberately
  not rushed into 1.0.8.
- **Scope:** First a design note: inventory every place env is read as
  state (vs. legitimate one-time configuration at startup), the data
  flow each one serves, and a typed replacement (explicit config/state
  struct passed through). Then one small, behavior-preserving step
  behind tests. No big-bang rewrite in one PR.
- **Acceptance:** Design doc reviewed by the maintainer before code;
  each step PR keeps `cargo test` and `tests/run-tests.sh` green, adds
  regression tests for the touched path, and measurably shrinks the
  env-as-state inventory; GG-59 stays open until the inventory is empty.

## 8. GG-71: Go core user management and traffic accounting parity

- **Labels:** `architecture`, `help wanted` · **Difficulty:** hard
- **Context:** Open audit item GG-71 (mitigated): the Go core is
  experimental and panel-only — health, toggles, static UI — and returns
  explicit 501 for user management, traffic accounting, configs, and
  carrier. It is not a security or feature equivalent of the Rust core
  (see docs/en/rust-vs-go.md for measured size/RAM differences).
- **Scope:** Either implement user management + accounting in Go with
  the same on-disk format and fail-closed semantics as Rust, or make
  the case — with evidence — that the Go core's scope should be
  permanently narrowed and documented as such. Half-parity that looks
  complete is the one unacceptable outcome.
- **Acceptance:** If implementing: parity tests running the same
  scenarios against both cores (create/edit/disable user, quota and
  expiry enforcement, counter folding, corrupt-state handling), docs
  updated, 501s removed only where parity is proven. If narrowing:
  maintainer decision recorded, docs/installer wording made unambiguous.

## 9. GG-04: cross-core access-control parity tests and installer guard

- **Labels:** `security`, `testing` · **Difficulty:** medium
- **Context:** Open audit item GG-04 (mitigated): the Go fallback was
  incomplete and could be substituted silently. It is now labelled
  experimental/panel-only, the installer only selects it with
  `GAK_ALLOW_GO_CORE=1`, and CSRF/Host guards were brought closer to
  Rust — but a two-core access-control test proving equivalent behavior
  does not exist.
- **Scope:** Write a test harness that runs the same access-control
  scenarios against both cores: unauthenticated requests, wrong/expired
  session, CSRF on state-changing routes, Host-header tricks
  (including loopback lookalikes), non-loopback bind without a strong
  token. Also test the installer refuses the Go core without the
  explicit opt-in.
- **Repro:** Each scenario is a scripted request with expected status;
  a divergence between cores is the bug report.
- **Acceptance:** Harness in `tests/` (skipping cleanly when a core
  binary is absent, never silently passing), divergences fixed or filed,
  results recorded; GG-04 remains open until parity is demonstrated,
  not asserted.

## 10. Transaction journal for multi-file state changes (design)

- **Labels:** `architecture`, `security` · **Difficulty:** hard
- **Context:** Several operations update more than one file (users,
  settings, generated engine config). Individual writes are atomic
  (temp file + rename + fsync), but a crash between files can still
  leave state that is half-applied. The audit lists a transaction
  journal as missing.
- **Scope:** Design first: which operations are multi-file, what
  "committed" means for each, journal format and location (must work
  rootless and on shared hosting), recovery on startup, interaction
  with backups and with the SQLite discussion (draft 15 — do not assume
  its outcome). Prototype only after the design is agreed.
- **Acceptance:** Design doc with crash-point analysis per operation
  and a recovery test plan (kill -9 at each step); maintainer sign-off
  recorded before implementation PRs.

## 11. Linux uninstall: clean removal that respects user data

- **Labels:** `help wanted`, `testing` · **Difficulty:** medium
- **Context:** Install paths exist for root, no-root, and shared
  hosting; a documented, tested uninstall does not. The audit lists
  Linux uninstall as open. Operators who cannot cleanly remove a panel
  rightly distrust installing it.
- **Scope:** Design and implement uninstall for root and no-root modes:
  stop/disable services, remove cron entries, binaries, and units;
  ask (or flag) before deleting user data, settings, and backups, with
  a keep-data default; never delete files Grandgetta did not create.
  Shared-hosting mode documented separately if it differs.
- **Repro:** Install on a disposable VM, populate state, uninstall,
  then diff the filesystem against the pre-install snapshot.
- **Acceptance:** Tested on a clean VM in both modes with the diff
  shown; data-preservation choice demonstrated; docs updated (en, fa/ru
  follow-ups listed); reinstall after uninstall works.

## 12. Russian translation refresh

- **Labels:** `documentation`, `good first issue`, `help wanted` ·
  **Difficulty:** easy–medium (needs Russian)
- **Context:** Russian documentation exists (README.ru_RU.md and
  equivalents where present) but has not kept pace with the fa/en docs:
  version numbers, install modes, and the 1.0.7-stable /
  1.0.8-experimental status need checking page by page.
- **Scope:** Compare the Russian files against current en/fa behavior:
  fix stale versions and commands, translate missing sections you can
  write correctly, and list what remains. Languages stay in separate
  files, never mixed; code identifiers and commands stay unchanged.
- **Acceptance:** Parity checklist (page × status) in the PR or issue;
  every "done" cell verified against current behavior; remaining gaps
  listed as follow-ups, not silently left.

## 13. fa/en documentation parity and stale-version sweep

- **Labels:** `documentation`, `good first issue` ·
  **Difficulty:** easy
- **Context:** Docs written around earlier releases still mention old
  version numbers and plans in places. A reader who lands on a stale
  page gets a wrong picture of what is stable (1.0.7) versus
  experimental (1.0.8, unreleased, NO-GO).
- **Scope:** Grep `docs/en/`, `docs/fa/`, and the READMEs for version
  mentions and roadmap claims; fix what is stale, in the language you
  write well, and list the other language's follow-ups in your PR. Do
  not change behavior docs beyond making them match reality.
- **Acceptance:** List of files checked in the PR; no page presents
  1.0.8 as released or an old version as current; fa/en follow-ups
  explicitly listed where only one language was fixed.

## 14. Signed releases: minisign or cosign (design proposal)

- **Labels:** `security`, `architecture`, `help wanted` ·
  **Difficulty:** medium–hard
- **Context:** Releases already carry `SHA256SUMS.txt` (mandatory
  verification in installer/updater) and GitHub build-provenance
  attestations. Independent signing would let users verify a release
  without trusting the download channel alone. Key custody is the hard
  part for a single-maintainer project, not the cryptography.
- **Scope:** Propose minisign or cosign with reasoning: key generation
  and storage, what happens if the key is lost or compromised,
  offline verification for users, installer/updater behavior when a
  signature is present, absent, or invalid (fail-closed), and how this
  composes with existing attestations. Design agreed before code.
- **Acceptance:** Design recorded in the issue with maintainer decision;
  if adopted, signed assets plus a test proving the installer refuses a
  bad signature; user verification docs in en, fa/ru follow-ups listed.
  Sensitive area: extra review applies.

## 15. SQLite storage: run the ADR benchmark before deciding

- **Labels:** `performance`, `architecture`, `help wanted` ·
  **Difficulty:** medium–hard
- **Context:** User/settings state is JSON files today (atomic rename,
  file locking, hashed tokens). Whether SQLite would be better is an
  open question, written up as a proposal in
  [docs/en/sqlite-adr.md](sqlite-adr.md) — explicitly not a decision,
  and not assumed superior. The zero-dependency rule means adopting it
  needs measured justification.
- **Scope:** Build the reproducible benchmark the ADR describes:
  status-quo JSON vs. a rusqlite-bundled prototype vs. system SQLite,
  on weak hardware profiles, measuring binary size, idle/peak RSS,
  user-list and accounting-fold latency at 1/10/50/500 users, crash
  consistency, and backup/restore behavior. Prototype code stays out
  of the shipped core until a decision is recorded.
- **Acceptance:** Benchmark script + raw results with machine, versions,
  and commit named; numbers that were not measured reported as not
  measured; a recommendation that follows from the data, including
  "keep JSON" if that is what the data says.
