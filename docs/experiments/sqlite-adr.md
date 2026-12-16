# ADR (experimental): user storage — JSON vs SQLite

Status: research proposal for a possible v1.1.0. Not implemented in
the v1.0.8 candidate; JSON remains the production default.
Evidence: `experiments/sqlite-storage` benchmarks + failure
injection (see research report). Synthetic data only.

## Context

Production storage is a single `users.json`, whole-file rewrite per
mutation, flock-serialized, atomic rename. The panel crate is
zero-dependency by design. Question: does SQLite improve
reliability/concurrency/accounting enough to justify its cost?

## Findings (summary)

- Update latency: JSON grows linearly (41µs @1 user → 5.4ms @10k,
  p50); SQLite-WAL flat ~29µs at every size. Crossover ≈ 50–100
  users; at 10k SQLite is ~187× faster per accounting update.
- Concurrent writers (10 clients): JSON 141 updates/s @10k users
  (serialized whole-file rewrite) vs SQLite-WAL ~20k/s (one
  connection per client). At ≤100 users both are >8k/s.
- Lookup: JSON in-memory scan is faster below ~5k users
  (0.2–19µs vs SQLite ~13–15µs indexed); SQLite wins at 10k.
- Binary size (experiment binary, same profile): JSON-only
  441,704 B; +system SQLite 510,880 B (+69 KB, runtime libsqlite3
  required, dev package needed to build); +bundled SQLite
  1,532,952 B (+1.09 MB, +247%). Against the 1.21 MB panel binary,
  bundled would roughly double it; system adds ~6% but breaks
  single-static-binary portability (musl/rootless/weak servers).
- Memory: selftest peak RSS 11,416 KB (JSON) vs 11,604 KB
  (bundled) — overhead ≈ +188 KB, negligible. Bench-process RSS
  figures in the CSV are cumulative across backends and must not
  be read as per-backend RSS.
- Disk: SQLite-WAL files larger at small N (WAL not checkpointed:
  ~0.9 MB @50 users vs JSON 13 KB); at 10k, 6.5 MB vs 2.6 MB.
- Reliability: both backends passed kill-9-during-write ×5,
  corruption detection, concurrent exact counters, migration
  idempotence/malformed rejection. JSON's atomic rename is already
  crash-safe; SQLite adds multi-record transactions and indexed
  queries, not basic safety JSON lacks.
- Memory caps: selftest passed under real systemd MemoryMax
  128/256/512 MB for both (storage-only, not full-stack).

## Options

A. Keep JSON primary. Simplest, zero-dep, proven at realistic
   panel scale (tens–hundreds of users). Weakness only bites at
   thousands of users with frequent accounting writes.
B. SQLite primary in a future release. Best scale/concurrency,
   but bundled doubles binary size; system breaks portability.
C. Both backends behind the abstraction. Maintenance cost of two
   storage paths forever; justified only if large deployments
   actually appear.

## Recommendation

**A for now, with the abstraction kept ready.** At Grandgetta's
target scale (weak servers, small panels) JSON's measured costs
are negligible and its reliability already passes the same failure
injection. Revisit C (opt-in SQLite, bundled, WAL) only when a
real deployment exceeds ~1,000 users or accounting write rate
makes the O(N) rewrite measurable in production. Do not adopt
system-SQLite linking: it trades away the single-binary,
rootless, musl portability that defines the project.

Platforms: Linux amd64 tested. ARM64, musl, Windows NOT VERIFIED.
