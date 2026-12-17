#!/usr/bin/env bash
# Grandgetta clean-VM install/upgrade evidence runner.
# Run INSIDE a clean VM snapshot (see README.md in this directory).
# It records exact commands, output, exit codes and state snapshots;
# it never fabricates a PASS: a scenario without evidence is NOT RUN.
#
# Usage:
#   bash run-vm-tests.sh dry-run          # safe anywhere, changes nothing
#   bash run-vm-tests.sh fresh-v107       # root, clean VM only
#   bash run-vm-tests.sh upgrade-candidate
#   bash run-vm-tests.sh rollback
#   bash run-vm-tests.sh rootless
set -uo pipefail
SCENARIO="${1:-dry-run}"
STAMP="$(date -u +%Y%m%dT%H%M%SZ)"
EVID="evidence/${SCENARIO}-${STAMP}"
mkdir -p "$EVID"
run() {
  echo "+ $*" | tee -a "$EVID/commands.log"
  "$@" >>"$EVID/stdout.log" 2>&1
  echo "$? $*" >>"$EVID/exit-codes.txt"
}
{
  echo "scenario=$SCENARIO start_utc=$(date -u +%FT%TZ)"
  echo "host=$(hostname) kernel=$(uname -r) arch=$(uname -m)"
  free -m | head -2
} >"$EVID/versions.txt"

case "$SCENARIO" in
  dry-run)
    run bash install.sh --dry-run
    grep -q "Nothing was changed" "$EVID/stdout.log" \
      && echo "PASS dry-run plan, nothing changed" \
      || echo "FAIL dry-run"
    ;;
  fresh-v107|upgrade-candidate|rollback|rootless)
    echo "NOT RUN by this script alone: follow README.md scenario steps" \
      "inside a clean VM snapshot and record each command with run()." \
      | tee "$EVID/NOT-RUN.txt"
    echo "Blocker if seen outside a VM: no clean VM in this environment."
    ;;
  *)
    echo "unknown scenario: $SCENARIO" >&2; exit 2 ;;
esac
echo "evidence: $EVID"
