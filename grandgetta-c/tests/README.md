# Grandgetta C tests

End-to-end engine test: real PHP behind a keepalive/chunked front
proxy emulating Apache/FPM + real Xray client + local target. Checks
probe 404 without an admin session, VLESS/Trojan uplink/downlink
(1 KB–1 MB), and usage counting.

The front proxy dispatches to a pool of 8 single-worker `php -S`
backends, one request per backend, like an FPM pool. This matters:
one multi-worker `php -S` accepts an uplink POST into the same worker
that is holding the long-lived downlink GET and runs one script at a
time, so the packet stalls until a timeout (root cause of the
intermittent 10 s stall seen 2026-12-19: 22/23, 23/23, 22/23, 21/23).
Apache/LiteSpeed + FPM never dispatch to a busy worker. With the pool
emulation: **23/23 PASS in 10 consecutive runs** (2026-12-19) plus a
50x 1 MB download stress (25 VLESS + 25 Trojan), exact bytes.

Requirements: PHP 8.0+ CLI, Xray, Python 3, curl.

```sh
PHP_BIN=php XRAY_BIN=xray python3 grandgetta-c/tests/harness.py grandgetta-c
```

Expected: `23/23 PASS`.

Not covered: real cPanel, real HTTPS, host long-request/PATH_INFO
behaviour, Apache `.htaccess` enforcement (php -S ignores it).
