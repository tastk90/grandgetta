# نصب با ۳ دستور — بقیه‌اش کلیک در مرورگر است

برای سرور کانتینری/سندباکس بدون systemd و فقط با یک پورت SSH (مثل
Altare). ترمینال را فقط برای همین ۳ دستور باز می‌کنی؛ بقیهٔ کار در
مرورگر است: داشبورد Cloudflare و پنل Grandgetta.

## دستور ۱ — نصب Grandgetta (در SSH سرور)

```bash
curl -fsSL grandgetta.xmx.lat/i|bash
```

## دستور ۲ — نصب تانل (همان SSH)

قبلش در مرورگر، در Cloudflare توکن بگیر:
`Networking → Tunnels → Create a tunnel → Debian (64-bit)` و فقط توکن
طولانی (`eyJ...`) را کپی کن. دستور `service install` را نزن.

```bash
curl -fsSL https://raw.githubusercontent.com/tastk90/grandgetta/main/scripts/cloudflare-tunnel.sh | GG_CF_WIZARD=1 bash -s -- install
```

ویزارد قدم‌به‌قدم جلو می‌رود: توکن را مخفی پیست می‌کنی، دو هاست
(`panel.yourdomain.com` و `sub.yourdomain.com`) را می‌نویسی، و خودش
`cloudflared` را فقط یک بار و سبک دانلود و اجرا می‌کند. بعد منتظر
می‌ماند تا قدم مرورگری را تمام کنی.

## قدم مرورگر — فقط کلیک

۱. در Cloudflare، داخل تانل: `Routes → Add route → Published
application` و همان دو مسیری را که ویزارد چاپ کرد بساز:

```text
panel.yourdomain.com → http://127.0.0.1:8787
sub.yourdomain.com   → http://127.0.0.1:8080
```

۲. پنل را در مرورگر باز کن: `https://panel.yourdomain.com` و یک
Inbound بساز: ‏VLESS، پورت `8080`، ‏Transport ‏XHTTP، یک Path رندوم،
‏Mode ‏`packet-up`، ‏Security ‏`none` (TLS بین کاربر و Cloudflare
است؛ این تکه فقط روی خود سرور است)، Flow خالی.

۳. لینک خام پنل را کپی کن، برگرد به همان ویزارد و پیستش کن؛ لینک
نهایی آمادهٔ برنامه را همان‌جا تحویل می‌گیری. دستور اضافه‌ای لازم نیست.

## دستور ۳ — فقط بعد از ری‌استارت سرور (اختیاری)

```bash
bash ~/.gak-panel/bin/cloudflare-tunnel.sh restart
```

بدون دانلود دوباره. وضعیت و توقف هم همان‌جا:
`status` و `stop` و `check`.

## نکته‌ها

- سبک و فقط هنگام نیاز: تا نصب تانل را نزنی هیچی دانلود نمی‌شود؛
  اجرا با یک اتصال http2 است، رم کم و بدون Bus error کانتینر.
- توکن مخفی می‌ماند: فایل `600`، نه چاپ، نه لاگ، نه خط فرمان.
- خطای DNS گرفتی؟ در `DNS → Records` برای هر ساب‌دامین رکورد CNAME
  با ابر نارنجی روشن باشد و دامنه در Cloudflare ‏Active باشد.
- پلن رایگان Cloudflare برای مصرف سبک و تست است؛ دامنهٔ اصلی سایتت
  را جدا نگه دار و پسورد/کلید خصوصی روی سرور رایگان ذخیره نکن.
