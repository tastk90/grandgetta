# Module C — Proxy Hub prototype (experiment)

Prototype only. Not wired into the production core; no network calls, no
background workers, synthetic data only.

## What it models

- **Telegram MTProto proxies** — parses `tg://proxy?...` and
  `https://t.me/proxy?...` links (`parse_mtproto_link`).
- **User-provided endpoints** — `socks5/http/https/vless/trojan/ss`
  `scheme://[user:<password>@]host:port#label` (`parse_user_endpoint`).
- **Imported subscription sources** — https-only URL descriptors
  (`parse_subscription_source`); the path/query (which may carry a token)
  is never published, only the host.

## Safety rules

- **Public sources are never silently trusted.** Every endpoint/source
  starts `QUARANTINED`. Promotion requires `trust_explicitly(confirm=True)`.
  Quarantined endpoints are refused by the health checker (never probed,
  never used).
- **Redaction everywhere:** credentials are excluded from `repr`,
  `to_public_dict()`, and `log_line()`; `redact_text()` also sweeps
  `secret=/password=/token=` patterns and URL userinfo from arbitrary log
  text. Proven by `RedactionTests`.
- **Duplicate detection:** fingerprint = SHA-256 over
  kind+scheme+host+port+username+credential (hash only, credential never
  stored in the key). Re-adding increments `duplicate_count`.
- **Expiration:** `expires_at` per endpoint/source, `expired()`,
  `expiring_within(window)`, `prune_expired()`.
- **Health/latency design:** `ProxyHub.check_health(endpoint, checker)`
  applies trust gate → expiry → probe. `checker` is injected; this
  prototype ships only `MockChecker` (deterministic, offline). A real
  checker would do a bounded-timeout TCP/TLS probe — deliberately not
  implemented here so the prototype makes zero network calls.
- **Bounded:** hub capacity cap (`max_endpoints`, default 5000), host/label/
  credential length caps.

## Run tests

```sh
python3 -m unittest discover -s experiments/modules/proxy-hub -v
```
