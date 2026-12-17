# GrandStore — Experimental Pure-Rust Embedded Storage (Architecture)

Status: research prototype only. Not integrated into production, not merged,
not released. Frozen v1.0.8 candidate (`a934f6c`), documentation branch,
SQLite experiment and Solare soaks are untouched. Synthetic data only.

## Why

The SQLite experiment (PR #24) recommended keeping JSON primary at
Grandgetta's target scale: bundled SQLite roughly doubles the binary,
system SQLite breaks single-binary/rootless portability. GrandStore asks
whether a specialized, dependency-free engine can get transactional
accounting and O(1)-ish updates without that size/portability cost —
without recreating SQLite's SQL engine.

## Existing pure-Rust alternatives (evaluated first)

| Engine | Version tested | License | Deps (transitive, this crate) | Minimal binary* | Notes |
|---|---|---|---|---|---|
| redb | 2.6.4 (5.0.1 exists) | MIT OR Apache-2.0 | ~2 (libc) | 933,200 B | ACID B-tree, single-writer/multi-reader, mature, actively maintained. Values stored as JSON bytes in this experiment. |
| fjall | 2.11.2 | MIT OR Apache-2.0 | many (lsm-tree stack) | 913,688 B | LSM-tree, good write throughput, heavier dependency tree, no single-file backup API used here (JSON export). |
| sled | 0.34.7 (fetchable, not benchmarked) | MIT/Apache-2.0 | — | — | Long-known beta; upstream warns API/format not stable. Not benchmarked: adopting an unstable-format engine for user credentials is not justified when redb exists. |
| GrandStore prototype | 0.1.0 | (project license) | 0 | 349,056 B | This experiment. |
| JSON (current) | — | — | 0 | 315,600 B | Production semantics. |
| SQLite bundled | 3.46.0 via rusqlite 0.32 | public domain / MIT | C library | 2,196,656 B | From PR #24 experiment. |

*Minimal size binaries, LTO + strip, same profile; see benchmark CSV.
crates.io was reachable through the proxy; redb/fjall/sled/proptest all
fetched successfully, so nothing is BLOCKED on availability.

Honest framing: redb is a mature component and GrandStore must beat it on
evidence (size, simplicity, fit), not on "zero dependencies" pride. If
Grandgetta ever outgrows JSON, redb is the low-risk adoption candidate;
GrandStore is the zero-dependency, audit-every-line candidate whose
maintenance burden would be ours forever.

## GrandStore design

Files in one directory, mode 0600:

- `snapshot.gs` — versioned binary snapshot: magic, schema version, seq,
  record count, per-record `[len][crc32][record]`, whole-file CRC32.
- `wal.gs` — append-only transaction frames:
  `[payload_len u32][crc32 u32][payload]`, payload =
  `seq u64, op_count u32, ops…` where ops are Put / Delete /
  AddTraffic(name, up_delta, down_delta).

Semantics:

- **Atomic transaction / durability**: append one frame + `fsync` WAL,
  then apply in memory. A frame is either fully replayed or not at all.
- **Crash recovery**: load snapshot, replay frames with `seq > snapshot
  seq` in strict sequence. A torn/corrupt tail (partial frame, bad CRC at
  end) is truncated and reported in `RecoveryInfo` — it was never
  acknowledged as committed. Corruption followed by a valid frame is an
  explicit error (`mid-WAL corruption`), never a silent discard.
  Sequence gaps are explicit errors.
- **Checksums**: CRC32 per WAL frame, per snapshot record, and whole
  snapshot. Corrupt snapshot = explicit error, no empty-start fallback.
- **Single writer / concurrent readers**: writer `Mutex`, readers share
  `RwLock<BTreeMap>` index. One process handle only — multi-process
  writers are NOT supported by the prototype (documented limitation;
  production would need flock like the JSON backend).
- **Incremental accounting**: AddTraffic frame is ~50 bytes regardless of
  user count; no full-file rewrite (JSON) and no page rewrite (B-tree).
- **Compaction/checkpoint**: write snapshot to tmp + fsync + atomic rename
  + dir fsync, then truncate WAL. Interrupted compaction leaves either
  the old snapshot+full WAL or the new snapshot+empty WAL.
- **Consistent snapshot/backup**: checkpoint, validate CRC, atomic copy.
- **JSON import/export**: users.json shape, chunked transactions on
  import; invalid records are explicit errors.
- **Schema migration**: snapshot version field; v1 (no
  `engine_cut_pending`) migrates explicitly to v2 on read, rewritten on
  next checkpoint. Unsupported versions are explicit errors.
- **Bounded memory**: index holds all user records in RAM (same as JSON
  backend today); record/frame size caps (64 KiB / 16 MiB) bound
  corruption-driven allocation. Disk-backed index is future work, not
  claimed.
- **Safe Rust only**: zero `unsafe`, zero dependencies in the engine.

Known limitations: token lookup is a scan (no secondary index yet);
single-process only; no encryption at rest (same as JSON today, 0600);
CRC32 detects corruption, not tampering; fsync-per-commit latency is
dominated by the storage device for every engine.

## Reliability testing

`tests/reliability.rs` (11 tests): CRUD+recovery, torn tail, corrupt tail
CRC, mid-WAL corruption error, corrupt snapshot error,
checkpoint/backup/restore, JSON roundtrip, concurrent readers + single
writer (exact counter), v1→v2 migration, 500-case randomized mutation
harness (hand-rolled, labelled honestly — not cargo-fuzz), and a proptest
randomized transaction sequence checked against a model after reopen.

`run-failure-injection.sh`: kill -9 during continuous writes ×5,
verifying every printed committed transaction survives reopen.
Caveat: the harness ran on this VM's btrfs; true power-loss behavior of
consumer SSDs/SD cards is NOT VERIFIED.

Disk-full / read-only FS: writes surface explicit `io` errors and the
in-memory state is not applied for a failed frame append; not separately
fault-injected in this prototype (labelled gap).

## Benchmark methodology

`run-benchmarks.sh`: JSON vs SQLite-WAL vs SQLite-journal vs redb vs
fjall vs GrandStore; 1/10/50/100/500/1,000/10,000/100,000 synthetic
users; fsync-per-commit durability on every engine; seed via bulk import
per engine; update/lookup latency percentiles; 10 concurrent clients
(separate handles for SQLite/redb/fjall, serialized single-writer model
for JSON/GrandStore); disk bytes; startup/reopen; backup; write bytes per
update from `/proc/self/io`; peak RSS of the bench process (cumulative,
labelled). 3 repeats ≤1,000 users (median/min/max), 1 repeat above.
Bench directory on btrfs (not tmpfs) so fsync costs are real.

Targets (<300 KB added size, <2 MB added memory at small scale, bounded
growth, no full-rewrite accounting, minimal deps) are research targets,
evaluated in the Persian report against measured numbers.
