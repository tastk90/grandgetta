#!/usr/bin/env bash
# Tests for scripts/cloudflare-tunnel.sh — mock cloudflared + mock curl.
# No network, no real token. Run: bash tests/cloudflare-tunnel.sh
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SCRIPT="$ROOT/scripts/cloudflare-tunnel.sh"
TMP="$(mktemp -d)"; trap 'rm -rf "$TMP"' EXIT
export GAK_HOME="$TMP/gak" HOME="$TMP"
mkdir -p "$GAK_HOME/etc" "$TMP/mockbin"
PASS=0; FAIL=0
ok()   { PASS=$((PASS+1)); echo "PASS $1"; }
bad()  { FAIL=$((FAIL+1)); echo "FAIL $1"; }
check(){ if eval "$2"; then ok "$1"; else bad "$1"; fi; }

# Mock curl: records every call, writes a >1MB fake binary.
cat > "$TMP/mockbin/curl" <<'EOF'
#!/usr/bin/env bash
echo "curl $*" >> "$MOCK_LOG"
out=""; prev=""
for a in "$@"; do [ "$prev" = "-o" ] && out="$a"; prev="$a"; done
head -c 2000000 /dev/zero > "$out"
EOF
# The downloaded "cloudflared" is replaced after download by a mock via
# GG_CLOUDFLARED_BIN in later steps; for the download test we only check
# that start fetched it once and status/routes/link fetched nothing.
chmod +x "$TMP/mockbin/curl"
export MOCK_LOG="$TMP/mock.log"; : > "$MOCK_LOG"
export PATH="$TMP/mockbin:$PATH"

# 1) status/routes/link/check must NOT download anything.
bash "$SCRIPT" status >/dev/null
GG_PANEL_HOST=panel.example.com GG_SUB_HOST=sub.example.com bash "$SCRIPT" routes > "$TMP/routes.txt"
GG_SUB_HOST=sub.example.com GG_XHTTP_PATH=/my-path \
  bash "$SCRIPT" link 'vless://11111111-2222-3333-4444-555555555555@127.0.0.1:8080?encryption=none&security=none&type=xhttp&fp=unsafe&cs=abc#raw' > "$TMP/link.txt"
check "no download on status/routes/link" '[ ! -s "$MOCK_LOG" ] && [ ! -e "$GAK_HOME/bin/cloudflared" ]'
check "routes show panel+config localhost targets" \
  'grep -q "panel.example.com.*127.0.0.1:8787" "$TMP/routes.txt" && grep -q "sub.example.com.*127.0.0.1:8080" "$TMP/routes.txt"'
check "link rewritten to tunnel form" \
  'grep -qx "vless://11111111-2222-3333-4444-555555555555@sub.example.com:443?encryption=none&security=tls&sni=sub.example.com&host=sub.example.com&fp=chrome&type=xhttp&mode=packet-up&path=%2Fmy-path#grandgetta-xhttp-cf" "$TMP/link.txt"'
check "link drops fp=unsafe/cs/fragment junk" '! grep -Eq "unsafe|cs=" "$TMP/link.txt"'

# 2) start without token fails and downloads nothing.
if bash "$SCRIPT" start >/dev/null 2>&1; then bad "start without token must fail"; else ok "start without token fails"; fi
check "failed start downloaded nothing" '[ ! -s "$MOCK_LOG" ]'

# 3) world-readable token file is refused.
echo "eyJfake-token-value" > "$GAK_HOME/etc/cf-tunnel-token"; chmod 644 "$GAK_HOME/etc/cf-tunnel-token"
if bash "$SCRIPT" start >/dev/null 2>&1; then bad "644 token must be refused"; else ok "644 token refused"; fi
chmod 600 "$GAK_HOME/etc/cf-tunnel-token"

# 4) start downloads once (on demand), token via env only, never in argv/log.
#    Swap the downloaded blob for a mock that records argv + env presence.
bash "$SCRIPT" start > "$TMP/start.txt" 2>&1 || true
check "start downloaded cloudflared once" '[ "$(grep -c "^curl " "$MOCK_LOG")" = 1 ] && [ -x "$GAK_HOME/bin/cloudflared" ]'
bash "$SCRIPT" stop >/dev/null 2>&1 || true
cat > "$GAK_HOME/bin/cloudflared" <<'EOF'
#!/usr/bin/env bash
echo "argv: $*" >> "$MOCK_CF_LOG"
[ -n "${TUNNEL_TOKEN:-}" ] && echo "env-token: present" >> "$MOCK_CF_LOG"
sleep 30
EOF
chmod +x "$GAK_HOME/bin/cloudflared"
export MOCK_CF_LOG="$TMP/cf.log"; : > "$MOCK_CF_LOG"
bash "$SCRIPT" start > "$TMP/start2.txt" 2>&1
sleep 1
check "second start does not re-download" '[ "$(grep -c "^curl " "$MOCK_LOG")" = 1 ]'
check "cloudflared args: http2 + 1 connection + no-autoupdate" \
  'grep -q "tunnel --no-autoupdate --protocol http2 --ha-connections 1 run" "$MOCK_CF_LOG"'
check "token not in argv" '! grep -q "eyJfake" "$MOCK_CF_LOG"'
check "token passed via env" 'grep -q "env-token: present" "$MOCK_CF_LOG"'
check "token not printed on start" '! grep -q "eyJfake" "$TMP/start2.txt"'
check "status reports running" 'bash "$SCRIPT" status | grep -q "^running"'
bash "$SCRIPT" stop >/dev/null
sleep 1
check "stop works" 'bash "$SCRIPT" status | grep -q "^stopped"'

# 5) check reports closed local ports honestly.
if bash "$SCRIPT" check > "$TMP/check.txt" 2>&1; then bad "check must fail when ports closed"; else ok "check fails when ports closed"; fi
check "check names the closed ports" 'grep -q "CLOSED" "$TMP/check.txt"'


# 6) one-command install: env token + hosts, mock cloudflared, no download.
export GAK_HOME="$TMP/gak2"; mkdir -p "$GAK_HOME"
: > "$MOCK_LOG"
GG_CF_TUNNEL_TOKEN='eyJinstall-secret' GG_PANEL_HOST=panel.example.com \
GG_SUB_HOST=sub.example.com GG_CLOUDFLARED_BIN="$TMP/gak/bin/cloudflared" \
  bash "$SCRIPT" install > "$TMP/install.txt" 2>&1 || true
check "install saves token file chmod 600" \
  '[ "$(stat -c %a "$GAK_HOME/etc/cf-tunnel-token")" = 600 ]'
check "install does not print the token" '! grep -q "eyJinstall" "$TMP/install.txt"'
check "install prints both routes" \
  'grep -q "panel.example.com.*127.0.0.1:8787" "$TMP/install.txt" && grep -q "sub.example.com.*127.0.0.1:8080" "$TMP/install.txt"'
check "install saves a local script copy" '[ -x "$GAK_HOME/bin/cloudflare-tunnel.sh" ]'
check "install downloaded nothing (binary already present)" '[ ! -s "$MOCK_LOG" ]'
check "install left tunnel running" \
  'GG_CLOUDFLARED_BIN="$TMP/gak/bin/cloudflared" bash "$SCRIPT" status | grep -q "^running"'
bash "$SCRIPT" stop >/dev/null 2>&1 || true
# Re-running install reuses the saved token and still downloads nothing.
GG_PANEL_HOST=panel.example.com GG_SUB_HOST=sub.example.com \
GG_CLOUDFLARED_BIN="$TMP/gak/bin/cloudflared" \
  bash "$SCRIPT" install > "$TMP/install2.txt" 2>&1 || true
check "re-install reuses saved token, no download" \
  'grep -q "saved tunnel token" "$TMP/install2.txt" && [ ! -s "$MOCK_LOG" ]'
bash "$SCRIPT" stop >/dev/null 2>&1 || true

# 7) UI-first: install shows the 3-step browser flow, saves hostnames,
#    and `link` then works with no env vars typed again.
check "install shows step 1 and step 2 browser flow" \
  'grep -q "STEP 1 of 3" "$TMP/install.txt" && grep -q "STEP 2 of 3" "$TMP/install.txt"'
check "install saves hostnames for later" \
  'grep -qx "sub=sub.example.com" "$GAK_HOME/etc/cf-tunnel-hosts"'
bash "$SCRIPT" link 'vless://11111111-2222-3333-4444-555555555555@127.0.0.1:8080?security=none#raw' > "$TMP/link2.txt"
check "link uses saved hostname, no env needed" \
  'grep -q "@sub.example.com:443" "$TMP/link2.txt"'

echo "cloudflare-tunnel: $PASS passed, $FAIL failed"
[ "$FAIL" = 0 ]
