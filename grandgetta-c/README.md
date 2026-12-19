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
2. Upload `grandgetta-c-0.2.1-beta.zip` in File Manager into that folder and Extract.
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
Switch. Each live session holds one PHP worker and the host may kill
long requests. Traffic really exits from the host IP; many shared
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
