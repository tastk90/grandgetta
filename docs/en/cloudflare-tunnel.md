# Cloudflare Tunnel mode — container server, no systemd, one SSH port

On some container/sandbox servers (like Altare) there is no systemd and
no extra public port; only SSH is open. In this mode the Grandgetta
panel and the config stay on `127.0.0.1`, and `cloudflared` dials out
to Cloudflare itself. No inbound port has to be opened at all.

Lightweight and on-demand: nothing is downloaded until you run `start`.
`cloudflared` is fetched once, at that moment, and runs with a single
http2 connection so it uses little RAM/CPU and avoids Bus errors and
UDP buffer limits in restricted containers.

## 1. Create the tunnel in Cloudflare

In the Cloudflare dashboard go to:

```text
Networking → Tunnels → Create a tunnel → Debian (64-bit)
```

Copy only the tunnel token (the long `eyJ...` string). Do not run the
`service install` command; you have no systemd.

Put the token on the server in a file only you can read:

```bash
mkdir -p ~/.gak-panel/etc
printf '%s' 'YOUR_TUNNEL_TOKEN' > ~/.gak-panel/etc/cf-tunnel-token
chmod 600 ~/.gak-panel/etc/cf-tunnel-token
```

The token is never printed, never logged, and never on the command
line; the script refuses to run if the token file is readable by
others.

## 2. Run it

```bash
bash scripts/cloudflare-tunnel.sh start
bash scripts/cloudflare-tunnel.sh status
bash scripts/cloudflare-tunnel.sh check
```

`check` tells you whether the panel and XHTTP ports are open on
localhost. Stop with `bash scripts/cloudflare-tunnel.sh stop`.

If the server restarts, run the same `start` again; nothing is
downloaded a second time.

## 3. Connect your domains

```bash
GG_PANEL_HOST=panel.yourdomain.com GG_SUB_HOST=sub.yourdomain.com \
  bash scripts/cloudflare-tunnel.sh routes
```

It prints the exact two routes to create in Cloudflare, inside the
tunnel under `Routes → Add route → Published application`:

```text
panel.yourdomain.com → http://127.0.0.1:8787
sub.yourdomain.com   → http://127.0.0.1:8080
```

If you get DNS errors, check `DNS → Records`: each hostname needs an
orange-cloud CNAME, and the domain must be Active in Cloudflare.

## 4. Create the VLESS + XHTTP config in the panel

Open the panel (`https://panel.yourdomain.com`) and add an inbound:

```text
Protocol:  VLESS
Port:      8080
Transport: XHTTP
Path:      a random path, e.g. /my-custom-path
Mode:      packet-up
Security:  none
Flow:      empty
```

`Security: none` is fine here: TLS runs between the client and
Cloudflare, and this hop is localhost only.

## 5. Final link for the app

The panel's raw link uses the internal port with no TLS. Convert it:

```bash
GG_SUB_HOST=sub.yourdomain.com GG_XHTTP_PATH=/my-custom-path \
  bash scripts/cloudflare-tunnel.sh link 'vless://...'
```

Output looks like:

```text
vless://YOUR_UUID@sub.yourdomain.com:443?encryption=none&security=tls&sni=sub.yourdomain.com&host=sub.yourdomain.com&fp=chrome&type=xhttp&mode=packet-up&path=%2Fmy-custom-path#grandgetta-xhttp-cf
```

Do not keep extra parameters like `fp=unsafe`, `cs=...`, or fragment
lengths 0/1; behind Cloudflare they cause EOF errors. The `link`
command strips them for you.

## Notes

- On Cloudflare's free plan this suits light use and testing; keep
  your main site domain separate from the tunnel domain.
- For financial/exchange accounts use a fixed dedicated IP, not a
  shared datacenter IP.
- Do not store panel passwords or private keys on free servers.
- Ports are configurable: `GG_PANEL_PORT` and `GG_XHTTP_PORT`.
