# Protocol parity — all 18 inbounds

The standalone panel can create every protocol in the table below.
New/heavy protocols are **off by default**; off means nothing is
generated and no engine config entry exists (zero RAM cost).
Everything is fully free, including commercial use.

## Create inbounds

Panel: **Protocols** page → switch on what you want → fill host /
domain / certificate paths → **Create enabled inbounds**.
CLI equivalent:

```bash
grandgetta protocols gen \
  --users-file users.json --out-dir protocols \
  --host vpn.example.com --domain vpn.example.com \
  --cert /etc/letsencrypt/live/vpn.example.com/fullchain.pem \
  --key  /etc/letsencrypt/live/vpn.example.com/privkey.pem \
  --enable vless,vmess,shadowtls,anytls,naive,tuic,masque,mixed
```

Then run the engine with the generated config and restart it after
each regen:

```bash
scripts/protocols-engines.sh sing-box   # pinned + checksummed, on demand
sing-box run -c protocols/sing-box.json
scripts/protocols-engines.sh xray       # only for MASQUE
xray run -c protocols/xray-masque.json
```

Outputs (all `0600`, credentials never shown in the panel):
`sing-box.json`, `sing-box-tun.json` (TUN, isolated so a TUN failure
cannot take other inbounds down), `xray-masque.json`,
`amneziawg/awg0.conf`, `mtproto.env`, per-user exports in
`users/<name>/` (links.txt, sing-box.json, clash.yaml,
wireguard.conf, amneziawg.conf, masque-client.json), masked
`summary.json`, credential `state.json`. Share links from the last
gen are appended to each user's subscription automatically.

Ports are `port-base` (default 31000) + a fixed offset per protocol
(VLESS +0 … MTProto +16); the summary lists them. Open only the
ports you enabled in your firewall. UDP protocols do not work on
NAT servers without UDP forwarding — use TCP configs there.

## The table

| Protocol | Engine | Needs | Export |
|---|---|---|---|
| VLESS + Reality | sing-box / Xray | — | link, sing-box, Clash |
| VMess | sing-box / Xray | — (TLS optional) | link, sing-box, Clash |
| Trojan | sing-box / Xray | domain + cert | link, sing-box, Clash |
| Shadowsocks 2022 | sing-box / Xray | — | link, sing-box, Clash |
| ShadowTLS v3 | sing-box | — | sing-box, Clash plugin (no share link exists) |
| AnyTLS | sing-box | domain + cert | link, sing-box, Clash |
| NaiveProxy | sing-box | domain + valid cert | naive+https link, sing-box |
| Hysteria2 | sing-box / Xray | UDP + cert | link, sing-box, Clash |
| TUIC v5 | sing-box | UDP + cert | link, sing-box, Clash |
| MASQUE (CONNECT-IP) | Xray 26.11.9+ | cert (UDP for HTTP/3, TCP for HTTP/2) | Xray client JSON (no share link exists) |
| WireGuard | sing-box endpoint | UDP | .conf, sing-box, Clash |
| AmneziaWG | kernel module / amneziawg-go | UDP + root | .conf (AmneziaVPN), Clash (Mihomo) |
| TUN | sing-box | root / CAP_NET_ADMIN | sing-box JSON |
| HTTP | sing-box | — | link, sing-box, Clash |
| Mixed (HTTP+SOCKS) | sing-box | — | sing-box, Clash |
| SOCKS5 | sing-box | — | link, sing-box, Clash |
| Tunnel (port-forward) | sing-box direct | fixed target | none (host:port) |
| MTProto | mtg | — | tg://proxy link |

Notes that matter:

- **MASQUE** is not in sing-box 1.14 (it lands in 1.15); Grandgetta
  runs it on pinned Xray 26.11.9, the same core the bundled 3x-ui
  ships. Clients need an Xray-based app and the exported JSON.
- **AmneziaWG** has no official release binary. Production path is
  the kernel module (`awg-quick up awg0`, root); the userspace
  `amneziawg-go` is built from pinned source on demand
  (`scripts/protocols-engines.sh amneziawg`). Parameters
  (Jc/Jmin/Jmax/S1/S2/H1–H4) are generated once and shared by the
  server and every client .conf — they must match.
- **TUN** captures the device's own traffic and needs root. In
  no-root mode it is disabled in the panel with an explanation,
  never fake-enabled. `auto_route` is off: nothing is captured
  until routing is configured deliberately.
- **Tunnel** has no authentication — anyone who can reach the port
  is forwarded to the fixed target. Firewall it or keep it private.
- **MTProto** is one shared FakeTLS secret (mtg): no per-user
  identity, counting or cap. It fronts a real site
  (`--mtproto-domain`, default www.microsoft.com), not your domain.
- **NaiveProxy** clients verify the certificate; a self-signed cert
  only works with sing-box clients explicitly set insecure.
- Plain HTTP/SOCKS/Mixed have no encryption; per-app use only.

## Counting, caps, expiry — plainly

Only **active** users are written into engine configs: capped,
expired or disabled users are excluded on every regen, so
enforcement survives engine restarts. Run gen again after
`engine-sync` folds counters, then restart the engine.

Per-user **counting** depends on the engine, and the panel says so
per protocol instead of implying a cap that cannot run:

- sing-box inbounds: the official build has no `v2ray_api`, so no
  per-user counters. Caps bite at regen from counters folded by
  engines that do count (Xray VLESS via `engine-sync`).
- MASQUE (Xray): per-user counters via the loopback stats API.
- WireGuard / AmneziaWG: per-peer counters via `wg show` / `awg show`.
- TUN, Tunnel, MTProto: no per-user identity at all.

## RAM

Panel idle RSS stays ~3 MiB. Engines are separate processes and
only run for protocols you enabled: sing-box with all TCP inbounds
measured ~61 MiB RSS locally; enabling fewer protocols costs less.
Download-on-demand only: nothing is fetched at install time.
