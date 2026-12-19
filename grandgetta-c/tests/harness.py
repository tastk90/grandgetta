#!/usr/bin/env python3
"""Grandgetta C engine e2e: real PHP (php -S) behind a keepalive/chunked
front proxy emulating Apache/FPM (php -S closes every connection, which
breaks Xray XMUX packet-up; cPanel Apache/LiteSpeed keepalive), real Xray
client, local target. Usage: harness.py <site_src_dir> [label]"""
import subprocess, time, os, json, shutil, hashlib, socket, threading, sys, signal
import urllib.request, urllib.error, urllib.parse, http.cookiejar
SRC = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')
LABEL = sys.argv[2] if len(sys.argv) > 2 else SRC
PHP = os.environ.get('PHP_BIN', 'php')
XRAY = os.environ.get('XRAY_BIN', 'xray')
HERE = os.path.dirname(os.path.abspath(__file__))
os.makedirs('/tmp/ggc-fix', exist_ok=True)
ROOT = '/tmp/ggc-fix/site'
PHP_PORT, PROXY_PORT, SOCKS_PORT, TARGET_PORT = 18181, 18183, 18180, 18182
shutil.rmtree(ROOT, ignore_errors=True); shutil.copytree(SRC, ROOT)
TOKEN = 'ggc-test-token-not-a-secret'
uh = hashlib.sha256(('ggc-engine:' + TOKEN).encode()).hexdigest()[:32]
UUID = f"{uh[:8]}-{uh[8:12]}-{uh[12:16]}-{uh[16:20]}-{uh[20:]}"
admin_hash = subprocess.check_output([PHP, '-r', 'echo password_hash("testpass123", PASSWORD_DEFAULT);']).decode()
def write_store():
    store = {'admin': {'hash': admin_hash},
     'settings': {'title': 't', 'lang': 'fa', 'theme': 'light', 'goal': 'seller', 'support_url': '',
      'engine_enabled': True, 'engine_allow_private': True, 'engine_block_smtp': True,
      'engine_max_seconds': 60, 'engine_max_sessions': 50, 'engine_max_per_user': 10,
      'modules': {'users': True, 'routes': True, 'engine': True, 'exits': True, 'vpngate': True,
                  'proxy': True, 'sponsor': True, 'rescue': True, 'agent': True, 'charts': True}},
     'users': [{'id': 'u1', 'name': 'test', 'token': TOKEN, 'gb': 10, 'used_gb': 0, 'days': 30,
                'created': int(time.time()), 'enabled': True, 'configs': '', 'route_id': '', 'note': ''}],
     'routes': [], 'exits': [], 'sponsors': [], 'proxy': {}, 'rescue': {},
     'agent': {'tokens': [], 'log': []}, 'counters': {},
     'engine_stats': {'sessions': 0, 'bytes_up': 0, 'bytes_down': 0, 'last_session': 0},
     'activity': [], 'login_fails': []}
    os.makedirs(ROOT + '/data/engine', exist_ok=True)
    json.dump(store, open(ROOT + '/data/store.json', 'w'))
write_store()
def target():
    srv = socket.socket(); srv.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    srv.bind(('127.0.0.1', TARGET_PORT)); srv.listen(50)
    while True:
        c, _ = srv.accept()
        def h(c=c):
            data = b''; body = b''
            try:
                c.settimeout(20)
                while b'\r\n\r\n' not in data:
                    ch = c.recv(65536)
                    if not ch: break
                    data += ch
                head, _, body = data.partition(b'\r\n\r\n')
                cl = 0
                for l in head.split(b'\r\n')[1:]:
                    if l.lower().startswith(b'content-length:'): cl = int(l.split(b':')[1])
                while len(body) < cl:
                    ch = c.recv(262144)
                    if not ch: break
                    body += ch
                path = head.split(b' ')[1].decode()
                if path.startswith('/down'):
                    n = int(urllib.parse.parse_qs(urllib.parse.urlparse(path).query)['n'][0])
                    payload = (b'0123456789abcdef' * (n // 16 + 1))[:n]
                    resp = b'HTTP/1.1 200 OK\r\nContent-Length: %d\r\nConnection: close\r\n\r\n' % n + payload
                else:
                    msg = b'UP %d %s' % (len(body), hashlib.sha256(body).hexdigest().encode())
                    resp = b'HTTP/1.1 200 OK\r\nContent-Length: %d\r\nConnection: close\r\n\r\n' % len(msg) + msg
                c.sendall(resp)
            except Exception as e:
                print('[target] err', e, len(body), flush=True)
            finally:
                c.close()
        threading.Thread(target=h, daemon=True).start()
threading.Thread(target=target, daemon=True).start()
with open(ROOT + '/router.php', 'w') as f:
    f.write("<?php $u=strtok($_SERVER['REQUEST_URI'],'?');"
            " if(strpos($u,'/engine.php')===0){ $_SERVER['PATH_INFO']=substr($u,strlen('/engine.php'))?:null;"
            " require __DIR__.'/engine.php'; return true; } return false;")
# FPM-pool emulation: N single-worker php -S backends, front proxy
# dispatches each request to a free backend like Apache/LiteSpeed+FPM.
# (One multi-worker php -S queues an uplink POST behind the downlink
# GET inside a single worker — a php -S accept flaw, not FPM behaviour;
# see keepalive_proxy.py header.)
BACKEND_PORTS = [18201 + i for i in range(8)]
php_procs = [subprocess.Popen([PHP, '-S', f'127.0.0.1:{p}', '-t', ROOT, ROOT + '/router.php'],
    env=dict(os.environ, PHP_CLI_SERVER_WORKERS='1'),
    stdout=open('/tmp/ggc-fix/php.log', 'a'), stderr=subprocess.STDOUT, start_new_session=True)
    for p in BACKEND_PORTS]
php = php_procs[0]
proxy = subprocess.Popen([sys.executable, HERE + '/keepalive_proxy.py'],
    env=dict(os.environ, GGC_BACKENDS=','.join(str(p) for p in BACKEND_PORTS)),
    stdout=open('/tmp/ggc-fix/proxy.log', 'w'), stderr=subprocess.STDOUT, start_new_session=True)
time.sleep(1.5)
def xray_cfg(proto, cred):
    if proto == 'vless':
        out = {'protocol': 'vless', 'settings': {'vnext': [{'address': '127.0.0.1', 'port': PROXY_PORT,
               'users': [{'id': cred, 'encryption': 'none'}]}]},
               'streamSettings': {'network': 'xhttp', 'security': 'none',
               'xhttpSettings': {'path': '/engine.php', 'mode': 'packet-up', 'host': '127.0.0.1'}}}
    else:
        out = {'protocol': 'trojan', 'settings': {'servers': [{'address': '127.0.0.1', 'port': PROXY_PORT, 'password': cred}]},
               'streamSettings': {'network': 'xhttp', 'security': 'none',
               'xhttpSettings': {'path': '/engine.php', 'mode': 'packet-up', 'host': '127.0.0.1'}}}
    cfg = {'log': {'loglevel': 'warning'},
           'inbounds': [{'port': SOCKS_PORT, 'listen': '127.0.0.1', 'protocol': 'socks', 'settings': {'udp': False}}],
           'outbounds': [out]}
    json.dump(cfg, open('/tmp/ggc-fix/xray.json', 'w'))
    p = subprocess.Popen([XRAY, 'run', '-c', '/tmp/ggc-fix/xray.json'],
        stdout=open('/tmp/ggc-fix/xray.log', 'w'), stderr=subprocess.STDOUT, start_new_session=True)
    time.sleep(1.2); return p
CLEAN = {k: v for k, v in os.environ.items() if 'proxy' not in k.lower()}
results = []
def check(name, cond, extra=''):
    results.append((name, bool(cond))); print(('PASS' if cond else 'FAIL'), name, extra, flush=True)
def payload(n): return (bytes(range(256)) * (n // 256 + 1))[:n]
def curl_up(n, timeout=20):
    data = payload(n); fn = f'/tmp/ggc-fix/up-{n}.bin'
    open(fn, 'wb').write(data); t0 = time.time()
    r = subprocess.run(['curl', '-s', '--max-time', str(timeout), '--socks5-hostname', f'127.0.0.1:{SOCKS_PORT}',
                        '-X', 'POST', '--data-binary', '@' + fn, f'http://127.0.0.1:{TARGET_PORT}/up'],
                       capture_output=True, text=True, env=CLEAN)
    return r.stdout.strip() == f'UP {n} {hashlib.sha256(data).hexdigest()}', f'{time.time()-t0:.2f}s rc={r.returncode} out={r.stdout.strip()[:60]!r}'
def curl_down(n, timeout=20):
    t0 = time.time()
    r = subprocess.run(['curl', '-s', '--max-time', str(timeout), '--socks5-hostname', f'127.0.0.1:{SOCKS_PORT}',
                        f'http://127.0.0.1:{TARGET_PORT}/down?n={n}'], capture_output=True, env=CLEAN)
    want = (b'0123456789abcdef' * (n // 16 + 1))[:n]
    return r.stdout == want, f'{time.time()-t0:.2f}s got={len(r.stdout)}B rc={r.returncode}'
def stats(): return json.load(open(ROOT + '/data/store.json'))['engine_stats']
def wait_stats(pred, timeout=8):
    t0 = time.time()
    while time.time() - t0 < timeout:
        s = stats()
        if pred(s): return s
        time.sleep(0.25)
    return stats()
print(f'== {LABEL} ==')
for label, url in [('probe unauthenticated 404', f'http://127.0.0.1:{BACKEND_PORTS[0]}/engine.php?probe=1'),
                   ('engine root 404', f'http://127.0.0.1:{BACKEND_PORTS[0]}/engine.php')]:
    try:
        body = urllib.request.urlopen(url, timeout=5).read().decode()
        check(label, False, body[:80])
    except urllib.error.HTTPError as e:
        check(label, e.code == 404, f'HTTP {e.code}')
cj = http.cookiejar.CookieJar(); opener = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(cj))
login_page = opener.open(f'http://127.0.0.1:{BACKEND_PORTS[0]}/index.php', timeout=5).read().decode()
import re as _re
csrf = _re.search(r'name="csrf" value="([0-9a-f]+)"', login_page).group(1)
opener.open(f'http://127.0.0.1:{BACKEND_PORTS[0]}/index.php',
            data=urllib.parse.urlencode({'action': 'login', 'password': 'testpass123', 'csrf': csrf}).encode(), timeout=5)
try:
    probe = json.loads(opener.open(f'http://127.0.0.1:{BACKEND_PORTS[0]}/engine.php?probe=1', timeout=5).read())
    check('probe with admin session works', probe.get('enabled') is True and probe.get('transport') == 'xhttp-packet-up', str(probe)[:100])
except Exception as e:
    check('probe with admin session works', False, str(e))
x = xray_cfg('vless', UUID)
for n in [1024, 10240, 51200]:
    ok, e = curl_up(n); check(f'VLESS uplink {n}B', ok, e)
for n in [102400, 204800, 1048576]:
    for i in (1, 2):
        ok, e = curl_up(n); check(f'VLESS uplink {n}B run{i}', ok, e)
for n in [307200, 1048576]:
    ok, e = curl_down(n); check(f'VLESS downlink {n}B', ok, e)
os.killpg(x.pid, signal.SIGTERM); time.sleep(0.5)
x = xray_cfg('trojan', TOKEN)
for n in [102400, 1048576]:
    ok, e = curl_up(n); check(f'Trojan uplink {n}B', ok, e)
ok, e = curl_down(307200); check('Trojan downlink 307200B', ok, e)
os.killpg(x.pid, signal.SIGTERM); time.sleep(0.5)
write_store(); x = xray_cfg('vless', UUID)
ok, e = curl_up(1048576); check('usage-run VLESS uplink 1048576B', ok, e)
s = wait_stats(lambda s: s['bytes_up'] >= 1048576)
check('usage bytes_up = payload + small overhead', 0 <= s['bytes_up'] - 1048576 <= 4096,
      f"bytes_up={s['bytes_up']} overhead={s['bytes_up']-1048576} sessions={s['sessions']}")
check('usage bytes_down small for uplink run', 0 < s['bytes_down'] <= 4096, f"bytes_down={s['bytes_down']}")
before = stats()
ok, e = curl_down(307200); check('usage-run VLESS downlink 307200B', ok, e)
s = wait_stats(lambda s: s['bytes_down'] - before['bytes_down'] >= 307200)
check('usage bytes_down = payload + small overhead', 0 <= (s['bytes_down'] - before['bytes_down']) - 307200 <= 4096,
      f"delta_down={s['bytes_down']-before['bytes_down']} overhead={(s['bytes_down']-before['bytes_down'])-307200}")
store = json.load(open(ROOT + '/data/store.json'))
check('user used_gb recorded > 0', store['users'][0]['used_gb'] > 0, str(store['users'][0]['used_gb']))
os.killpg(x.pid, signal.SIGTERM); os.killpg(proxy.pid, signal.SIGTERM)
for p in php_procs: os.killpg(p.pid, signal.SIGTERM)
fails = [r for r in results if not r[1]]
print(f"\n{len(results)-len(fails)}/{len(results)} PASS  [{LABEL}]")
if fails: print('FAILURES:', [f[0] for f in fails])
sys.exit(1 if fails else 0)
