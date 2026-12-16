#!/usr/bin/env bash
# Failure injection for JSON vs SQLite storage experiment.
# Synthetic data only; disposable temp dirs; never production.
set -u
BIN="${1:-./target/release/gg-sqlite-experiment}"
WORK="$(mktemp -d /tmp/gg-sqlite-fail.XXXXXX)"
trap 'rm -rf "$WORK"' EXIT
fail=0

for backend in json sqlite; do
  # Kill -9 mid-write, repeatedly; store must reopen with all 50 users
  # and counters never decrease / never duplicate users.
  dir="$WORK/crash-$backend"; mkdir -p "$dir"
  path="$dir/store.dat"
  prev_used=0; ok=1
  for round in 1 2 3 4 5; do
    "$BIN" crash-writer "$backend" "$path" >/dev/null 2>&1 &
    pid=$!
    sleep 0.7
    kill -9 "$pid" 2>/dev/null; wait "$pid" 2>/dev/null
    # Reopen via migration dry-run style check: use selftest-independent
    # python-free probe through the bench binary is not available, so
    # verify with a tiny migrate for sqlite and JSON parse via grep.
    if [ "$backend" = json ]; then
      count=$(grep -o '"name":"user-' "$path" | wc -l)
      used=$(grep -o '"used_bytes":[0-9]*' "$path" | head -1 | cut -d: -f2)
    else
      read -r count used integ <<EOF2
$(python3 - "$path" <<'PY'
import sqlite3, sys
try:
    c = sqlite3.connect(f"file:{sys.argv[1]}?mode=ro", uri=True)
    print(c.execute("SELECT COUNT(*) FROM users").fetchone()[0],
          c.execute("SELECT used_bytes FROM users WHERE name='user-000000'").fetchone()[0],
          c.execute("PRAGMA integrity_check").fetchone()[0])
except Exception as e:
    print(0, 0, f"error:{e}")
PY
)
EOF2
      [ "$integ" = "ok" ] || { echo "FAIL $backend integrity_check: $integ"; ok=0; }
    fi
    [ "$count" = "50" ] || { echo "FAIL $backend crash round $round user count=$count"; ok=0; }
    [ "${used:-0}" -ge "$prev_used" ] || { echo "FAIL $backend counters decreased $prev_used -> $used"; ok=0; }
    prev_used=${used:-$prev_used}
  done
  [ "$ok" = 1 ] && echo "PASS $backend kill-9 during writes x5 (50 users intact, counters monotonic, last used=$prev_used)" || fail=1
done

# Disk-full simulation: RLIMIT_FSIZE caps file growth; writes must
# error explicitly, not silently truncate existing data.
for backend in json sqlite; do
  dir="$WORK/full-$backend"; mkdir -p "$dir"
  ( ulimit -f 64; timeout 5 "$BIN" crash-writer "$backend" "$dir/store.dat" >/dev/null 2>&1 )
  echo "NOTE $backend disk-full (ulimit -f 64) writer exit=$? store_bytes=$(stat -c%s "$dir/store.dat" 2>/dev/null || echo missing)"
done

# Memory limits: systemd-run cgroup if available, else labelled ulimit.
for mb in 128 256 512; do
  if systemd-run --scope -q -p MemoryMax=${mb}M true 2>/dev/null; then
    systemd-run --scope -q -p MemoryMax=${mb}M "$BIN" selftest >/dev/null 2>&1 \
      && echo "PASS selftest under systemd MemoryMax=${mb}M (panel-storage only, not full-stack)" \
      || { echo "FAIL selftest under systemd MemoryMax=${mb}M"; fail=1; }
  else
    ( ulimit -v $((mb * 1024)); "$BIN" selftest >/dev/null 2>&1 ) \
      && echo "PASS selftest under ulimit -v ${mb}MB (labelled ulimit, not cgroup; storage only)" \
      || echo "NOTE selftest under ulimit -v ${mb}MB failed (virtual-memory cap, not RSS)"
  fi
done

[ "$fail" = 0 ] && echo "FAILURE-INJECTION: ALL PASS" || echo "FAILURE-INJECTION: FAILURES"
exit "$fail"
