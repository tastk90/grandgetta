#!/usr/bin/env bash
# Phase IV sustained benchmarks. One engine per fresh process.
# Usage: bash run-phase4-benchmarks.sh [out.csv]
set -u
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH"
OUT="${1:-/tmp/grandstore-phase4-benchmarks.csv}"
BIN=./target/release/bench_sustained
cargo build --release --bin bench_sustained >/dev/null 2>&1 || { echo "build failed" >&2; exit 1; }
{
echo "engine,users,workload,checkpoints,ops,seed_ms,sustained_s,throughput_ops_s,op_p50_ms,op_p95_ms,op_p99_ms,op_max_ms,checkpoint_p50_ms,checkpoint_max_ms,reader_lookup_p99_us,reader_lookup_max_us,rss_kb,pss_kb,peak_rss_kb,cpu_ms,disk_start_bytes,disk_end_bytes,disk_max_bytes,write_bytes_total,write_bytes_per_op,space_amp,recovery_ms,compactions,segments_end"
# 100K: all engines, 100 checkpoints x 1000 ops, random x2 trials + skewed
for trial in 1 2; do
  for e in gs-seg gs-full sqlite-tuned redb; do
    "$BIN" "$e" 100000 100 1000 "$HOME/workspace/grandgetta-grandstore/bench-tmp/gs-p4-$e-100k-r$trial" random
  done
done
for e in gs-seg gs-full sqlite-tuned redb; do
  "$BIN" "$e" 100000 100 1000 "$HOME/workspace/grandgetta-grandstore/bench-tmp/gs-p4-$e-100k-skew" skewed
done
# JSON rewrites the whole file per op: reduced op count, labelled in report.
"$BIN" json 100000 10 100 $HOME/workspace/grandgetta-grandstore/bench-tmp/gs-p4-json-100k random
# 1M: 100 checkpoints x 1000 ops, random; gs-seg repeated
for e in gs-seg gs-full sqlite-tuned redb gs-seg; do
  "$BIN" "$e" 1000000 100 1000 "$HOME/workspace/grandgetta-grandstore/bench-tmp/gs-p4-$e-1m" random
done
"$BIN" gs-seg 1000000 100 1000 $HOME/workspace/grandgetta-grandstore/bench-tmp/gs-p4-gs-seg-1m-skew skewed
# 10M: GrandStore segmented only, reduced checkpoints (resource limit,
# labelled): seed + 10 checkpoints. Other engines materialize all
# users in RAM in this harness and exceed this VM's memory at 10M.
"$BIN" gs-seg 10000000 10 1000 $HOME/workspace/grandgetta-grandstore/bench-tmp/gs-p4-gs-seg-10m random
} > "$OUT"
echo "wrote $OUT" >&2
cat "$OUT"
