# Maintainers

Grandgetta is currently a single-maintainer project. This file lists
everyone with a maintainer or reviewer role, and nobody else — if a name
is not here, that person has not agreed to a role, whatever their
contribution history.

## Owner-maintainer

| Name | GitHub | Responsibilities |
|---|---|---|
| Gak | [@tastk90](https://github.com/tastk90) | Repository owner; final decision on merges, releases, roadmap, security response, and Code of Conduct enforcement (see [GOVERNANCE.md](GOVERNANCE.md)) |

Contact route: GitHub. Security reports follow [SECURITY.md](SECURITY.md)
(private vulnerability reporting first); conduct reports follow
[CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md). There is no project email
address.

## Reviewers

None yet. A second reviewer for the sensitive paths (crypto/auth,
installer, self-update, privacy defaults, config generation) is a
standing need; see [GOVERNANCE.md](GOVERNANCE.md) for how the role is
earned and offered.

## Open roles

These are open in the sense that help is wanted and a path exists — they
are not vacant seats to claim, and taking one on starts with contributing
in that area and agreeing it with the maintainer:

- **Reviewer, sensitive paths** — installer, update, crypto/auth, backup.
- **Testing** — clean-VM install matrix, ARM64, Windows, weak-server soak.
- **Documentation and translation** — fa/en/ru parity; each language in
  its own files, never mixed.
- **Go core parity** — user management and traffic accounting, or an
  honest decision to narrow the Go core's scope (open items GG-04/GG-71).

Contributors who are not maintainers are credited in the release
notes of the version their work lands in (there is currently no
contributors section in the English README); testing, documentation, translation, and review count the same
as code for that. If your name is missing or wrong, open an issue.
