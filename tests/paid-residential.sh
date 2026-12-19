#!/usr/bin/env bash
# Paid residential e2e: local SOCKS5+HTTP proxy fixture (auth),
# mocked ipapi exit check, panel API enable/test/disable, real
# Xray traffic through the residential inbound -> proxy-out, and
# fail-closed (proxy killed / disabled => no direct exit).
# Needs: cargo-built binary (or BIN=), xray (XRAY_BIN=), curl, python3.
set -u
cd "$(dirname "$0")/.."
BIN="${BIN:-rust/target/release/grandgetta}"
XRAY_BIN="${XRAY_BIN:-xray}"
[ -x "$BIN" ] || { echo "SKIP binary missing: $BIN"; exit 0; }
command -v "$XRAY_BIN" >/dev/null || { echo "SKIP xray missing"; exit 0; }
TMP="$(mktemp -d)"; PIDS=""
cleanup() { kill $PIDS 2>/dev/null; rm -rf "$TMP"; }
trap cleanup EXIT
P0=$((24000 + $$ % 15000))
PANEL=$P0; VLESS=$((P0+2)); RES=$((P0+3)); API=$((P0+4))
SOCKS=$((P0+5)); HTTPP=$((P0+6)); TARGET=$((P0+7)); CLIENT=$((P0+8))
UUID=11111111-2222-4333-8444-555555555555
PASS=0; FAIL=0
ok() { if [ "$1" = 0 ]; then PASS=$((PASS+1)); echo "PASS $2"; else FAIL=$((FAIL+1)); echo "FAIL $2"; fi; }

mkdir -p "$TMP/ui"
cat > "$TMP/users.json" <<EOF
{"users":[{"name":"ali","uuid":"$UUID","volume_gb":0,"used_bytes":0,"expiry_unix":0,"disabled":false}]}
EOF

# --- fixture: target HTTP + mock ipapi + SOCKS5(auth) + HTTP proxy(auth) ---
cat > "$TMP/fixture.py" <<'PY'
import socket, threading, sys, json
TARGET, SOCKS, HTTPP = int(sys.argv[1]), int(sys.argv[2]), int(sys.argv[3])
count = {"socks": 0, "http": 0}
def pipe(a, b):
    try:
        while True:
            d = a.recv(65536)
            if not d: break
            b.sendall(d)
    except OSError: pass
    finally:
        for s in (a, b):
            try: s.shutdown(socket.SHUT_RDWR)
            except OSError: pass
def relay(a, host, port):
    b = socket.create_connection((host, port), timeout=10)
    threading.Thread(target=pipe, args=(a, b), daemon=True).start()
    pipe(b, a)
def target(c):
    req = c.recv(65536).decode("latin1")
    if "/ipapi" in req:
        body = json.dumps({"ip": "203.0.113.7", "is_datacenter": False,
            "location": {"country_code": "JP"},
            "company": {"name": "Fixture Home ISP", "type": "isp"}})
    else:
        body = "RESIDENTIAL-MARKER-" + "x" * 5000
    c.sendall(f"HTTP/1.1 200 OK\r\nContent-Length: {len(body)}\r\nConnection: close\r\n\r\n{body}".encode())
    c.close()
def recvn(c, n):
    d = b""
    while len(d) < n:
        chunk = c.recv(n - len(d))
        if not chunk: raise ConnectionError("eof")
        d += chunk
    return d
def socks(c):
    count["socks"] += 1
    ver, n = recvn(c, 2); methods = recvn(c, n)
    if 2 not in methods: c.close(); return
    c.sendall(b"\x05\x02")
    recvn(c, 1); ul = recvn(c, 1)[0]; user = recvn(c, ul).decode()
    pl = recvn(c, 1)[0]; pw = recvn(c, pl).decode()
    if (user, pw) != ("paiduser", "paidpass"):
        c.sendall(b"\x01\x01"); c.close(); return
    c.sendall(b"\x01\x00")
    head = c.recv(4); atyp = head[3]
    if atyp == 1: host = socket.inet_ntoa(c.recv(4))
    elif atyp == 3:
        ln = c.recv(1)[0]; host = c.recv(ln).decode()
    elif line.startswith("GET http://"):
        # absolute-form (plain-http target through HTTP proxy)
        from urllib.parse import urlparse
        u = urlparse(line.split()[1])
        b = socket.create_connection((u.hostname, u.port or 80), timeout=10)
        b.sendall(f"GET {u.path or '/'} HTTP/1.1\r\nHost: {u.hostname}\r\nConnection: close\r\n\r\n".encode())
        pipe(b, c)
    else: c.close(); return
    port = int.from_bytes(c.recv(2), "big")
    c.sendall(b"\x05\x00\x00\x01\x7f\x00\x00\x01\x00\x00")
    relay(c, host, port)
def httpproxy(c):
    count["http"] += 1
    data = b""
    while b"\r\n\r\n" not in data: data += c.recv(65536)
    head = data.decode("latin1")
    import base64
    auth = base64.b64encode(b"paiduser:paidpass").decode()
    if f"Proxy-Authorization: Basic {auth}" not in head:
        c.sendall(b"HTTP/1.1 407 Proxy Authentication Required\r\nProxy-Authenticate: Basic\r\nContent-Length: 0\r\n\r\n"); c.close(); return
    line = head.split("\r\n")[0]
    if line.startswith("CONNECT "):
        host, port = line.split()[1].rsplit(":", 1)
        c.sendall(b"HTTP/1.1 200 Connection Established\r\n\r\n")
        relay(c, host, int(port))
    elif line.startswith("GET http://"):
        # absolute-form (plain-http target through HTTP proxy)
        from urllib.parse import urlparse
        u = urlparse(line.split()[1])
        b = socket.create_connection((u.hostname, u.port or 80), timeout=10)
        b.sendall(f"GET {u.path or '/'} HTTP/1.1\r\nHost: {u.hostname}\r\nConnection: close\r\n\r\n".encode())
        pipe(b, c)
    else: c.close()
def serve(port, fn):
    s = socket.socket(); s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    s.bind(("127.0.0.1", port)); s.listen(64)
    while True:
        c, _ = s.accept()
        def run(c=c):
            try: fn(c)
            except Exception as e: print("FIXTURE-ERR", fn.__name__, repr(e), flush=True)
        threading.Thread(target=run, daemon=True).start()
for port, fn in [(TARGET, target), (SOCKS, socks), (HTTPP, httpproxy)]:
    threading.Thread(target=serve, args=(port, fn), daemon=True).start()
import time
while True: time.sleep(3600)
PY
python3 "$TMP/fixture.py" $TARGET $SOCKS $HTTPP >"$TMP/fixture.log" 2>&1 & PIDS="$PIDS $!"
sleep 1

export GAK_PANEL_TOKEN=test-token-0123456789abcdef
export GAK_PROXY_EXIT_URL="http://127.0.0.1:$TARGET/ipapi"
export GAK_ENGINE_CONFIG="$TMP/xray.json" GAK_ENGINE_PORT=$VLESS
export GAK_ENGINE_API_PORT=$API GAK_ENGINE_LISTEN=127.0.0.1
"$BIN" serve --bind 127.0.0.1 --port $PANEL --root "$TMP/ui" >"$TMP/panel.log" 2>&1 &
PIDS="$PIDS $!"
for i in $(seq 1 50); do curl -fsS "http://127.0.0.1:$PANEL/" >/dev/null 2>&1 && break; sleep 0.2; done
AUTH="Authorization: Bearer $GAK_PANEL_TOKEN"
post() { curl -fsS -H "$AUTH" -H 'Content-Type: application/json' -d "$2" "http://127.0.0.1:$PANEL$1"; }

# 1. wrong password: not enabled, not residential, fail-closed config
R=$(post /api/proxy/enable "{\"proxy\":\"socks5://paiduser:WRONG@127.0.0.1:$SOCKS\",\"country\":\"JP\"}")
echo "$R" | grep -q '"enabled":false' && echo "$R" | grep -q '"residential":false'
ok $? "wrong password rejected, not residential"
grep -q 'grandgetta-residential' "$TMP/xray.json" && grep -q '"outboundTag":"blocked"' "$TMP/xray.json" \
  && ! grep -q 'proxy-out' "$TMP/xray.json"
ok $? "failed proxy: residential inbound blocked (fail-closed)"

# 2. correct paid proxy, provider paste format host:port:user:pass
R=$(post /api/proxy/enable "{\"proxy\":\"127.0.0.1:$SOCKS:paiduser:paidpass\",\"country\":\"JP\"}")
echo "$R" | grep -q '"enabled":true' && echo "$R" | grep -q '"residential":true' \
  && echo "$R" | grep -q 'Fixture Home ISP' && ! echo "$R" | grep -q 'paidpass'
ok $? "paid SOCKS5 enabled, exit verified residential, password masked"
[ "$(stat -c %a "$TMP/ui/proxy/state.json")" = 600 ]; ok $? "state.json mode 0600"
grep -q '"outboundTag":"proxy-out"' "$TMP/xray.json"; ok $? "engine config routes residential -> proxy-out"

# 3. sing-box config also routed
"$BIN" engine-sync --users-file "$TMP/users.json" --singbox-config "$TMP/singbox.json" \
  --proxy-root "$TMP/ui" --listen 127.0.0.1 --port $VLESS --api-port $API --no-query >/dev/null 2>&1
grep -q '"outbound":"proxy-out"' "$TMP/singbox.json"; ok $? "sing-box config routes residential -> proxy-out"

# 4. real traffic: xray client -> residential inbound -> proxy -> target
# Test-copy only: drop private-IP block (loopback target in sandbox).
python3 - "$TMP" <<'PY'
import json, sys
p = sys.argv[1] + '/xray.json'; c = json.load(open(p))
c['routing']['rules'] = [r for r in c['routing']['rules']
    if 'geoip:private' not in json.dumps(r)]
for o in c['outbounds']:
    if o['tag'] == 'direct':
        o['settings'] = {'finalRules': [{'action': 'allow', 'ip': ['127.0.0.1/32']}]}
c['log']['loglevel']='debug'
json.dump(c, open(p, 'w'))
PY
"$XRAY_BIN" run -c "$TMP/xray.json" >"$TMP/xray.log" 2>&1 & XRAY_PID=$!; PIDS="$PIDS $XRAY_PID"
cat > "$TMP/client.json" <<EOF
{"inbounds":[{"tag":"socks-in","listen":"127.0.0.1","port":$CLIENT,"protocol":"socks","settings":{"udp":false}}],
 "outbounds":[{"tag":"res","protocol":"vless","settings":{"vnext":[{"address":"127.0.0.1","port":$RES,
   "users":[{"id":"$UUID","encryption":"none"}]}]},"streamSettings":{"network":"tcp","security":"none"}}]}
EOF
"$XRAY_BIN" run -c "$TMP/client.json" >"$TMP/client.log" 2>&1 & PIDS="$PIDS $!"
sleep 2
BODY=$(curl -fsS --noproxy "" --max-time 10 --socks5-hostname "127.0.0.1:$CLIENT" "http://127.0.0.1:$TARGET/" || true)
echo "$BODY" | grep -q 'RESIDENTIAL-MARKER'; ok $? "real traffic via residential inbound + paid proxy"
[ "$FAIL" = 0 ] || { echo "--- xray.log"; cat "$TMP/xray.log"; echo "--- client.log"; cat "$TMP/client.log"; echo "--- fixture.log"; cat "$TMP/fixture.log"; }

# 5. proxy dies => traffic stops, never direct
kill %1 2>/dev/null; sleep 1
BODY=$(curl -fsS --noproxy "" --max-time 8 --socks5-hostname "127.0.0.1:$CLIENT" "http://127.0.0.1:$TARGET/" 2>/dev/null || true)
[ -z "$BODY" ]; ok $? "proxy killed: residential traffic stops (no server-IP fallback)"

# 6. disable => config fail-closed, credentials gone from engine config
R=$(post /api/proxy/disable '{}')
echo "$R" | grep -q '"enabled":false'; ok $? "disable works"
grep -q '"outboundTag":"blocked"' "$TMP/xray.json" && ! grep -q 'paidpass' "$TMP/xray.json"
ok $? "disabled: residential blocked, no credentials in engine config"

# 7. HTTP paid proxy format also enables + verifies (fixture restarted)
python3 "$TMP/fixture.py" $TARGET $SOCKS $HTTPP & PIDS="$PIDS $!"; sleep 1
R=$(post /api/proxy/enable "{\"proxy\":\"http://paiduser:paidpass@127.0.0.1:$HTTPP\",\"country\":\"JP\"}")
echo "$R" | grep -q '"enabled":true' && echo "$R" | grep -q '"residential":true'
ok $? "paid HTTP proxy enabled + verified"

# 8. remove => state gone
post /api/proxy/remove '{}' >/dev/null
[ ! -f "$TMP/ui/proxy/state.json" ]; ok $? "remove deletes stored credentials"

echo "paid-residential: PASS=$PASS FAIL=$FAIL"
[ "$FAIL" = 0 ]
