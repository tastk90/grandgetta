# حالت Cloudflare Tunnel — سرور کانتینری بدون systemd و فقط با یک پورت SSH

روی بعضی سرورهای کانتینری/سندباکس (مثل Altare) نه systemd هست و نه پورت
عمومی اضافه؛ فقط SSH باز است. در این حالت پنل Grandgetta و کانفیگ روی
`127.0.0.1` می‌مانند و `cloudflared` خودش به بیرون، به Cloudflare، وصل
می‌شود. پس هیچ پورت ورودی‌ای لازم نیست باز شود.

سبک و فقط هنگام نیاز: تا وقتی خودت `start` نزنی، هیچ چیزی دانلود
نمی‌شود. `cloudflared` فقط یک بار، همان موقع، دانلود می‌شود و با یک
اتصال و پروتکل http2 اجرا می‌شود تا رم و CPU کمی بگیرد و روی کانتینر
خطای Bus error و محدودیت بافر UDP ندهد.

## ۱. ساخت تانل در Cloudflare

در پنل Cloudflare برو به:

```text
Networking → Tunnels → Create a tunnel → Debian (64-bit)
```

فقط توکن تانل (رشتهٔ طولانی `eyJ...`) را کپی کن. دستور
`service install` را اجرا نکن؛ systemd نداری.

توکن را روی سرور، در فایلی با دسترسی فقط خودت بگذار:

```bash
mkdir -p ~/.gak-panel/etc
printf '%s' 'YOUR_TUNNEL_TOKEN' > ~/.gak-panel/etc/cf-tunnel-token
chmod 600 ~/.gak-panel/etc/cf-tunnel-token
```

توکن هیچ‌وقت چاپ نمی‌شود، در لاگ نمی‌آید و در خط فرمان هم نیست؛ اسکریپت
اگر فایل توکن برای بقیه خوانا باشد، اصلاً اجراش نمی‌کند.

## ۲. اجرا

```bash
bash scripts/cloudflare-tunnel.sh start
bash scripts/cloudflare-tunnel.sh status
bash scripts/cloudflare-tunnel.sh check
```

`check` می‌گوید پنل و پورت XHTTP روی localhost باز هستند یا نه.
توقف: `bash scripts/cloudflare-tunnel.sh stop`

اگر سرور ری‌استارت شد، همین `start` را دوباره بزن؛ دانلود دوباره‌ای
در کار نیست.

## ۳. اتصال دامنه‌ها

```bash
GG_PANEL_HOST=panel.yourdomain.com GG_SUB_HOST=sub.yourdomain.com \
  bash scripts/cloudflare-tunnel.sh routes
```

خروجی دقیقاً دو مسیری را می‌گوید که در Cloudflare داخل تانل، در
`Routes → Add route → Published application` باید بسازی:

```text
panel.yourdomain.com → http://127.0.0.1:8787
sub.yourdomain.com   → http://127.0.0.1:8080
```

اگر خطای DNS گرفتی، در `DNS → Records` چک کن برای هر ساب‌دامین رکورد
CNAME با ابر نارنجی روشن ساخته شده باشد و وضعیت دامنه در Cloudflare
‏Active باشد.

## ۴. ساخت کانفیگ VLESS + XHTTP در پنل

وارد پنل شو (`https://panel.yourdomain.com`) و یک Inbound بساز:

```text
Protocol:  VLESS
Port:      8080
Transport: XHTTP
Path:      یک مسیر رندوم، مثل /my-custom-path
Mode:      packet-up
Security:  none
Flow:      خالی
```

‏`Security: none` نگران‌کننده نیست: TLS بین کاربر و Cloudflare برقرار
است و این بخش فقط ارتباط داخلی روی خود سرور است.

## ۵. لینک نهایی برای برنامه

لینک خام پنل روی پورت داخلی و بدون TLS است. با این دستور به فرم نهایی
تبدیلش کن:

```bash
GG_SUB_HOST=sub.yourdomain.com GG_XHTTP_PATH=/my-custom-path \
  bash scripts/cloudflare-tunnel.sh link 'vless://...'
```

خروجی این شکلی است:

```text
vless://YOUR_UUID@sub.yourdomain.com:443?encryption=none&security=tls&sni=sub.yourdomain.com&host=sub.yourdomain.com&fp=chrome&type=xhttp&mode=packet-up&path=%2Fmy-custom-path#grandgetta-xhttp-cf
```

پارامترهای اضافه مثل `fp=unsafe`، `cs=...` و Fragmentهای با طول ۰ یا ۱
را نگه ندار؛ پشت Cloudflare خطای EOF می‌دهند. دستور `link` خودش آن‌ها
را حذف می‌کند.

## نکته‌ها

- این روش روی پلن رایگان Cloudflare برای مصرف سبک و تست مناسب است؛
  دامنهٔ اصلی سایتت را از دامنهٔ تانل جدا نگه دار.
- برای حساب‌های مالی و صرافی از IP ثابت و اختصاصی استفاده کن، نه IP
  اشتراکی دیتاسنتری.
- پسورد پنل و کلید خصوصی را روی سرورهای رایگان ذخیره نکن.
- پورت‌ها قابل تغییرند: `GG_PANEL_PORT` و `GG_XHTTP_PORT`.
