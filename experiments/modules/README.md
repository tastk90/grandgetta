# Connectivity modules prototypes — C / D / E / F (experiment)

Standalone Python 3 (stdlib-only) prototypes on branch `experiment/modules`,
built from the frozen tree. **Not** wired into the production core; no
existing files were modified. No network calls, no background workers,
synthetic data only, clearly-fake placeholder credentials in tests.

| Module | Dir | What it proves |
|---|---|---|
| C Proxy Hub | `proxy-hub/` | MTProto/user/subscription-source models + parsers, quarantine-by-default trust (public sources never silently trusted), dedup, expiration, mock health/latency checks, credential redaction in all outputs |
| D DNS | `dns/` | DNS profiles incl. DoH/DoT config model; staged checks keeping resolution / TCP / TLS verification / proxy connectivity as four separate states. DNS alone never claimed to bypass restrictions |
| E Aggregator | `aggregator/` | vless/vmess/trojan/ss + base64 subscriptions: bounded-memory streaming parse, dedup, validate, convert/export; malformed input counted/skipped, never crashes |
| F Recipes | `recipes/` | Reusable connectivity profiles with descriptions + rollback plans; system networking/firewall changes are dry-run/plan-only behind an explicit authorization gate; execution disabled in prototype |

## Run all tests (offline)

```sh
for d in proxy-hub dns aggregator recipes; do
  python3 -m unittest discover -s experiments/modules/$d
done
```

## Measurement (Module E, synthetic)

`python3 experiments/modules/aggregator/benchmark.py 10000` — 10,000 fake
vless links, 1,017,780 input bytes, streamed in 64 KiB chunks, count-only
pass (nothing retained but dedup hashes). Three runs on this machine:
25,435 / 29,131 / 31,659 links/s (median ≈ 29k links/s, ≈ 3.0 MB/s,
≈ 0.34 s), peak traced memory 1,676 KiB in every run (dominated by the
10k-entry dedup fingerprint set). Timing and memory are measured in
separate passes because `tracemalloc` distorts throughput (~9× here).

## Non-goals / risks

- No real health/DNS/proxy probing: checkers and probes are mocks behind
  injected contracts. Real probes need bounded timeouts and their own
  review before any production use.
- Aggregator format detection: base64 only if the head decodes to link
  text; a base64 blob whose first ~4 KiB decode to comments (no `://`)
  would be treated as plain lines and counted as errors, not parsed.
- ss method validation is a charset/shape check, not a cipher allowlist.
- Recipes produce plans only; an executor for system changes does not
  exist here and must not be bolted on without separate review.
