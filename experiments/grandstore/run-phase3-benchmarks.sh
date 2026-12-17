#!/usr/bin/env bash
# Phase III: every engine/size in an independent fresh process.
# Bench dir on workspace filesystem (btrfs), NOT tmpfs.
# Durability: fsync-before-ack for GrandStore/paged; SQLite tuned =
# WAL + synchronous=FULL; redb default durable commit; JSON atomic
# rename + fsync (no directory fsync in Phase I harness — noted).
set -u
cd "$(dirname "$0")"
BIN=target/release/bench_one
OUT="${1:-/tmp/grandstore-phase3.csv}"
EXTRA="${OUT%.csv}-extra.txt"
: > "$EXTRA"
echo "engine,users,seed_ms,update_p50_ms,update_p95_ms,update_p99_ms,lookup_p50_us,throughput_ops_s,rss_kb,pss_kb,peak_rss_kb,cpu_ms,disk_bytes,write_bytes_per_update,startup_ms" > "$OUT"
run() { # engine users ops [env...]
  local e=$1 n=$2 ops=$3; shift 3
  echo "== $e $n $*" >&2
  env "$@" timeout 900 "$BIN" "$e" "$n" "$ops" "$HOME/workspace/gs-bench3-$e-$n" >>"$OUT" 2>>"$EXTRA" \
    || echo "$e,$n,FAILED" >> "$OUT"
  rm -rf "$HOME/workspace/gs-bench3-$e-$n"
}
for n in 1000 10000 100000; do
  for e in json sqlite-tuned redb grandstore grandstore-paged grandstore-paged-8k; do
    run "$e" "$n" 30
  done
  run grandstore-paged-group "$n" 500
done
# 1M records: the bounded-memory target size.
for e in sqlite-tuned redb grandstore grandstore-paged; do
  run "$e" 1000000 10
done
run grandstore-paged-group 1000000 500
# Cache-size sweep at 1M (label via extra file; CSV engine renamed).
for mb in 1 64; do
  echo "== grandstore-paged cache=${mb}MB 1000000" >&2
  GS_CACHE_MB=$mb timeout 900 "$BIN" grandstore-paged 1000000 10 "$HOME/workspace/gs-bench3-cache$mb" 2>>"$EXTRA" \
    | sed "s/^grandstore-paged,/grandstore-paged-cache${mb}mb,/" >> "$OUT" \
    || echo "grandstore-paged-cache${mb}mb,1000000,FAILED" >> "$OUT"
  rm -rf "$HOME/workspace/gs-bench3-cache$mb"
done
cat "$OUT"
