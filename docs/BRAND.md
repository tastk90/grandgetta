# Grandgetta — Brand and philosophy

## Slogans

- **Control the chaos.**
- **Built for weak servers. Ready for hard networks.**

What they mean, precisely — and what they do not promise:

- *Control the chaos* is about the operator's side of a hostile
  network: ports blocked, IPs filtered, protocols fingerprinted, free
  servers dying without warning. Grandgetta's answer is control —
  measured profiles, fail-closed routing, honest health states,
  rollback paths — not magic. It does not promise that any config
  works on any network, and it never invents a fake one when none
  does.
- *Built for weak servers* means weak, shared, and no-root machines
  are the primary design target, not a degraded afterthought: a
  zero-dependency Rust panel measured at roughly 3 MB idle RSS
  (panel only; see the
  [validation handbook](en/validation-handbook.md) for exact figures,
  scope, and what is not claimed — in particular, no full-stack
  128 MB claim exists).
- *Ready for hard networks* means the design assumes filtering,
  fingerprinting, and burned IPs from the start: multiple transports,
  carrier-aware ordering from local signals only, CDN fronting, and
  honest "unverified" states. Ready is a design posture, not a
  guarantee of survival on any specific carrier; carrier behaviour
  is only claimed where it was measured inside that network.

## Inspired, not copied

The name Grandgetta is inspired by Grundgetta, the grumpy guardian
character from Sesame Street / the Muppets, with the spelling changed.
The mascot artwork in this repository is original and independent.
Grandgetta is not affiliated with, endorsed by, or connected to Sesame
Workshop, the Muppets, or any of their owners, and no trademark is
claimed over their names or characters. The mascot is a guardian, not
a costume: it stands for suspicion of open ports, weak passwords, and
unmeasured claims. Do not redraw it into a copy of any existing
character, and do not use it to imply endorsement by anyone.

## Archetype: guardian, strategist, rebel

Grandgetta is a guardian first: suspicious of every open port,
unimpressed by weak passwords, happiest when everything is encrypted,
backed up and boring. A strategist second: it reads the server, the
network and the budget, then picks the smallest configuration that
actually works. A rebel third: fully free forever, including
commercial use, built for the servers nobody else designs for —
weak, shared, no-root, half-filtered.

## Story (short, and deliberately unexaggerated)

Networks under pressure are chaos. Grandgetta is the grumpy guardian
who stands in that chaos and says: not today. Small enough that the
panel idles in a few megabytes of RAM, stubborn enough to fail closed
instead of leaking, honest enough to say "unverified", "blocked", or
"interrupted" instead of pretending. That is the whole story. There
is no origin myth, no download-count bragging, and no superlative
that a measurement cannot cash.

## Philosophy: seven principles

1. **Fully free and open source, forever** — personal and commercial,
   no paid tier, no per-server fee, no user cap with its own core.
   GPL-3.0-or-later; third-party components keep their own licences.
   Free is not a trial and not a funnel.
2. **Fail closed, never leak** — when no route is valid, block; never
   fall back to direct and call it fine. Privacy is a routing
   property, not a settings-page promise: encrypted DNS detoured
   through the proxy, plain HTTP blocked in privacy mode, randomness
   that errors instead of falling back to something predictable.
3. **Honest verification** — verified, unverified, failed, blocked,
   skipped, and interrupted are different words, and we use the right
   one. Every published number carries its version, commit, scope
   (panel / engine / full-stack), and environment. Failed and
   interrupted runs stay in the record. An unfinished soak is never
   a successful soak.
4. **Lightweight by design** — weak and no-root servers are
   first-class. Zero-dependency Rust core, small binary, measured
   memory — and the discipline to say which scope a number belongs
   to instead of letting a panel figure pose as a full-stack figure.
5. **Fewer, fully-stable protocols over many half-done ones** — a
   protocol counts as working only where a real client completed a
   real connection. Config generation is not proof.
6. **No secrets in logs, errors, issues or chat — ever.** Tokens and
   subscription URLs are redacted before they can reach an error
   message; secret-bearing files are `0600` from creation.
7. **The user keeps control** — sensitive changes need approval and a
   rollback path; automation is rule-based, not an autonomous agent
   making unsupervised changes. Dry-run before apply, snapshot
   before mutation, explicit states (including DEGRADED) instead of
   silent partial installs.

## Enemies

- **Bloat** — panels that need a big server to manage a small one.
- **Fog** — fake health, fake countries, fake residential labels.
- **Leak** — DNS, direct fallback, tokens in error messages.
- **Break** — updates and reinstalls that destroy working setups.
- **Noise** — hype, emoji walls and claims nobody measured.

## Voice

Short. Precise. Honest. Fail-closed over false confidence. Measured
numbers or no numbers. If it was not tested, say it was not tested.
Attract developers with real engineering problems and open issues,
not star-begging. Persian, English and Russian stay in separate
files, never mixed. Development is AI-assisted and that is disclosed
plainly wherever it matters; the maintainer reviews, decides, and
answers for the result.

## Visual identity (future guidance only)

The approved mascot image stays as-is; do not redesign or replace it.
Future guidance: dark glass surfaces, one accent color, SVG icons, no
emoji in UI or README, Vazirmatn for Persian, correct RTL.

## Release lines

- v1.0.6 — "The Stabilization Release": security, install and proof
  fixes over new features.
- v1.0.7 — current public stable.
- v1.0.8 — experimental stabilization candidate, **NO-GO** for
  release at time of writing (open findings GG-04/GG-59/GG-71,
  24-hour soak unfinished). It gets a codename only if and when it
  actually ships.
