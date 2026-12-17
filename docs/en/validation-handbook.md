# Validation handbook

How Grandgetta measures itself, what has actually been measured, and
what has not. This is the evidence record behind every number quoted
in the README, the website, and announcements. If a number is not in
here (or in the raw evidence it points to), it must not be quoted.

Companion documents: [benchmark.md](benchmark.md) explains how to run
the benchmark script; [test-matrix.md](test-matrix.md) lists what the
acceptance checks cover. This handbook records the results.

## Version state at time of writing

- **Public stable: v1.0.7.** This is the only released version users
  should install.
- **v1.0.8: experimental, NO-GO.** It exists on stabilization branches
  (frozen candidate `a934f6c`), has no tag and no GitHub Release, and
  must not be described as released, stable, or recommended.
- Every measurement below is labelled with the version/commit it came
  from. A v1.0.8 experimental result is never evidence about v1.0.7,
  and vice versa, unless the entry says both were measured.

## Status vocabulary

Every result uses exactly one of these words. They are not
interchangeable, and none of them may be upgraded in retelling.

| Status | Meaning |
|---|---|
| PASS | The check ran, on the stated commit and environment, and met its stated criterion. |
| FAIL | The check ran and did not meet its criterion. Failures stay in this record after they are fixed, with the fix noted. |
| SKIP | The check did not run in that environment (missing tool, offline, not applicable). SKIP is never a pass. |
| BLOCKED | The check could not run because the environment lacks something essential (privileges, hardware, a VM). The blocker is named. |
| INTERRUPTED | The check started but was cut off before its planned duration (e.g. the host rebooted). An interrupted run proves neither stability nor instability, and interrupted runs are never added together to fake a longer run. |
| RUNNING | The check is in progress at time of writing. A running check has no result yet; quoting it as successful before it finishes is forbidden. |
| NOT VERIFIED | No measurement exists. The honest answer is "we don't know yet". |

## Scope vocabulary: panel vs engine vs full-stack

Most inflated claims in this space come from mixing these three
scopes. Every measurement here states its scope.

- **Panel only** — the Grandgetta binary (`grandgetta serve`) alone:
  its RSS, CPU, startup, health endpoint. This says nothing about
  proxy throughput or total deployment memory. Narrower still is
  **CLI only** (e.g. `version` / `toggles --json` under a memory
  cap): that does not even start the serving panel and must never
  be reported as a panel result.
- **Engine** — a proxy core (sing-box or Xray) running a
  Grandgetta-generated config, measured on its own: connection
  success, counters, engine RSS.
- **Full-stack** — panel + engine + Tor (where enabled) + OS overhead
  together on one machine, under a real memory cap, serving real
  traffic. **No full-stack measurement at 128 MB exists.** In
  particular, there is no claim that the full stack fits or performs
  in 128 MB. Panel-only numbers must never be quoted as full-stack
  numbers.

## Current evidence snapshot (v1.0.8 experimental candidate)

Frozen candidate commit: `a934f6c`. The experimental candidate
binary is roughly ~1.2 MB. Exact final-candidate binary size/hash
and RSS figures previously recorded here have been **removed as
unverified-in-repo**: no raw evidence for them (hardware, kernel,
date, raw output) is committed in this repository, so under the
rules at the end of this handbook they must not be quoted until
that evidence is committed. The soak runs below therefore identify
their binaries by run and start time, not by an unverified hash.

### Automated tests and CI

| Check | Scope | Result | Evidence / notes |
|---|---|---|---|
| `cargo test` (Rust unit/regression) | Panel code | PASS — 115/115 | Final-audit recovery round; earlier rounds were 90/90, then 92/92, growing as regression tests were added. |
| CI on `a934f6c` | Whole repo | PASS — 11 checks success (including CodeQL scanning), 1 skipped | The skipped check is `attest-rc`, skipped **by design** on pull requests; attestation on `workflow_dispatch` remains unproven and must not be claimed. One earlier acceptance run flaked red on identical code before the final green run; that flake is part of the record. |
| Memory-cap tests 128/256/512 MB | CLI only | PASS in CI under `systemd-run` | **CLI-only scope:** under each cap only `grandgetta version` and `grandgetta toggles --json` ran — not `serve`, not the serving panel, no engine, no Tor. This does **not** prove the panel, let alone panel + engine + Tor, fits or performs in 128 MB; no full-stack 128 MB claim is made. An earlier local attempt could only apply labelled `ulimit -v` virtual-memory caps (real cgroup cap BLOCKED locally); the CI `systemd-run` result supersedes it for the CLI scope only. |
| sing-box 1.14.9 official-build compatibility | Engine | PASS (after fix) | See failure history below. Per-user sing-box counters on the official build: NOT RUN — the capability (`with_v2ray_api`) is absent from that build; reported explicitly, never faked. |
| Xray real traffic, counters, cap revocation, expiry | Engine | PASS | Official Xray 26.11.9, local loopback: real VLESS traffic, counter advanced, expired user excluded, traffic cut after cap even after engine restart. Loopback only; says nothing about carrier networks. |

### Panel measurements — historical, patched-engine, and final candidate kept separate

Three different things are recorded here and must not be conflated:

1. **Historical measurements** (earlier builds, with the comparison
   below). These are the only panel/engine RSS figures quoted.
2. **Patched-engine measurements**: the sing-box figure below was
   measured on a labelled test copy with `v2ray_api` removed. It is
   not a measurement of an official sing-box build.
3. **Final v1.0.8 candidate**: exact idle/peak RSS and exact binary
   size/hash figures for the final candidate are **unverified-in-repo
   and removed** — their raw evidence (hardware, kernel, date, raw
   output) is not committed here, so they must not be quoted until
   it is. Only the approximate experimental binary size (~1.2 MB,
   experimental/unreleased) is stated.

Historical same-conditions comparison (240 requests / 24 threads,
RSS sampled every 10 ms, loopback, panel process only) measured the
then-current 1.0.8 development panel peak RSS at
3,840 / 3,916 / 4,728 KB for 1/10/50 users (idle
3,076 / 3,116 / 3,188 KB) against public v1.0.7 at
3,652 / 3,792 / 4,376 KB peak (idle 2,972 / 3,036 / 3,024 KB) — i.e.
roughly 100–350 KB more RSS for that 1.0.8 development build, CPU
roughly equal. Engine peak RSS in that historical run: Xray
31,764 / 33,384 / 38,572 KB and sing-box (**patched test copy
without `v2ray_api` — see failure history; not an official build**)
55,816 / 56,624 / 58,944 KB, connection success
4/4, 40/40, 200/200 on loopback. These are loopback figures on one
local Linux machine; they do not transfer to ARM64, to weak VPS
hardware, or to any carrier network.

For binary-size context, earlier builds measured 1,134,728 B (base
`3671a12`) and 1,165,672 B (earlier stabilization branch); growth
came from streaming SHA-256/HMAC, attestation/manifest checks, and
audit fixes — not new dependencies (the Rust core remains
zero-dependency).

### Soak history (preserved in full, including failures)

A soak only counts if it runs uninterrupted for its full planned
duration on the exact binary being claimed. Interrupted runs are
listed, never merged, and never rounded up to a pass.

| Run | Binary / commit | Started (UTC) | Planned end (UTC) | Status |
|---|---|---|---|---|
| Local run 1 | older build, sha256 `c1d95813…698c` | 2026-12-16T12:27:01Z | +24 h | **INTERRUPTED** — environment reboot (~12:47Z; 21 OK / 0 FAIL before death). Not a panel failure, not a pass. |
| Local run 2 | older build | 2026-12-16T12:53:15Z | +24 h | **INTERRUPTED** — environment reboot. |
| Local run 3 | older build | 2026-12-16T15:05:32Z | +24 h | **INTERRUPTED** — environment reboot; last log 2026-12-16T17:00:37Z, ok=116 / fail=0. |
| Stable-infra run | candidate `f739d2c`, binary sha256 `e714fb71…d2a` | 2026-12-16T20:42:20Z | 2026-12-17T20:42:20Z | **RUNNING** at time of writing — isolated, loopback, memory/CPU capped, production services untouched. No result until it finishes. |
| Final-binary run | frozen candidate binary (exact size/hash unverified-in-repo, see above) | 2026-12-16T21:24:54Z | 2026-12-17T21:24:54Z | **RUNNING** at time of writing — isolated, loopback only. No result until it finishes. |

Until a run finishes and its log tail is verified, the correct
statement is: "the 24-hour soak has not yet completed; earlier
attempts were interrupted by host reboots; two runs are in progress."
Any shorter version that sounds like success is a misquote.

### Failure history (kept, not deleted)

- **sing-box 1.14.9 official build, first contact: FAIL.** The
  unmodified generated server config would not start
  (`v2ray_api is not included in this build`), and the generated
  privacy client config used a legacy DNS format plus a metadata
  field the engine rejects. Traffic passed only on patched, labelled
  test copies — those were explicitly **not** counted as product
  passes. Fix: capability detection for `v2ray_api` with explicit
  failure instead of silently disabling traffic accounting/quota,
  typed DNS servers, metadata moved out of the engine config.
  Verified afterwards with the official engine, including a
  dead-proxy negative control that must fail (no bypass). Per-user
  counters on the official build remain NOT RUN (capability absent).
- **Browser acceptance CI hang: FAIL, then fixed.** The panel's token
  `prompt()` modal blocked headless Chrome forever and the script had
  no wall-clock timeout. Fixed with a CDP driver, real timeout, and
  FAIL (never SKIP) when Chrome exists but misbehaves; negative
  controls (broken/fake/hanging Chrome) all FAIL as required.
- **Audit findings still open:** GG-04 (Go fallback core is
  experimental/panel-only; full parity with Rust not achieved —
  mitigated by explicit labelling and opt-in only), GG-59
  (env-as-state root cause remains; mitigated with locked snapshots),
  GG-71 (Go core has no user management/accounting; explicit 501 and
  honest health instead of pretending). These are part of why v1.0.8
  is NO-GO.

### Blocked / not verified (no claim may be made)

| Area | Status | Why |
|---|---|---|
| DNS leak check with packet capture | BLOCKED | No `tcpdump` / `CAP_NET_RAW` in the test environment. Config-level DNS detour assertions pass, and resolver observation through the proxy was done on a labelled test copy, but neither is packet capture. No "no DNS leak" claim is made. |
| Clean-VM install / upgrade / rollback / uninstall | BLOCKED | Only clean-prefix + namespace tests ran (dry-run, prefix install, health, binary rollback, prefix removal). A real VM/host install with root, systemd, apt and firewall changes has not been run. |
| ARM64 hardware | NOT VERIFIED | ARM64 release binaries build in CI; no idle-RSS, startup, or acceptance result exists from real ARM64 hardware. x86_64 numbers do not transfer. |
| Windows | NOT VERIFIED | Windows CSPRNG/installer code exists; it has not been tested on Windows. Windows support is experimental. |
| Iran carrier behaviour | NOT VERIFIED | No ping, throughput, or config-survival figure for Iranian carriers is claimed from outside those networks. |
| Real protocol handshakes (Hysteria2, WireGuard, Reality, WS+TLS) | NOT VERIFIED by benchmark | Config generation, a TCP connect, a 101 upgrade, or a checker "unverified" is not a working protocol. Only a real client completing a real connection counts, per protocol, per network. |
| Full-stack 128 MB endurance | NOT VERIFIED | Only CLI-only memory-cap tests pass in CI (above: `version` + `toggles --json` under 128/256/512 MB caps). The serving panel, and panel + engine + Tor together under a 128 MB cap serving traffic, have not been measured. |
| Independent security audit | NOT DONE | Internal audit rounds (GG-01…GG-71) exist and are recorded in `AUDIT-v1.0.8.md`; that is not an independent audit and must not be called one. |

## How to reproduce

```bash
bash tests/benchmark.sh     # binary size / idle RSS / startup (panel scope)
bash tests/acceptance.sh    # acceptance checks; short health loop defaults to 60 s
GG_BIN=/path/to/grandgetta GG_SOAK_HOURS=24 bash tests/soak.sh   # the real 24 h soak
cd rust && cargo test --release   # Rust unit/regression tests (cargo needs the rust/ dir)
```

Rules for anyone publishing a measurement (maintainers and
contributors alike):

1. State version **and** commit, binary size and sha256, OS/kernel,
   architecture, CPU count, total RAM, and date (UTC).
2. State the scope: panel only, engine, or full-stack. State user
   count and workload (requests, threads, traffic volume, duration).
3. Use the status vocabulary above exactly. SKIP/BLOCKED/INTERRUPTED
   are results too — publish them, don't hide them.
4. Never merge interrupted runs, never quote a running soak, never
   transfer numbers across architectures or networks.
5. Keep the raw output. A number without its environment line and raw
   evidence is marketing, not measurement.
6. If a later run contradicts an earlier one, keep both and explain;
   do not silently replace history.

## Reporting a measurement

Open an issue or discussion with: commit, binary sha256, environment
line from `tests/benchmark.sh`, the full table it printed, scope,
workload, and status per check. Reports from weak, no-root, shared,
ARM64, or carrier-network environments are the most valuable
contributions this project can receive — including, especially, the
ones that fail.
