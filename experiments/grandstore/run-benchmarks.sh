#!/usr/bin/env bash
# Reproducible benchmark: JSON vs SQLite WAL/journal vs redb vs fjall vs GrandStore.
# Durability: fsync-per-commit on every engine (see src/engines.rs).
set -euo pipefail
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH"
export GS_BENCH_DIR="${GS_BENCH_DIR:-$HOME/workspace/grandgetta-grandstore/bench-tmp}"
mkdir -p "$GS_BENCH_DIR"
OUT="${1:-$HOME/workspace/your_files/grandgetta-grandstore-benchmarks.csv}"
RAW="${2:-$HOME/workspace/your_files/grandgetta-grandstore-benchmark-raw.txt}"
echo "engine,users,metric,value" > "$OUT"
: > "$RAW"
cargo build --release 2>&1 | tail -1
for engine in json sqlite-wal sqlite-journal redb fjall grandstore; do
  for users in 1 10 50 100 500 1000 10000 100000; do
    repeats=3; [ "$users" -ge 10000 ] && repeats=1
    # JSON at 100k: every update rewrites ~28MB; still measured, 50 samples.
    ./target/release/bench "$engine" "$users" "$repeats" "$OUT" >> "$RAW" 2>&1
    echo "done $engine $users"
  done
done
# Binary sizes per engine (minimal bins, LTO+strip).
for b in size-json size-grandstore size-sqlite size-redb size-fjall; do
  sz=$(stat -c%s "target/release/$b")
  echo "${b#size-},0,binary_bytes,$sz" >> "$OUT"
  echo "$b bytes=$sz sha256=$(sha256sum target/release/$b | cut -d' ' -f1)" >> "$RAW"
done
echo "CSV: $OUT  RAW: $RAW"
