# سرور رایگان Altare + Grandgetta

پلن رایگان Altare: **۴ گیگ رم، ۱۲۵٪ CPU، ۱۵ گیگ دیسک، ۱ سرور، بدون کارت.**
پنل Grandgetta فقط حدود ۳٫۳ مگ رم می‌گیرد. **کامپیوتر نداری؟ با گوشی اندروید هم می‌شود**؛ هر دستور در یک بلوک جداست، با یک ضربه کپی کن و پیست کن.

## ایجنت داری؟ این را بهش بده

این متن را کپی کن و به ایجنتت بده تا قدم‌به‌قدم راهنمایی‌ات کند:

```text
این آموزش را بخوان و قدم‌به‌قدم برایم اجرا کن: https://github.com/tastk90/grandgetta/blob/feat/cloudflare-tunnel-mode/docs/fa/altare.md
هدف: سرور رایگان Altare + نصب Grandgetta، حداکثر ۵ دستور ساده، بقیه کلیک در مرورگر. اگر گوشی اندروید دارم، مسیر Termux (نسخهٔ F-Droid) را بگو.
قوانین: کارت و پرداخت نه؛ اطلاعات جعلی نه؛ رمز، توکن و کلید خصوصی SSH را در چت از من نخواه؛ ثبت‌نام، لینک Discord و تأیید موبایل را خودم می‌زنم، تو فقط بگو کجا کلیک کنم؛ اپ Altare را پاک نکن؛ پورت اضافه نخر، اگر فقط پورت SSH هست از Cloudflare Tunnel همان آموزش استفاده کن.
آخرش پنل و کانفیگ را واقعاً تست کن؛ تا وصل نشده نگو «تمام شد». اگر جایی گیر کردی، دقیق بگو کدام قدم و چه خطایی.
```

![صفحهٔ واقعی قیمت‌های Altare؛ ستون اول Always Free با ۴ گیگ رم، ۱۲۵٪ CPU، ۱۵ گیگ دیسک و ۱ سرور](images/altare/pricing-real.svg)

*عکس واقعی صفحهٔ قیمت Altare؛ پلن رایگان ستون اول است: https://altare.gg/en/pricing*

## ۱. حساب و سرور — همه با کلیک، بدون دستور

![صفحهٔ واقعی ورود Altare؛ دکمه‌های Continue with Google و Continue with Discord و فرم ایمیل و رمز، و لینک Create one برای حساب جدید](images/altare/console-login-real.svg)

1. برو به https://console.altare.gg و **Create one** را بزن؛ حساب بساز و ایمیل را تأیید کن.
2. در کنسول **Link Discord** را بزن و تأیید کن (برای روشن‌کردن سرور لازم است).

![تصویر مرحله‌ای تأیید موبایل: اسکن QR، نصب اپ Altare و زدن Link this phone](images/altare/step2-mobile-verify.svg)

3. برو به https://console.altare.gg/verify-phone ، QR را اسکن کن، اپ Altare را نصب کن و **Link this phone** را بزن. اپ را پاک نکن. روی گوشی، همین صفحه را در مرورگر گوشی باز کن.

![تصویر مرحله‌ای ساخت سرور: Apps، دکمهٔ Create app، انتخاب Ubuntu 24.04 Sandbox و منابع کامل رایگان](images/altare/step3-create-sandbox.svg)

4. **Apps ← + Create app ← Ubuntu 24.04 Sandbox**؛ اسم: `grandgetta`؛ منابع: **4 GiB / 125% / 15 GiB**. اگر مکان جا نداشت، مکان دیگری انتخاب کن.

## ۲. کلید SSH — دستور ۱ (فقط یکی از دو حالت زیر)

![تصویر مرحله‌ای کلید SSH: ساخت کلید روی کامپیوتر و پیست‌کردن کلید عمومی در فرم Altare](images/altare/step4-ssh-key.svg)

**با کامپیوتر** بزن:

```bash
ssh-keygen -t ed25519 && cat ~/.ssh/id_ed25519.pub
```

**با گوشی اندروید:** اول اپ **Termux** را از F-Droid نصب کن (نسخهٔ Play Store قدیمی است)، بازش کن و همین یک دستور را پیست کن:

```bash
pkg install -y openssh && ssh-keygen -t ed25519 && cat ~/.ssh/id_ed25519.pub
```

خطی که با `ssh-ed25519` شروع می‌شود را کپی کن (روی گوشی: انگشت را روی متن نگه دار ← Copy) و در فرم Altare در مرورگر پیست کن، **Create** و بعد **Start** را بزن.
کلید خصوصی (بدون `.pub`) را هرگز جایی نفرست. آدرس و پورت SSH را از صفحهٔ سرور در کنسول بردار؛ خودت تایپ نکن، کپی کن تا اشتباه نشود.

## ۳. وصل شو و نصب کن — دستور ۲ و ۳

آدرس و پورت را از کنسول کپی کن و جای نمونه بگذار (مثال: `ssh root@cz-prg01.altare.global -p 25145`):

```bash
ssh root@آدرس-سرورت -p پورت
```

روی گوشی همین دستور را در Termux پیست کن. هنگام نصب صفحهٔ گوشی را روشن نگه دار و از Termux بیرون نرو.

```bash
curl -fsSL grandgetta.xmx.lat/i|bash
```

![سایت واقعی فارسی Grandgetta با دستور نصب یک‌خطی در ترمینال صفحه](images/altare/grandgetta-site-real.svg)

همین. نصب خودش روت/بدون‌روت و سندباکس را تشخیص می‌دهد و آدرس پنل را چاپ می‌کند.
پنل را باز کن، سؤال هدف را جواب بده و کاربر بساز. سایت: https://grandgetta.xmx.lat

## ۴. فقط پورت SSH داری؟ Cloudflare Tunnel — دستور ۴

پورت اضافه نخر (هر allocation ‏$0.05 است و لازم نیست).
در Cloudflare برو **Networking ← Tunnels ← Create a tunnel ← Debian** و فقط توکن (`eyJ...`) را کپی کن؛ `service install` را نزن. بعد روی سرور:

```bash
curl -fsSL https://raw.githubusercontent.com/tastk90/grandgetta/main/scripts/cloudflare-tunnel.sh | GG_CF_WIZARD=1 bash -s -- install
```

توکن را وقتی پرسید پیست کن (مخفی می‌ماند؛ روی گوشی انگشت را نگه دار ← Paste). بعد در مرورگر، در همان تانل، دو مسیر بساز
(**Routes ← Add route ← Published application**):

- `panel.yourdomain.com` ← `http://127.0.0.1:8787`
- `sub.yourdomain.com` ← `http://127.0.0.1:8080`

دو مسیر و پنل را روی گوشی هم در مرورگر می‌سازی. پنل روی `https://panel.yourdomain.com` باز می‌شود؛ آنجا Inbound ‏**VLESS + XHTTP** روی پورت `8080` با **Mode: packet-up** بساز.
جزئیات: [آموزش Cloudflare Tunnel](cloudflare-tunnel.md)

بعد از ری‌استارت سرور — دستور ۵ (بدون دانلود دوباره):

```bash
bash ~/.gak-panel/bin/cloudflare-tunnel.sh restart
```

## مشکل؟

- **Create app قفل است:** تأیید موبایل (قدم ۱) انجام نشده.
- **سرور روشن نمی‌شود:** Discord را لینک کن و **Start** بزن.
- **Continue خاکستری است:** کلید عمومی SSH را کامل پیست نکرده‌ای.
- **کانفیگ وصل نمی‌شود:** پورت لینک باید دقیقاً پورت allocation باشد؛ اگر فقط SSH داری، قدم ۴ را اجرا کن.

> این سندباکس اوبونتو است، نه VPS اختصاصی؛ systemd ندارد و نصب خودش تشخیص می‌دهد.
> Altare سقف ترافیک اعلام نکرده؛ «نامحدود قطعی» نیست.
