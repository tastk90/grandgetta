# Module E — Subscription aggregator prototype (experiment)

Prototype only. Not wired into the production core. No network calls and
no fetching of subscription URLs — callers hand bytes in. Synthetic data
only in tests/benchmark.

## Formats

Import/parse/validate/dedup/convert/export for:

- `vless://<uuid>@host:port?params#name`
- `vmess://base64(JSON)` (`add/port/id/ps` + preserved extras)
- `trojan://<password>@host:port?params#name`
- `ss://` SIP002 (`base64(method:password)@host:port`, plain userinfo too)
  and legacy `ss://base64(method:password@host:port)`
- Whole subscriptions as plain link lines **or** a base64 blob
  (auto-detected from the first line; wrapped base64 supported)

Export: `node_to_link`, `export_links`, `export_subscription_b64`
(round-trip tested: re-parsing an export yields the same fingerprint).
Credentials appear only in explicit export output; `to_public_dict()` and
error samples are redacted.

## Bounded-memory streaming

`iter_nodes(chunks, limits, stats)` is a generator over byte chunks:

- incremental base64 decoding (complete quanta only, bounded tail),
- line splitting with a hard `max_line_bytes` cap — oversized lines are
  counted and discarded up to the next newline, never buffered whole,
- caps: `max_total_bytes` (8 MiB), `max_line_bytes` (8 KiB),
  `max_nodes` (20k), `max_error_samples` (20, redacted + truncated),
- dedup by SHA-256 fingerprint (protocol/host/port/credential/method/
  params/extras; display name is not identity). The fingerprint set is
  bounded by `max_nodes`.

## Malformed input never crashes

Bad lines are counted in `ParseStats.errors` and skipped. Negative tests
cover truncated base64, a 200 KB single line, NUL bytes, invalid UTF-8,
duplicate floods (5000×), garbage/binary input, and cap enforcement.

## Benchmark (synthetic)

```sh
python3 experiments/modules/aggregator/benchmark.py 10000
```

Generates 10k fake vless links and streams them in 64 KiB chunks,
reporting links/s, MB/s, and peak traced memory (count-only pass:
nothing retained but dedup hashes).

## Run tests

```sh
python3 -m unittest discover -s experiments/modules/aggregator -v
```
