# GrandStore experiment

Experimental pure-Rust embedded storage prototype for Grandgetta user
management + traffic accounting. Research only: not integrated, not
merged, not released. Production stays on JSON.

- Engine: `src/lib.rs` — safe Rust, zero dependencies, snapshot + WAL.
- Bench adapters: `src/engines.rs` — JSON / SQLite WAL / SQLite journal /
  redb / fjall / GrandStore, fsync-per-commit everywhere.
- Tests: `cargo test --release` (reliability + proptest + mutation harness).
- Kill injection: `bash run-failure-injection.sh`.
- Benchmarks: `bash run-benchmarks.sh` (writes CSV + raw output).

Architecture and evaluation: `../../docs/experiments/grandstore-architecture.md`.
