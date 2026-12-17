# ADR proposal: should Grandgetta move state storage to SQLite?

- **Status:** Proposed — community discussion. **Not decided, not
  implemented in the shipped core.** Nothing in this document is a
  commitment to adopt SQLite, and SQLite is not assumed to be
  superior. An isolated storage experiment has now been run (results
  below); its recommendation is **option A — keep JSON as the main
  backend**, keep a storage abstraction ready, and revisit SQLite
  only as an opt-in if a real deployment grows past roughly 1,000
  users or accounting write rates make the O(N) rewrite hurt in
  practice. System-linked SQLite is not recommended.
- **Provisional target if adopted:** 1.1.0 (storage/accounting
  proposals). It will not be rushed into a stabilization release.
  Public stable is v1.0.7; v1.0.8 is experimental and NO-GO, and no
  storage change belongs in it.
- **Decision owner:** the owner-maintainer (see
  [community-issues.md](community-issues.md), draft 15).
- Persian version: [docs/fa/sqlite-adr.md](../fa/sqlite-adr.md)

## Context: what exists today

Grandgetta's Rust core has **zero dependencies** (`rust/Cargo.toml`:
std only, `opt-level = "z"`, LTO, strip, `panic = "abort"`). That is a
deliberate product property, not an accident: small binary, tiny
panel RSS, offline builds, and no dependency tree to audit. Version
labels matter for every figure: about 805 KB with helpers and panel
RSS around 2.4 MB were measured on **2026-12-14 on an older build**
(see [rust-vs-go.md](rust-vs-go.md)) and are historical, not current;
the experimental v1.0.8 candidate binary is roughly ~1.2 MB
(experimental, unreleased). Any storage change that adds a
dependency must justify itself against all four properties.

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
  amplification. This has now been measured in the isolated
  experiment below: negligible below roughly 100 users, material at
  thousands.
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
- Cons: **ends the zero-dependency property.** Measured in the
  experiment (experimental storage-crate binary, Linux x86_64):
  bundled SQLite took the binary from 441,704 B (JSON-only) to
  **1,532,952 B — +1.09 MB, +247%**; relative to the roughly ~1.2 MB
  experimental panel binary that is approximately a doubling. Build
  now needs a C compiler and the `cc` build dependency, complicating
  offline builds and ARM64/musl cross-compilation, which are release
  assets today; audit surface grows by a large C codebase (well-tested,
  but ours to track for CVEs and updates); state is no longer
  hand-readable without tooling; `panic = "abort"` plus FFI needs care
  at the boundary. Memory overhead in the experiment was small
  (selftest peak RSS 11,416 KB JSON vs 11,604 KB bundled, ~188 KB),
  but page-cache tuning for 128–512 MB servers still has to be proven
  in the real panel, not only in the storage layer.

### C. SQLite via system library (`libsqlite3`)

Link dynamically against the host's SQLite.

- Pros: binary grows least (measured: 510,880 B, **+69 KB** over the
  JSON-only experimental binary); security updates come with the OS;
  same transaction/WAL benefits as B.
- Cons: **it breaks the single-binary property** — the host must
  provide `libsqlite3` at runtime (and the dev package at build time;
  linking failed without it in the experiment VM). Availability and
  version vary by distro; **rootless and shared-hosting installs
  cannot assume the library exists** — those modes are core to
  Grandgetta, so this would mean two storage paths or dropping modes;
  musl-static release assets conflict with dynamic linking; behavior
  differences across SQLite versions become our support burden.
  **Not recommended.**

A pure-Rust embedded database is not proposed here: none is evaluated,
and adding one would still end the zero-dependency property while
trading SQLite's maturity for a smaller audit surface. If someone wants
to propose one, it needs its own ADR with the same benchmark.

## Comparison on the axes that matter here

| Axis | A. JSON | B. rusqlite bundled | C. system SQLite |
|---|---|---|---|
| Binary size | Smallest (historical ~805 KB on 2026-12-14 older build; experimental v1.0.8 candidate ~1.2 MB; JSON-only experiment binary 441,704 B) | 1,532,952 B in the experiment (**+1.09 MB, +247%** vs JSON-only experiment binary) | 510,880 B (**+69 KB**), but host `libsqlite3` required — breaks single-binary |
| Memory (weak server) | Historical ~2.4 MB panel RSS (2026-12-14, older build); current panel RSS is a few MB, panel-only | ~188 KB selftest peak-RSS overhead in the experiment; page cache still to tune/prove in the real panel | Same as B |
| Transactions | Per-file atomic rename; multi-file needs a journal | Real multi-table transactions | Same as B |
| Concurrency | Coarse file/in-process locks | WAL: concurrent readers, one writer | Same as B |
| Accounting folds | Whole-file rewrite per fold | Row updates, indexed | Same as B |
| Backup consistency | Copy files; each untorn, set may span moments | `VACUUM INTO` / backup API gives one consistent snapshot; WAL files must be handled correctly | Same as B |
| ARM64 / musl / Windows | Current release assets build; ARM64/Windows runtime NOT VERIFIED on real hardware | **NOT VERIFIED** — experiment was Linux x86_64 only; cross-compile needs C toolchain per target and must be proven in CI | **NOT VERIFIED**; musl-static effectively excluded |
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

## Experiment results (isolated prototype, not the shipped core)

The benchmark has been run as an isolated experiment: a separate
storage crate with a `Store` abstraction and two backends — JSON
(reproducing production semantics) and SQLite via rusqlite 0.32.1
(bundled = SQLite 3.46.0; system-linked also built and tested). The
production crate stayed zero-dependency, JSON stayed the production
default, and the public API did not change. Machine: AMD EPYC,
Linux x86_64, 3 repetitions, medians; data fully synthetic. Absolute
numbers are from a shared VM, not a real weak server; the trends
(linear vs constant) are the finding.

| Users | Update p50 JSON | SQLite-WAL | Lookup p50 JSON/SQLite | Concurrent 10 clients JSON/WAL (update/s) |
|---|---|---|---|---|
| 1 | 41 µs | 29 µs | 0.2 / 13.3 µs | — |
| 50 | 51 µs | 29 µs | 0.3 / 13.7 µs | 8,521 / 17,175 |
| 500 | 343 µs | 29 µs | 2.3 / 13.9 µs | 2,050 / 10,581 |
| 1,000 | 548 µs | 29 µs | 3.1 / 13.8 µs | 1,486 / 20,304 |
| 5,000 | 2,738 µs | 30 µs | 19.4 / 14.3 µs | 271 / 9,662 |
| 10,000 | 5,411 µs (~5.4 ms) | 29 µs | 58.0 / 15.0 µs | 141 / 20,363 |

- JSON update cost grows from 41 µs at 1 user to ~5.4 ms at 10,000
  users (whole-file rewrite); SQLite-WAL stays at ~29 µs. At 10,000
  users SQLite-WAL update is about **187× faster** and concurrent
  throughput about **144×** JSON. Seeding 10,000 users took JSON
  29.6 s (O(N²)) vs SQLite 0.39 s.
- **Below roughly 100 users the difference is negligible**, and
  in-memory JSON lookup is faster than SQLite up to ~5,000 users.
  Disk: SQLite-WAL files are larger at small N (uncheckpointed WAL);
  JSON backup (file copy) is faster than `VACUUM INTO`.
- Binary size (experimental storage binary): JSON-only 441,704 B;
  +system SQLite 510,880 B (+69 KB, runtime `libsqlite3` required);
  +bundled SQLite 1,532,952 B (**+1.09 MB, +247%**).
- Reliability, both backends: kill -9 mid-write ×5 (50 users intact,
  counters monotonic, `integrity_check` ok), corruption detected
  without silent emptying, exact concurrent counters
  (10×100×20 = 20,000), valid/idempotent/dry-run migration rejecting
  corrupt input without silent deletion, disk-full simulated with
  `ulimit` (JSON: timeout with file intact; SQLite: explicit error).
  Read-only checks were inconclusive under root and are reported as
  such. Real systemd `MemoryMax` caps at 128/256/512 MB passed for
  both backends — **storage layer only, not full-stack**.
- Migration in the experiment leaves the source JSON untouched,
  validates every record before writing, supports dry-run, is
  idempotent, errors on conflict, and verifies the destination
  record by record. Rollback is pointing back at JSON and deleting
  the experimental DB; no reverse migration is needed.
- Limits: **Linux amd64 only; ARM64, musl, and Windows are
  NOT VERIFIED.** The abstraction lives in the experimental crate,
  not in the panel; wiring it into the panel is separate v1.1.0 work.

## Decision criteria and recommendation

**Recommendation: option A — keep JSON as the main backend** and keep
the storage abstraction ready. SQLite returns only as an **opt-in**
backend (bundled, not system-linked) if a real deployment passes
roughly 1,000 users or accounting write rates make the O(N) rewrite
hurt in practice — and then only with the migration/rollback work
above implemented and tested, ARM64/musl builds proven in CI, and
binary/RSS growth accepted by the maintainer with these numbers in
hand. At the user counts Grandgetta actually targets (weak, free,
no-root servers), the measured win does not pay for +247% binary
size and the end of the zero-dependency property. "SQLite is
standard" is not by itself a reason; neither is "JSON is simple" if
future measurements at real scale show it failing.

## Open questions for the community

- What user counts and fold intervals do real installs actually run?
  Evidence from operators beats speculation in both directions.
- Is hand-repairable state a feature operators use, or a comfort only
  developers value?
- Would history/reporting features (traffic history charts, audit log)
  change the calculus, and should they live in the same store?
- Who would maintain the C-dependency update cadence (SQLite CVEs,
  rusqlite releases) in a single-maintainer project?
