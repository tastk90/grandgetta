# Grandgetta Documentation

Central index. English pages live in [`en/`](en/), Persian pages in
[`fa/`](fa/); each language has its own files and they are never
mixed in one file. Where a category has no dedicated page yet, this
index says so and points at the closest existing section instead of
inventing a link.

Current public stable release: **v1.0.7**. Version 1.0.8 is
experimental, unreleased, and NO-GO until its validation finishes —
see [../RELEASE-POLICY.md](../RELEASE-POLICY.md). Nothing in these
docs should be read as claiming an unreleased feature has shipped.

## Getting Started

- [Simple guide](en/simple.md) · [راهنمای ساده](fa/simple.md)
- [Beginner guide (Persian, full)](fa/beginner-full.md)
- [Exact step-by-step guide for beginners and simple language models](AI-GUIDE.md)
- [Panel overview](en/panel.md) · [پنل](fa/panel.md)
- [Profiles: economic / balanced / antifilter / selling / privacy](en/profiles.md) · [پروفایل‌ها](fa/profiles.md)
- [Free servers](en/free-servers.md) · [سرورهای رایگان](fa/free-servers.md)
- [FAQ (Persian)](fa/faq.md)

## Installation

- [Install: root and no-root, requirements, verification](en/install.md) · [نصب](fa/install.md)
- [Shared hosting mode](en/shared-hosting.md) · [هاست اشتراکی](fa/shared-hosting.md)
- [Windows](en/windows.md) · [ویندوز](fa/windows.md) — experimental,
  not yet verified end to end on Windows.
- [Agent install guide](en/agent-install.md) · [نصب با ایجنت](fa/agent-install.md)

## Configuration

- [Configuration reference: environment variables, panel settings, flags](CONFIGURATION.md)
- [Toggles: every feature on/off](en/toggles.md) · [سوییچ‌ها](fa/toggles.md)
- [Configuration (Persian)](fa/configuration.md)
- [The exact 15-config profile and auto-switch](en/configs-15.md) · [۱۵ کانفیگ](fa/configs-15.md)
- [IP shield: CDN fronting, clean IPs, fragment, rotation](en/ip-shield.md) · [IP shield](fa/ip-shield.md)
- [Multilayer (ultra): Tor / two-server chaining](en/multilayer.md) · [چندلایه](fa/multilayer.md)
- [Tor exit](en/tor.md) · [Tor](fa/tor.md)
- [IPv4-over-tunnel for IPv6-only nodes](en/ipv4-tunnel.md) · [تونل IPv4](fa/ipv4-tunnel.md)
- [IPv6-over-tunnel for IPv4-only nodes](en/ipv6-tunnel.md) · [تونل IPv6](fa/ipv6-tunnel.md)

## User Management

No dedicated page yet. What exists today:

- [Panel API and layout](en/panel.md) — the standalone panel surface.
- [Architecture handbook: user store, caps, expiry](en/architecture-handbook.md#user-management-and-the-user-store)
  · [دفتر معماری](fa/architecture-handbook.md)

## Supported Protocols

- [Protocol table: transports, UDP requirements, honest notes](en/protocols.md) · [پروتکل‌ها](fa/protocols.md)
- [Hardest-filtering protocol notes (Persian)](fa/protocols-hardest.md)
- [Carrier-aware config ordering](en/architecture-handbook.md#carrier-detection-and-config-ordering)

## Privacy and Security

- [Privacy profile and its honest limits](en/privacy.md) · [حریم خصوصی](fa/privacy.md)
- [Privacy, full version (Persian)](fa/privacy-full.md)
- [Risks and solutions (Persian)](fa/risks.md)
- [Security policy and vulnerability reporting](../SECURITY.md)
- [Architecture handbook: auth, privacy enforcement](en/architecture-handbook.md#privacy-enforcement)

## Traffic Accounting

No dedicated page yet. What exists today:

- [Architecture handbook: engine counters, cap/expiry enforcement, the official sing-box `with_v2ray_api` limitation](en/architecture-handbook.md#traffic-accounting-and-enforcement)
  · [دفتر معماری](fa/architecture-handbook.md)

## Backup and Recovery

No dedicated page yet. What exists today:

- [Architecture handbook: encrypted backup, restore, update rollback](en/architecture-handbook.md#backup-and-restore)
- [Configuration reference](CONFIGURATION.md) for the backup-related
  toggles and environment variables.

## Troubleshooting

- [Troubleshooting table](en/troubleshooting.md) · [عیب‌یابی](fa/troubleshooting.md)
- [Test matrix: what is covered and what is not](en/test-matrix.md) · [ماتریس تست](fa/test-matrix.md)

## Architecture

- [Architecture handbook (from the actual source)](en/architecture-handbook.md)
  · [دفتر معماری](fa/architecture-handbook.md)
- [Architecture overview](../ARCHITECTURE.md)
- [Rust vs Go, measured](en/rust-vs-go.md) · [Rust در برابر Go](fa/rust-vs-go.md)
- [v1.0.8 audit report, including open findings GG-04/GG-59/GG-71](../AUDIT-v1.0.8.md)

## Development

- [Developer onboarding](en/developer-onboarding.md)
  · [شروع کار توسعه‌دهنده](fa/developer-onboarding.md)
- [Agent guide](en/agent-guide.md) · [راهنمای ایجنت](fa/agent-guide.md)
- [Open community issues](en/community-issues.md) · [مسائل باز جامعه](fa/community-issues.md)

## Contributing

- [Contributing guide](../CONTRIBUTING.md) · [مشارکت](../CONTRIBUTING.fa.md)
- [Code of conduct](../CODE_OF_CONDUCT.md)
- [Security policy](../SECURITY.md)

## Benchmarks

- [Benchmark methodology and what is not measured](en/benchmark.md) · [بنچمارک](fa/benchmark.md)
- [Validation handbook: the evidence record (English only)](en/validation-handbook.md)
- [SQLite storage ADR proposal](en/sqlite-adr.md) · [سند تصمیم SQLite](fa/sqlite-adr.md)
- [Translation status](translation-status.md)
- [Rust vs Go measurements](en/rust-vs-go.md)

## Release History

- [Changelog](../CHANGELOG.md) · [تغییرات](../CHANGELOG.fa.md)
- [Release policy: stable vs development vs candidates, release gates](../RELEASE-POLICY.md)
- [Roadmap](../ROADMAP.md) — goals, not claims; the version plan
  there (1.0.8 experimental/NO-GO, then 1.0.9 / 1.1.0 / 1.2.0 and
  unscheduled future work) is planned, not implemented, except where
  a section explicitly records shipped stable v1.0.7 behaviour.
- [GitHub Releases](https://github.com/tastk90/grandgetta/releases)

## Project Philosophy

- [Brand story, slogans, seven principles](BRAND.md) · [داستان برند](BRAND.fa.md)
- [License: fully free for everyone, GPL-3.0-or-later](../LICENSE.md)
  · [لایسنس](../LICENSE.fa.md)

## Gaps in this index

These categories deliberately have no dedicated page yet (see the
notes under User Management, Traffic Accounting, and Backup and
Recovery above). Writing one of those pages — in English, Persian,
or both — is a welcome contribution; see
[../CONTRIBUTING.md](../CONTRIBUTING.md).
