#!/usr/bin/env bash
# Power-loss simulation: kill -9 during writes x5; committed seqs must survive.
set -euo pipefail
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH"
cargo build --release --bin kill_writer 2>&1 | tail -1
for run in 1 2 3 4 5; do
  dir=$(mktemp -d /tmp/gs-kill-XXXXXX)
  ./target/release/kill_writer "$dir" > "$dir/log.txt" 2>&1 &
  pid=$!
  sleep 0.3
  kill -9 "$pid" || true
  wait "$pid" 2>/dev/null || true
  last=$(tail -1 "$dir/log.txt" | awk '{print $3}')
  # Verify via a fresh open: used_bytes must be >= last committed count
  # (may be last+1 if commit fsynced before print).
  out=$(./target/release/kill_writer "$dir" verify)
  echo "run=$run printed_committed=$last $out"
  used=$(echo "$out" | sed -n 's/.*used=\([0-9]*\).*/\1/p')
  if [ "$used" -lt "$last" ]; then echo "FAIL committed data lost run=$run"; exit 1; fi
  rm -rf "$dir"
done
echo "kill-writer runs completed (see reliability tests for reopen assertions)"
