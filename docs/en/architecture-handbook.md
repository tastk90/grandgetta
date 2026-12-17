# Grandgetta Architecture Handbook

This handbook describes how Grandgetta is actually built, module by
module, from the source in this repository. Planned work is marked
as planned; it is never described as if it existed. For the short
overview see [ARCHITECTURE.md](../../ARCHITECTURE.md); for the
version plan see [ROADMAP.md](../../ROADMAP.md); for the current
audit state see [AUDIT-v1.0.8.md](../../AUDIT-v1.0.8.md).

Status reminder: the public stable release is **v1.0.7**. The code
in the development tree is **v1.0.8, experimental and unreleased**
(NO-GO until its soak and remaining release gates pass). Where this
handbook describes behaviour that only exists in the development
tree, it says so.

## The one-sentence architecture

Grandgetta is a management layer, not a data plane: a single
zero-dependency Rust binary installs, configures, checks, backs up,
and repairs external proxy engines (Xray, sing-box, and optional
helpers such as Tor), which carry the actual traffic.

Keeping management separate from the data plane is what lets the
panel idle at roughly 3 MB RSS while the engines use tens of
megabytes. It also means Grandgetta inherits engine limits honestly:
if an engine build cannot report per-user counters, Grandgetta
cannot invent them (see
[Traffic accounting](#traffic-accounting-and-enforcement)).

## Component diagram

```mermaid
flowchart TB
    subgraph clients["Clients"]
        C["Proxy clients<br/>(VLESS / Trojan / SS2022 / Hysteria2 / WireGuard …)"]
        B["Operator browser"]
    end

    subgraph server["Server (root or no-root)"]
        subgraph core["Grandgetta Rust core (one binary, zero deps)"]
            PANEL["Panel HTTP server<br/>main.rs serve"]
            CLI["CLI subcommands<br/>intake / plan / checker / gen /<br/>bootstrap / agent / backup / update"]
            TRAFFIC["traffic.rs<br/>engine-sync"]
            HELP["helpers.rs + helpers/<br/>config generation, checker,<br/>backup, guards"]
        end
        STATE[("Plain-file state<br/>settings.env · users.json<br/>encrypted backups")]
        XRAY["Xray (external engine)"]
        SB["sing-box (external engine)"]
        OPT["Optional helpers<br/>Tor · mtg · dnsproxy · wstunnel"]
        GO["Go fallback core (experimental,<br/>panel-only, opt-in)"]
    end

    C -->|"proxy traffic"| XRAY
    C -->|"proxy traffic"| SB
    B -->|"HTTP, token auth"| PANEL
    PANEL --- STATE
    CLI --- STATE
    TRAFFIC --- STATE
    PANEL -->|"regenerate engine configs<br/>(write only, no restart)"| XRAY
    PANEL -->|"regenerate engine configs"| SB
    TRAFFIC -->|"statsquery / rmu<br/>(loopback API)"| XRAY
    TRAFFIC -.->|"v2ray_api counters<br/>only if build has with_v2ray_api"| SB
    HELP -->|"generated configs"| XRAY
    HELP -->|"generated configs"| SB
    XRAY -.-> OPT
    SB -.-> OPT
    GO -.->|"serves panel API subset only;<br/>users/accounting return 501"| STATE
```

## Data flow: user lifecycle and accounting

```mermaid
sequenceDiagram
    participant Op as Operator
    participant P as Panel (Rust core)
    participant U as users.json
    participant E as Engine (Xray)
    participant Sync as engine-sync (cron/CLI)

    Op->>P: POST /api/users (create user, cap, expiry)
    P->>U: store user + SHA-256 token hash (atomic write, locked)
    P->>E: regenerate engine config file (0600, active users only)
    Note over P,E: config written, not applied —<br/>response says pending_engine_reload
    E-->>Sync: per-user counters (xray api statsquery, loopback)
    Sync->>U: fold counter deltas into used_bytes (restart-safe baselines)
    alt cap reached / expired / disabled
        Sync->>U: mark disabled, set engine_cut_pending
        Sync->>E: xray api rmu (deny new connections now)
        Sync->>E: regenerate config without the user
        Note over Sync,E: existing connections are cut only if the<br/>operator configured GAK_ENGINE_RESTART_CMD
    end
```

## Repository layout

```text
grandgetta/
  rust/            Rust core (primary): panel server + agent logic
    Cargo.toml     zero dependencies, size-optimised release profile
    src/main.rs    CLI dispatch, toggle registry, settings, panel
                   HTTP server, users API
    src/helpers.rs JSON, config generation, profiles, guards,
                   privacy/multilayer generation, CLI helpers
    src/helpers/checker.rs   link parsing, TCP/TLS/WS probes
    src/helpers/backup.rs    encrypted backup create/verify/restore
    src/traffic.rs engine traffic accounting + enforcement
    src/crypto.rs  SHA-256/HMAC, fail-closed randomness, tokens
    src/update.rs  self-update with verification and rollback
    src/carrier.rs carrier detection + config ordering
    src/stealth.rs WireGuard-over-WSS setup generation (opt-in)
    src/ipv4tunnel.rs / ipv6tunnel.rs  tunnel setup generation
    src/service.rs Windows Service host for the panel
  go/              Go fallback core (experimental, panel-only)
  ui/              static files served by the standalone panel
  docs/index.html  intro / project page only — NOT the panel UI.
                   The shipped panel UI is currently the original
                   Sanaei 3x-ui UI; DLN Liquid Circle is the target
                   design for the final UI (kept verbatim once
                   adopted). Do not redesign either without approval
  install.sh       installer: root mode and no-root user mode
  scripts/         gakctl, user-mode supervisor, healthcheck,
                   autoheal, dev.sh
  tests/           run-tests.sh (offline), acceptance.sh,
                   benchmark.sh, soak.sh, engine-traffic.sh, …
  docs/en, docs/fa documentation, one language per file
```

## The Rust core

`rust/Cargo.toml` declares an empty `[dependencies]`: everything is
`std` only. That is a deliberate constraint — small binary, tiny
RAM, offline builds, no dependency tree to audit — and it has a
real cost: JSON parsing/rendering and SHA-256/HMAC are hand-rolled
(`helpers.rs`, `crypto.rs`), and TLS handshakes, tar.gz, and AES are
delegated to system tools (`openssl`, `tar`) when present, with
fail-closed behaviour when they are absent. Reviewers should hold
the hand-rolled parts to a higher bar precisely because they are
hand-rolled; they have not had an independent security audit.

Release profile: `opt-level = "z"`, LTO, one codegen unit,
`panic = "abort"`, stripped.

### `main.rs` — dispatch, toggles, settings, panel, users API

- **CLI dispatch** for the top-level commands (`serve`, `toggles`,
  `settings`, `intake`, `plan`, `cdn`, `check`, `carrier`,
  `stealth`, `ipv4-tunnel`, `ipv6-tunnel`, `engine-sync`, `update`,
  `service`, `version`); everything else is delegated to
  `helpers::run`.
- **Toggle registry**: 41 toggles as a static table, resolved from
  the environment / `settings.env`. Unknown or invalid values are
  errors, not silently ignored.
- **Settings**: 31 non-secret fields. Secrets (panel token, proxy
  password, WireGuard keys, signing key, backup passphrase) are
  never accepted or returned by the settings API. Saving settings
  writes `settings.env` and reports `config_applied: false` with
  `restart_required: true` — saved is not applied, and the API
  says so.
- **Panel HTTP server**: hand-rolled HTTP/1.1 on `std::net`, fixed
  worker pool (1–8 threads, default min(cores, 4)), bounded accept
  queue with load shedding (503 when full), request size/header
  limits, slowloris deadline, security headers, and an
  mtime-revalidated static-file cache.
- **Users API**: create/list/disable/delete/usage over
  `users.json` (see below).

### `helpers.rs` and `helpers/`

The shared toolbox and the largest file in the tree: the JSON value
type with parser/renderer, escaping, server-profile selection from
measured RAM/disk (`full` / `lite` / `nano` / `ultra-nano`),
intake/smart decisions, config generation (sing-box/Clash client
configs, the exact 15-config profile, CDN configs), privacy and
multilayer config generation, guard decisions (per-user cap, rate
limit, padding, SNI rotation, fingerprint, kill switch, leak test),
secret-file writing (atomic, mode 0600 from creation), and the
remaining CLI subcommands (`probe`, `checker`, `gen`, `bootstrap`,
`agent`, `apply`, `backup`, `configs15`, `ip-shield`, `guard`, …).
Splitting it further is open work, not done.

- `helpers/checker.rs` — link parsing, subscription decoding, and
  TCP/TLS/WebSocket probes. A passing probe is reported as exactly
  that; protocols without a real handshake check (Reality, XHTTP,
  Hysteria2, WireGuard) are reported unverified, never "working".
- `helpers/backup.rs` — encrypted backup create/verify/restore:
  tar.gz payload, AES-256-CBC via system `openssl`,
  encrypt-then-MAC with PBKDF2, streaming hashes so large backups
  do not need to fit in RAM. Restore is transactional with
  rollback. Without a passphrase, scheduled backup is skipped —
  never written in plaintext.

### `traffic.rs` — accounting and enforcement

Covered in [its own section](#traffic-accounting-and-enforcement).

### `crypto.rs`

Native streaming SHA-256 and HMAC, constant-time comparison,
URL-safe token generation, and randomness from the OS CSPRNG
(`/dev/urandom` on Unix, `BCryptGenRandom` on Windows) that
**fails closed**: if randomness is unavailable, operations that
need it error out instead of falling back to something predictable.

### `update.rs`

Self-update: HTTPS-only (or `file://` for local mirrors/tests),
strictly validated repo/ref, SemVer ordering including prereleases
(`1.0.8-rc.1 < 1.0.8-rc.2 < 1.0.8`), checksum verification against
`SHA256SUMS.txt`, a tarball backup of the install tree before any
change, restore on failed rebuild, settings/user data never
touched, a git checkout never overwritten, and no restart unless
`--restart` is explicitly given — an update must not disconnect
users. Verification is not absolute, and the exceptions are explicit:
checksum verification is mandatory by default, but an operator who
sets `GAK_ALLOW_UNVERIFIED=1` accepts an unverified download at their
own risk (loud warning); build-provenance attestation checking is
warning-only when the `gh` CLI is missing or unauthenticated (SHA256
still verified), a failed attestation refuses the update, and
`GAK_REQUIRE_ATTESTATION=1` makes a checked attestation mandatory.

### `carrier.rs`

Carrier (operator) detection from signals the server already has at
request time (client ASN / ASN organisation / PTR hostname passed
by a reverse proxy), then stable-sorting **all** configs by how
well each protocol/transport/port fits that carrier. Nothing is
dropped, no user IP is sent to a third-party lookup, nothing is
logged, and an unknown carrier returns the original order byte for
byte.

### `stealth.rs`, `ipv4tunnel.rs`, `ipv6tunnel.rs`

Opt-in, off by default, and generation-only: they print the exact
server/client commands, configs, and systemd units for
WireGuard-over-WebSocket-over-TLS (external `wstunnel` binary, not
bundled), IPv4 egress for IPv6-only nodes (WARP or NAT64), and the
IPv6 mirror. They never execute anything by themselves, so the
operator can inspect the setup first.

### `service.rs`

Windows Service host: speaks the Service Control Manager protocol
over `advapi32` FFI (still zero dependencies). Run by hand it falls
back to foreground serving; on Linux it reports that it is
Windows-only. Windows support is experimental and not verified end
to end.

## HTTP API and authentication

`grandgetta serve [--bind IP] [--port 8787] [--root ui]` serves the
panel and its JSON API.

Authentication model:

- Default bind is loopback (`127.0.0.1`). Binding a non-loopback
  address without `GAK_PANEL_TOKEN` is **refused**; a token shorter
  than 16 characters is refused for network binds. A non-loopback
  bind warns that the panel speaks plain HTTP and belongs behind an
  HTTPS reverse proxy.
- With a token set, `POST /api/login` exchanges the panel token
  (JSON body, so cross-site form CSRF does not apply) for a random
  per-session token (12-hour expiry); login attempts are rate
  limited per peer. `POST /api/logout` revokes the session.
  Requests authenticate with `Authorization: Bearer <token>`.
- A per-user token reaches only that user's own usage
  (`/api/me`) and the configs15 profile. Everything else requires
  the admin token/session. `/api/health` is public but reveals
  nothing without auth; detail requires the admin token.
- Loopback without a token is allowed for local use, with a strict
  Host guard (duplicate or look-alike Host headers are rejected).
- There are no multi-admin roles: anyone with the panel token has
  full control. Treat it like a root password. (Roles are planned,
  not implemented.)

Main routes:

| Route | Purpose |
|---|---|
| `GET /`, `/admin`, `/subscription.html` | standalone panel / subscription pages |
| `GET /api/health` | liveness; detail only with admin auth |
| `GET /api/system` | measured RSS, memory, load from `/proc` |
| `GET /api/toggles`, `GET/POST /api/settings`, `POST /api/settings/reset` | resolved toggles; non-secret settings |
| `GET /api/configs`, `GET /api/configs15` | generated config profiles |
| `GET /api/carrier` | carrier detection from ASN/org/PTR signals |
| `GET/POST /api/users`, `/api/users/disable`, `/api/users/delete`, `/api/users/usage` | user management |
| `GET /api/me` | the calling user's own usage |
| `POST /api/login`, `POST /api/logout` | session exchange / revoke |

## Persistence: plain files on purpose

State is plain files — inspectable, backup-friendly, and readable
by an external assistant without a database client. There is no
database today; a storage change (for example SQLite) is a future
proposal to be decided in the open, not a current fact.

- **`settings.env`** — persisted panel settings/toggles as
  `KEY=value` lines (`GAK_*`). Location: `GAK_SETTINGS_FILE` if
  set, otherwise next to the panel root. Real environment variables
  win over the file. Secrets are not stored here. An existing but
  unreadable or malformed settings file is a startup error, never
  silently "no settings".
- **`users.json`** — standalone panel users: name, persistent
  per-user UUID (the VLESS client id), volume cap, used bytes,
  expiry, disabled flag, and the SHA-256 hash of each user token
  (never the token itself). Location: `GAK_USERS_FILE` if set,
  otherwise next to the panel root. Writes are atomic (temp file +
  rename + fsync) under a file lock, with secret-file permissions.
  A corrupt users file is quarantined, not silently overwritten.
- **Engine configs** — generated Xray/sing-box configs are written
  mode 0600 and contain only active users.
- **Backups** — encrypted tarballs; the passphrase lives in a
  root-only env file (`/etc/gak-panel/backup.env`, 0600) in root
  mode. No passphrase means no backup.
- **Logs** — `/var/log/gak-panel/` in root mode. Privacy defaults
  keep user IPs out of Grandgetta's own logs; what the engines log
  is controlled by the privacy toggles.

Known debt in this area is tracked as GG-59 (below): configuration
state still lives partly in process environment variables.

## User management and the user store

Panel users map 1:1 to protocol credentials: the persistent
per-user UUID is the VLESS client id, and the user name is the
engine stats identity (Xray client email / sing-box user name).
Creating, disabling, deleting, or capping a user updates
`users.json` and regenerates the engine config files. The panel
never restarts the engine by itself, so the API response separates
the states honestly: `config_saved`, `config_written`,
`config_applied: "pending_engine_reload"`, `config_verified:
"unknown"` until traffic/accounting prove otherwise. If config
regeneration fails, the response says so instead of a bare
`ok: true` — the edit is saved, the engine just has not picked it
up.

## Traffic accounting and enforcement

`grandgetta engine-sync` (run from cron, at least every minute to
bound the loss window) does four things:

1. Queries trusted per-user counters from the running Xray
   (`xray api statsquery`, loopback API inbound only).
2. Folds deltas into `users.json`. This is restart-safe: a counter
   lower than the stored baseline means the engine restarted, so
   the current value itself is the delta; usage is never
   double-counted. A partial counter set never zeroes the other
   direction's baseline.
3. Enforces volume cap / expiry / manual disable: marks the user
   disabled, removes them live from the running Xray
   (`xray api rmu`, which denies **new** connections), and
   regenerates engine configs that exclude them, so enforcement
   survives restarts.
4. Writes Xray + sing-box configs (0600) containing only active
   users.

Limits, stated plainly:

- Existing connections of a revoked user are cut only when the
  operator sets `GAK_ENGINE_RESTART_CMD` (an engine restart
  disconnects everyone briefly, so it is opt-in, never silent, and
  runs only once per newly revoked user).
- Accounting is fold-based: an external engine restart or crash
  loses usage accrued since the last sync.
- A broken stats API does not fail enforcement open: the error is
  recorded, enforcement continues from known state, and the result
  reports `ok: false` with the errors.
- **Official sing-box builds cannot do complete per-user
  accounting.** They omit the `with_v2ray_api` build tag, and a
  config containing `experimental.v2ray_api` is rejected by such a
  build. Grandgetta probes the engine's capability
  (`sing-box version` tags) before touching state: if sing-box
  accounting was requested (`--singbox-api`) and the build lacks
  `with_v2ray_api` — or the capability cannot be verified — sync
  fails explicitly rather than silently disabling quota
  enforcement. Without an accounting request, the sing-box config
  is generated without `v2ray_api` and the capability state is
  reported, never hidden. Per-user counters on an official sing-box
  build are therefore **not run / not available**, never reported
  as passing. Use Xray, or a sing-box build with `with_v2ray_api`,
  where accounting matters.
- Counters are aggregate bytes only: no destination, DNS, or
  history logging.

## Config generation

Config generation is where a bug breaks every user at once, so
generated output is tested, not eyeballed:

- Client configs (sing-box JSON, Clash YAML, iOS DNS profile,
  Telegram proxy links) are generated from subscription links by
  `grandgetta gen`; the exact 15-config profile with its
  auto-switch (url-test) group comes from `grandgetta configs15`.
  Fewer than 15 real links are never advertised as 15.
- Server configs for Xray/sing-box are generated from the user
  store by `traffic.rs` (active users only, 0600) and by the
  bootstrap/install paths.
- Privacy policy is enforced at generation time: in privacy mode,
  insecure transports (for example VLESS/VMess without TLS/Reality,
  `insecure=1`, raw selector/urltest/dns outbounds, detours to
  direct) are rejected, and the generated routing fails closed —
  no valid route means block, never a silent direct leak.
- Country labels must match the measured real exit country; a
  label is never trusted on its own. (Full separation of
  user-facing labels from measured exit location is still open
  audit work.)

## Privacy enforcement

The privacy profile (`GAK_PRIVACY=1`, each child switch separately
toggleable) enforces, at config-generation and routing level:

- encrypted inbounds only (Reality/TLS, Shadowsocks 2022,
  Hysteria2, WireGuard);
- plain-HTTP (port 80) egress blocked;
- encrypted DNS only (DoH/DoT); plain DNS port 53 blocked;
- no-log by default: aggregate counters only, RAM logs with
  rotation (a root owner can re-enable logging — the signed config
  hash exists to make that visible);
- optional ultra multi-layer chaining (Tor / second server),
  fail-closed: layer 2 down means blocked, never direct.

Honest limits: a single-server root owner can see user IP,
destination IP/domain, and traffic time/volume; HTTPS content
stays unreadable, plain HTTP does not (which is why the profile
blocks it). Ultra mode hides the destination from the first server
at the cost of speed. Privacy removes logs and plaintext; it
cannot remove root access. Packet-level DNS-leak verification has
not been run, so no "zero leak" claim is made. See
[privacy.md](privacy.md).

## Carrier detection and config ordering

See `carrier.rs` above. Detection is local-only (ASN/org/PTR
signals already present at request time), sends nothing to third
parties, logs nothing, never drops a config, and returns the
original order for unknown carriers.

## Install modes and paths

`install.sh` supports two modes; the same core binary runs in both.
Read the `--dry-run` plan before applying.

**Root mode** (VPS with root): installs under
`/usr/local/share/gak-panel` (symlinked as
`/usr/local/bin/grandgetta`), secrets and service env files under
`/etc/gak-panel/` (directory 0700, env files 0600), logs under
`/var/log/gak-panel/`, credentials summary at
`/root/gak-panel-summary.txt` (0600), systemd units, and cron
entries (checker, autoheal, weekly encrypted backup, update
check). Release binaries are verified against `SHA256SUMS.txt`; by
default the installer refuses downloads it cannot verify, with the
one explicit operator escape hatch `GAK_ALLOW_UNVERIFIED=1`
(unverified download accepted at the operator's own risk, with a
warning), and attestation checking is warning-only without an
authenticated `gh` CLI (see `update.rs` above;
`GAK_REQUIRE_ATTESTATION=1` enforces it). ARM64 and
musl-static assets are selected automatically. Root installs can
set up the GPL-3.0 3x-ui core underneath, with its own UI — that
original Sanaei 3x-ui UI is the panel UI currently shipped, until
the final Grandgetta UI (target design: DLN Liquid Circle, kept
verbatim once adopted) is designed; `docs/index.html` is only the
intro page. The standalone Rust panel is the
no-root/shared-hosting surface.

**No-root user mode** (shared hosting, free shells, no systemd):
detected automatically when root is unavailable, or run via
`scripts/gak_user_mode.sh`. Everything lives under `~/.gak-panel`
(override with `GAK_HOME`), all ports are above 1024, the panel
listens on `http://127.0.0.1:12053` by default, and survival is a
systemd `--user` unit if available, else a cron keepalive. The
official sing-box binary is downloaded user-space and a Reality
UUID/keypair is generated and kept across reinstalls so client
links never change. Limits are honest: no low ports, no BBR/
firewall/fail2ban, no systemd restart guarantees, and shared web
hosting that kills long-running processes cannot run a proxy at
all.

**Windows**: `scripts/install-windows.ps1` registers the panel as
a Windows service via the `service` subcommand. Experimental and
unverified end to end.

Install states are reported explicitly (including a degraded
install) rather than hidden behind a success message; a partial
install fails loudly.

## Update

See `update.rs` above. In short: verified download, backup before
change, rollback on failure, user data and settings untouched, no
restart without `--restart`, and version ordering that never
promotes a prerelease over a release. Promotion of a development
version to stable is a maintainer decision gated by
[RELEASE-POLICY.md](../../RELEASE-POLICY.md) — soak, tests,
real-engine checks, and performance evidence bound to the exact
candidate commit and binary hash.

## Backup and restore

Encrypted backups (tar.gz + AES-256-CBC + encrypt-then-MAC,
PBKDF2) are created/verified/restored by `grandgetta backup`.
Rules that matter:

- No passphrase → no backup. A plaintext copy is never written as a
  fallback, including from cron.
- Verify before prune; retention never deletes the last known-good
  backup.
- Restore is transactional: a failure mid-restore rolls back to
  the previous state and reports any destination it could not roll
  back.
- Enumeration errors are reported, not silently skipped; an
  invalid manifest is rejected.

There is no dedicated backup/recovery user guide yet; this section
plus [CONFIGURATION.md](../CONFIGURATION.md) are the current
reference.

## The Go fallback core

`go/` is a smaller, standard-library-only Go implementation
(`main.go`, `settings.go`, Go 1.23) of part of the panel surface:
`/api/health`, `/api/login`, `/api/logout`, `/api/system`,
`/api/toggles`, `/api/settings`, `/api/configs`, and static `ui/`
files. It exists for environments where Go tooling is the
practical option and as a measured comparison point
([rust-vs-go.md](rust-vs-go.md)).

Its limits are explicit, in code and in the API:

- **Panel-only.** No user management, no traffic accounting, no
  configs15, no carrier: `/api/users`, `/api/me`, `/api/configs15`,
  and `/api/carrier` return an explicit 501. Checker, backup,
  tunnels, stealth, and self-update are Rust-core features.
- **Not a security or feature equivalent** of the Rust core. The
  binary labels itself experimental; do not expose it in
  production as if it were the Rust core.
- **Never substituted silently.** The installer/user-mode scripts
  only build the Go core when the operator explicitly sets
  `GAK_ALLOW_GO_CORE=1`, with a printed warning.
- New management features land in Rust first; the Go core is kept
  correct for what it does implement. Its version string can lag
  between releases; the Rust core version is authoritative.

## Known technical debt

From the v1.0.8 audit ([AUDIT-v1.0.8.md](../../AUDIT-v1.0.8.md)).
These are open, not fixed, and not hidden:

- **GG-04 (open, mitigated)** — the Go fallback core is incomplete
  and was at risk of silent substitution. Mitigations in place:
  explicit experimental labelling, CSRF/Host-guard hardening,
  minimum token length on non-loopback binds, substitution only
  with `GAK_ALLOW_GO_CORE=1`, and removal of "same panel API"
  claims from the docs. Full parity and a two-core access-control
  test suite do not exist; parity is tied to GG-71.
- **GG-59 (open)** — environment-as-state: part of the
  configuration state still lives in process environment
  variables, which makes save/reset/restart semantics harder to
  reason about. Mitigations: snapshot-under-lock and preservation
  of the original startup environment across panel save/reset.
  Removing env-as-state entirely is a large rewrite that has not
  been done.
- **GG-71 (open, mitigated)** — the Go core has no user management
  and no traffic accounting. Mitigations: explicit 501 responses
  and honest health reporting instead of fake success.
  Implementing the missing surface is new feature work, not a fix.

Other honest gaps: no multi-admin roles, no multi-server
management, no history charts, no independent security audit of
the hand-rolled crypto/JSON, checker handshakes incomplete for
some protocols, Windows and ARM64 runtime behaviour not verified
on real hardware, and no full-stack 128 MB memory claim (see
[benchmark.md](benchmark.md)).

## Where this is going

Planned, not implemented — see [ROADMAP.md](../../ROADMAP.md) for
the version plan, aligned with that file: 1.0.8 stabilization and
security (experimental, unreleased, NO-GO; GG-04/GG-59/GG-71 open,
24-hour soak unfinished), 1.0.9 install and recovery, 1.1.0 storage
and accounting proposals (including the SQLite ADR), 1.2.0
architecture (modularization, standard documented API), and future
community-driven, unscheduled directions (managing other panels,
smart infrastructure assistance with approval + rollback guardrails,
plugins, multi-server) with no version number promised. Concrete
open work: [community-issues.md](community-issues.md). Nothing in
that list should be quoted as a current feature.
