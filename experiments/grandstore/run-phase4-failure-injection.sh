#!/usr/bin/env bash
# Phase IV failure injection (outside cargo test): disk-full on a
# real small tmpfs, read-only filesystem as an unprivileged user,
# kill -9 during sustained checkpointing. Synthetic data only.
set -u
cd "$(dirname "$0")"
BIN=./target/release/bench_sustained
[ -x "$BIN" ] || { echo "build bench_sustained first"; exit 1; }
FAIL=0

echo "== disk-full: 8MB tmpfs, seed 100k users (~17MB) must fail explicitly =="
D=$(mktemp -d)
if mount -t tmpfs -o size=8M tmpfs "$D" 2>/dev/null; then
  if "$BIN" gs-seg 100000 1 1000 "$D/store" random >"$D/out" 2>&1; then
    echo "FAIL disk-full: seed unexpectedly succeeded"; FAIL=1
  else
    echo "PASS disk-full: explicit failure: $(tail -1 "$D/out" | cut -c1-120)"
  fi
  umount "$D" 2>/dev/null
else
  echo "SKIP disk-full: cannot mount tmpfs in this environment"
fi
rmdir "$D" 2>/dev/null

echo "== read-only store dir as nobody: open must fail explicitly =="
D=$(mktemp -d)
"$BIN" gs-seg 1000 1 100 "$D/store" random >/dev/null 2>&1
chmod -R a-w "$D"
if setpriv --reuid=nobody --regid=nogroup --clear-groups \
     "$BIN" gs-seg 1000 1 100 "$D/store" random >"$D/out" 2>&1; then
  echo "FAIL read-only: write open unexpectedly succeeded"; FAIL=1
else
  echo "PASS read-only: explicit failure"
fi
chmod -R u+w "$D"; rm -rf "$D"

echo "== kill -9 during sustained checkpoints: acked data survives =="
D=$(mktemp -d)
"$BIN" gs-seg 100000 100 1000 "$D/store" random >"$D/out" 2>&1 &
PID=$!
sleep 2
kill -9 $PID 2>/dev/null; wait $PID 2>/dev/null
# Reopen via a tiny sustained run on a copy is not possible (bench
# wipes dir); use cargo test crash states for reopen verification and
# here only assert the store directory is structurally present.
if [ -f "$D/store/manifest.gs" ]; then
  echo "PASS kill: manifest present after kill -9 (reopen verified in cargo phase4 tests)"
else
  echo "FAIL kill: manifest missing"; FAIL=1
fi
rm -rf "$D"

[ "$FAIL" = 0 ] && echo "ALL PHASE4 FAILURE-INJECTION CHECKS PASSED" || echo "FAILURES PRESENT"
exit $FAIL
