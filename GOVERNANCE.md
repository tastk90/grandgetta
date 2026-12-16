# Governance

This document describes how Grandgetta is actually run today. It is
deliberately honest about being small: there is no council, no steering
committee, and no voting body, and this file will not pretend otherwise.
If the project grows maintainers, this document is where that change gets
recorded first.

## Current model: single maintainer

Grandgetta is a single-maintainer project. The owner-maintainer is
**Gak** (GitHub: https://github.com/tastk90), who owns the repository
(https://github.com/tastk90/grandgetta) and makes the final decision on:

- What is merged, and what is declined.
- Releases: version numbers, tags, release timing, and the release gates
  in [RELEASE-POLICY.md](RELEASE-POLICY.md). No merge to `main`, public
  tag, or public release happens without the maintainer's explicit
  approval.
- Security response and disclosure timing (see [SECURITY.md](SECURITY.md)).
- Code of Conduct enforcement (see [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)).
- Roadmap priorities (see [ROADMAP.md](ROADMAP.md)).
- The project's non-negotiables: fully free forever including commercial
  use, no paid tier or user cap, no telemetry or compatibility reporting
  without explicit opt-in, no fake configs or fake labels, and honest
  reporting of what has and has not been tested.

## How proposals are made

Anyone can propose. The route depends on size:

- **Small fixes** (bug fix, docs correction, test): open a pull request
  directly, following [CONTRIBUTING.md](CONTRIBUTING.md).
- **Anything larger** (feature, behavior change, new dependency,
  architecture change): open an issue first and agree the design before
  writing code. A new dependency in the zero-dependency Rust/Go cores
  additionally needs measured justification (binary size, RAM, audit
  surface) in that issue.
- **Open-ended discussion** (ideas, questions, design exploration):
  GitHub Discussions. Persian, English, and Russian are all welcome in
  issues, PRs, and Discussions.
- **Architecture decisions** with lasting consequences are recorded as
  ADR-style documents in `docs/en/` (with a Persian counterpart where
  feasible) and decided in the open. Example: the
  [SQLite ADR proposal](docs/en/sqlite-adr.md), which is a discussion
  document, not a decision, until the maintainer records one.

A proposal that is declined gets a reason. New evidence — measurements,
a working prototype, a real-world failure — is the way to reopen it.

## Review and merging

- The maintainer reviews and merges. Sensitive areas (crypto/auth,
  installer, self-update, privacy defaults, config generation — see
  [CONTRIBUTING.md](CONTRIBUTING.md)) get slower, stricter review and
  require tests. That is deliberate.
- CI must pass on the exact commit being merged. Skipped or blocked
  checks are reported as such, never counted as passing.
- Review capacity is the project's scarcest resource. Small, single-purpose
  PRs with tests and honest test reports are reviewed first; large mixed
  PRs wait. A slow review is a capacity limit, not a rejection.

## Becoming a maintainer or reviewer

Roles beyond contributor are open, but they are earned and offered, not
claimed. The realistic path:

1. Contribute testing reports, fixes, docs, or reviews that land.
2. Review other people's PRs, especially in an area you know well.
3. The maintainer may then offer a reviewer role for specific paths
   (recorded in [MAINTAINERS.md](MAINTAINERS.md) and, where relevant,
   `.github/CODEOWNERS`), and later broader maintainership.

No one is listed as a maintainer or reviewer in this repository until
they have agreed to it and the maintainer has recorded it. If you want
to help review, say so in an issue or Discussion — a second reviewer for
the sensitive paths is one of the project's standing needs.

## Money

Grandgetta is fully free forever, including commercial use. There is no
paid tier, no per-server fee, no user cap, no bounty program, and no
payment promise for contributions. Voluntary, transparent donations may
be mentioned as a future option only; there are currently no payment
links, and donating would never unlock features or priority.

## Changing this document

Changes to governance are proposed like any other large change — an
issue or Discussion first — and take effect when the maintainer merges
the change to this file. Until then, the model above is the model.
