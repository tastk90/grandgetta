# Security Policy

## Supported versions

| Version | Supported |
|---|---|
| 1.0.7 (latest stable, see `STABLE_VERSION`) | Yes — security fixes land here or in its successor |
| 1.0.8 (experimental, unreleased) | Not a public release; findings against it are welcome privately, but it carries no support promise |
| Anything older than 1.0.7 | No — please update to the latest stable before reporting |

Only the latest stable release is supported. Grandgetta is a
single-maintainer volunteer project (see [GOVERNANCE.md](GOVERNANCE.md)),
so there are no long-term-support branches and no backports to old
versions.

## Reporting a vulnerability

**Do not open a public issue for a security problem, and never post a
secret, token, private key, real server IP, or live subscription link in
an issue or PR.**

Report privately, in this order of preference:

1. **GitHub private vulnerability reporting** for this repository:
   https://github.com/tastk90/grandgetta/security/advisories/new
   (the "Report a vulnerability" button under the repository's Security
   tab). This keeps the report, the fix, and the eventual advisory in
   one private place. Note: this route only works once private
   vulnerability reporting / Security Advisories are activated in the
   repository settings; if the link 404s, use route 2 instead and say
   the private route was unavailable.
2. If that route is unavailable, contact the owner-maintainer (Gak)
   privately through GitHub: https://github.com/tastk90 — say only that
   you have a security report and ask for a private channel; do not put
   exploit details in a public place to get attention.

There is no project security email address; GitHub is the contact route,
so reports are not lost in an unmonitored inbox.

### What to include

- Affected version (output of `grandgetta version`, or the release tag)
  and, if you built from source, the commit.
- Install mode (root / no-root / shared hosting / Windows) and OS/arch.
- How to reproduce, step by step, with secrets and real IPs redacted.
- The impact you observed: what an attacker gains, and what access they
  need first (unauthenticated, panel token, local user, root).
- Whether you believe it is already being exploited, and any evidence.

### What to expect — honestly

- An acknowledgement when the maintainer next reads reports. This is one
  volunteer, not a security team: expect days, not hours, and there is
  no service-level agreement. A report that sits unanswered for a long
  time is a capacity problem, not a dismissal — a polite private ping is
  fine.
- An assessment of severity and affected versions, and a fix in the next
  stable release where feasible. Security fixes are not held back to
  bundle with features.
- Credit in the release notes / advisory under the name or handle you
  choose, unless you ask to stay anonymous.
- Please give a reasonable window to fix the issue before public
  disclosure, and coordinate the disclosure date with the maintainer.
  If a vulnerability is already public or being exploited, say so in the
  report so the response can be prioritized accordingly.

There is no bug-bounty program and no payment promise. Reports are still
genuinely valued and credited.

### Scope

In scope: the Rust core and panel, the Go fallback core, the installer
and update path, backup encryption, config generation, and anything that
could leak user traffic, credentials, or server identity, or weaken the
fail-closed privacy defaults.

Out of scope: vulnerabilities in third-party engines Grandgetta
configures (Xray, sing-box, Tor, and similar — report those upstream;
tell us privately too if Grandgetta's generated config makes it worse),
social engineering of individual operators, and issues that require an
attacker to already have root on the server.

Please test only on servers you own or are authorized to test. Do not
access, modify, or exfiltrate other people's data while investigating.

## Notes for operators

- Panel secrets (for example `GAK_PANEL_TOKEN`) belong only on your
  server: never in Git, logs, issues, or chat. If one leaks, rotate it;
  deleting the message that contained it is not enough.
- Release binaries are published with `SHA256SUMS.txt`. By default
  the installer and updater refuse downloads they cannot verify
  against a checksum. The one explicit escape hatch is
  `GAK_ALLOW_UNVERIFIED=1`: an operator who sets it accepts an
  unverified download, with a loud warning, at their own risk. Never
  set it on someone else's server or in documentation examples.
- The Go core is experimental and panel-only; it is not a security or
  feature equivalent of the Rust core (open audit items GG-04/GG-71).
  Do not substitute it for the Rust core on a production server.

## Release integrity

Release assets ship with `SHA256SUMS.txt` and GitHub
build-provenance attestations:

    gh attestation verify grandgetta-<version>-linux-x86_64 --repo tastk90/grandgetta

Verification, precisely: checksum verification in the installer and
updater is mandatory by default, except when the operator explicitly
sets `GAK_ALLOW_UNVERIFIED=1` (unverified download accepted at their
own risk, with a warning). Attestation verification is
**warning-only** when the `gh` CLI is missing or present but
unauthenticated — the SHA256 is still verified and a warning says
the attestation was not checked; a failed attestation verification
refuses the download. Set `GAK_REQUIRE_ATTESTATION=1` to make a
checked attestation mandatory.

Only tagged public GitHub Releases are releases. Development builds,
release candidates, and soak-test binaries are experimental artifacts and
must not be presented or used as a public release (see
[RELEASE-POLICY.md](RELEASE-POLICY.md)).

## Review process for sensitive areas

Changes to the installer, update system, CI workflows, crypto/auth
code, backup code, or anything handling user data require maintainer
review (see `.github/CODEOWNERS`) and must pass CI, clippy
(`-D warnings`), ShellCheck, gitleaks secret scanning and CodeQL
(`.github/workflows/security.yml`). Dependabot watches GitHub Actions,
Cargo and Go modules weekly.

Security is never weakened to make tests pass, and an unrun test is
never reported as a passed test.
