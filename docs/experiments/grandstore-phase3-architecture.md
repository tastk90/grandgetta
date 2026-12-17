# GrandStore Phase III — Bounded-Memory Architecture

Status: experimental research. Not integrated, not a release. Frozen
Grandgetta v1.0.8 candidate untouched.

## Problem

Phase II keeps the primary map and token index fully in RAM:
~946 MB RSS at 1M records vs ~271 MB for tuned SQLite. Memory must be
predictable and bounded by configuration, not by record count.

## Alternatives compared before implementation

| Design | Point lookup | Range/stream | Write path | Memory bound | Complexity / risk |
|---|---|---|---|---|---|
| Disk B+ tree (4/8 KiB pages, bounded page cache) | O(log n) page reads, cacheable | Native | Random page writes, splits, free-list, crash-consistent page updates need WAL/COW | Cache-configurable | Highest: split/merge, balancing, page reuse, fragmentation; easy to get subtly wrong |
| LSM-lite: sorted runs + sparse index + WAL overlay (chosen) | Binary search over sparse directory (RAM, ~1.2 B/record) + 1 page read; token index binary search on disk | Native streaming merge | Sequential WAL append; checkpoint = streaming merge rewrite | Overlay cap + page-cache cap + directory ~1.2 B/record | Moderate: single sorted run, no splits; checkpoint rewrites data file (write amplification on checkpoint, amortized by overlay size) |
| On-disk hash index | O(1) expected | No order; iteration = full scan | Bucket overflow/resize, poor locality | Bucket cache | Resize/rehash crash safety, no streaming order, token+name two tables |
| Sorted run + mmap | Fast | Native | Same as LSM-lite | OS page cache, not process-bounded; RSS accounting misleading | mmap + truncation = SIGBUS risk; unsafe; rejected for safe-Rust/bounded-RSS goals |
| Multi-level LSM (leveled/tiered) | Bloom + run search | Merge iterators | Compaction scheduling | Configurable | Overkill for single-node user store; compaction debt, space amplification |

Decision: **LSM-lite single sorted run**. Grandgetta's workload is
point lookup by name/token, incremental accounting updates, and full
streaming export — not arbitrary range writes. A B+ tree buys
in-place random updates we do not need at the price of the hardest
crash-consistency surface. Sorted-run checkpoint rewrite is the known
cost; it is sequential, streaming, and bounded-memory, and group
commit + overlay batching amortize it. This is a research decision
with measured trade-offs, not a claim of superiority over SQLite/redb.

## Chosen design

```mermaid
flowchart LR
  subgraph RAM["RAM (bounded)"]
    OV["Overlay map<br/>cap: entries/bytes"]
    DIR["Sparse directory<br/>first-key prefix per page<br/>~1.2 B/record"]
    PC["Page cache<br/>configurable 1-64 MiB, FIFO eviction"]
  end
  subgraph DISK["Disk (generation files)"]
    WAL["wal.gs<br/>CRC frames, fsync before ack"]
    DATA["data.&lt;gen&gt;.gs<br/>4 KiB pages, per-page CRC32"]
    TOK["token.&lt;gen&gt;.gs<br/>sorted 80 B entries"]
    MAN["manifest.gs<br/>atomic rename, CRC, gen+seq"]
  end
  W[Writer] -->|append+fsync| WAL
  W --> OV
  R[Reader] --> OV
  R --> DIR --> PC --> DATA
  R -->|token| PC --> TOK
  OV -->|checkpoint: streaming merge| DATA
  OV -->|external merge sort| TOK
  DATA & TOK -->|fsync, then| MAN
```

- **Pages**: fixed 4 KiB (8 KiB selectable at creation), header with
  record count + CRC32 over page body. Compact binary records: token
  and UUID stored as raw bytes, counters as varints (~74 B synthetic
  record vs ~172 B Phase II snapshot record).
- **Sparse directory**: first/last-key prefixes (24 B each) + page number per
  page, stored at the end of the data file, loaded at open. At ~55
  records/page this is ~1.2 B/record — 0.6 MB at 1M. It is reported
  separately from the page cache and is the one structure that still
  grows with n, sublinearly per record.
- **Page cache**: hard byte cap, configurable 1–64 MiB, FIFO
  eviction, shared by data and token pages. Cache accounting is
  exact (pages × page_size); eviction never writes back (pages are
  immutable between checkpoints).
- **Overlay**: recent puts/deletes/accounting results in a bounded
  map; exceeding the entry cap triggers checkpoint inside the
  transaction, after the WAL fsync. Reads check overlay first.
- **Token index**: sorted fixed 80 B entries (32 B hash + name),
  binary search with page-cache reads; rebuilt at checkpoint by
  chunked external merge sort (bounded run buffer), never holding
  all entries in RAM.
- **WAL**: same CRC frame discipline as Phase II. Ack only after
  fsync. Torn tail = uncommitted, discarded; valid frame after
  corruption = explicit error + quarantine copy, original untouched.
- **Checkpoint atomicity**: write `data.<gen+1>`/`token.<gen+1>`,
  fsync files, fsync directory, atomically rename manifest, fsync
  directory, only then truncate WAL. Crash before manifest rename:
  old generation + full WAL replay. Crash after: new generation,
  WAL frames ≤ manifest seq ignored.
- **Corruption**: page CRC mismatch, manifest CRC mismatch, token
  entry inconsistency, and mid-WAL corruption are explicit errors.
  Committed data is never silently discarded.
- **Streaming**: iteration and bulk import are streaming; bulk import
  requires name-sorted input (documented) and never holds all
  records in RAM.

## Targets (research, not requirements)

<32 MB RSS at 1M records; cache configurable 1–64 MiB; <200 KB
added binary where practical; durability equal to Phase II
(fsync-before-ack, directory fsync); safe Rust, zero new
dependencies; no full load of records or indexes.

## Known limitations

- Checkpoint rewrites the whole data+token files: write
  amplification is checkpoint-size / overlay-size; small overlays on
  huge stores are expensive. Incremental checkpointing is future work.
- Directory still grows ~1.2 B/record.
- Single writer; readers share the page cache behind a lock.
- CRC32 detects corruption, it does not authenticate.
- Hardware power-loss behaviour NOT VERIFIED.
