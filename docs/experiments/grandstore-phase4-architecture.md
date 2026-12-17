# GrandStore Phase IV — Sustained Workload & Checkpoint Architecture

Status: experimental research. Not integrated, not a release. Frozen
Grandgetta v1.0.8 candidate untouched; running soaks untouched.

## Problem

Phase III checkpointing is a full-dataset streaming rewrite: at 1M
records every overlay flush rewrites ~174 MB (data + token index).
With the default 8192-entry overlay that is ~21 KB of checkpoint
writes per updated record, before WAL and filesystem journal costs.
Sustained accounting workloads therefore pay write amplification
proportional to dataset size, not to the change set. This phase
measures that cost honestly and tests whether a bounded redesign
removes it without sacrificing correctness.

## Alternatives compared before implementation

| Design | Checkpoint write cost | Read cost | Disk growth | Crash surface | Complexity |
|---|---|---|---|---|---|
| Keep single-level full rewrite (Phase III) | O(dataset) per flush | 1 run | 2 generations | Smallest; proven | Lowest |
| Immutable segments + bounded compaction (chosen) | O(overlay) per flush; O(dataset) only on compaction every K segments | Overlay + up to K segment lookups + base | Base + K segments + previous set | Manifest lists segment set; orphan segments ignored; tombstones per segment | Moderate; reuses Phase III page/token formats |
| Partitioned compaction (hash/range partitions, rewrite dirty partitions only) | O(dataset/P) per flush if updates spread; O(dataset) worst case if skewed to one partition | 1 partition | P × 2 generations | Cross-partition transactions lose atomicity unless a global WAL/manifest coordinates them | Moderate-high; skew-sensitive |
| Multi-level LSM (leveled/tiered, size ratios) | Amortized O(log) per record | Bloom + level search | Space amplification from overlapping runs | Compaction scheduling, level metadata | Highest; overkill for single-node user store |
| B+ tree in-place page updates | O(page) per update | O(log n) pages | Fragmentation/free-list | Split/merge + COW/WAL page consistency | Highest correctness risk (rejected in Phase III, unchanged) |
| Incremental checkpoint (copy only dirty pages of the single run) | O(dirty pages) | 1 run | 2 generations | Page-level COW bookkeeping; directory/token index still rebuilt or patched | Moderate-high; token index remains O(dataset) |

Decision: **immutable segments with bounded compaction** (tiered,
single level of segments over one base run). A flush writes only the
overlay as a new immutable segment (data pages + token index +
tombstone file, same formats as Phase III) and atomically swaps a
manifest that lists base + segment generations. When the segment
count reaches a configurable bound (default 8) or segment records
exceed half the base, a full compaction merges base + segments +
overlay into a new base — the Phase III rewrite, but amortized over
K flushes instead of paid on every flush. This keeps the proven
formats and crash discipline, bounds read amplification to K+1 runs,
bounds disk to base + K segments + one previous generation set for
stale readers, and keeps memory bounded (segment directories are
overlay-sized; tombstone sets are overlay-capped).

Known costs, stated plainly: point lookup may probe several segment
token/data indexes; compaction still rewrites the dataset (amortized,
not eliminated); space amplification exists while segments accumulate;
token uniqueness must be checked across runs on write.

If sustained benchmarks show the single-level design is adequate for
the target workload (small servers, ≤ ~10k users, infrequent
checkpoints), keeping it simple remains the recommendation; segments
are justified only by measured sustained write amplification.

## Crash-consistency contract

Order per flush/compaction: write new generation files to `.tmp`,
fsync files, rename into place, fsync directory, write manifest to
`manifest.tmp`, fsync, atomic rename to `manifest.gs`, fsync
directory, only then truncate WAL and fsync it. Consequences:

- Crash before manifest rename: orphan generation files are ignored
  (and cleaned on next writable open); WAL still holds every
  acknowledged transaction.
- Crash after manifest rename, before WAL truncate: replay skips
  frames with seq ≤ manifest seq; nothing is double-applied.
- Acknowledged = WAL frame fsynced. No acknowledged transaction is
  ever silently discarded; corruption produces explicit errors and
  quarantine copies, originals untouched.
- Stale readers keep the previous generation set on disk until the
  next swap; cleanup never deletes the current or previous set.

## Durability equivalence for benchmarks

GrandStore: WAL append + fsync before ack; checkpoint files fsynced
before manifest rename; directory fsynced after renames.
SQLite tuned: WAL journal + synchronous=FULL. redb: default durable
commit. JSON: whole-file rewrite + fsync (no directory fsync after
rename in the harness — weaker, stated in results).

Stale-reader guarantee, precisely: a read-only opener keeps working
across one manifest swap (previous generation set retained). Across
further swaps its files may be cleaned up and reads then fail
explicitly with IO errors — never silently wrong data. Long-lived
readers must reopen periodically. This is a stated limitation, not
hidden behavior.
