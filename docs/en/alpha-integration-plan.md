# Alpha integration-branch plan — DRAFT PLAN, NOT APPROVED, NOT RELEASED

> **Status: draft plan only.** Nothing in this document has been
> approved, created, merged, tagged, or published. Public stable
> remains **v1.0.7**; **v1.0.8 is experimental, unreleased, and
> NO-GO** (CI green on the frozen candidate `a934f6c`; GG-59, GG-71,
> and GG-04 open/mitigated; two 24-hour soaks running, neither
> passed). A possible `1.1.0-alpha.1` is described in
> [alpha-1.1.0-architecture-changelog.md](alpha-1.1.0-architecture-changelog.md).
> This plan only defines the gates that would have to pass first.
> **No publish, tag, or merge happens without explicit final approval
> from the maintainer, naming that exact action.**

## Principle

Experimental architecture work (storage abstraction, GG-59 staged
removal, Go-core scope, signed releases, transaction journal) must
never destabilize the stable line or reach stable users by accident.
It therefore lives on a **separate experimental branch**, with its
own artifacts clearly marked alpha, and it graduates — if ever —
only through the gates below, one explicit approval at a time.

## Branch and artifact rules

- One dedicated experimental branch (name to be confirmed by the
  maintainer before creation; nothing scarce is registered or named
  without that confirmation). Alpha work targets that branch only.
- The stable line never merges alpha work piecemeal. Graduation of
  any piece to stable is a separate, reviewed decision with its own
  evidence; "it worked in alpha" is input, not proof.
- Alpha artifacts, if ever built for publication, carry an explicit
  `-alpha.N` version suffix in the version string, file names, and
  release title, and are marked pre-release wherever the platform
  supports it.
- **Stable installers and updaters must not select alpha**: no
  "latest" resolution, update check, or fallback path in stable may
  resolve to an alpha artifact, tag, or branch. Opting into alpha
  requires an explicit, documented operator action. A test must prove
  the stable updater ignores alpha artifacts (negative control: an
  alpha-only "newer" version is *not* offered to a stable install).
- Alpha builds are unsuitable for production and must say so in
  `--version`/startup output and in any download page text, not only
  in this plan.

## Prerequisites (all must hold before an alpha branch is cut)

1. **Documentation conflict resolved.** The docs branch/PR must merge
   cleanly against the frozen candidate line (the known README
   conflict resolved by merging the candidate base into the docs
   branch, line-by-line verification that no candidate fact — NO-GO
   status, GG items, numbers — is lost), with the final diff against
   the candidate containing documentation only, zero executable-code
   diff, internal links re-checked, CI green, and the PR no longer in
   a dirty merge state. Alpha docs built on a conflicting base would
   inherit exactly the stale-claim failures the review found.
2. **v1.0.8 gate respected.** The alpha line does not bypass, replace,
   or inherit the v1.0.8 decision: two soaks are running and neither
   has passed, and GG-04/GG-59/GG-71 remain open. Cutting an alpha
   branch must not be presented — internally or publicly — as
   progress toward releasing 1.0.8.
3. **Explicit architecture approval for SQLite, separately.** JSON
   stays the default/main backend (research recommendation A). SQLite
   is a proposal only and is **not integrated**; integrating it even
   as an alpha opt-in requires its own explicit architecture approval
   from the maintainer, after the benchmark/architecture discussion
   (community draft 15), including: bundled-vs-system decision with
   ARM64/musl evidence, binary/RSS budget, migration + tested
   export-back-to-JSON rollback, and who maintains the C-dependency
   update cadence. Absent that approval, alpha storage work is
   limited to the abstraction with JSON behind it.
4. **Scope written down.** The alpha's intended contents (from the
   architecture changelog draft) are confirmed item by item by the
   maintainer; anything not confirmed is out. No silent scope growth:
   new items enter through the same confirmation.
5. **Duplication check refreshed.** Open GitHub issues are re-listed
   before any alpha-related issue is opened, so alpha work coordinates
   with existing issues (at last check, 2026-12-17: clean-VM #6,
   ARM64 #7, signed releases #13, fa/ru parity #19) instead of
   duplicating them.

## Regression gates (before any alpha artifact is published)

- **Full CI green on the alpha branch head**: every workflow check
  that runs for stable, with any skipped check named and justified
  (e.g. `attest-rc` skipped by design on non-release builds) — never
  silently absent.
- **Security regression**: access-control scenarios (unauthenticated,
  wrong/expired session, CSRF, Host-header tricks, non-loopback bind
  without a strong token) pass on the alpha build; GG-04 parity
  harness results recorded if it exists by then; fail-closed
  behaviors (randomness, privacy mode, unverified-download refusal
  and its explicit `GAK_ALLOW_UNVERIFIED=1` escape) re-tested, with
  negative controls that must fail.
- **Operational regression**: install (root and no-root), upgrade
  from stable with populated state, rollback to stable from the
  pre-alpha backup, backup/restore, checker run, and reboot survival
  demonstrated on disposable machines — recorded as experimental
  evidence with exact versions/commits/SHA256, never as stable claims.
  Memory-cap evidence stays scoped: CLI-only caps are CLI-only; any
  full-stack (panel + engine + Tor) claim needs a full-stack run.
- **Soak honesty**: if an alpha soak is run, it is reported with the
  same PASS/FAIL/BLOCKED/INTERRUPTED discipline; a running or
  interrupted soak is never described as passed, and alpha soaks do
  not substitute for the v1.0.8 soaks.
- **Platform honesty**: ARM64/musl/Windows are claimed only where
  actually verified on real hardware/installs; otherwise they are
  labelled NOT VERIFIED in the alpha notes, exactly as in stable.

## Artifacts, checksums, and provenance

- Every published alpha artifact ships with `SHA256SUMS.txt` covering
  all assets, generated by the release workflow (not by hand), plus
  build-provenance attestation where the workflow supports it.
- The alpha download/install path verifies checksums by default and
  refuses on mismatch; any unverified escape is explicit, loud, and
  documented — same standard as stable, no alpha discount.
- Artifact names, version strings, and notes must make the alpha,
  experimental, unsuitable-for-production status impossible to miss,
  and must state the known limitations (GG-04/GG-59/GG-71 status at
  that time, unverified platforms, no independent audit).
- No artifact is published from a dirty tree or an unrecorded commit:
  the exact commit, workflow run, and hashes are recorded in the
  alpha notes.

## Persian readiness report before publication

Before any alpha publication step, a readiness report **in Persian**
is prepared for the maintainer covering, at minimum:

- exact scope included and excluded, and what remains experimental;
- gate results above (CI, security, operational, soak, platform),
  each with evidence links and honest NOT RUN / BLOCKED entries;
- artifact list with checksums and provenance status;
- migration/backup/rollback instructions as they will be published;
- known limitations GG-04/GG-59/GG-71 and any new findings;
- the exact publication actions requested (branch, tag, release,
  announcement texts), each awaiting separate explicit approval.

Publication proceeds only after the maintainer has read that report
and approved. The report is a decision document, not a formality:
unresolved BLOCKED items are stated as blockers, not footnotes.

## Approval rules (hard stops)

- **No publish, tag, or merge without explicit final approval** from
  the maintainer, naming that exact action and target. Approval of
  this plan is not approval to execute it; approval to cut a branch
  is not approval to tag; approval to tag is not approval to publish
  or announce.
- No force-push, history rewrite, or branch deletion on stable,
  candidate, or docs lines as part of alpha work.
- No announcement text is posted from drafts without the maintainer's
  own-words final text and a same-day re-check of version facts and
  target-community rules (see `docs/launch-kit.md`), including the
  non-affiliation statement and AI-assisted development disclosure.
- If any gate fails or is blocked, the alpha stops at that gate and
  the failure is reported as-is. Working around a gate — renaming,
  re-scoping after the fact, or quietly dropping a check — is treated
  as a failed gate, not a passed one.
