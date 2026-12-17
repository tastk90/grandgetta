<div align="center">

# Grandgetta

<img src="assets/grandgetta.webp" alt="Grandgetta" width="220">

**پنل هوشمند، کاملاً رایگان و چندلایهٔ پروکسی/VPN — ساختهٔ Gak**

[![Stable](https://img.shields.io/badge/stable-v1.0.7-blue)](STABLE_VERSION)
[![Free](https://img.shields.io/badge/free-for%20everyone-brightgreen)](LICENSE.md)
[![Languages](https://img.shields.io/badge/fa%20%7C%20en%20%7C%20ru-3%20languages-orange)](README.en.md)

[ سایت معرفی](https://grandgetta.xmx.lat/) ·
[انگلیسی](README.md) · [روسی](README.ru_RU.md)

</div>

> **کاملاً رایگان برای همه** — شخصی و تجاری، بدون نسخهٔ پولی، بدون سقف کاربر از طرف ما.
> فقط لطفاً اعتبار Gak و «Powered by Grandgetta» را نگه دارید.
>
> **وضعیت نسخه‌ها:** نسخهٔ پایدار عمومی **v1.0.7** است (در
> `STABLE_VERSION`) و همان را نصب کنید. نسخهٔ **v1.0.8 آزمایشی و
> منتشرنشده است و حکم انتشارش NO-GO است**: اجرای پیوستهٔ ۲۴ ساعتهٔ
> پایداری هنوز تمام نشده (در حال اجراست، قبول نشده) و موارد باز
> حسابرسی GG-04 و GG-59 و GG-71 باقی‌اند.

## Grandgetta چیست؟

لایهٔ مدیریت هوشمند، سبک و سازگار با هوش مصنوعی (قاعده‌محور، نه خودمختار) برای سرورهای ضعیف و بدون روت؛ امروز پنل هستهٔ Rust خودش را دارد و هدف بلندمدتش مدیریت پنل‌های دیگر (3x-ui و Marzban و Hiddify) از یک جاست — آن بخش آینده است، نه ادعای امروز (ROADMAP.md). کاملاً رایگان برای همیشه، شخصی و تجاری: بدون نسخهٔ پولی و سقف کاربر. روی فورک ثنایی 3x-ui (هسته GPL-3.0) با لایهٔ هوشمند Gak:
مدیریت کاربر (حجم/مدت/دستگاه)، لینک اشتراک، کانفیگ‌های ضدفیلتر، پروکسی تلگرام،
DNS رمزنگاری‌شده و رابط اصلی ثنایی (3x-ui). **هویت رابط کاربری:**
رابط پنلی که امروز منتشر شده همان رابط اصلی Sanaei 3x-ui است، دقیقاً
همان که داخل 3x-ui هست، تا وقتی رابط نهایی Grandgetta طراحی شود؛
`docs/index.html` فقط صفحهٔ معرفی پروژه است، نه رابط پنل. طرح
DLN Liquid Circle هدفِ رابط نهایی است و پس از پذیرش باید عیناً نگه
داشته شود — رابط امروز نیست و مشارکت‌کننده بدون تأیید صریح نگهدارنده
آن را بازطراحی یا جایگزین نمی‌کند. لینک این ریپو را به هر ایجنت هوش مصنوعی
بده و بگو «این رو نصب کن» — یا خودت با یک دستور نصبش کن.

**راهنمای دقیق برای مدل‌های زبانی ساده و مبتدی‌ها: [docs/AI-GUIDE.md](docs/AI-GUIDE.md)**
(قدم‌به‌قدم، دستور دقیق، چک و جدول خطاها — بدون ابهام.)

## نصب سریع

```bash
git clone --branch v1.0.7 --depth 1 https://github.com/tastk90/grandgetta.git
cd grandgetta   # پین‌شده روی ریلیز پایدار عمومی، نه درخت توسعه
bash install.sh --dry-run   # اول فقط برنامه را ببین، چیزی عوض نمی‌شود
sudo bash install.sh        # نصب واقعی
```

نصب بدون روت با دستور یک‌خطی پین‌شده روی همان نسخهٔ پایدار:

```bash
curl -fsSL https://raw.githubusercontent.com/tastk90/grandgetta/v1.0.7/install.sh | bash
```

شروع هوشمند (پروفایل بر اساس بودجه/کشور/اپراتور/ریسک):

```bash
grandgetta intake-full
```

## امکانات

- **هوشمند:** intake کامل (بودجه، شمار کاربر، هدف شخصی/فروش، روت،
  دامنه، اپراتور، کشور سرور، حجم ماهانه، رم/پردازنده، تمیزی IP،
  ریسک‌پذیری، پرچم حریم خصوصی/فوق‌امن و دسترسی UDP) → پروفایل پایهٔ
  خودکار (economic / balanced / antifilter / selling) با برآورد هزینهٔ
  ماهانه و هشدار سقف بودجه؛ Privacy اصلاح‌گر روی پروفایل پایه است
  (`privacy+<profile>`)، نه پروفایل پایهٔ پنجم. انتخاب خودکار هسته
  (sing-box سبک / Xray سخت‌ترین ضدفیلتر).
- **Privacy:** فقط ورودی رمزنگاری‌شده (Reality/TLS، Shadowsocks 2022، Hysteria2، WireGuard)،
  بلاک خروجی HTTP ساده و DNS ساده، No-Log واقعی، هش امضاشدهٔ کانفیگ.
- **فوق‌امن چندلایه:** کاربر ← سرور Grandgetta (صاحبش فقط IP ورودی و دادهٔ رمز شده می‌بیند)
  ← Tor یا سرور دوم ← مقصد؛ قطع امن هنگام خرابی لایهٔ دوم، بدون نشت مستقیم.
- **IP shield:** مخفی‌کردن IP سرور پشت CDN کلادفلر با چند IP تمیز و پورت، فرگمنت،
  چرخش IP/دامنه بدون نصب مجدد.
- **پروتکل‌ها:** Reality، XHTTP، gRPC، Trojan، Shadowsocks 2022، Hysteria2، WireGuard،
  TUIC v5، MTProto تلگرام، SOCKS5+HTTP، DNS رمزنگاری‌شده (DoH/DoT).
- **همه‌چیز سوییچ دارد:** ۴۱ سوییچ جدا برای هر قابلیت و هر پروتکل — جدول کامل در
  [docs/fa/configuration.md](docs/fa/configuration.md).
- **خودترمیمی:** چکر واقعی + autoheal، بک‌آپ رمزنگاری‌شده و مهاجرت یک‌دستوری،
  اعمال امن probe → plan → apply → verify → rollback با dry-run پیش‌فرض.
- **پنل مستقل Rust** با صفحهٔ اشتراک/وضعیت خودش، جست‌وجو و فیلتر مسیرها و داشبورد زندهٔ سرور. رابط پنل فعلی همان رابط اصلی ثنایی (3x-ui) است (بالا را ببینید)؛ DLN Liquid Circle هدف آینده است، نه رابط امروز.

## پروفایل‌ها

| پروفایل | برای کی؟ |
|---|---|
| economic | ارزان‌ترین حالت، سرور ضعیف/رایگان |
| balanced | استفادهٔ معمولی خانواده/دوستان  |
| antifilter | سخت‌ترین فیلترینگ، Xray + Reality/XHTTP |
| selling | فروش، سقف حجم و محدودیت ضدسوءاستفاده |
| privacy+… | اصلاح‌گر حریم خصوصی روی پروفایل پایه: No-Log، بلاک HTTP/DNS ساده |

## سوییچ‌های مهم (نمونه)

| سوییچ | Env | پیش‌فرض |
|---|---|---|
| فوق‌امن چندلایه | `GAK_ULTRA=off\|tor\|two-server\|auto` | off |
| Privacy | `GAK_PRIVACY=1` | off |
| CDN fronting | `GAK_CDN_FRONTING` | on |
| فرگمنت | `GAK_FRAGMENT` | off |
| WireGuard | `GAK_WG=1` | off |

جدول کامل ۴۱ سوییچ: [docs/fa/configuration.md](docs/fa/configuration.md)

## حقیقت‌های صادقانه

- یک سرور = یک IP و یک لوکیشن واقعی. خروجی کشور دیگر یعنی Tor/WARP/سرور دوم/CDN.
- صاحب روت یک سرور، IP کاربر و مقصد و حجم/زمان را می‌بیند؛ محتوای HTTPS را نه.
  حالت فوق‌امن چندلایه مقصد را هم از صاحب سرور اول پنهان می‌کند (کندتر است).
- اگه نت بین‌الملل کامل قطع بشه (نت ملی)، هیچ کانفیگ خارجی بدون رلهٔ داخل کشور کار نمی‌کند.
- هیچ‌کس «ضدفیلتر صددرصدی» نمی‌تواند قول بدهد. کانفیگ فیک هم نمی‌سازیم.
- رازها فقط روی سرور خودت می‌مانند؛ هرگز در چت، لاگ یا Git.

## سرور رایگان

راهنمای سرورهای رایگان بدون کارت، با گیر و ریسک حذف هرکدام:
[docs/fa/free-servers-full.md](docs/fa/free-servers-full.md)

## مستندات

| سند | توضیح |
|---|---|
| [docs/AI-GUIDE.md](docs/AI-GUIDE.md) | راهنمای دقیق قدم‌به‌قدم برای مدل ساده/مبتدی |
| [docs/fa/configuration.md](docs/fa/configuration.md) | همهٔ تنظیمات و سوییچ‌ها |
| [docs/fa/privacy-full.md](docs/fa/privacy-full.md) | حریم خصوصی، صادقانه |
| [docs/fa/risks.md](docs/fa/risks.md) | ریسک‌ها و راه‌حل‌ها |
| [docs/fa/free-servers-full.md](docs/fa/free-servers-full.md) | سرورهای رایگان |
| [docs/fa/faq.md](docs/fa/faq.md) | پرسش‌های پرتکرار |
| [docs/fa/beginner-full.md](docs/fa/beginner-full.md) | راهنمای مبتدی |
| [README.md](README.md) / [README.ru_RU.md](README.ru_RU.md) | انگلیسی / روسی |

## سایت معرفی (GitHub Pages)

صفحهٔ معرفی پروژه در `docs/index.html` است؛ این فایل رابط پنل نیست
(رابط پنل فعلی ثنایی 3x-ui است). برای فعال‌سازی:
GitHub → Settings → Pages → Source: `main` branch, `/docs` folder.
بعد از فعال‌سازی: https://grandgetta.xmx.lat/

## پرسش پرتکرار

**رایگانه؟** بله، کاملاً — شخصی و تجاری، بدون نسخهٔ پولی.
**روی سرور رایگان کار می‌کند؟** بله، پروفایل nano تا medium و حالت بدون روت دارد.
**IP سرورم فیلتر شد؟** کانفیگ‌های CDN را بزن؛ سرور را از نو نصب نکن.
**مدل زبانی ساده می‌تواند نصبش کند؟** بله، [docs/AI-GUIDE.md](docs/AI-GUIDE.md) دقیقاً برای همین نوشته شده.

## هسته Rust (سریع، کم‌رم)

هسته پنل، ایجنت و **همهٔ اسکریپت‌های کمکی** با **Rust** بازنویسی شده
(`rust/`، بدون هیچ وابستگی) تا سریع و کم‌مصرف باشد. باینری Rust مسیر
پیش‌فرض همه‌جاست (نصب‌کننده، چکر کرون، `gakctl.sh`)؛ اسکریپت‌های
فایل‌های `.py` و اسکریپت‌های پایتون محصول از ریپو حذف شده‌اند؛ اما
`python3` به‌صورت توکار (heredoc) در بعضی تست‌ها و workflowهای
انتشار هنوز اجرا می‌شود، پس «در این ریپو هیچ پایتونی نیست» دقیق نیست.
اندازه‌گیری تاریخی (نسخهٔ قدیمی‌تر، 2026-12-14؛ عدد امروز نیست و
نباید به‌عنوان وضعیت فعلی نقل شود): باینری ۸۰۵ کیلوبایت، رم پنل حدود
۲.۴ مگابایت؛ کمک‌ها در
برابر پایتون روی همان ماشین: `bootstrap --plan` ‏۲٫۲ در برابر ۱۰۱
میلی‌ثانیه، `probe` ‏۳٫۷ در برابر ۶۵، `intake-full` ‏۱٫۹ در برابر ۵۷
(حدود ۳۰ تا ۵۵ برابر سریع‌تر، بدون استارت مفسر). دست‌دادن TLS و
tar.gz/AES با `openssl`/`tar` سیستم انجام می‌شود؛ بقیه بومی Rust است.

```bash
cd rust && cargo build --release
./target/release/grandgetta serve --port 8787 --root ../ui
./target/release/grandgetta toggles --json
./target/release/grandgetta plan --privacy --ultra auto
./target/release/grandgetta bootstrap --plan
./target/release/grandgetta checker --sub-file links.txt --json
./target/release/grandgetta agent plan install
./target/release/grandgetta backup create --encrypt
./target/release/grandgetta probe
```

راهنمای دقیق قدم‌به‌قدم برای مدل‌های ساده: [docs/AI-GUIDE.md](docs/AI-GUIDE.md)

## مشارکت

Issue و Pull Request خوش‌آمد است. قبل از PR تست‌ها را اجرا کن:

```bash
bash tests/run-tests.sh   # باید ALL TESTS PASSED بدهد
```

## لایسنس

کاملاً رایگان برای همه، شخصی و تجاری. لایسنس Grandgetta برابر **GPL-3.0-or-later** است ([LICENSE](LICENSE)) و اجزای ثالث لایسنس خودشان را دارند ([LICENSE.fa.md](LICENSE.fa.md)).


## داستان برند

نام Grandgetta از Grundgetta، شخصیت نگهبان غرغروی خیابان کنجد / ماپت‌ها،
الهام گرفته شده و املایش عوض شده است. Grandgetta ما نگهبان غرغروی سرور
شماست: به هر پورت باز مشکوک است، با رمز ضعیف قانع نمی‌شود و وقتی همه‌چیز
رمزنگاری‌شده، بک‌آپ‌گرفته و بی‌دردسر است خوشحال‌تر است. تصویر ماسکات این
ریپو اصل و مستقل است. Grandgetta هیچ وابستگی یا تأییدی از Sesame Workshop
و ماپت‌ها و مالکانشان ندارد و هیچ ادعای علامت تجاری روی نام‌ها و
شخصیت‌های آن‌ها نیست.

## مشارکت‌کنندگان

نام هر مشارکت‌کننده اینجا و در یادداشت ریلیز می‌آید. برای پیوستن [CONTRIBUTING.fa.md](CONTRIBUTING.fa.md) را ببینید؛ کد، داک، ترجمه و تست همه حساب‌اند.

## چرا / داستان / فلسفه

مهار آشوب شبکه. سبک، سرسخت، دقیق. Grandgetta نگهبان غرغروی سرور شماست —
نگهبان، استراتژیست، شورشی — کاملاً رایگان برای همیشه، بسته‌شدن هنگام خطا
بهتر از اعتماد کاذب، و صادق دربارهٔ اینکه چه چیزی تأیید شده و چه چیزی نه.
داستان کامل و هفت اصل و دشمن‌ها: [docs/BRAND.fa.md](docs/BRAND.fa.md).
نسخهٔ 1.0.6 «The Stabilization Release» (ریلیز تثبیت) یک ریلیز
تاریخی است؛ پایدار عمومی فعلی **v1.0.7** است و v1.0.8 آزمایشی،
منتشرنشده و NO-GO است (GG-04 و GG-59 و GG-71 باز، اجرای پایداری
۲۴ ساعته در حال اجرا و تمام‌نشده).
