<!-- English README. This file mirrors README.md (the default English
     README); keep the two in sync when editing either one. -->
<div align="center">

# Grandgetta

<img src="assets/grandgetta.webp" alt="Grandgetta mascot" width="220">

**Control the chaos. Built for weak servers. Ready for hard networks.**

A free, lightweight management layer for proxy/VPN servers — built by Gak.

[![Stable](https://img.shields.io/badge/stable-v1.0.7-blue)](STABLE_VERSION)
[![License](https://img.shields.io/badge/license-GPL--3.0--or--later-green)](LICENSE.md)
[![Core](https://img.shields.io/badge/core-Rust%2C%20zero%20dependencies-orange)](rust/Cargo.toml)

[Website](https://grandgetta.xmx.lat/) ·
[Releases](https://github.com/tastk90/grandgetta/releases) ·
[Documentation](docs/README.md) ·
[فارسی](README.fa_IR.md) · [Русский](README.ru_RU.md)

</div>

Grandgetta installs, configures, checks, backs up, and repairs a
proxy/VPN server for you. It is designed first for weak and no-root
servers — the free or nearly-free machines people actually have — and
for networks where filtering is aggressive and configs break often.
The panel and agent logic are a single Rust binary with zero
dependencies. The traffic itself is carried by established external
engines (Xray and sing-box); Grandgetta is the management layer around
them, not a new protocol.

It is fully free for everyone, personal and commercial use alike: no
paid tier, no per-server fee, no user cap imposed by the project.
Please keep the Gak credit / "Powered by Grandgetta" line so others
can find it. That is a request, not an extra license condition.

## Project status

| Track | Version | State |
|---|---|---|
| Public stable | **v1.0.7** | The release to install. Recorded in [`STABLE_VERSION`](STABLE_VERSION); installer defaults and these docs point at it. |
| Development | v1.0.8 | **Experimental and unreleased.** In validation, currently **NO-GO** for release: the continuous 24-hour soak of the candidate binary is unfinished, and open audit items (GG-04, GG-59, GG-71) remain. Do not treat anything described as 1.0.8 work as shipped. |

See [RELEASE-POLICY.md](RELEASE-POLICY.md) for how versions are
promoted, [CHANGELOG.md](CHANGELOG.md) for what changed in each
release, and [AUDIT-v1.0.8.md](AUDIT-v1.0.8.md) for the current
audit state, including what is still open.

## What Grandgetta is — and is not

**It is:**

- A management layer: installer (root and no-root modes), panel,
  user management with volume caps and expiry, subscription/config
  generation, health checking, encrypted backup, and self-update
  with rollback.
- Rule-based automation ("smart intake" / `intake-full`): budget,
  user count, goal (personal/selling), root access, domain
  availability, carriers, server country, monthly volume, RAM/CPU
  (supplied, or probed by `smart`), clean-IP state, risk tolerance,
  privacy/ultra flags, and UDP availability select a base profile
  (economic / balanced / antifilter / selling) with explicit,
  inspectable rules. Privacy is a modifier layered on a base profile
  (`privacy+<profile>`), not a fifth base profile. Every feature is
  individually toggleable.
- Honest about verification: the checker reports only the probes it
  actually ran, saved settings are reported as saved-not-applied
  until a restart applies them, and unmeasured numbers are labelled
  unmeasured.

**It is not:**

- A new proxy protocol, and not a fork that replaces Xray or
  sing-box. If an engine cannot do something, Grandgetta says so
  instead of faking it (see the sing-box accounting limit below).
- An autonomous AI. "AI-friendly" means state and settings are plain
  files and JSON that a human or an external assistant can read and
  reason about; sensitive changes still need the operator.
- A guarantee against filtering. No config survives every network,
  a filtered server IP stays filtered until you front or move it,
  and during a national-internet cutoff no foreign config works
  without an in-country relay.
- Nova. That is a separate project by the same author; this
  repository is only Grandgetta.

## How it works

```text
clients ──► Xray / sing-box (external engines, carry the traffic)
                    ▲
                    │ generated configs, counters, live user removal
            Grandgetta Rust core (panel + CLI + agent logic)
                    ▲
        operator / cron (checker, autoheal, backup, update)
```

- **Rust core** (`rust/`, std-only, zero dependencies): panel HTTP
  server, CLI subcommands (intake, plan, checker, config generation,
  backup, carrier ordering, tunnels, update), toggle registry
  (41 toggles), and the standalone user store. Small binary, tiny
  RAM, builds offline once a Rust toolchain exists, and no
  dependency tree to audit.
- **Engines**: Xray and sing-box are external programs that
  Grandgetta configures. Root installs can also set up the GPL-3.0
  3x-ui panel core underneath; the standalone Rust panel serves its
  own subscription/status pages. **Panel UI identity, stated
  plainly:** the panel UI currently shipped is the original Sanaei
  3x-ui panel UI, exactly as shipped inside 3x-ui, until the final
  Grandgetta UI is designed. `docs/index.html` is only the intro /
  project page, not the panel UI. The maintainer's DLN Liquid Circle
  design is the target for that final UI and, once adopted, is to be
  kept verbatim — it is not the UI shipped today, and contributors
  must not redesign or replace the panel UI without explicit
  maintainer approval.
- **Protocols** (engine permitting): VLESS + Reality, VLESS + XHTTP,
  VLESS + WebSocket + TLS behind a CDN, Trojan, Shadowsocks 2022,
  Hysteria2, WireGuard, TUIC v5 (client export), MTProto, SOCKS5/HTTP,
  encrypted DNS. UDP protocols (Hysteria2, WireGuard, TUIC) cannot
  work on NAT servers without UDP forwarding; use TCP configs there.
  Full table: [docs/en/protocols.md](docs/en/protocols.md).
- **Privacy profile** (`GAK_PRIVACY=1`): encrypted inbounds only,
  plain-HTTP egress blocked, encrypted DNS only (plain port 53
  blocked), no-log by default (aggregate counters only), signed
  config hash, and an optional ultra multi-layer mode that chains
  through Tor or a second server, fail-closed. Honest limits:
  [docs/en/privacy.md](docs/en/privacy.md).
- **Traffic accounting**: per-user counters are read from the
  engine and folded into the user store; cap/expiry/disable is
  enforced by removing the user from the running engine and
  regenerating configs without them. This is fully verified on
  Xray. **Known limitation:** official sing-box builds do not
  include the `with_v2ray_api` build tag, so complete per-user
  accounting on an official sing-box build is impossible;
  Grandgetta detects this and refuses explicitly instead of
  silently disabling quota enforcement. Use Xray, or a sing-box
  build with `with_v2ray_api`, where accounting matters.
- **Go fallback** (`go/`): an experimental, panel-only core kept for
  environments where Go tooling is the practical option. It has no
  user management and no traffic accounting (those routes return an
  explicit 501), it is not a security or feature equivalent of the
  Rust core, and the installer only falls back to it when the
  operator explicitly sets `GAK_ALLOW_GO_CORE=1`. See
  [docs/en/rust-vs-go.md](docs/en/rust-vs-go.md).

Architecture in depth: [docs/en/architecture-handbook.md](docs/en/architecture-handbook.md)
(and the shorter [ARCHITECTURE.md](ARCHITECTURE.md)).

## Measured footprint

Measurements, not marketing numbers — and three different things
must not be conflated: **historical** measurements of earlier builds,
measurements on a **patched-engine test copy**, and the **final
v1.0.8 candidate**. Exact final-candidate RSS/binary-size figures
previously quoted here have been removed: their raw evidence
(hardware, kernel, date, raw output) is not in this repository, so
under this project's own rule they are unverified-in-repo and must
not be quoted until that evidence is committed. What can be stated
is that the experimental v1.0.8 candidate binary is roughly
~1.2 MB (experimental, unreleased — not the stable v1.0.7 binary).

Historical comparison (earlier 1.0.8 development build vs public
v1.0.7, same conditions, loopback, panel process only; 240 requests /
24 threads, RSS sampled every 10 ms — see the
[validation handbook](docs/en/validation-handbook.md) for the full
record):

| Metric (historical) | Earlier 1.0.8 dev | Public v1.0.7 |
|---|---|---|
| Panel idle RSS, 1/10/50 user records | 3,076 / 3,116 / 3,188 KB | 2,972 / 3,036 / 3,024 KB |
| Panel peak RSS, 1/10/50 user records | 3,840 / 3,916 / 4,728 KB | 3,652 / 3,792 / 4,376 KB |
| Rust test suite on the frozen candidate | 115/115 tests passing; CI green on commit `a934f6c` | — |

Methodology caveats: RSS is `VmRSS` from `/proc`, which counts
shared pages in full per process; it is not a cgroup total. The
engines are separate processes and use far more memory than the
panel. In that same historical run Xray peaked at
31,764 / 33,384 / 38,572 KB, while sing-box peaked at
55,816 / 56,624 / 58,944 KB — **but the sing-box figure was measured
on a labelled patched test copy with `v2ray_api` removed, not on an
official sing-box build**, and must not be quoted as an official
sing-box measurement. Grandgetta makes **no full-stack 128 MB
claim**: panel + engine + optional Tor under an enforced 128 MB
limit has not been proven, and
[docs/en/benchmark.md](docs/en/benchmark.md) lists exactly what is
and is not measured. Reproduce measurements yourself with
`bash tests/benchmark.sh`.

## Install (stable v1.0.7)

Requirements: a Linux server (Ubuntu 22.04/24.04 or Debian
recommended), a public IP or NAT with forwarded TCP ports, and root
for the full install. No-root mode uses ports above 1024 only.
Details and honest limits: [docs/en/install.md](docs/en/install.md).

Root install — read the dry-run plan before applying anything:

```bash
git clone --branch v1.0.7 --depth 1 https://github.com/tastk90/grandgetta.git
cd grandgetta   # pinned to the public stable release, not the dev tree
bash install.sh --dry-run   # plan only, changes nothing
sudo bash install.sh
```

No-root install (free server, shared shell): plain
`bash install.sh` switches to the user-space install by itself, or
use the pinned one-liner:

```bash
curl -fsSL https://raw.githubusercontent.com/tastk90/grandgetta/v1.0.7/install.sh | bash
```

Everything then lives in `~/.gak-panel`, the panel listens on
`http://127.0.0.1:12053`, and the client link is written to
`~/.gak-panel/etc/client-link.txt`.

After a root install, credentials are in
`/root/gak-panel-summary.txt` (mode 600). Never paste that file —
or any token, key, or subscription link — into chat, Git, or an
issue. Verify the result with:

```bash
bash scripts/healthcheck.sh
grandgetta checker
```

## Documentation

Start at the central index: [docs/README.md](docs/README.md).
The most-used pages:

- Install: [docs/en/install.md](docs/en/install.md) ·
  [فارسی](docs/fa/install.md)
- Configuration and toggles: [docs/CONFIGURATION.md](docs/CONFIGURATION.md)
- Protocols: [docs/en/protocols.md](docs/en/protocols.md)
- Privacy: [docs/en/privacy.md](docs/en/privacy.md)
- Troubleshooting: [docs/en/troubleshooting.md](docs/en/troubleshooting.md)
- Architecture: [docs/en/architecture-handbook.md](docs/en/architecture-handbook.md)
- Developing: [docs/en/developer-onboarding.md](docs/en/developer-onboarding.md)
- Exact step-by-step guide for beginners and simple language
  models: [docs/AI-GUIDE.md](docs/AI-GUIDE.md)

## Contributing

Testing on real hardware, bug reports with evidence, documentation,
translations, and small well-scoped PRs are all welcome; you do not
need to write Rust to help. Start with
[CONTRIBUTING.md](CONTRIBUTING.md) ([فارسی](CONTRIBUTING.fa.md)),
[docs/en/developer-onboarding.md](docs/en/developer-onboarding.md),
and the open-work list in
[docs/en/community-issues.md](docs/en/community-issues.md).
Every contributor is credited in the release notes of the version
their work lands in.

## Security

Do not open a public issue for a vulnerability, and never post a
secret, token, private key, real server IP, or live subscription
link anywhere public. Follow [SECURITY.md](SECURITY.md): contact
the maintainer privately through GitHub.

Release binaries ship with `SHA256SUMS.txt` and GitHub
build-provenance attestations. By default the installer and updater
refuse downloads they cannot verify against a checksum — with one
explicit, loudly-warned escape hatch: an operator who sets
`GAK_ALLOW_UNVERIFIED=1` accepts an unverified download at their own
risk. Attestation checking is warning-only when the `gh` CLI is
missing or unauthenticated (SHA256 is still verified); set
`GAK_REQUIRE_ATTESTATION=1` to make attestation mandatory. See
[SECURITY.md](SECURITY.md).

## License

Grandgetta is licensed **GPL-3.0-or-later** ([LICENSE](LICENSE)).
Third-party components (3x-ui, Xray, sing-box, Tor, mtg, dnsproxy)
keep their own licenses — see [LICENSE.md](LICENSE.md).

## Brand

The name Grandgetta is inspired by Grundgetta, the grumpy guardian
character from Sesame Street / the Muppets, with the spelling
changed. Our Grandgetta is a grumpy guardian for your server:
suspicious of every open port, unimpressed by weak passwords, and
happiest when everything is encrypted, backed up, and boring. The
mascot artwork in this repository is original and independent.
Grandgetta is not affiliated with, endorsed by, or connected to
Sesame Workshop, the Muppets, or any of their owners, and no
trademark is claimed over their names or characters. The full
story and principles are in [docs/BRAND.md](docs/BRAND.md).
