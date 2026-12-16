# Launch kit — DRAFTS ONLY, NOT PUBLISHED

**Nothing in this file has been posted anywhere.** Every text needs
the maintainer's explicit approval, a re-check of the target
community's current rules at posting time, and the maintainer present
to answer replies. Several communities restrict AI-generated posts:
development of Grandgetta is AI-assisted (disclosed in every draft
below), and the final posted text must be the maintainer's own words.
This kit supersedes `announcements-drafts.md`, whose drafts are
merged and updated here.

Goal: attract **developers and testers**, not stars. Every draft
leads with an engineering problem, states limitations up front, and
asks for critique or a test report. No superlatives, no download
counts, no upvote requests, no cross-posting the same text
everywhere at once.

## Facts every draft must stay consistent with

- Grandgetta: smart, lightweight, AI-friendly (rule-based automation,
  not an autonomous AI) management layer for weak and no-root
  servers. It installs, configures, checks, backs up, and repairs
  existing proxy cores (sing-box/Xray); it is not a new protocol.
  Long-term goal: manage other panels (3x-ui, Marzban, Hiddify) from
  one lightweight layer — future, not current.
- Fully free forever, including commercial use; no paid tier, no
  per-server fee, no user cap with its own core. GPL-3.0-or-later.
- Rust core, zero dependencies (`std` only). Panel measured at
  roughly 3 MB idle RSS (**panel only** — no full-stack 128 MB claim;
  exact figures, scope, and hashes in
  `docs/en/validation-handbook.md`). Go fallback core is experimental
  and panel-only (GG-04/GG-71 open).
- **Public stable v1.0.7. v1.0.8 is experimental and NO-GO**: open
  findings GG-04 (Go parity), GG-59 (env-as-state), GG-71 (Go user
  management/accounting absent, explicit 501), 24-hour soak
  unfinished (three attempts INTERRUPTED by host reboots; two runs
  in progress at last update — never quote as passed).
- Not verified / blocked: DNS packet capture (BLOCKED), clean-VM
  install (BLOCKED), ARM64 hardware and Windows (NOT VERIFIED), Iran
  carrier behaviour from outside, real per-protocol handshakes in
  the checker still being completed. No independent security audit.
- Development is AI-assisted; the maintainer reviews, decides, and
  answers for the result. Say so plainly, especially where a
  community's rules ask.

---

## 1. Short repository description (GitHub "About")

> Control the chaos. Lightweight, fail-closed proxy/VPN management
> layer for weak and no-root servers — zero-dependency Rust panel,
> honest verification, fully free forever (GPL-3.0).

## 2. Technical description (one paragraph, for directories/listings)

> Grandgetta is an open-source management layer for proxy/VPN servers
> that are too weak, too shared, or too rootless for conventional
> panels. A zero-dependency Rust core (hand-rolled JSON and
> SHA-256/HMAC, AES/TLS delegated to system `openssl`, fail-closed
> randomness from `/dev/urandom`) installs, configures,
> health-checks, backs up, and repairs existing sing-box/Xray cores,
> picks a profile from measured RAM/disk, and orders configs by
> carrier using only local signals. Privacy mode fails closed:
> encrypted DNS detoured through the proxy, plain HTTP blocked, no
> direct fallback. Every published measurement carries version,
> commit, scope (panel/engine/full-stack), and status — including
> FAIL, BLOCKED, and INTERRUPTED results. Public stable v1.0.7;
> v1.0.8 is an experimental NO-GO candidate. Fully free forever,
> including commercial use.

## 3. Persian Telegram introduction (draft)

> سلام. گرندگتا رو معرفی می‌کنم؛ یه پروژهٔ متن‌باز و کاملاً رایگان
> (شخصی و تجاری، بدون نسخهٔ پولی) برای سرورهای ضعیف و بدون روت —
> همون سرورهای رایگان و ارزونی که پنل‌های معمول روشون جا نمی‌شن.
>
> گرندگتا پروتکل جدید نیست؛ یه لایهٔ مدیریته که هسته‌های موجود
> (sing-box و xray) رو نصب، پیکربندی، بررسی، بک‌آپ و تعمیر می‌کنه.
> هستهٔ پنل راستِ بدون هیچ وابستگیه و حافظهٔ بی‌کار خود پنل حدود
> ۳ مگابایت اندازه‌گیری شده (فقط پنل، نه کل پشته؛ عدد دقیق و روشش
> توی ریپو هست). حالت حریم خصوصی بسته‌شونده‌ست: مسیر معتبر نباشه
> بلاک می‌کنه، مستقیم نمی‌شه که نشت بده.
>
> صادقانه بگم چی هنوز تموم نیست: نسخهٔ پایدار عمومی 1.0.7 ـه؛
> 1.0.8 هنوز آزمایشی و NO-GO ـه، تست پایداری ۲۴ ساعته‌اش تموم
> نشده (چند تلاش به‌خاطر ری‌بوت میزبان قطع شد)، روی ARM64 و ویندوز
> تأیید نشده و حسابرسی امنیتی مستقل هم نداره. توسعه‌اش با کمک هوش
> مصنوعیه و خودم بازبینی و تصمیم‌گیری می‌کنم.
>
> چیزی که بیشتر از هرچیزی لازم دارم ستاره نیست؛ گزارش تسته — مخصوصاً
> روی سرور ضعیف، بدون روت یا اشتراکی، حتی اگه نصب ناموفق باشه.
> ایشوهای باز با معیار پذیرش مشخص توی ریپو هستن.
>
> https://github.com/tastk90/grandgetta

## 4. English Reddit introduction (draft)

Venue note: check the subreddit's current self-promotion and
AI-content rules first; a weekly "what are you working on" thread may
be the right venue instead of a standalone post. Disclose authorship.
Rewrite in the maintainer's own words before posting.

> Title: Zero-dependency Rust management layer for 512 MB no-root
> servers — critique and test reports wanted
>
> I maintain Grandgetta, an open-source management layer for the
> servers people actually have: free tiers, shared hosting, weak
> VPSes without root, where conventional proxy panels don't fit. It
> manages existing cores (sing-box/Xray) rather than being a new
> protocol: install, configure, health-check, back up, repair,
> profile selection from measured RAM, carrier-aware config ordering
> from local signals only.
>
> The constraint that shapes everything: the Rust core has zero
> dependencies, `std` only. Hand-rolled JSON and SHA-256/HMAC,
> AES/TLS delegated to system `openssl` (fail-closed when absent),
> randomness from `/dev/urandom` that errors instead of falling
> back. Panel idle RSS measures around 3 MB — panel only, and the
> repo's validation handbook states scope, commit, and hash for
> every number, including the failures.
>
> Honest state: public stable is v1.0.7. v1.0.8 is experimental and
> NO-GO — open findings include Go-fallback parity (GG-04/GG-71)
> and env-as-state (GG-59); the 24h soak has been interrupted three
> times by host reboots and is still running, not passed. ARM64 and
> Windows are not verified, DNS packet capture and clean-VM install
> are blocked in my test environment, and there has been no
> independent security audit. Development is AI-assisted; I review
> and answer for the result.
>
> Fully free forever including commercial use, GPL-3.0. What I want
> is not stars: it's critique of the zero-dependency trade-off and
> install reports from weak/no-root machines, failed ones included.
> Open validation tasks with acceptance criteria are in the repo.
>
> https://github.com/tastk90/grandgetta

## 5. Show HN (draft)

Venue note: Show HN requires something people can try, the submitter
to be the author, and a factual title. No upvote requests anywhere.
Post only when the maintainer can stay and answer for several hours.

> Title: Show HN: Grandgetta – zero-dependency Rust panel layer for
> weak, no-root servers
>
> First comment (author):
>
> I built this because the servers many people actually have — free
> tiers, shared hosting, 512 MB VPSes without root — are exactly the
> ones existing proxy panels do not fit on. Grandgetta is a
> management layer, not a new protocol: it installs, configures,
> checks, backs up, and repairs sing-box/Xray cores, picks a profile
> from measured RAM/disk, and orders configs by detected carrier
> using only local signals (nothing is sent to a third-party
> lookup). Privacy mode fails closed: encrypted DNS through the
> proxy, plain HTTP blocked, no direct fallback.
>
> Technical choices I expect to be argued with, and want argued
> with: the Rust core has zero dependencies (hand-rolled JSON and
> SHA-256/HMAC, AES/TLS delegated to system openssl, fail-closed
> randomness); the panel binds loopback by default and refuses a
> public bind without a token; automation is rule-based with admin
> approval for sensitive changes, not an autonomous agent. A Go
> fallback implements part of the panel surface and is explicitly
> experimental — parity is an open finding, not a claim.
>
> What is not done, stated up front: v1.0.8 is NO-GO (open findings
> GG-04/GG-59/GG-71), the 24-hour soak is unfinished after three
> host-reboot interruptions, ARM64/Windows are unverified, DNS
> packet capture and clean-VM install are blocked in my
> environment, and there is no independent security audit.
> Development is AI-assisted; I review, decide, and answer for it.
> The validation handbook in the repo records PASS/FAIL/BLOCKED/
> INTERRUPTED results with commit and scope, failures included.
>
> Fully free forever including commercial use, GPL-3.0. Happy to
> answer questions about the zero-dependency trade-off or running on
> no-root hosts.

## 6. GitHub Discussions welcome (draft)

> Welcome. Grandgetta is a lightweight, fail-closed management layer
> for weak and no-root proxy/VPN servers — built for weak servers,
> ready for hard networks, fully free forever.
>
> Before posting, three honest facts: public stable is **v1.0.7**;
> **v1.0.8 is experimental and NO-GO** (open findings GG-04/GG-59/
> GG-71, 24h soak unfinished); and there has been **no independent
> security audit** yet. Development is AI-assisted and disclosed;
> the maintainer reviews and decides.
>
> Good posts here: install reports from weak/no-root/shared machines
> (failed installs are valuable — include OS, RAM, root or not, and
> the exact error, with secrets redacted); carrier/network
> observations measured from inside that network; critique of the
> zero-dependency Rust trade-off; translation help (see
> `docs/translation-status.md`).
>
> Rules: never paste tokens, subscription URLs, or private keys —
> redact first, the checker does it for its own errors and so should
> we. "Verified" means a real client completed a real connection;
> config generation alone is "unverified", and that's a fine thing
> to report as-is.

## 7. Rust community drafts (merged from announcements-drafts)

Persian Rust community and Rust Users Forum / r/rust variants from
the earlier drafts remain valid in structure — engineering problem,
three decisions to critique (zero-dependency hand-rolled
JSON/SHA-256 with openssl delegation; fail-closed randomness;
local-signals-only carrier ordering), honest limits, free forever —
with these mandatory updates before any use: stable v1.0.7 /
v1.0.8 NO-GO wording, GG-04/GG-59/GG-71 named, soak described as
interrupted/running (never passed), AI-assisted development
disclosed up front, and panel-RSS figures quoted panel-only with a
handbook link. Community rules (self-promotion, AI-content,
announcement categories) must be re-checked at posting time, and
the maintainer posts as a participant who stays to answer.

## 8. FAQ (draft answers)

**Is it really free? What's the catch?**
Fully free forever, personal and commercial, no paid tier, no
per-server fee, no user cap with its own core, GPL-3.0-or-later.
The catch is maturity, stated plainly: no independent audit yet,
some platforms unverified, v1.0.8 not released.

**Is this a new VPN protocol?**
No. It manages existing cores (sing-box/Xray) and generates configs
for established transports. A protocol counts as working only where
a real client completed a real connection.

**Does the whole stack run in 128 MB?**
That is not claimed. The panel alone passes 128/256/512 MB
memory-cap tests in CI and idles around 3 MB RSS; panel + engine +
Tor together under 128 MB serving traffic has not been measured.
See the validation handbook for scope-precise figures.

**Why zero dependencies? Hand-rolled crypto sounds dangerous.**
JSON and SHA-256/HMAC are hand-rolled and tested against known
vectors; AES/TLS are delegated to system `openssl`, fail-closed
when absent — no hand-rolled ciphers. The payoff is a ~1.2 MB
binary, offline builds, and no dependency tree to audit. The cost
is real: more code we own, no independent audit yet. That trade-off
is exactly what we ask reviewers to attack.

**What does "AI-friendly / smart" mean? Is an AI running my server?**
Rule-based automation: profile selection from measured resources,
carrier ordering from local signals, self-healing checks with
approval and rollback for sensitive changes. No autonomous agent
makes unsupervised changes. Separately, development of the project
itself is AI-assisted and disclosed.

**Why is v1.0.8 not released if CI is green?**
Green CI is necessary, not sufficient. Open findings GG-04/GG-59/
GG-71, an unfinished 24-hour soak (interrupted three times by host
reboots, currently running), blocked DNS packet capture and
clean-VM install, and unverified ARM64/Windows keep it NO-GO.
Shipping anyway would break the project's own verification rules.

**Can the server owner see my traffic?**
On a single-server setup the owner sees user IP, destination
IP/domain, timing and volume; HTTPS content is not readable, plain
HTTP is (privacy mode blocks it). Multilayer mode (Tor/second
server) separates who sees the incoming IP from who sees the
destination, at a speed cost. Details and limits: privacy docs.

**Will it work on my carrier / during a shutdown?**
Unverified unless measured inside that network — we don't claim
carrier figures from outside. With a full international shutdown
and no in-country relay, no config works, and we don't fabricate
ones that pretend to.

## 9. Responses to common architectural criticisms (drafts)

**"Hand-rolled JSON/crypto in a security tool is irresponsible."**
Fair challenge, and the boundary matters: ciphers and TLS are not
hand-rolled — system `openssl`, fail-closed. Hand-rolled parts are
JSON and SHA-256/HMAC with known-vector tests, chosen for offline
builds and zero dependency tree on machines where a toolchain
update may be impossible. No independent audit has happened yet;
that's stated in the README, not buried. If you find a flaw, the
issue tracker and acceptance criteria are open.

**"Another panel? 3x-ui/Marzban/Hiddify exist."**
For a root server with gigabytes of RAM, use them — seriously.
Grandgetta targets the machines they don't fit: weak, shared,
no-root. Long-term direction is managing those panels from one
lightweight layer, which is roadmap, not current fact.

**"Go fallback that's incomplete is a security hole."**
It was a silent-substitution risk; that's GG-04, still open and
labelled as such. Current state: Go core is experimental,
panel-only, opt-in only in the installer, missing user management/
accounting returns explicit 501 (GG-71), and docs no longer claim
API parity. Incomplete and labelled beats incomplete and hidden;
full parity or removal is the fix, not marketing.

**"Env vars as state (GG-59) is a design smell."**
Agreed, and it's recorded as an open finding rather than defended.
Mitigations (locked snapshots, original-env snapshot) reduce the
blast radius; the root-cause rewrite is deliberately not rushed
into a stabilization release.

**"Your benchmarks are loopback toys."**
Correct, and labelled loopback, panel/engine/full-stack scoped,
with commit and hash. They bound panel cost; they claim nothing
about carrier throughput. The most useful contribution is a
measurement from a real weak server or carrier network using the
handbook's reporting format — especially one that contradicts ours.

**"AI-assisted code can't be trusted."**
Don't trust it; verify it. That's why results are published with
statuses including FAIL/BLOCKED/INTERRUPTED, why negative controls
must fail, and why v1.0.8 stays NO-GO until soak and findings
close. The maintainer reviews and answers for every change;
disclosure is in the open so you can judge with full information.

**"Free forever means abandoned or secretly monetised."**
GPL-3.0-or-later, no paid tier, no telemetry funnel, no user cap.
Sustainability risk is real for any solo-maintained project; the
mitigation is open code, open issues with acceptance criteria, and
docs that let someone else pick it up.

## Posting checklist (before any draft goes out)

- [ ] Maintainer approved the exact final text, in their own words.
- [ ] Target community rules re-checked (self-promotion, AI-content,
      announcement venue).
- [ ] Authorship and AI-assisted development disclosed.
- [ ] Version facts current at posting time (stable / NO-GO / soak
      status re-verified that day — a finished soak changes the text).
- [ ] Maintainer available to answer replies for the first hours.
- [ ] No upvote requests, no simultaneous cross-posting, no claim
      beyond the validation handbook.
