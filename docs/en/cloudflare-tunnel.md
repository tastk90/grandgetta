# Install in 3 commands — the rest is browser clicks

For container/sandbox servers with no systemd and only one SSH port
(e.g. Altare). You open the terminal for these 3 commands only;
everything else happens in the browser: the Cloudflare dashboard and
the Grandgetta panel.

## Command 1 — install Grandgetta (server SSH)

```bash
curl -fsSL grandgetta.xmx.lat/i|bash
```

## Command 2 — install the tunnel (same SSH)

First, in the browser, get a token in Cloudflare:
`Networking → Tunnels → Create a tunnel → Debian (64-bit)` and copy
only the long token (`eyJ...`). Do not run `service install`.

```bash
curl -fsSL https://raw.githubusercontent.com/tastk90/grandgetta/main/scripts/cloudflare-tunnel.sh | GG_CF_WIZARD=1 bash -s -- install
```

The wizard walks you through it: paste the token (hidden), type the
two hostnames (`panel.yourdomain.com`, `sub.yourdomain.com`), and it
downloads `cloudflared` once, lightweight, and starts it. Then it
waits while you finish the browser step.

## Browser step — clicks only

1. In Cloudflare, inside the tunnel: `Routes → Add route → Published
application`, create exactly the two routes the wizard printed:

```text
panel.yourdomain.com → http://127.0.0.1:8787
sub.yourdomain.com   → http://127.0.0.1:8080
```

2. Open the panel in the browser: `https://panel.yourdomain.com` and
create an inbound: VLESS, port `8080`, Transport XHTTP, a random
Path, Mode `packet-up`, Security `none` (TLS is between client and
Cloudflare; this hop is localhost only), Flow empty.

3. Copy the raw link from the panel, paste it back into the same
wizard, and it hands you the final client link. No extra command.

## Command 3 — only after a server restart (optional)

```bash
bash ~/.gak-panel/bin/cloudflare-tunnel.sh restart
```

No re-download. `status`, `stop` and `check` live there too.

## Notes

- Lightweight, on demand: nothing downloads until you install the
  tunnel; it runs with one http2 connection, low RAM, no container
  Bus error.
- The token stays hidden: 0600 file, never printed, logged, or in argv.
- DNS error? `DNS → Records` must show an orange-cloud CNAME for each
  hostname and the domain must be Active in Cloudflare.
- Free Cloudflare is for light use/testing; keep your main site domain
  separate and never store passwords/private keys on free servers.
