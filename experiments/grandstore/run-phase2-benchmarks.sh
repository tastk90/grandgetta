#!/usr/bin/env bash
# Phase II: every engine/size in an independent fresh process.
# Bench dir on the workspace filesystem (btrfs), NOT tmpfs.
set -u
cd "$(dirname "$0")"
BIN=target/release/bench_one
OUT="${1:-/tmp/grandstore-phase2.csv}"
echo "engine,users,seed_ms,update_p50_ms,update_p95_ms,update_p99_ms,lookup_p50_us,throughput_ops_s,rss_kb,pss_kb,peak_rss_kb,cpu_ms,disk_bytes,write_bytes_per_update,startup_ms" > "$OUT"
for n in 1000 10000 100000; do
  for e in json sqlite-wal sqlite-tuned sqlite-journal redb grandstore grandstore-group; do
    ops=30; [ "$e" = grandstore-group ] && ops=500
    echo "== $e $n" >&2
    timeout 600 "$BIN" "$e" "$n" "$ops" "$HOME/workspace/gs-bench-$e-$n" >> "$OUT" || echo "$e,$n,FAILED" >> "$OUT"
    rm -rf "$HOME/workspace/gs-bench-$e-$n"
  done
done
# 1M records where resources permit (JSON included with few update ops).
for e in grandstore sqlite-tuned redb json; do
  ops=10; [ "$e" = json ] && ops=3
  echo "== $e 1000000" >&2
  timeout 900 "$BIN" "$e" 1000000 "$ops" "$HOME/workspace/gs-bench-$e-1m" >> "$OUT" || echo "$e,1000000,FAILED" >> "$OUT"
  rm -rf "$HOME/workspace/gs-bench-$e-1m"
done
cat "$OUT"
