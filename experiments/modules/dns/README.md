# Module D — DNS prototype (experiment)

Prototype only. Not wired into the production core; no network calls —
every probe is an injected mock (`MockProbes`).

> **DNS alone does not bypass network restrictions.** Changing resolvers
> (plain/DoH/DoT) only changes who answers name lookups and whether those
> lookups are encrypted. It does not make blocked TCP connections, TLS
> handshakes, or proxy paths work. This module never claims otherwise.

## Config model

`DnsProfile(name, mode, description, servers, doh_url, dot_hostname,
dot_port)` with modes `system | plain | doh | dot`, validated at
construction (server IPs must parse, DoH URL must be https, DoT needs an
auth hostname for TLS verification, default port 853). `EXAMPLE_PROFILES`
ships four labelled examples; the addresses are config data only and are
never contacted by this prototype.

## Local DNS testing design — four separate states

`run_dns_checks(profile, target, probes)` reports each stage separately
(`PASS / FAIL / SKIPPED / NOT_RUN`); they are never collapsed into one
"connected" boolean:

| Stage | Question it answers |
|---|---|
| `RESOLUTION` | Did the resolver return an answer for the name? |
| `TCP_CONNECTIVITY` | Did a TCP connection to target:port succeed? |
| `TLS_VERIFICATION` | Did TLS handshake **and certificate verification** succeed? (SKIPPED if TCP failed) |
| `PROXY_CONNECTIVITY` | Did traffic actually flow through the proxy path? |

Only `PROXY_CONNECTIVITY = PASS` may be shown as "proxy path works"
(`report.proxy_path_works`). Resolution passing while TCP/proxy fail is
reported exactly as that, with the disclaimer in `report.summary()`.
Missing probes yield `NOT_RUN`, never an assumed pass; a probe exception
fails only its own stage.

A production implementation would inject bounded-timeout socket/TLS
probes behind the same `Probe` contract — deliberately absent here.

## Run tests

```sh
python3 -m unittest discover -s experiments/modules/dns -v
```
