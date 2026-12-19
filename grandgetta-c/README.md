# Grandgetta C — BETA

The lightweight Grandgetta edition for **cPanel shared hosting** (PHP only, no database).
Every screen is labeled **BETA**; take a backup before serious use.

> Beyond the ordinary. A different kind of infrastructure.

## Honest limits

Xray/sing-box binaries cannot run on shared hosting, so the engine is
rewritten in pure PHP (`engine.php`, beta, off by default — see below).
This panel is also the management layer: users, subscription links, routes,
sponsors and panel tools. Main-server configs (a VPS running full Grandgetta)
work alongside the PHP engine.

- ✅ Users: volume, days, enable/disable, renew, new link, bulk create, search
- ✅ Subscription link: browser shows a subscription page (usage ring, QR, app buttons); apps get Base64 with volume/expiry headers
- ✅ Goal question with 6 options (personal, team/family, seller, reseller, professional, custom) and exact details per goal
- ✅ Routes: ready config bundles assigned to many users
- ✅ Exits (GrandBridge): registry + reachability test — not connected to traffic
- ✅ VPNGate: volunteer list + OpenVPN file download — cannot connect on shared hosting; volunteers are strangers
- ✅ Exit proxy SOCKS5/HTTP: real test with exit IP — not connected to traffic, password never shown
- ✅ Sponsor & revenue: up to 10 sponsors, hourly rotation, always-labeled, free sponsored subscription, revenue simulator, report button, aggregate stats, no tracking
- ✅ Rescue (GrandRescue): 15-minute one-time invite at panel level — cannot move VPN traffic
- ✅ AI agent API: scoped read/write tokens shown once, activity log
- ✅ Charts, JSON backup/restore, host health, module toggles (off = hidden, zero cost)
- ✅ Persian / English / Russian, light & dark themes, Vazirmatn + Inter bundled
- ❌ UDP, REALITY, raw WebSocket, Kill Switch, DNS-leak protection — impossible on shared hosting

## Install on cPanel

1. Create a subdomain or folder in cPanel (e.g. `panel.example.com`).
2. Upload `grandgetta-c-0.2.2-beta.zip` in File Manager into that folder and Extract.
3. In **MultiPHP Manager** set PHP to **8.0 or higher**.
4. In **SSL/TLS Status** issue a free certificate and enable HTTPS.
5. Open the panel URL, create the admin password (8+ chars) and pick your goal.
6. Paste configs from your main server under Users or Routes.
7. Send each user their subscription link.

Notes: the `data` folder must be writable; data lives in `data/store.json`, blocked
from the web by `.htaccess`. If your host ignores `.htaccess`, move `data` outside
`public_html` and adjust the path at the top of `index.php`. Back up regularly;
the backup file is like a password.

Requires PHP 8.0+ (json, openssl; curl for full proxy test). No database, no Composer, no Node.

Full edition for servers/VPS: https://github.com/tastk90/grandgetta


## PHP engine (beta, off by default)

Xray/sing-box binaries cannot run on shared hosting, so the engine is
rewritten in pure PHP (`engine.php`): **VLESS and Trojan over XHTTP
packet-up**, the one transport that fits PHP request/response.
TCP only — no UDP/raw DNS, no REALITY, no raw WebSocket, no Kill
Switch. Each concurrent session needs ~2 PHP workers (one holds the
downlink, uplink POSTs need a second free worker) and the host may
kill long requests. Traffic really exits from the host IP; many shared
hosts forbid proxying and may suspend the account, so the engine is
off by default. Enable it on the "PHP engine (beta)" page.

## Changes in 0.2.1-beta

- Fixed large-uplink failure in the PHP engine: uploads of 100 KB–1 MB
  (and above) died on 0.2.0; VLESS and Trojan now pass 1 MB uplink and
  1 MB downlink exactly, with correct usage counting, in local tests
  (real PHP + real Xray).
- `engine.php?probe=1` is no longer public; it only answers with a
  logged-in panel admin session and returns a plain 404 otherwise.
- Limits unchanged: TCP only, no UDP/REALITY/raw WebSocket, beta,
  engine off by default. Not yet tested on real cPanel/HTTPS.

## Changes in 0.2.2-beta

- Download-stall investigation: the intermittent 10 s stall seen in
  local retests was traced to PHP's built-in dev server
  (`php -S` multi-worker accepts the uplink POST into the same worker
  that is holding the downlink GET, so the packet never starts).
  Apache/LiteSpeed + FPM dispatch each request to a free pool worker
  and do not do this. The test harness now emulates an FPM pool
  (8 single-worker backends, free-worker dispatch): **23/23 PASS in
  10 consecutive runs** plus **50/50** 1 MB downloads (25 VLESS +
  25 Trojan), exact bytes. Capacity honesty: uplink POSTs need a
  second free PHP worker while a session's downlink is held — plan
  on ~2 workers per concurrent session; an exhausted host pool will
  still stall packets.
- UI security hardening: strict CSP (self-only scripts/styles/fonts),
  nosniff, frame denial, no-referrer, Permissions-Policy and HSTS on
  direct HTTPS across panel/subscription/API/download responses;
  CSRF tokens now also on setup, login, sponsor report and the
  backup/.ovpn downloads; atomic login rate-limit (parallel guessing
  can no longer race past it); session fixation closed at setup,
  strict-mode sessions, idle timeout, current-password check and
  session regeneration on password change; backup import revalidates
  URLs/theme/lang (no `javascript:` hrefs); `.htaccess` denies store
  temp files, login-gate and engine packet/meta files and no longer
  500s under PHP-FPM; a corrupt `store.json` no longer reopens the
  installer. Verified locally: 37/37 security checks (headers,
  cookie flags, CSRF rejects, XSS payloads escaped, parallel-login
  lockout). Apache `.htaccess` enforcement itself was not run
  locally (php -S ignores it); on nginx add
  `location ^~ /data/ { deny all; }`.
- Limits unchanged: TCP only, beta, engine off by default. Real
  cPanel/HTTPS still NOT RUN.
