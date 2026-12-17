# Developer Onboarding

How to build Grandgetta, run its tests, reproduce a bug, and land a
first pull request. The rules that govern contributions live in
[CONTRIBUTING.md](../../CONTRIBUTING.md); this page is the practical
path. Persian version: [../fa/developer-onboarding.md](../fa/developer-onboarding.md).

**Target, stated as a target:** a new contributor with a Rust
toolchain already installed should be able to go from clone to a
running panel and a first small, well-scoped change in roughly
15–30 minutes. That is the onboarding goal we design for; it is not
a measured guarantee, and toolchain installation time is not
included.

Status reminder: public stable is **v1.0.7**; the development tree
is **v1.0.8, experimental and unreleased** (NO-GO until validation
finishes). Work against the development branch is welcome; do not
describe 1.0.8 features as shipped.

## Repository structure

```text
grandgetta/
  rust/            Rust core (primary, zero dependencies)
    Cargo.toml     empty [dependencies]; size-optimised release profile
    src/main.rs    CLI dispatch, toggles, settings, panel server, users API
    src/helpers.rs JSON, config generation, profiles, guards, CLI helpers
    src/helpers/   checker.rs (probes), backup.rs (encrypted backup)
    src/traffic.rs engine traffic accounting + enforcement
    src/crypto.rs  SHA-256/HMAC, fail-closed randomness, tokens
    src/update.rs  self-update with verification and rollback
    src/carrier.rs carrier detection + config ordering
    src/stealth.rs, src/ipv4tunnel.rs, src/ipv6tunnel.rs
                   opt-in setup generators (print, never execute)
    src/service.rs Windows Service host
  go/              Go fallback core (experimental, panel-only)
    go.mod         module grandgetta, Go 1.23, stdlib only
    main.go, settings.go, main_test.go
  ui/              static files served by the standalone panel
  docs/            documentation (en/, fa/), index at docs/README.md
  install.sh       installer (root and no-root modes)
  scripts/         dev.sh, gakctl.sh, gak_user_mode.sh,
                   healthcheck.sh, autoheal.sh
  tests/           run-tests.sh, acceptance.sh, benchmark.sh,
                   soak.sh, engine-traffic.sh, …
  VERSION          development version (1.0.8, unreleased)
  STABLE_VERSION   public stable version (1.0.7)
```

Read [architecture-handbook.md](architecture-handbook.md) for how
the pieces fit before changing behaviour.

## Tools you need

- `git` and `bash`.
- A Rust toolchain (`cargo`) for the core. The core has zero
  dependencies, so it builds offline once the toolchain exists.
- Go 1.23+ only if you touch the fallback core in `go/`.
- Optional: `shellcheck` (CI runs it), `node` (some test groups),
  `openssl`/`tar` (backup and TLS probe paths use the system
  tools when present).

There are no `.py` files in this repository and the shipped product
contains no Python — but `python3` **is** executed as embedded
heredoc code inside some test scripts (`tests/acceptance.sh`,
`tests/benchmark.sh`, `tests/engine-traffic.sh`, the browser-auth
CDP driver) and release workflows, so "there is no Python in this
repository" would be inaccurate. Do not add Python to the product;
test/workflow heredocs are the existing, bounded exception.

## Build and run locally (one command)

```bash
git clone https://github.com/tastk90/grandgetta.git
cd grandgetta
bash scripts/dev.sh
```

`scripts/dev.sh` builds the release binary, runs the Rust unit
tests, then starts the panel on loopback with throwaway
settings/users files in a temp directory and prints the URL
(`http://127.0.0.1:8787` by default). Nothing in your checkout or
home directory is used as live state: the script points
`GAK_SETTINGS_FILE` and `GAK_USERS_FILE` at the temp directory and
deletes it on exit. Ctrl-C stops the panel.

Variants: `bash scripts/dev.sh --no-test` skips the unit tests;
`GG_DEV_PORT=8899 bash scripts/dev.sh` picks another loopback port.

Manual equivalents, if you prefer:

```bash
cd rust && cargo build --release
./target/release/grandgetta serve --port 8787 --root ../ui
./target/release/grandgetta toggles --json
./target/release/grandgetta version
```

Go fallback (experimental, panel-only — no user management or
accounting; see the architecture handbook):

```bash
cd go && go build -o grandgetta-go . && ./grandgetta-go serve --port 8787 --root ../ui
```

## Tests

Run the checks that match what you touched; run all of them before
a release-facing change.

```bash
cd rust && cargo test            # Rust unit tests (offline, std only)
bash tests/run-tests.sh          # offline suite; must end ALL TESTS PASSED
bash tests/acceptance.sh         # local acceptance: temp dir, loopback only
bash tests/benchmark.sh          # measured numbers only, with methodology
cd go && go test ./...           # Go fallback tests, if you touched go/
```

Notes that matter:

- `tests/run-tests.sh` needs no server, no network, and no root.
  With `GG_STRICT=1` (as in CI), mandatory checks that cannot run
  fail instead of skipping; locally, a run with skipped mandatory
  coverage ends DEGRADED, never "ALL TESTS PASSED". A SKIP is never
  a PASS — report it as not run.
- `tests/acceptance.sh` binds 127.0.0.1 on an ephemeral port and
  kills its children on exit. `GG_OFFLINE=1` skips the network-using
  legs it controls (the GitHub release-asset checksum check, and the
  mandatory sing-box tunnel-traffic leg, which then reports degraded
  locally / FAIL under `GG_STRICT=1`); `GG_SOAK_SECS` changes the
  short acceptance health-loop length. That loop is not a 24-hour
  soak — the real soak is `tests/soak.sh` — and must not be quoted
  as one.
- Performance claims need `tests/benchmark.sh` output from the
  machine you measured on, with the machine described. Numbers that
  were not measured are reported as not measured. See
  [benchmark.md](benchmark.md) for methodology and limits.

## Reproducing a bug

A useful report — and the starting point for your own fix — has:

1. Version (`grandgetta version`, and whether it is the stable
   release or a development build), OS, and install mode
   (root / no-root / shared hosting / local dev).
2. The exact command or panel action, and the exact output or
   error. Redact secrets: never include tokens, keys, passwords,
   real server IPs, or live subscription links.
3. What you expected, and what happened instead.
4. The smallest reproduction you can manage. For panel/API bugs,
   `bash scripts/dev.sh` plus a `curl` against loopback is ideal;
   for config-generation bugs, the exact input links (with fake
   UUIDs/hosts) and the generated output.

If you cannot reproduce it, say so in the issue with what you
tried; that is useful information, not failure.

## Writing the fix and its regression test

- One logical change per PR. Small PRs get reviewed; large mixed
  PRs wait.
- **A behaviour change needs a test that fails without it.** Add or
  extend a Rust unit test next to the code (`#[cfg(test)]` modules
  in the same file), a Go test in `go/main_test.go`, or a check in
  `tests/run-tests.sh` / `tests/acceptance.sh`, matching where the
  behaviour lives. A fix without a regression test will be asked
  for one.
- Prefer negative controls: show the check fails on the broken
  behaviour (wrong input rejected, missing capability refused,
  corrupt file quarantined), not only that the happy path passes.
- Keep the zero-dependency rule: `rust/` and `go/` use only the
  standard library. A new dependency needs an issue with measured
  justification (binary size, RAM, audit surface) and maintainer
  approval before the PR.
- Fail closed and say so: when a capability is missing or a check
  cannot run, return an explicit error / NOT RUN, never a silent
  success. Saved is not applied; a probe is not a handshake; a
  SKIP is not a PASS. This honesty rule is the project's core
  convention.
- Update the docs for the behaviour you changed, in the language
  files you can write correctly, and note in the PR which
  languages still need the same update. English, Persian, and
  Russian docs live in separate files and are never mixed.
- Do not redesign `docs/index.html` or replace the panel UI wholesale
  without explicit maintainer approval in an issue first.
  `docs/index.html` is the intro / project page, not the panel UI;
  the shipped panel UI is currently the original Sanaei 3x-ui UI,
  and DLN Liquid Circle is the target design for the final UI (kept
  verbatim once adopted), not today's UI.
- No emoji in the UI or README; avoid emoji in docs and commit
  messages too.
- Never commit secrets, tokens, private keys, real server IPs, or
  real subscription links. If you do by accident, say so in the PR
  immediately so it can be rotated — removing it from the diff is
  not enough.
- Version numbers, `VERSION`, `STABLE_VERSION`, and release tags
  are the maintainer's job; do not bump them in a PR unless asked.

## Picking a first contribution

- [community-issues.md](community-issues.md) lists scoped open
  work by label (`good first issue`, `help wanted`,
  `documentation`, `testing`, `security`, `performance`,
  `architecture`). Those drafts are not all published as GitHub
  issues yet — claim one by opening an issue with its exact title
  so two people do not duplicate the work.
- Testing on real hardware counts on its own: a clean-VPS install
  report, an ARM64 run, or carrier measurements from a real
  network are worth more than most features. You do not need to
  also fix what you find.
- Documentation gaps are marked in [../README.md](../README.md)
  (for example, there is no dedicated user-management or
  backup/recovery page yet).
- Comment before starting anything large, so the design is agreed
  before you spend time on code.

## Pull request checklist

- [ ] One logical change; issue linked if there is one.
- [ ] What changed, why, and how you tested it — paste the test
      commands and their result lines, not whole logs.
- [ ] Regression test added/updated; it fails without the change.
- [ ] `cd rust && cargo test` and `bash tests/run-tests.sh` pass (or the
      relevant subset, with skips reported as skips).
- [ ] Docs updated, or the PR notes which languages still need it.
- [ ] No secrets, real IPs, or live links anywhere in the diff.
- [ ] Sensitive area touched? Say so at the top (next section).

## Security-sensitive review

Changes in these areas get slower, stricter review and must have
tests. That is deliberate: a bug here can lock users out, leak
traffic, or break every subscription at once.

- **Crypto and randomness** — `rust/src/crypto.rs`, backup
  encryption (`rust/src/helpers/backup.rs`).
- **Authentication and sessions** — panel token login, per-session
  tokens, CSRF/Host guards, user tokens in `users.json`.
- **Traffic accounting and enforcement** — `rust/src/traffic.rs`,
  including the sing-box `with_v2ray_api` capability gate: never
  weaken it into silently disabling accounting.
- **Self-update** — `rust/src/update.rs`: verification, rollback,
  never overwriting settings or user data.
- **Installer** — `install.sh`, `scripts/gak_user_mode.sh`: runs as
  root on user machines, downloads binaries, writes systemd units
  and cron. The Go core must never be substituted silently; it
  stays behind `GAK_ALLOW_GO_CORE=1`.
- **Privacy defaults** — anything that could log user IPs, send
  data to a third party, or weaken fail-closed behaviour.
  Telemetry and compatibility reports are opt-in only, forever.
- **Config generation** — generated output must be tested, not
  eyeballed.

If your PR touches one of these, say so at the top of the
description and explain the failure mode you considered. For
reporting a vulnerability, do not open a public issue — follow
[SECURITY.md](../../SECURITY.md).

Grandgetta is currently a single-maintainer project, so review can
be slow; small, well-scoped PRs and testing reports are the fastest
way in. There is no contributor license agreement; by opening a PR
you offer your change under the project's existing license
(GPL-3.0-or-later). Contributors are credited in the release notes
of the version their work lands in.
