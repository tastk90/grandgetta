#!/usr/bin/env bash
# Grandgetta — Cloudflare Tunnel mode for container/sandbox servers.
#
# For hosts with no systemd and only one open (SSH) port: the panel and a
# VLESS+XHTTP inbound stay on 127.0.0.1, and cloudflared dials OUT to
# Cloudflare, so no inbound port has to be opened at all.
#
# Lightweight / on-demand rules (Kasra's order):
#   * Nothing is downloaded until you explicitly run `start`.
#   * `status`, `stop`, `routes`, `link` and `check` never download.
#   * cloudflared runs with --protocol http2 --ha-connections 1
#     --no-autoupdate: one connection, no UDP buffer pressure, no Bus
#     error in restricted containers, no surprise self-updates.
#   * The tunnel token is read from a 0600 file (or the environment),
#     passed to cloudflared via its TUNNEL_TOKEN env var only — never on
#     the command line (visible in `ps`), never printed, never logged.
#
# UI-first install — 3 commands total for the whole setup, everything
# else is clicks in the browser (Cloudflare dashboard + Grandgetta panel):
#   1) curl -fsSL grandgetta.xmx.lat/i|bash
#   2) curl -fsSL https://raw.githubusercontent.com/tastk90/grandgetta/main/scripts/cloudflare-tunnel.sh | GG_CF_WIZARD=1 bash -s -- install
#   3) open https://panel.yourdomain.com in the browser
# The wizard pauses at the browser steps and turns the raw panel link
# into the final client link when you paste it back — no extra commands.
#
# Usage:
#   bash scripts/cloudflare-tunnel.sh install|start|stop|status|restart
#   GG_PANEL_HOST=panel.example.com GG_SUB_HOST=sub.example.com \
#     bash scripts/cloudflare-tunnel.sh routes
#   GG_SUB_HOST=sub.example.com GG_XHTTP_PATH=/my-path \
#     bash scripts/cloudflare-tunnel.sh link 'vless://...'
#   bash scripts/cloudflare-tunnel.sh check
#
# Env:
#   GAK_HOME          base dir            (default ~/.gak-panel)
#   GG_CF_TOKEN_FILE  token file, 0600    (default $GAK_HOME/etc/cf-tunnel-token)
#   GG_CF_TUNNEL_TOKEN token via env instead of file (never printed)
#   GG_PANEL_PORT     local panel port    (default 8787)
#   GG_XHTTP_PORT     local XHTTP port    (default 8080)
#   GG_PANEL_HOST     public panel hostname for `routes`
#   GG_SUB_HOST       public config hostname for `routes` / `link`
#   GG_XHTTP_PATH     XHTTP path          (default /grandgetta-xhttp)
#   GG_CLOUDFLARED_BIN  existing cloudflared binary (skip download)
set -uo pipefail

BASE="${GAK_HOME:-$HOME/.gak-panel}"
BIN_DIR="$BASE/bin"; RUN_DIR="$BASE/run"; LOG_DIR="$BASE/logs"
TOKEN_FILE="${GG_CF_TOKEN_FILE:-$BASE/etc/cf-tunnel-token}"
HOSTS_FILE="$BASE/etc/cf-tunnel-hosts"
PANEL_PORT="${GG_PANEL_PORT:-8787}"
XHTTP_PORT="${GG_XHTTP_PORT:-8080}"
XHTTP_PATH="${GG_XHTTP_PATH:-/grandgetta-xhttp}"
PIDF="$RUN_DIR/cloudflare-tunnel.pid"
LOG="$LOG_DIR/cloudflare-tunnel.log"
CF_BIN="${GG_CLOUDFLARED_BIN:-$BIN_DIR/cloudflared}"

die() { echo "cloudflare-tunnel: $*" >&2; exit 1; }
alive() { [ -f "$PIDF" ] && kill -0 "$(cat "$PIDF" 2>/dev/null)" 2>/dev/null; }

read_token() {
  if [ -n "${GG_CF_TUNNEL_TOKEN:-}" ]; then printf '%s' "$GG_CF_TUNNEL_TOKEN"; return 0; fi
  [ -f "$TOKEN_FILE" ] || die "no tunnel token: put it in $TOKEN_FILE (chmod 600) or set GG_CF_TUNNEL_TOKEN"
  # Refuse a token file other users can read.
  local perms
  perms="$(stat -c '%a' "$TOKEN_FILE" 2>/dev/null || stat -f '%Lp' "$TOKEN_FILE" 2>/dev/null || echo 600)"
  case "$perms" in 600|400) ;; *) die "$TOKEN_FILE must be chmod 600 (now $perms); refusing to use a readable token";; esac
  tr -d ' \t\r\n' < "$TOKEN_FILE"
}

# Download cloudflared ONLY when start needs it and it is missing.
ensure_binary() {
  [ -x "$CF_BIN" ] && return 0
  command -v cloudflared >/dev/null 2>&1 && { CF_BIN="$(command -v cloudflared)"; return 0; }
  local arch url tmp
  case "$(uname -m)" in
    x86_64|amd64) arch=amd64 ;;
    aarch64|arm64) arch=arm64 ;;
    *) die "unsupported arch $(uname -m); set GG_CLOUDFLARED_BIN to your own cloudflared" ;;
  esac
  url="${GG_CLOUDFLARED_URL:-https://github.com/cloudflare/cloudflared/releases/latest/download/cloudflared-linux-$arch}"
  mkdir -p "$BIN_DIR"
  tmp="$BIN_DIR/.cloudflared.tmp.$$"
  echo "cloudflare-tunnel: downloading cloudflared ($arch) once, on demand..."
  if command -v curl >/dev/null 2>&1; then
    curl -fSL --retry 2 -o "$tmp" "$url" || { rm -f "$tmp"; die "download failed: $url"; }
  elif command -v wget >/dev/null 2>&1; then
    wget -q -O "$tmp" "$url" || { rm -f "$tmp"; die "download failed: $url"; }
  else
    die "need curl or wget to fetch cloudflared, or set GG_CLOUDFLARED_BIN"
  fi
  # Sanity: a real cloudflared is tens of MB; reject error pages/truncation.
  local size; size="$(wc -c < "$tmp" | tr -d ' ')"
  [ "$size" -gt 1000000 ] || { rm -f "$tmp"; die "downloaded file too small ($size bytes); not installing"; }
  chmod +x "$tmp" && mv "$tmp" "$CF_BIN"
  echo "cloudflare-tunnel: installed $CF_BIN ($size bytes)"
}

cmd_start() {
  alive && { echo "already running pid $(cat "$PIDF")"; return 0; }
  local token; token="$(read_token)" || exit 1
  [ -n "$token" ] || die "empty tunnel token"
  ensure_binary
  mkdir -p "$RUN_DIR" "$LOG_DIR"
  # Supervisor loop (no systemd): restart cloudflared if it exits.
  # Token travels via env only; it is not in argv and not in the log.
  TUNNEL_TOKEN="$token" GG_CF_BIN="$CF_BIN" nohup bash -c '
    while true; do
      "$GG_CF_BIN" tunnel --no-autoupdate --protocol http2 --ha-connections 1 run
      echo "[cloudflare-tunnel] exited, restart in 5s"
      sleep 5
    done' >>"$LOG" 2>&1 &
  echo $! > "$PIDF"
  sleep 1
  alive || die "failed to start, see $LOG"
  echo "cloudflare-tunnel: running pid $(cat "$PIDF") (http2, 1 connection, no inbound port needed)"
  echo "panel route:  https://${GG_PANEL_HOST:-panel.yourdomain.com} -> http://127.0.0.1:$PANEL_PORT"
  echo "config route: https://${GG_SUB_HOST:-sub.yourdomain.com} -> http://127.0.0.1:$XHTTP_PORT"
}


# --- one-command install -------------------------------------------------
# Prompt on the terminal even when the script itself arrives via a pipe
# (curl | bash): stdin is the script, so answers must come from /dev/tty.
prompt() { # prompt <var> <label> [hidden]
  local __var="$1" __label="$2" __hidden="${3:-}" __val=""
  [ -r /dev/tty ] || return 1
  if [ "$__hidden" = hidden ]; then
    read -r -s -p "$__label" __val < /dev/tty || return 1
    echo > /dev/tty
  else
    read -r -p "$__label" __val < /dev/tty || return 1
  fi
  printf -v "$__var" '%s' "$__val"
}

save_self() {
  # Keep a copy for later stop/status/restart. Copying the local file is
  # free; when piped from curl, fetch this one small script (~10 KB).
  local dest="$BIN_DIR/cloudflare-tunnel.sh"
  mkdir -p "$BIN_DIR"
  if [ -f "$0" ] && [ "$0" != "$dest" ]; then
    cp "$0" "$dest" 2>/dev/null && chmod +x "$dest" && return 0
  fi
  [ -x "$dest" ] && return 0
  local url="${GG_CF_SCRIPT_URL:-https://raw.githubusercontent.com/tastk90/grandgetta/main/scripts/cloudflare-tunnel.sh}"
  local tmp="$dest.tmp.$$"
  if command -v curl >/dev/null 2>&1; then curl -fsSL -o "$tmp" "$url" 2>/dev/null || { rm -f "$tmp"; return 1; }
  elif command -v wget >/dev/null 2>&1; then wget -q -O "$tmp" "$url" 2>/dev/null || { rm -f "$tmp"; return 1; }
  else return 1; fi
  head -n 1 "$tmp" 2>/dev/null | grep -q bash || { rm -f "$tmp"; return 1; }
  chmod +x "$tmp" && mv "$tmp" "$dest"
}

cmd_install() {
  echo "=================================================================="
  echo " STEP 1 of 3 — paste the token, the rest is browser clicks"
  echo "=================================================================="
  local token="${GG_CF_TUNNEL_TOKEN:-}"
  if [ -z "$token" ] && [ -f "$TOKEN_FILE" ]; then
    token="$(read_token 2>/dev/null || true)"
    [ -n "$token" ] && echo "using the saved tunnel token ($TOKEN_FILE)"
  fi
  if [ -z "$token" ]; then
    prompt token "Paste the Cloudflare tunnel token (hidden): " hidden       || die "no terminal to ask for the token; set GG_CF_TUNNEL_TOKEN or put it in $TOKEN_FILE (chmod 600)"
  fi
  token="$(printf '%s' "$token" | tr -d ' \t\r\n')"
  [ -n "$token" ] || die "empty tunnel token"
  if [ -z "${GG_PANEL_HOST:-}" ]; then prompt GG_PANEL_HOST "Panel hostname (e.g. panel.yourdomain.com, Enter to skip): " || true; fi
  if [ -z "${GG_SUB_HOST:-}" ]; then prompt GG_SUB_HOST "Config hostname (e.g. sub.yourdomain.com, Enter to skip): " || true; fi
  export GG_PANEL_HOST="${GG_PANEL_HOST:-}" GG_SUB_HOST="${GG_SUB_HOST:-}"
  # Save the token 0600 in a 0700 dir; never printed, never in argv.
  ( umask 077; mkdir -p "$(dirname "$TOKEN_FILE")"; printf '%s' "$token" > "$TOKEN_FILE" )
  chmod 700 "$(dirname "$TOKEN_FILE")" 2>/dev/null || true
  chmod 600 "$TOKEN_FILE"
  # Remember the hostnames so `link` later needs no env vars typed again.
  ( umask 077; mkdir -p "$(dirname "$HOSTS_FILE")"
    printf 'panel=%s\nsub=%s\npath=%s\n' "$GG_PANEL_HOST" "$GG_SUB_HOST" "$XHTTP_PATH" > "$HOSTS_FILE" )
  GG_CF_TUNNEL_TOKEN="$token" cmd_start
  save_self || echo "note: could not save a local copy of this script; re-run the one command to manage it"
  echo
  echo "=================================================================="
  echo " STEP 2 of 3 — in your BROWSER (no more terminal commands)"
  echo "=================================================================="
  cmd_routes
  echo
  echo "Then open the panel in the browser:  https://${GG_PANEL_HOST:-panel.yourdomain.com}"
  if [ "${GG_CF_WIZARD:-0}" = 1 ]; then
    local _done="" raw_link=""
    prompt _done "Press Enter after the two routes + the inbound are created... " || true
    echo
    echo "=================================================================="
    echo " STEP 3 of 3 — paste the raw link from the panel (Enter to skip)"
    echo "=================================================================="
    prompt raw_link "Raw vless:// link: " || true
    if [ -n "$raw_link" ]; then
      echo
      echo "Your final client link (copy it into the app):"
      cmd_link "$raw_link" || echo "could not rewrite that link; check it starts with vless://"
    fi
  fi
  echo
  echo "Manage later (only if needed):  bash $BIN_DIR/cloudflare-tunnel.sh status|stop|restart|check"
  echo "After a server restart, run that same restart command; nothing re-downloads."
  cmd_check || true
}

cmd_stop() {
  if alive; then
    local pid; pid="$(cat "$PIDF")"
    # Kill the supervisor and its cloudflared child.
    pkill -P "$pid" 2>/dev/null || true
    kill "$pid" 2>/dev/null || true
    rm -f "$PIDF"; echo "stopped"
  else
    rm -f "$PIDF"; echo "not running"
  fi
}

cmd_status() {
  if alive; then echo "running pid $(cat "$PIDF") panel=127.0.0.1:$PANEL_PORT xhttp=127.0.0.1:$XHTTP_PORT"
  else echo "stopped"; fi
  [ -x "$CF_BIN" ] && echo "cloudflared: $CF_BIN" || echo "cloudflared: not downloaded yet (only fetched on start)"
}

cmd_routes() {
  cat <<EOF
In Cloudflare: Networking -> Tunnels -> your tunnel -> Routes ->
Add route -> Published application. Create exactly these two routes:

  1) Panel:  ${GG_PANEL_HOST:-panel.yourdomain.com}  ->  http://127.0.0.1:$PANEL_PORT
  2) Config: ${GG_SUB_HOST:-sub.yourdomain.com}  ->  http://127.0.0.1:$XHTTP_PORT

Then in the Grandgetta panel create the inbound:
  Protocol VLESS, Port $XHTTP_PORT, Transport XHTTP, Path $XHTTP_PATH,
  Mode packet-up, Security none (TLS is between client and Cloudflare;
  this hop is localhost only), Flow empty.

If DNS errors appear: DNS -> Records must show an orange-cloud CNAME for
each hostname, and the domain must be Active in Cloudflare.
EOF
}

# Rewrite a raw vless:// link (local port, no TLS) into the tunnel form:
# host:443, security=tls, sni/host=<sub host>, fp=chrome, type=xhttp,
# mode=packet-up, path=<xhttp path>. Drops fp=unsafe, cs=..., fragment
# params that cause EOF errors behind Cloudflare.
load_saved_hosts() {
  [ -f "$HOSTS_FILE" ] || return 0
  local k v
  while IFS='=' read -r k v; do
    case "$k" in
      panel) [ -z "${GG_PANEL_HOST:-}" ] && GG_PANEL_HOST="$v" ;;
      sub)   [ -z "${GG_SUB_HOST:-}" ] && GG_SUB_HOST="$v" ;;
      path)  [ -z "${GG_XHTTP_PATH:-}" ] && XHTTP_PATH="$v" ;;
    esac
  done < "$HOSTS_FILE"
  export GG_PANEL_HOST="${GG_PANEL_HOST:-}" GG_SUB_HOST="${GG_SUB_HOST:-}"
}

cmd_link() {
  load_saved_hosts
  local raw="${1:-}" host="${GG_SUB_HOST:-}"
  [ -n "$raw" ] || die "usage: GG_SUB_HOST=sub.example.com $0 link 'vless://...'"
  [ -n "$host" ] || die "set GG_SUB_HOST=sub.yourdomain.com"
  case "$raw" in vless://*) ;; *) die "only vless:// links can be rewritten";; esac
  local rest="${raw#vless://}"
  local uuid="${rest%%@*}"
  [ -n "$uuid" ] && [ "$uuid" != "$rest" ] || die "could not parse UUID from link"
  local enc_path="${XHTTP_PATH//\//%2F}"
  printf 'vless://%s@%s:443?encryption=none&security=tls&sni=%s&host=%s&fp=chrome&type=xhttp&mode=packet-up&path=%s#grandgetta-xhttp-cf\n' \
    "$uuid" "$host" "$host" "$host" "$enc_path"
}

port_open() { (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null && exec 3>&- 3<&-; }

cmd_check() {
  local ok=1
  if port_open "$PANEL_PORT"; then echo "panel  127.0.0.1:$PANEL_PORT  open"
  else echo "panel  127.0.0.1:$PANEL_PORT  CLOSED (start Grandgetta first)"; ok=0; fi
  if port_open "$XHTTP_PORT"; then echo "xhttp  127.0.0.1:$XHTTP_PORT  open"
  else echo "xhttp  127.0.0.1:$XHTTP_PORT  CLOSED (create the VLESS+XHTTP inbound)"; ok=0; fi
  alive && echo "tunnel running pid $(cat "$PIDF")" || { echo "tunnel stopped"; ok=0; }
  [ "$ok" = 1 ] && echo "check: OK" || { echo "check: incomplete (see above)"; return 1; }
}

case "${1:-status}" in
  install) cmd_install ;;
  start) cmd_start ;;
  stop) cmd_stop ;;
  restart) cmd_stop; cmd_start ;;
  status) cmd_status ;;
  routes) cmd_routes ;;
  link) shift; cmd_link "${1:-}" ;;
  check) cmd_check ;;
  *) echo "usage: $0 install|start|stop|status|restart|routes|link|check" >&2; exit 2 ;;
esac
