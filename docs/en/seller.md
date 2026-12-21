# Seller core: resellers, groups, per-user limits

Fully free, like everything in Grandgetta. No paid tier, no license.
The module is **off by default**: until the owner enables it in the
panel (**Seller** section) or with `grandgetta seller enable`, the
panel behaves exactly as before. Turning it off locks resellers out
and stops seller enforcement; nothing is deleted.

## Resellers (sub-admins)

- The owner creates a reseller with a username, password, a
  **user-count cap** and an **allocated-volume cap** (sum of
  `volume_gb` over their users; 0 = no cap). A volume-capped
  reseller cannot create unlimited-volume users.
- A reseller logs in with username + password in the same login
  dialog and only ever sees and touches **their own users**. Other
  users answer 404, as if they did not exist.
- **Per-section permissions** (users, create/edit/delete, sub-link,
  groups, connections, audit, settings, routes, ads, proxy, home IP,
  bridge) are enforced on the server on every request, not just
  hidden in the UI. Defaults: user management + groups + connections.
- Caps are checked on create **and** on volume-raising edits.
- Passwords are stored salted + iterated SHA-256 in `seller.json`
  (0600, next to `users.json`). Never plaintext, never logged.
- Every action lands in the **audit log** (owner sees all; a
  reseller with the audit permission sees only their own).

## User groups

A group carries defaults — volume, days, and the full limit set
(inbounds, ad-block, torrent block, …). Defaults apply when a user
is created in the group; explicit user values win. Owner groups are
global; a reseller's groups are theirs.

## Per-user limits and how each is enforced

| Limit | Enforcement |
|---|---|
| Volume cap, expiry, disable, blocked | Excluded from the generated Xray/sing-box config; removed live from Xray (`rmu`) by `engine-sync` |
| Daily cap | Engine counters folded by `engine-sync`; excluded at the cap, resets next panel-timezone day |
| Allowed time window | Excluded from engine config outside the window (panel timezone, set in the Seller section); `engine-sync` applies it within its interval |
| Allowed inbounds | User only present in the allowed inbounds of the generated config |
| Usage multiplier | Billed usage = raw engine delta × multiplier (raw up/down stay exact) |
| Torrent block | Real routing rule: Xray `protocol:["bittorrent"]` per user, sing-box sniff + `auth_user` rule |
| Ad-block | Xray `geosite:category-ads-all` (needs `geosite.dat` next to the Xray binary); sing-box uses a small built-in domain list, so it is partial there |
| Max devices (HWID) | At subscription delivery: a new device beyond the cap gets 403 |
| Max concurrent IPs | At subscription delivery; plus, with `GAK_XRAY_ACCESS_LOG` set, `engine-sync` disables a user whose distinct source IPs in the trailing hour exceed the cap |
| Speed up/down | **Stored only.** Xray and sing-box have no per-user rate limit, so Grandgetta shows the value with a "not enforced" note instead of faking it |

Honest limits: existing connections of a revoked user are cut only
when the operator configured `GAK_ENGINE_RESTART_CMD` (engine
restart drops everyone briefly, so it stays opt-in). A copied config
used from a new IP is only caught by the access-log path, because
the engine stats APIs do not report source IPs. Re-adding a user to
a running engine needs an engine reload/restart; the generated
config is always correct immediately.

## Connection report

Per user: IPs and devices (HWID/model headers apps send) with
first/last seen, block/unblock per IP or device, and a reset
button. With `GAK_XRAY_ACCESS_LOG=/path/to/access.log` (Xray
`log.access`), `engine-sync` also records real connection source
IPs. Destinations are never stored.

## API

`GET /api/seller` (state, actor, groups, enforcement matrix),
`POST /api/seller/enable|timezone|resellers|resellers/update|resellers/delete|groups|groups/update|groups/delete|connections/block|connections/reset`,
`GET /api/seller/audit`, `GET /api/seller/connections?name=…`.
Users: `POST /api/users` accepts `group` + `limits`;
`POST /api/users/update` edits volume/days/group/limits/blocked.
Reseller login: `POST /api/login {"username":…,"password":…}`.
