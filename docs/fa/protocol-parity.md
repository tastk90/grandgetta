# برابری پروتکل‌ها — هر ۱۸ ورودی

پنل مستقل می‌تواند همهٔ پروتکل‌های جدول زیر را بسازد.
پروتکل‌های جدید و سنگین **پیش‌فرض خاموش‌اند**؛ خاموش یعنی هیچ
چیزی تولید نمی‌شود و هیچ ورودی‌ای در کانفیگ موتور نیست (هزینهٔ
رم صفر). همه‌چیز کاملاً رایگان است، حتی برای فروش.

## ساختن ورودی

پنل: صفحهٔ **پروتکل‌ها** ← هرکدام را خواستی روشن کن ← آدرس سرور /
دامنه / مسیر گواهی را پر کن ← **ساختن ورودی‌های روشن**.
معادل خط فرمان:

```bash
grandgetta protocols gen \
  --users-file users.json --out-dir protocols \
  --host vpn.example.com --domain vpn.example.com \
  --cert /etc/letsencrypt/live/vpn.example.com/fullchain.pem \
  --key  /etc/letsencrypt/live/vpn.example.com/privkey.pem \
  --enable vless,vmess,shadowtls,anytls,naive,tuic,masque,mixed
```

بعد موتور را با کانفیگ ساخته‌شده اجرا کن و بعد از هر ساخت دوباره
ری‌استارتش کن:

```bash
scripts/protocols-engines.sh sing-box   # پین‌شده و چک‌سامی، فقط هنگام نیاز
sing-box run -c protocols/sing-box.json
scripts/protocols-engines.sh xray       # فقط برای MASQUE
xray run -c protocols/xray-masque.json
```

خروجی‌ها (همه `0600` و رمزها هیچ‌وقت در پنل نشان داده نمی‌شوند):
`sing-box.json`، `sing-box-tun.json` (TUN جداست تا خرابیش بقیهٔ
ورودی‌ها را نخواباند)، `xray-masque.json`، `amneziawg/awg0.conf`،
`mtproto.env`، خروجی هر کاربر در `users/<name>/` (links.txt،
sing-box.json، clash.yaml، wireguard.conf، amneziawg.conf،
masque-client.json)، خلاصهٔ ماسک‌شدهٔ `summary.json` و
`state.json` رمزها. لینک‌های آخرین ساخت خودکار به اشتراک هر کاربر
اضافه می‌شوند.

پورت‌ها «پورت پایه» (پیش‌فرض 31000) به‌علاوهٔ آفست ثابت هر
پروتکل‌اند (VLESS +0 تا MTProto +16)؛ خلاصه فهرستشان می‌کند. فقط
پورت‌های روشن را در فایروال باز کن. پروتکل‌های UDP روی سرور NAT
بدون فوروارد UDP کار نمی‌کنند؛ آنجا از TCP استفاده کن.

## جدول

| پروتکل | موتور | نیاز | خروجی |
|---|---|---|---|
| VLESS + Reality | sing-box / Xray | — | لینک، sing-box، Clash |
| VMess | sing-box / Xray | — (TLS اختیاری) | لینک، sing-box، Clash |
| Trojan | sing-box / Xray | دامنه + گواهی | لینک، sing-box، Clash |
| Shadowsocks 2022 | sing-box / Xray | — | لینک، sing-box، Clash |
| ShadowTLS v3 | sing-box | — | sing-box، پلاگین Clash (لینک اشتراک ندارد) |
| AnyTLS | sing-box | دامنه + گواهی | لینک، sing-box، Clash |
| NaiveProxy | sing-box | دامنه + گواهی معتبر | لینک naive+https، sing-box |
| Hysteria2 | sing-box / Xray | UDP + گواهی | لینک، sing-box، Clash |
| TUIC v5 | sing-box | UDP + گواهی | لینک، sing-box، Clash |
| MASQUE (CONNECT-IP) | Xray 26.11.9+ | گواهی (UDP برای HTTP/3، TCP برای HTTP/2) | JSON کلاینت Xray (لینک اشتراک ندارد) |
| WireGuard | اندپوینت sing-box | UDP | فایل .conf، sing-box، Clash |
| AmneziaWG | ماژول کرنل / amneziawg-go | UDP + روت | فایل .conf (AmneziaVPN)، Clash (Mihomo) |
| TUN | sing-box | روت / CAP_NET_ADMIN | JSON sing-box |
| HTTP | sing-box | — | لینک، sing-box، Clash |
| Mixed (HTTP+SOCKS) | sing-box | — | sing-box، Clash |
| SOCKS5 | sing-box | — | لینک، sing-box، Clash |
| Tunnel (فوروارد پورت) | direct در sing-box | مقصد ثابت | ندارد (host:port) |
| MTProto | mtg | — | لینک tg://proxy |

نکته‌های مهم:

- **MASQUE** در sing-box 1.14 نیست (در 1.15 می‌آید)؛ گرندگتا آن را
  روی Xray پین‌شدهٔ 26.11.9 اجرا می‌کند، همان هسته‌ای که 3x-ui
  همراه دارد. کلاینت باید اپ مبتنی بر Xray باشد و JSON خروجی را بگیرد.
- **AmneziaWG** باینری رسمی آماده ندارد. مسیر اصلی ماژول کرنل است
  (`awg-quick up awg0` با روت)؛ نسخهٔ یوزراسپیس `amneziawg-go` فقط
  هنگام نیاز از سورس پین‌شده ساخته می‌شود
  (`scripts/protocols-engines.sh amneziawg`). پارامترها
  (Jc/Jmin/Jmax/S1/S2/H1–H4) یک بار ساخته و بین سرور و همهٔ
  .confهای کلاینت مشترک‌اند؛ باید یکی باشند.
- **TUN** ترافیک خود دستگاه را می‌گیرد و روت می‌خواهد. در حالت
  بدون روت در پنل با توضیح غیرفعال است و الکی روشن نشان داده
  نمی‌شود. `auto_route` خاموش است: تا وقتی مسیریابی را آگاهانه
  تنظیم نکنی چیزی گرفته نمی‌شود.
- **Tunnel** احراز هویت ندارد؛ هرکس به پورت برسد به مقصد ثابت
  فوروارد می‌شود. فایروالش کن یا خصوصی نگهش دار.
- **MTProto** یک سکرت مشترک FakeTLS است (mtg): کاربر جدا، شمارش و
  سقف حجم ندارد. جلویش یک سایت واقعی است (`--mtproto-domain`،
  پیش‌فرض www.microsoft.com)، نه دامنهٔ تو.
- کلاینت‌های **NaiveProxy** گواهی را بررسی می‌کنند؛ گواهی
  خودامضا فقط با کلاینت sing-box که صریحاً insecure شده کار می‌کند.
- HTTP/SOCKS/Mixed ساده رمزنگاری ندارند؛ فقط برای اپ‌های خاص.

## شمارش، سقف حجم و انقضا — شفاف

فقط کاربران **فعال** در کانفیگ موتور نوشته می‌شوند: کاربر
تمام‌شده (سقف حجم/انقضا/غیرفعال) در هر ساخت دوباره حذف می‌شود،
پس قطع‌کردن با ری‌استارت موتور هم می‌ماند. بعد از اینکه
`engine-sync` شمارنده‌ها را جمع کرد دوباره بساز و موتور را
ری‌استارت کن.

**شمارش** هر کاربر به موتور بستگی دارد و پنل برای هر پروتکل
شفاف می‌گوید، به‌جای اینکه سقفی را القا کند که اجرا نمی‌شود:

- ورودی‌های sing-box: بیلد رسمی `v2ray_api` ندارد، پس شمارندهٔ
  هر کاربر نیست. سقف هنگام ساخت دوباره از شمارنده‌هایی اعمال
  می‌شود که موتورهای شمارنده‌دار (Xray VLESS با `engine-sync`) جمع کرده‌اند.
- MASQUE (Xray): شمارندهٔ هر کاربر از API آمار لوکال.
- WireGuard / AmneziaWG: شمارندهٔ هر پیر با `wg show` / `awg show`.
- TUN و Tunnel و MTProto: اصلاً هویت کاربر ندارند.

## رم

رم پنل در حالت بیکار حدود ۳ مگابایت می‌ماند. موتورها پروسهٔ جدا
هستند و فقط برای پروتکل‌های روشن اجرا می‌شوند: sing-box با همهٔ
ورودی‌های TCP محلی حدود ۶۱ مگابایت اندازه گرفته شد؛ پروتکل کمتر
یعنی هزینهٔ کمتر. دانلود فقط هنگام نیاز است؛ هنگام نصب چیزی
گرفته نمی‌شود.
