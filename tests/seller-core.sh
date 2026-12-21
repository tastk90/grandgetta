#!/usr/bin/env bash
# Seller core e2e (panel-http + engine-config enforcement):
# owner enables module -> creates reseller with caps -> reseller
# logs in, creates user in a group, cannot exceed caps, cannot see
# or touch the owner's users, cannot open other sections ->
# subscription device cap + block -> engine-sync with a fake Xray
# fixture folds counters with multiplier, daily cap revokes +
# rmu-removes, torrent/ad routing rules land in both engine
# configs, access-log IP limit disables. Real Xray traffic is
# covered by tests/engine-traffic.sh (needs an xray binary).
set -u
export no_proxy= NO_PROXY= http_proxy= https_proxy= HTTP_PROXY= HTTPS_PROXY= all_proxy= ALL_PROXY=
cd "$(dirname "$0")/.." || exit 1
export PATH="$HOME/.cargo/bin:$PATH"
cargo build --release --manifest-path rust/Cargo.toml >/dev/null 2>&1 \
  || { echo "FAIL build"; exit 1; }
BIN=rust/target/release/grandgetta
TMP="$(mktemp -d)"; trap 'kill $(jobs -p) 2>/dev/null; rm -rf "$TMP"' EXIT
PORT=$((24000 + $$ % 10000))
PASS=0; FAIL=0
ok() { PASS=$((PASS+1)); echo "PASS $*"; }
bad() { FAIL=$((FAIL+1)); echo "FAIL $*"; }
mkdir -p "$TMP/ui" && cp -r ui/* "$TMP/ui/"
export GAK_PANEL_TOKEN=ownertoken123456
export GAK_USERS_FILE="$TMP/users.json"
export GAK_ENGINE_CONFIG="$TMP/xray.json"
export GAK_ENGINE_SINGBOX_CONFIG="$TMP/singbox.json"
export GAK_XRAY_BIN="$TMP/fake-xray"
export GAK_SINGBOX_BIN="$TMP/fake-singbox"
# Fake engines: statsquery returns counters, rmu records removals,
# sing-box version has no with_v2ray_api (official-build shape).
cat > "$TMP/fake-xray" <<'EOF'
#!/usr/bin/env bash
if [ "$1 $2" = "api statsquery" ]; then
  cat "$FAKE_STATS"
elif [ "$1 $2" = "api rmu" ]; then
  echo "$@" >> "$FAKE_RMU"
  echo "removed"
fi
exit 0
EOF
cat > "$TMP/fake-singbox" <<'EOF'
#!/usr/bin/env bash
echo "sing-box version 1.14.9"
echo "Tags: with_gvisor,with_quic,with_wireguard"
exit 0
EOF
chmod +x "$TMP/fake-xray" "$TMP/fake-singbox"
export FAKE_STATS="$TMP/stats.json" FAKE_RMU="$TMP/rmu.log"
echo '{"stat":[]}' > "$FAKE_STATS"; : > "$FAKE_RMU"

"$BIN" serve --bind 127.0.0.1 --port "$PORT" --root "$TMP/ui" \
  >"$TMP/serve.log" 2>&1 &
for i in $(seq 1 50); do
  curl -s -o /dev/null "http://127.0.0.1:$PORT/api/health" && break
  sleep 0.2
done
B="http://127.0.0.1:$PORT"
OWNER="Authorization: Bearer ownertoken123456"
post() { # post <auth-header> <path> <json>
  curl -s -o "$TMP/resp.json" -w "%{http_code}" -X POST "$B$2" \
    -H "$1" -H "Content-Type: application/json" -d "$3"
}
get() { curl -s -o "$TMP/resp.json" -w "%{http_code}" "$B$2" -H "$1"; }
has() { grep -q "$1" "$TMP/resp.json"; }

# Module off by default: reseller creation refused, state readable.
code=$(post "$OWNER" /api/seller/resellers '{"name":"shop","password":"longenough"}')
[ "$code" = 403 ] && ok "seller module off by default" || bad "off-by-default ($code)"
code=$(post "$OWNER" /api/users '{"name":"boss-user","volume_gb":10,"days":30}')
[ "$code" = 200 ] && ok "owner user created (legacy path)" || bad "owner user ($code)"
code=$(post "$OWNER" /api/seller/enable '{"enabled":true}')
[ "$code" = 200 ] && has '"enabled":true' && ok "module enabled" || bad "enable ($code)"
code=$(post "$OWNER" /api/seller/groups '{"name":"gold","defaults":{"volume_gb":20,"days":30,"limits":{"max_devices":1,"max_ips":5,"multiplier":2,"daily_cap_gb":0.000001,"torrent_block":true,"ad_block":true}}}')
[ "$code" = 200 ] && ok "group created" || bad "group ($code)"
code=$(post "$OWNER" /api/seller/resellers '{"name":"shop","password":"longenough","max_users":1,"max_volume_gb":50}')
[ "$code" = 200 ] && ok "reseller created with caps" || bad "reseller ($code)"
grep -q "longenough" "$TMP/seller.json" \
  && bad "reseller password stored in plaintext" \
  || ok "reseller password hashed at rest"
[ "$(stat -c %a "$TMP/seller.json")" = 600 ] \
  && ok "seller.json is 0600" || bad "seller.json permissions"

# Reseller login + scoped session.
code=$(curl -s -o "$TMP/resp.json" -w "%{http_code}" -X POST "$B/api/login" \
  -H "Content-Type: application/json" \
  -d '{"username":"shop","password":"longenough"}')
SESSION=$(python3 -c "import json;print(json.load(open('$TMP/resp.json'))['session_token'])")
SHOP="Authorization: Bearer $SESSION"
[ "$code" = 200 ] && [ -n "$SESSION" ] && ok "reseller login" || bad "reseller login ($code)"
code=$(curl -s -o /dev/null -w "%{http_code}" -X POST "$B/api/login" \
  -H "Content-Type: application/json" \
  -d '{"username":"shop","password":"wrong-password"}')
[ "$code" = 401 ] && ok "wrong reseller password rejected" || bad "wrong password ($code)"

code=$(get "$SHOP" /api/users)
[ "$code" = 200 ] && has '"total":0' && ! has "boss-user" \
  && ok "reseller sees only own users (none yet)" || bad "reseller list scope ($code)"
code=$(post "$SHOP" /api/settings '{"privacy":true}')
[ "$code" = 403 ] && ok "reseller denied settings section" || bad "settings gate ($code)"
code=$(get "$SHOP" /api/configs15)
[ "$code" = 403 ] && ok "reseller denied routes section" || bad "routes gate ($code)"
code=$(post "$SHOP" /api/seller/resellers '{"name":"x","password":"longenough"}')
[ "$code" = 403 ] && ok "reseller cannot create resellers" || bad "reseller-create gate ($code)"

# Create in group: defaults apply; then caps bite.
code=$(post "$SHOP" /api/users '{"name":"c1","group":"gold"}')
[ "$code" = 200 ] && ok "reseller created user in group" || bad "create c1 ($code)"
TOKEN=$(python3 -c "import json;print(json.load(open('$TMP/resp.json'))['token'])")
code=$(get "$SHOP" /api/users)
has '"volume_gb":20' && has '"max_devices":1' && has '"owner_id":"shop"' \
  && ok "group defaults applied (volume+limits+owner)" || bad "group defaults"
code=$(post "$SHOP" /api/users '{"name":"c2","volume_gb":1,"days":1}')
[ "$code" = 403 ] && ok "user-count cap enforced" || bad "count cap ($code)"
code=$(post "$SHOP" /api/users/update '{"name":"c1","volume_gb":60}')
[ "$code" = 403 ] && ok "volume cap enforced on edit" || bad "volume cap ($code)"
code=$(post "$SHOP" /api/users/delete '{"name":"boss-user"}')
[ "$code" = 404 ] && ok "owner's user invisible to reseller (404)" || bad "cross-owner delete ($code)"
code=$(get "$OWNER" /api/users)
has '"total":2' && ok "owner sees all users" || bad "owner list"

# Subscription delivery: device cap + block/unblock.
code=$(curl -s -o /dev/null -w "%{http_code}" "$B/sub/$TOKEN" -H "x-hwid: dev-1")
[ "$code" = 200 ] && ok "sub fetch device 1" || bad "sub dev1 ($code)"
code=$(curl -s -o "$TMP/resp.txt" -w "%{http_code}" "$B/sub/$TOKEN" -H "x-hwid: dev-2")
[ "$code" = 403 ] && grep -q "device limit" "$TMP/resp.txt" \
  && ok "second device refused at sub delivery" || bad "device cap ($code)"
code=$(post "$SHOP" /api/seller/connections/block '{"name":"c1","hwid":"dev-1","blocked":true}')
[ "$code" = 200 ] && ok "device blocked" || bad "block device ($code)"
code=$(curl -s -o /dev/null -w "%{http_code}" "$B/sub/$TOKEN" -H "x-hwid: dev-1")
[ "$code" = 403 ] && ok "blocked device refused" || bad "blocked device ($code)"
post "$SHOP" /api/seller/connections/block '{"name":"c1","hwid":"dev-1","blocked":false}' >/dev/null
code=$(curl -s -o /dev/null -w "%{http_code}" "$B/sub/$TOKEN" -H "x-hwid: dev-1")
[ "$code" = 200 ] && ok "unblocked device works again" || bad "unblock ($code)"
code=$(get "$SHOP" "/api/seller/connections?name=c1")
has "dev-1" && ok "connection report lists device" || bad "connection report ($code)"
code=$(get "$SHOP" "/api/seller/connections?name=boss-user")
[ "$code" = 404 ] && ok "connection report scoped" || bad "connection scope ($code)"

# Engine enforcement: multiplier x2 + daily cap -> revoke + rmu,
# torrent/ad rules in both configs, boss-user untouched.
cat > "$FAKE_STATS" <<'EOF'
{"stat":[{"name":"user>>>c1>>>traffic>>>downlink","value":"1000"}]}
EOF
"$BIN" engine-sync --users-file "$TMP/users.json" \
  --xray-config "$TMP/xray.json" --singbox-config "$TMP/singbox.json" \
  --xray-bin "$TMP/fake-xray" --singbox-bin "$TMP/fake-singbox" \
  > "$TMP/sync.json" 2>"$TMP/sync.err" \
  && ok "engine-sync ran" || { bad "engine-sync"; cat "$TMP/sync.err"; }
python3 - "$TMP" <<'PY' && ok "multiplier billed, daily cap revoked, configs exclude c1" || bad "engine enforcement state"
import json, sys
tmp = sys.argv[1]
users = {u["name"]: u for u in json.load(open(tmp + "/users.json"))["users"]}
c1 = users["c1"]
assert c1["down_bytes"] == 1000, c1
assert c1["used_bytes"] == 2000, c1  # multiplier 2
assert c1["daily_used_bytes"] == 2000, c1
assert not c1.get("disabled"), "daily cap must not permanently disable"
sync = json.load(open(tmp + "/sync.json"))
assert sync["seller_enabled"] is True, sync
assert "c1" in sync["revoked"], sync
assert "c1" in sync["live_removed"], sync
xray = open(tmp + "/xray.json").read()
assert '"c1"' not in xray and '"boss-user"' in xray, xray
PY
grep -q "rmu" "$FAKE_RMU" && grep -q "c1" "$FAKE_RMU" \
  && ok "live rmu removal issued for daily-capped user" || bad "rmu removal"

# Torrent/ad rules: raise daily cap so c1 is active again, re-sync.
post "$OWNER" /api/users/update '{"name":"c1","limits":{"max_devices":1,"max_ips":1,"multiplier":1,"torrent_block":true,"ad_block":true}}' >/dev/null
"$BIN" engine-sync --users-file "$TMP/users.json" \
  --xray-config "$TMP/xray.json" --singbox-config "$TMP/singbox.json" \
  --xray-bin "$TMP/fake-xray" --singbox-bin "$TMP/fake-singbox" \
  --no-query > "$TMP/sync2.json" 2>/dev/null
grep -q '"bittorrent"' "$TMP/xray.json" \
  && grep -q 'geosite:category-ads-all' "$TMP/xray.json" \
  && grep -q '"sniffing"' "$TMP/xray.json" \
  && ok "xray torrent+ad routing rules generated" || bad "xray rules"
grep -q '"auth_user":\["c1"\]' "$TMP/singbox.json" \
  && grep -q 'doubleclick.net' "$TMP/singbox.json" \
  && ok "sing-box torrent+ad rules generated" || bad "sing-box rules"

# Access-log IP limit: max_ips=1, two source IPs -> disabled.
cat > "$TMP/access.log" <<'EOF'
2026/12/21 10:00:00 from tcp:1.2.3.4:5555 accepted tcp:example.com:443 [grandgetta-vless >> direct] email: c1
2026/12/21 10:01:00 from tcp:5.6.7.8:5556 accepted tcp:secret.example:443 [grandgetta-vless >> direct] email: c1
EOF
"$BIN" engine-sync --users-file "$TMP/users.json" \
  --xray-config "$TMP/xray.json" --singbox-config "$TMP/singbox.json" \
  --xray-bin "$TMP/fake-xray" --singbox-bin "$TMP/fake-singbox" \
  --access-log "$TMP/access.log" > "$TMP/sync3.json" 2>/dev/null
python3 - "$TMP" <<'PY' && ok "access-log IP limit disables user" || bad "ip limit"
import json, sys
tmp = sys.argv[1]
users = {u["name"]: u for u in json.load(open(tmp + "/users.json"))["users"]}
assert users["c1"].get("disabled") is True, users["c1"]
assert users["c1"].get("disabled_reason") == "ip_limit", users["c1"]
sync = json.load(open(tmp + "/sync3.json"))
assert "c1" in sync["ip_limit_disabled"], sync
assert "secret.example" not in open(tmp + "/seller.json").read()
PY

# Audit log: owner sees reseller actions, no secrets inside.
code=$(get "$OWNER" /api/seller/audit)
has "user.create" && has "shop" && ! has "longenough" \
  && ok "audit log records reseller actions without secrets" || bad "audit ($code)"
code=$(get "$SHOP" /api/seller/audit)
[ "$code" = 403 ] && ok "audit denied without permission" || bad "audit gate ($code)"

# Module off locks reseller out.
post "$OWNER" /api/seller/enable '{"enabled":false}' >/dev/null
code=$(get "$SHOP" /api/users)
[ "$code" = 401 ] && ok "module off locks reseller session out" || bad "lockout ($code)"

echo "----"
echo "seller-core: $PASS passed, $FAIL failed"
[ "$FAIL" -eq 0 ]
