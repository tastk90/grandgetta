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
  `docs/en/validation-handbook.md`). The ~1.2 MB binary figure belongs
  to the **experimental v1.0.8 candidate**, not to stable v1.0.7 —
  always label it experimental when quoted. Go fallback core is
  experimental and panel-only (GG-04/GG-71 open); its `/api/configs`
  route is a static stub note, not config management, while
  users/me/configs15/carrier return explicit 501.
- Panel UI identity, stated accurately: the panel/subscription UI
  currently shipped is the **original Sanaei 3x-ui UI**, unchanged,
  until the final Grandgetta UI is designed; the DLN Liquid Circle UI
  is the maintainer's target design, not what ships today.
  `docs/index.html` is an intro page, not the panel UI.
- Non-affiliation (include in every launch text): Grandgetta is not affiliated with or endorsed by Sanaei/3x-ui, Marzban, Hiddify, or any other panel project it can manage or interoperate with.
  The mascot/branding is likewise not affiliated with Sesame Workshop
  or the Muppets.
- **Public stable v1.0.7. v1.0.8 is experimental and NO-GO.** Latest
  verified candidate state (2026-12-17): CI green on commit
  `a934f6c` — 11 checks successful, `attest-rc` skipped by design.
  Audit findings GG-48..GG-70, GG-02, and GG-05 are fixed with
  regression tests; **GG-59, GG-71, and GG-04 remain open/mitigated**.
  Green CI does not make it a release: two 24-hour soaks are running
  and **neither has passed** (earlier attempts were INTERRUPTED by
  host reboots; never quote a running soak as passed). Development is
  frozen at that candidate pending soak verification.
- Memory-cap scope, stated accurately: the 128/256/512 MB memory-cap
  checks in CI are **CLI-only** (`version` and `toggles --json` under
  the cap in `tests/acceptance.sh`, not `serve`). They are not
  panel-serving or full-stack (panel + engine + Tor) evidence.
- SQLite research (isolated experiment, not integrated): the
  recommendation is **A — JSON stays the default/main backend**;
  revisit SQLite only as opt-in beyond roughly 1,000 users or when
  accounting write rates make the O(N) rewrite cost real. Numbers
  (shared x86_64 VM, synthetic data): at 10,000 users SQLite-WAL
  updates ~187× and concurrent throughput ~144× JSON; below ~100
  users the difference was negligible; bundled SQLite added ~1.09 MB
  (+247%) to the experimental binary. ARM64/musl/Windows NOT
  VERIFIED. SQLite is a proposal/discussion, never a shipped feature
  in any launch text.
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
> honest verification, fully free forever (GPL-3.0). Not affiliated
> with Sanaei/3x-ui, Marzban, or Hiddify.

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
> v1.0.8 is an experimental NO-GO candidate (CI green on the frozen
> candidate, soaks still running, GG-04/GG-59/GG-71 open). The panel
> UI currently shipped is the original Sanaei 3x-ui UI; the DLN
> Liquid Circle UI is the target design. Fully free forever,
> including commercial use. Grandgetta is not affiliated with or endorsed by Sanaei/3x-ui, Marzban, Hiddify, or any other panel project it can manage or interoperate with.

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
> 1.0.8 هنوز آزمایشی و NO-GO ـه (CI کاندید فریز سبزه و GG-48 تا
> GG-70 و GG-02 و GG-05 رفع شدن، اما GG-04 و GG-59 و GG-71 بازن و
> دو تست پایداری ۲۴ ساعته هنوز در حال اجراست و هیچ‌کدام قبول نشده؛
> چند تلاش قبلی به‌خاطر ری‌بوت میزبان قطع شد)، روی ARM64 و ویندوز
> تأیید نشده و حسابرسی امنیتی مستقل هم نداره. رابط پنل فعلی UI اصلی
> Sanaei 3x-ui ـه و DLN Liquid Circle طراحی هدفه. توسعه‌اش با کمک
> هوش مصنوعیه و خودم بازبینی و تصمیم‌گیری می‌کنم.
>
> چیزی که بیشتر از هرچیزی لازم دارم ستاره نیست؛ گزارش تسته — مخصوصاً
> روی سرور ضعیف، بدون روت یا اشتراکی، حتی اگه نصب ناموفق باشه.
> ایشوهای باز با معیار پذیرش مشخص توی ریپو هستن.
>
> گرندگتا وابسته یا مورد تأیید Sanaei/3x-ui، مرزبان، هیدیفای یا هیچ پروژهٔ پنل دیگری که مدیریت یا با آن کار می‌کند نیست.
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
> NO-GO — CI is green on the frozen candidate (`a934f6c`, 11 checks,
> attest-rc skipped by design) and GG-48..GG-70/GG-02/GG-05 are
> fixed, but Go-fallback parity (GG-04/GG-71) and env-as-state
> (GG-59) remain open; two 24h soaks are running and neither has
> passed (earlier attempts were interrupted by host reboots). The
> panel UI shipped today is the original Sanaei 3x-ui UI; DLN Liquid
> Circle is the target design. ARM64 and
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
> Grandgetta is not affiliated with or endorsed by Sanaei/3x-ui, Marzban, Hiddify, or any other panel project it can manage or interoperate with.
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
> What is not done, stated up front: v1.0.8 is NO-GO (CI green on
> the frozen candidate `a934f6c` and GG-48..GG-70/GG-02/GG-05 fixed,
> but GG-04/GG-59/GG-71 open), two 24-hour soaks are running and
> neither has passed (earlier attempts died to host reboots),
> ARM64/Windows are unverified, DNS
> packet capture and clean-VM install are blocked in my
> environment, and there is no independent security audit.
> Development is AI-assisted; I review, decide, and answer for it.
> The validation handbook in the repo records PASS/FAIL/BLOCKED/
> INTERRUPTED results with commit and scope, failures included.
>
> Fully free forever including commercial use, GPL-3.0. The panel UI
> shipped today is the original Sanaei 3x-ui UI (DLN Liquid Circle is
> the target design). Grandgetta is not affiliated with or endorsed by Sanaei/3x-ui, Marzban, Hiddify, or any other panel project it can manage or interoperate with.
> Happy to answer questions about the zero-dependency trade-off or
> running on no-root hosts.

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
>
> Grandgetta is not affiliated with or endorsed by Sanaei/3x-ui, Marzban, Hiddify, or any other panel project it can manage or interoperate with.

## 7. Rust community drafts (ready text, still DRAFT — not published)

Venue note: Persian Rust community, Rust Users Forum, or r/rust —
re-check each venue's self-promotion, AI-content, and announcement
rules at posting time; the maintainer posts as a participant who
stays to answer, in their own words.

### English (Rust Users Forum / r/rust)

> Title: Grandgetta — a zero-dependency Rust management layer for
> weak, no-root proxy/VPN servers; critique wanted
>
> I maintain Grandgetta, an open-source (GPL-3.0-or-later, fully free
> forever including commercial use) management layer for servers too
> weak, shared, or rootless for conventional panels. It is not a new
> protocol: it installs, configures, health-checks, backs up, and
> repairs existing sing-box/Xray cores, picks a profile from measured
> RAM/disk, and orders configs by carrier using only local signals.
>
> Three engineering decisions I want critiqued:
>
> 1. **Zero dependencies, `std` only.** JSON and SHA-256/HMAC are
>    hand-rolled with known-vector tests; AES/TLS are delegated to
>    system `openssl`, fail-closed when absent — no hand-rolled
>    ciphers. Payoff: a small binary (the ~1.2 MB figure is the
>    experimental v1.0.8 candidate, labelled as such), offline builds,
>    no dependency tree to audit. Cost: more code we own, and no
>    independent security audit yet.
> 2. **Fail-closed randomness and privacy.** Randomness comes from
>    `/dev/urandom` and errors instead of falling back; privacy mode
>    detours encrypted DNS through the proxy, blocks plain HTTP, and
>    has no direct fallback.
> 3. **Local-signals-only carrier ordering.** Nothing is sent to a
>    third-party lookup; "verified" means a real client completed a
>    real connection, and config generation alone is reported as
>    unverified.
>
> Honest state: public stable is v1.0.7. v1.0.8 is experimental and
> NO-GO — CI is green on the frozen candidate (`a934f6c`, 11 checks
> successful, `attest-rc` skipped by design) and findings
> GG-48..GG-70, GG-02, and GG-05 are fixed, but GG-04 (Go parity),
> GG-59 (env-as-state), and GG-71 (Go user management/accounting)
> remain open, and two 24-hour soaks are running with neither passed
> yet. Memory-cap checks in CI are CLI-only (`version`/`toggles`
> under 128/256/512 MB caps), not a serving full stack; panel idle
> RSS is around 3 MB, panel only. ARM64 and Windows are not verified.
> The panel UI shipped today is the original Sanaei 3x-ui UI; the DLN
> Liquid Circle UI is the target design. A recent isolated SQLite
> storage experiment recommended keeping JSON as the default backend
> (SQLite only as a possible opt-in at much larger user counts) —
> that discussion, with numbers, is in the repo.
>
> Development is AI-assisted; I review, decide, and answer for the
> result. What I want is critique of the zero-dependency trade-off
> and install/test reports from weak, no-root, or shared machines —
> failed ones included. Prioritized contribution items with
> acceptance criteria are in `docs/en/community-issues.md`.
>
> """+NA_EN+"""
>
> https://github.com/tastk90/grandgetta

### Persian (جامعهٔ Rust فارسی)

> سلام. گرندگتا رو معرفی می‌کنم؛ لایهٔ مدیریت متن‌باز و کاملاً رایگان
> (شخصی و تجاری، GPL-3.0) برای سرورهای ضعیف، اشتراکی و بدون روت که
> پنل‌های معمول روشون جا نمی‌شن. پروتکل جدید نیست؛ هسته‌های موجود
> sing-box و xray رو نصب، پیکربندی، بررسی، بک‌آپ و تعمیر می‌کنه،
> پروفایل رو از RAM و دیسک اندازه‌گیری‌شده انتخاب می‌کنه و کانفیگ‌ها
> رو فقط با سیگنال محلی بر اساس اپراتور مرتب می‌کنه.
>
> سه تصمیم مهندسی که نقدشون رو می‌خوام: (۱) هستهٔ راست بدون هیچ
> وابستگی، فقط `std` — JSON و SHA-256/HMAC دستی با تست بردار شناخته‌شده،
> AES/TLS واگذارشده به `openssl` سیستمی و بسته‌شونده وقتی نیست؛ عدد
> حدود ۱٫۲ مگابایت باینری مال کاندید آزمایشی 1.0.8 است و همان‌طور
> برچسب می‌خورد. (۲) تصادفی‌سازی و حریم خصوصی بسته‌شونده: خطا به‌جای
> fallback، DNS رمزنگاری‌شده از داخل پروکسی، HTTP ساده مسدود و بدون
> مسیر مستقیم. (۳) مرتب‌سازی اپراتوری فقط با سیگنال محلی، بدون ارسال
> چیزی به سرویس بیرونی؛ «تأییدشده» یعنی کلاینت واقعی اتصال واقعی
> کامل کرده باشد.
>
> وضعیت صادقانه: پایدار عمومی 1.0.7 است؛ 1.0.8 آزمایشی و NO-GO است —
> CI کاندید فریز (`a934f6c`) سبز است (۱۱ بررسی موفق، `attest-rc` طبق
> طراحی رد شده) و GG-48 تا GG-70 و GG-02 و GG-05 رفع شده‌اند، اما
> GG-04 و GG-59 و GG-71 بازند و دو تست پایداری ۲۴ ساعته در حال
> اجراست و هیچ‌کدام هنوز قبول نشده‌اند. تست سقف حافظه در CI فقط CLI
> است (`version` و `toggles` زیر سقف‌های ۱۲۸/۲۵۶/۵۱۲)، نه تمام‌پشتهٔ
> در حال سرویس؛ RSS بی‌کار پنل حدود ۳ مگابایت و فقط پنل است. ARM64 و
> ویندوز تأیید نشده‌اند. رابط پنل فعلی UI اصلی Sanaei 3x-ui است و
> DLN Liquid Circle طراحی هدف است. آزمایش ایزولهٔ اخیر SQLite توصیه
> کرد JSON پیش‌فرض بماند (SQLite فقط opt-in احتمالی در شمار کاربر
> خیلی بالاتر)؛ بحث و اعدادش در ریپو هست.
>
> توسعه با کمک هوش مصنوعی است و خودم بازبینی، تصمیم‌گیری و پاسخ‌گویی
> می‌کنم. چیزی که می‌خوام نقد موازنهٔ بدون‌وابستگی و گزارش تست روی
> ماشین ضعیف/بدون روت/اشتراکی است، حتی ناموفق. موردهای اولویت‌دار
> مشارکت با معیار پذیرش در `docs/fa/community-issues.md` هستند.
>
> """+NA_FA+"""
>
> https://github.com/tastk90/grandgetta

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
That is not claimed. The 128/256/512 MB memory-cap checks in CI are
CLI-only — `version` and `toggles --json` under the cap, not `serve`
— and the panel idles around 3 MB RSS (panel only). Panel + engine +
Tor together under 128 MB serving traffic has not been measured.
See the validation handbook for scope-precise figures.

**Why zero dependencies? Hand-rolled crypto sounds dangerous.**
JSON and SHA-256/HMAC are hand-rolled and tested against known
vectors; AES/TLS are delegated to system `openssl`, fail-closed
when absent — no hand-rolled ciphers. The payoff is a small binary
(~1.2 MB for the experimental v1.0.8 candidate — that figure is
experimental, not the stable release), offline builds, and no
dependency tree to audit. The cost
is real: more code we own, no independent audit yet. That trade-off
is exactly what we ask reviewers to attack.

**What does "AI-friendly / smart" mean? Is an AI running my server?**
Rule-based automation: profile selection from measured resources,
carrier ordering from local signals, self-healing checks with
approval and rollback for sensitive changes. No autonomous agent
makes unsupervised changes. Separately, development of the project
itself is AI-assisted and disclosed.

**Why is v1.0.8 not released if CI is green?**
Green CI is necessary, not sufficient. CI is green on the frozen
candidate `a934f6c` (11 checks successful, `attest-rc` skipped by
design) and GG-48..GG-70/GG-02/GG-05 are fixed, but GG-04/GG-59/
GG-71 remain open, two 24-hour soaks are running and neither has
passed (earlier attempts were interrupted by host reboots), DNS
packet capture and clean-VM install are blocked in the maintainer's
environment, and ARM64/Windows are unverified. That keeps it NO-GO;
shipping anyway would break the project's own verification rules.

**Is SQLite coming / is state moving out of JSON?**
Not decided and not integrated. An isolated experiment recommended
keeping JSON as the default/main backend, revisiting SQLite only as
opt-in beyond roughly 1,000 users or when accounting write rates
make the O(N) rewrite cost real (at 10,000 synthetic users
SQLite-WAL was ~187× faster on updates, but bundled SQLite added
~1.09 MB, +247%, to the experimental binary; below ~100 users the
difference was negligible). The architecture discussion is open in
the repo; no launch text should present SQLite as shipped.

**Is Grandgetta affiliated with 3x-ui / Marzban / Hiddify?**
No. Grandgetta is not affiliated with or endorsed by Sanaei/3x-ui, Marzban, Hiddify, or any other panel project it can manage or interoperate with. The panel UI
currently shipped is the original Sanaei 3x-ui UI, unchanged, until
the final Grandgetta UI (DLN Liquid Circle target) is designed;
attribution stays with the original projects.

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
panel-only, opt-in only in the installer, missing user management,
accounting, configs15, and carrier return explicit 501 (GG-71;
`/api/configs` is a static stub note, not config management), and
docs no longer claim API parity. Incomplete and labelled beats incomplete and hidden;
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
