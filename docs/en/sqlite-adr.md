# ADR proposal: should Grandgetta move state storage to SQLite?

- **Status:** Proposed — community discussion. **Not decided, not
  implemented.** Nothing in this document is a commitment to adopt
  SQLite, and SQLite is not assumed to be superior.
- **Provisional target if adopted:** 1.1.0 (storage/accounting
  proposals). It will not be rushed into a stabilization release.
- **Decision owner:** the owner-maintainer, after the benchmark in this
  document has actually been run (see
  [community-issues.md](community-issues.md), draft 15).
- Persian version: [docs/fa/sqlite-adr.md](../fa/sqlite-adr.md)

## Context: what exists today

Grandgetta's Rust core has **zero dependencies** (`rust/Cargo.toml`:
std only, `opt-level = "z"`, LTO, strip, `panic = "abort"`). That is a
deliberate product property, not an accident: small binary (about
805 KB with helpers, measured 2026-12-14; see
[rust-vs-go.md](rust-vs-go.md)), panel RSS around 2.4 MB, offline
builds, and no dependency tree to audit. Any storage change that adds a
dependency must justify itself against all four.

State today is JSON files:

- `users.json` — panel users, hashed tokens, quotas, expiry, and folded
  traffic counters. Writes go through a temp file plus atomic rename,
  guarded by an in-process lock in the panel (`USERS_LOCK` in
  `rust/src/main.rs`) and a file lock in the accounting path
  (`rust/src/traffic.rs`, `lock_file_for`). A corrupt users file is
  quarantined rather than silently discarded.
- Settings file — written atomically at mode 0600, unknown/secret keys
  rejected rather than saved.
- Generated engine configs — derived state, regenerated from users and
  settings; not a source of truth.
- Backups — authenticated, encrypt-then-MAC archives of the state
  files, so backup consistency today means "the files as they were at
  copy time, each individually untorn thanks to atomic rename."

Traffic accounting (`rust/src/traffic.rs`) reads engine counters, folds
deltas into `users.json` restart-safely (a counter that went backwards
is treated as an engine restart, not negative traffic), and enforces
quota/expiry. The whole users file is rewritten on each fold.

Known pressures on this design:

- Multi-file updates (users + settings + generated config) are not one
  transaction; a crash between files can half-apply an operation. A
  transaction journal is an open design item either way.
- Rewriting the whole users file per accounting fold is O(users) write
  amplification. At tens of users this is trivial; at hundreds with a
  short fold interval it may not be — this is measurable, not yet
  measured.
- Concurrent writers are serialized by locks, which is correct but
  coarse: panel edits and accounting folds block each other.
- JSON gives operators something valuable in return: state they can
  read, diff, grep, hand-repair, and back up with `cp`. On a broken
  weak server at 3 a.m., that matters.

## Options

### A. Keep JSON (status quo), improve incrementally

Keep `users.json`/settings as the store; invest in the transaction
journal, narrower locking, and possibly append-only accounting deltas
folded periodically.

- Pros: zero dependencies preserved; smallest binary and RSS; state
  stays human-readable and hand-repairable; rootless and shared-hosting
  modes keep working anywhere a file can be written; backup is a file
  copy inside the existing encrypted archive; no migration, no rollback
  problem; builds stay offline and cross-compile stays trivial.
- Cons: no real multi-statement transactions without building a journal
  ourselves; whole-file rewrite per fold; no indexed queries (irrelevant
  at current scale, maybe relevant for history/reporting later);
  corruption handling is ours to get right every time.

### B. SQLite via rusqlite with bundled SQLite

Add `rusqlite` with the `bundled` feature, compiling the SQLite C
amalgamation into the binary.

- Pros: real transactions (users + counters + settings in one commit),
  WAL-mode concurrency (readers do not block the writer), indexed
  queries if history/reporting grows, mature crash recovery, single-file
  database that still works rootless. No runtime dependency on the host.
- Cons: **ends the zero-dependency property.** Binary grows by the
  SQLite amalgamation (typically several hundred KB to ~1 MB depending
  on compile options — to be measured, not quoted from memory); build
  now needs a C compiler and the `cc` build dependency, complicating
  offline builds and ARM64/musl cross-compilation, which are release
  assets today; audit surface grows by a large C codebase (well-tested,
  but ours to track for CVEs and updates); state is no longer
  hand-readable without tooling; `panic = "abort"` plus FFI needs care
  at the boundary. Memory: SQLite page cache defaults must be tuned
  down for 128–512 MB servers and proven under a cgroup limit.

### C. SQLite via system library (`libsqlite3`)

Link dynamically against the host's SQLite.

- Pros: binary stays small; security updates come with the OS; same
  transaction/WAL benefits as B.
- Cons: availability and version vary by distro; **rootless and
  shared-hosting installs cannot assume the library exists** — those
  modes are core to Grandgetta, so this would mean two storage paths or
  dropping modes; musl-static release assets conflict with dynamic
  linking; behavior differences across SQLite versions become our
  support burden. This option looks weak for this project, but it is
  listed so the discussion can reject it with reasons rather than by
  omission.

A pure-Rust embedded database is not proposed here: none is evaluated,
and adding one would still end the zero-dependency property while
trading SQLite's maturity for a smaller audit surface. If someone wants
to propose one, it needs its own ADR with the same benchmark.

## Comparison on the axes that matter here

| Axis | A. JSON | B. rusqlite bundled | C. system SQLite |
|---|---|---|---|
| Binary size | Smallest (current ~805 KB) | + SQLite amalgamation; measure | Small binary, host library required |
| Memory (weak server) | ~2.4 MB panel RSS today | Page cache + connection overhead; tune and measure under cgroup | Same as B |
| Transactions | Per-file atomic rename; multi-file needs a journal | Real multi-table transactions | Same as B |
| Concurrency | Coarse file/in-process locks | WAL: concurrent readers, one writer | Same as B |
| Accounting folds | Whole-file rewrite per fold | Row updates, indexed | Same as B |
| Backup consistency | Copy files; each untorn, set may span moments | `VACUUM INTO` / backup API gives one consistent snapshot; WAL files must be handled correctly | Same as B |
| ARM64 / musl | Current release assets work | Cross-compile needs C toolchain per target; must be proven in CI | musl-static effectively excluded |
| Rootless / shared hosting | Works anywhere files work | Works (single file, no server) | Library may be absent |
| Operator repair | Read/edit JSON by hand | Needs `sqlite3` CLI or panel tooling | Same as B |
| Dependencies / audit | Zero | rusqlite + libsqlite3-sys + C amalgamation | rusqlite + host library variance |
| Migration / rollback | None needed | One-way door unless export-back-to-JSON is built and tested | Same as B |

## Migration and rollback, if B were ever adopted

Adoption would require, before any release containing it:

1. One-time import: read `users.json`/settings, write the database,
   verify counts and hashes of critical fields, keep the JSON files
   untouched as the fallback until the new store has survived a soak.
2. Export path back to JSON, tested, so rollback to the previous
   release does not strand user state in a format it cannot read.
   Without this, the upgrade is irreversible and must be labelled so.
3. Backup/restore covering the database file (and WAL handling) inside
   the existing encrypted backup format, with restore tested on a
   clean machine.
4. Corruption behavior: what the panel does with a damaged database —
   fail closed, quarantine, offer restore — never silently start empty
   and wipe users.
5. File permissions at least as strict as today (0600 state), including
   `-wal`/`-shm` side files, in root, no-root, and shared-hosting modes.

## Reproducible benchmark plan (run before deciding)

Prototype outside the shipped core; the zero-dependency rule is only
broken by a recorded decision, not by a benchmark branch.

- **Variants:** A (current JSON), B (rusqlite bundled, tuned page
  cache), C (system SQLite) where available.
- **Machines:** one weak profile (512 MB / 1 core or cgroup equivalent,
  plus a 128 MB run) and one ordinary VPS; name CPU, RAM, OS, disk type.
  ARM64 included if hardware is available, otherwise reported as not run.
- **Workloads:** user counts 1 / 10 / 50 / 500; panel user-list latency;
  accounting fold latency and write volume at a realistic fold interval;
  concurrent panel edit during a fold; startup time; idle and peak RSS;
  binary size per target (x86_64, ARM64, musl where applicable).
- **Crash tests:** kill -9 during fold, during user edit, during
  backup; verify state afterwards (no lost users, no double-counted
  traffic, no torn files) for each variant.
- **Backup tests:** backup during active folds; restore on a clean
  machine; verify users, counters, and settings.
- **Reporting:** script committed with the results, raw numbers with
  machine/versions/commit named; anything not measured reported as not
  measured. No number from this ADR's prose may be quoted as a result.

## Decision criteria (proposed, for discussion)

Adopt B only if the benchmark shows a material win where it hurts —
for example accounting or concurrency pain at realistic user counts
that option A's journal cannot fix — **and** binary/RSS growth stays
within limits the maintainer sets after seeing the numbers, **and**
ARM64/musl release builds work in CI, **and** migration/rollback above
is implemented and tested. Otherwise keep A and spend the effort on the
transaction journal. "SQLite is standard" is not by itself a reason;
neither is "JSON is simple" if the measurements show it failing.

## Open questions for the community

- What user counts and fold intervals do real installs actually run?
  Evidence from operators beats speculation in both directions.
- Is hand-repairable state a feature operators use, or a comfort only
  developers value?
- Would history/reporting features (traffic history charts, audit log)
  change the calculus, and should they live in the same store?
- Who would maintain the C-dependency update cadence (SQLite CVEs,
  rusqlite releases) in a single-maintainer project?
