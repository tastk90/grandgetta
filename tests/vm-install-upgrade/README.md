# Clean-VM install / upgrade test plan — UNPUBLISHED, prepared 2026-12-17

Status: **prepared, NOT RUN on a clean VM yet.** As of preparation, the
agent environment has `systemd-nspawn` but no machine rootfs image, no
docker/podman, and no `/dev/kvm` (no qemu). A namespace/container run is
**not** a VM result and must never be reported as one. The dry-run steps
below were executed locally; every real install step is NOT RUN with the
blocker named.

## Environment required

- Clean VM snapshot (revert between scenarios): Ubuntu 24.04 x86_64,
  1 vCPU, 1 GB and 512 MB variants, no prior Grandgetta/3x-ui state,
  root SSH, outbound HTTPS to GitHub.
- Record: VM image/hash, kernel, RAM, disk, start/end UTC, operator.
- Evidence dir per scenario: `evidence/<scenario>-<utc>/` containing
  `commands.log` (exact commands), `stdout.log`, `exit-codes.txt`,
  `systemctl-status.txt`, `health.json`, `versions.txt`, screenshots
  only if a UI claim is made.

## Scenarios (exact commands, expected output, pass/fail)

### A. Fresh install v1.0.7 (stable)
```
curl -fsSL https://raw.githubusercontent.com/tastk90/grandgetta/v1.0.7/install.sh -o /tmp/install.sh
sha256sum /tmp/install.sh            # record; compare with release SHA256SUMS
GAK_DRY_RUN=1 bash /tmp/install.sh   # expect: plan + "Nothing was changed."
bash /tmp/install.sh                 # root; expect exit 0
grandgetta --version                 # expect: grandgetta 1.0.7 (rust core)
curl -s http://127.0.0.1:<panel-port>/api/health   # expect honest JSON, panel running
systemctl is-active grandgetta x-ui  # expect: active / active (names per install log)
```
PASS: exit 0, version exact, health panel=running, no checksum warning
left unaddressed. FAIL: any 404, unverified download accepted silently,
version mismatch, service inactive.

### B. Upgrade v1.0.7 -> v1.0.8 candidate (only after soak + approval)
```
grandgetta backup create             # record archive path + sha256, mode 0600
grandgetta update check              # expect: candidate reported, stable pin respected
GAK_REPO_REF=<candidate-ref> GAK_REPO_SHA256=<pin> bash install.sh
grandgetta --version                 # expect: grandgetta 1.0.8 (rust core)
# users/configs preserved: compare user count + one subscription fetch
curl -s http://127.0.0.1:<panel-port>/api/health
```
PASS: users/counters/expiry preserved, health honest, backup exists.
FAIL: data loss, silent config reset, version not exact.

### C. Rollback to v1.0.7
```
grandgetta update rollback           # or restore pre-upgrade backup
grandgetta --version                 # expect: 1.0.7
curl -s http://127.0.0.1:<panel-port>/api/health
```
PASS: version + data back, services active. FAIL: mixed-version state.

### D. Uninstall
Follow the documented uninstall path in the repo at test time; verify
services removed/disabled, ports closed (`ss -ltnp`), data dir state
matches the documented promise (kept or removed — record which).
PASS: no orphan service/port. FAIL: leftovers contradicting docs.
Note: no official uninstall was verified in earlier audits — if still
absent, record BLOCKED, do not invent one.

### E. Rootless install (unprivileged user)
```
useradd -m ggtest && su - ggtest
bash scripts/gak_user_mode.sh init   # per docs; record exact output
# start panel on loopback, curl health, stop cleanly
```
PASS: panel health OK as non-root, files under user home only.
FAIL: root required where docs claim rootless.

### F. Failure cases
- Corrupted download (flip a byte): installer must abort on checksum.
- No network mid-install: must fail loudly, no half-claimed success.
- Re-run installer over existing install: idempotent or explicit refusal.

## Evidence capture
`run-vm-tests.sh` wraps each scenario: tees stdout/stderr, records exit
codes and timestamps, snapshots `systemctl status`, health JSON and
versions into the evidence dir. Run it inside the VM, copy evidence out,
and attach raw files to the validation report. Never summarise a
scenario as PASS without its evidence dir.

## What was run during preparation (2026-12-17, agent VM — NOT a clean VM)
- `bash install.sh --dry-run` locally: plan printed, nothing changed.
- Container/VM availability check: systemd-nspawn present, no rootfs
  image, no docker/podman, no /dev/kvm → scenarios A–F NOT RUN,
  blocker: no clean VM available in this environment.
