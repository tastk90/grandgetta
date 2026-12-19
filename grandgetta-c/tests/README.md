# Grandgetta C tests

End-to-end engine test: real PHP (`php -S` behind a keepalive/chunked front
proxy emulating Apache/FPM) + real Xray client + local target. Checks probe
404 without an admin session, VLESS/Trojan uplink/downlink (1 KB–1 MB),
and usage counting.

Requirements: PHP 8.0+ CLI, Xray, Python 3, curl.

```sh
PHP_BIN=php XRAY_BIN=xray python3 grandgetta-c/tests/harness.py grandgetta-c
```

Expected: `23/23 PASS`. Known: an intermittent single downlink stall
(10 s timeout, empty reply) was seen in 2 of 3 local runs on 2026-12-19
(22/23, 23/23, 22/23) — under investigation, not hidden.

Not covered: real cPanel, real HTTPS, host long-request/PATH_INFO behaviour.
