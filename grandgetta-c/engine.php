<?php
/*
 * Grandgetta C — PHP Engine (BETA)
 * موتور بازنویسی‌شده برای هاست اشتراکی cPanel، فقط با PHP.
 *
 * چرا XHTTP packet-up؟ روی هاست اشتراکی PHP زیر FPM/LSAPI/CGI اجرا
 * می‌شود: به سوکت خام کاربر دسترسی ندارد، نمی‌تواند پورت گوش بدهد و
 * باینری Xray/sing-box هم اجرا نمی‌شود. پس WebSocket خام، REALITY و
 * CONNECT آنجا ممکن نیست. چیزی که واقعاً از PHP رد می‌شود درخواست و
 * پاسخ HTTP است؛ XHTTP packet-up دقیقاً برای همین ساخته شده:
 *   GET  engine.php/{session}        دان‌لینک (پاسخ جریانی)
 *   POST engine.php/{session}/{seq}  آپ‌لینک (بسته‌های شماره‌دار)
 * داخل این جریان، پروتکل VLESS (و Trojan) خوانده می‌شود، کاربر و حجم
 * و انقضا بررسی می‌شود، به مقصد TCP وصل می‌شویم و بایت‌ها دوطرفه رد
 * می‌شوند. مصرف واقعی همین‌جا شمرده و در پنل ثبت می‌شود.
 *
 * Honest limits (also shown in the panel):
 * - TCP only. UDP (incl. raw DNS) is rejected; clients should use
 *   TCP DNS or DoH inside the tunnel.
 * - No REALITY, no raw WebSocket, no Kill Switch / DNS-leak control:
 *   PHP on shared hosting has no client socket and no system routing.
 * - Each concurrent session needs ~2 PHP workers: one holds the
 *   downlink GET for its whole life (the host may kill it at
 *   max_execution_time; the session then ends and the client must
 *   reconnect) and uplink POSTs need a SECOND free worker while the
 *   downlink is held. So the host PHP pool must be ~2x the live
 *   session count; a pool of 1 can never carry a session, and an
 *   exhausted pool stalls new packets.
 * - PATH_INFO must reach PHP (engine.php/{session}); some hosts strip
 *   it. The panel probe reports what this host actually gives us.
 * - Traffic really passes through this host and its IP is the exit.
 *   Many shared hosts forbid proxying in their terms and may suspend
 *   the account. Engine is OFF by default for exactly that reason.
 */
declare(strict_types=1);
ini_set('display_errors', '0');
ini_set('display_startup_errors', '0');

const GG_ENGINE_VERSION = '0.2.2-beta';
const GG_DATA_DIR = __DIR__ . '/data';
const GG_STORE = GG_DATA_DIR . '/store.json';
const GG_LOCK = GG_DATA_DIR . '/store.lock';
const GG_ENGINE_DIR = GG_DATA_DIR . '/engine';
const GG_MAX_PACKET = 4194304;      // 4 MB per uplink packet (authenticated)
const GG_MAX_SEQ = 200000;
const GG_MAX_FILES = 4000;          // anti disk-fill
/* Pre-auth abuse caps: until the downlink has parsed a valid user header
 * (meta gains a 'user'), an uplink packet is capped at 1 MiB (Xray's
 * default packet-up post size is ~1 MB, so real first packets fit) and
 * the packets queued for one session at 4 MiB total. Unauthenticated
 * session files also expire fast (60 s) instead of the 900 s sweep. */
const GG_PREAUTH_MAX_PACKET = 1048576;
const GG_PREAUTH_MAX_TOTAL = 4194304;
const GG_PREAUTH_TTL = 60;

/* ---------- store (read-mostly; same file as index.php) ---------- */
function gg_engine_store(): array {
    $raw = @file_get_contents(GG_STORE);
    $data = $raw ? json_decode($raw, true) : null;
    return is_array($data) ? $data : [];
}
function gg_engine_settings(array $store): array {
    $s = is_array($store['settings'] ?? null) ? $store['settings'] : [];
    return [
        'enabled' => !empty($s['engine_enabled'])
            && !empty($s['modules']['engine'] ?? true),
        'allow_private' => !empty($s['engine_allow_private']),
        'block_smtp' => ($s['engine_block_smtp'] ?? true) !== false,
        'max_seconds' => max(10, min(600, (int)($s['engine_max_seconds'] ?? 120))),
        'max_sessions' => max(1, min(500, (int)($s['engine_max_sessions'] ?? 50))),
        'max_per_user' => max(1, min(100, (int)($s['engine_max_per_user'] ?? 10))),
    ];
}
/* Keep in sync with gg_engine_uuid() in index.php. */
function gg_engine_uuid_hex(array $user): string {
    return substr(hash('sha256', 'ggc-engine:' . (string)($user['token'] ?? '')), 0, 32);
}
function gg_engine_user_state(array $u): string {
    if (empty($u['enabled'])) { return 'disabled'; }
    if ((int)($u['days'] ?? 0) > 0 && time() > (int)($u['created'] ?? 0) + (int)$u['days'] * 86400) { return 'expired'; }
    if ((float)($u['gb'] ?? 0) > 0 && (float)($u['used_gb'] ?? 0) >= (float)$u['gb']) { return 'volume'; }
    return 'active';
}
function gg_engine_find_user(array $store, callable $match): ?array {
    foreach (($store['users'] ?? []) as $u) {
        if (is_array($u) && $match($u)) { return $u; }
    }
    return null;
}
/* Persist usage + stats under the same lock index.php uses. */
function gg_engine_account(string $userId, int $up, int $down, bool $newSession): void {
    if (!is_dir(GG_DATA_DIR)) { return; }
    $lock = @fopen(GG_LOCK, 'c');
    if ($lock) { flock($lock, LOCK_EX); }
    try {
        $store = gg_engine_store();
        if (!$store) { return; }
        foreach (($store['users'] ?? []) as $i => $u) {
            if (($u['id'] ?? '') === $userId) {
                $store['users'][$i]['used_gb'] =
                    round((float)($u['used_gb'] ?? 0) + ($up + $down) / 1e9, 6);
                break;
            }
        }
        $stats = is_array($store['engine_stats'] ?? null) ? $store['engine_stats'] : [];
        $stats['sessions'] = (int)($stats['sessions'] ?? 0) + ($newSession ? 1 : 0);
        $stats['bytes_up'] = (int)($stats['bytes_up'] ?? 0) + $up;
        $stats['bytes_down'] = (int)($stats['bytes_down'] ?? 0) + $down;
        $stats['last_session'] = time();
        $store['engine_stats'] = $stats;
        $tmp = GG_STORE . '.tmp' . bin2hex(random_bytes(4));
        if (file_put_contents($tmp, json_encode($store, JSON_UNESCAPED_UNICODE | JSON_PRETTY_PRINT)) !== false) {
            @chmod($tmp, 0600);
            rename($tmp, GG_STORE);
        }
    } finally {
        if ($lock) { flock($lock, LOCK_UN); fclose($lock); }
    }
}

/* ---------- helpers ---------- */
/* XHTTP servers answer with an X-Padding header (random length); clients
 * expect it on session responses. Send it on uplink acks + downlink. */
function gg_engine_padding(): void {
    header('X-Padding: ' . str_repeat('X', random_int(100, 1000)));
}
function gg_engine_reply(int $code, string $body = ''): void {
    http_response_code($code);
    header('X-Content-Type-Options: nosniff');
    header('X-Frame-Options: DENY');
    header('Referrer-Policy: no-referrer');
    header('Content-Type: text/plain; charset=utf-8');
    header('Cache-Control: no-store');
    header('Content-Length: ' . strlen($body));
    echo $body;
    exit;
}
function gg_engine_segments(): array {
    $path = (string)($_SERVER['PATH_INFO'] ?? '');
    if ($path === '') {
        $uri = strtok((string)($_SERVER['REQUEST_URI'] ?? ''), '?');
        $pos = strpos($uri, 'engine.php');
        $path = $pos !== false ? substr($uri, $pos + strlen('engine.php')) : '';
        if ($path === '' && preg_match('#/engine(/.*)?$#', $uri, $m)) { $path = $m[1] ?? ''; }
    }
    return array_values(array_filter(explode('/', trim($path, '/')), 'strlen'));
}
function gg_engine_meta_user(string $metaFile): bool {
    $meta = json_decode((string)@file_get_contents($metaFile), true);
    return is_array($meta) && !empty($meta['user']);
}
function gg_engine_cleanup_old(): void {
    $now = time();
    foreach ((@glob(GG_ENGINE_DIR . '/*.meta') ?: []) as $m) {
        $age = $now - (int)@filemtime($m);
        // Authenticated sessions touch their meta while streaming; a
        // meta with no user yet is an unauthenticated hold: 60 s TTL.
        $ttl = gg_engine_meta_user($m) ? 900 : GG_PREAUTH_TTL;
        if ($age > $ttl) {
            $sid = basename($m, '.meta');
            foreach ((@glob(GG_ENGINE_DIR . '/' . $sid . '-*.pkt') ?: []) as $f) { @unlink($f); }
            @unlink($m);
        }
    }
    foreach ((@glob(GG_ENGINE_DIR . '/*.pkt') ?: []) as $f) {
        $age = $now - (int)@filemtime($f);
        if ($age > 900) { @unlink($f); continue; }
        // Orphan packet (seq 0 posted before any downlink): short TTL.
        if ($age > GG_PREAUTH_TTL
            && preg_match('/^([0-9a-f-]{36})-\d+\.pkt$/', basename($f), $mm)
            && !is_file(GG_ENGINE_DIR . '/' . $mm[1] . '.meta')) {
            @unlink($f);
        }
    }
}
/* Serialize session admission (count + meta write) so parallel GETs
 * cannot race past max_sessions. Held only for the admission check,
 * never while streaming. Best-effort on hosts with weak flock (NFS). */
function gg_engine_admission_lock() {
    $lock = @fopen(GG_ENGINE_DIR . '/.sessions.lock', 'c');
    if ($lock) { flock($lock, LOCK_EX); }
    return $lock;
}
function gg_engine_admission_unlock($lock): void {
    if ($lock) { flock($lock, LOCK_UN); fclose($lock); }
}
function gg_engine_ip_blocked(string $ip, bool $allowPrivate): bool {
    if ($allowPrivate) { return false; }
    if (filter_var($ip, FILTER_VALIDATE_IP, FILTER_FLAG_IPV4)) {
        $long = ip2long($ip);
        foreach ([['0.0.0.0', 8], ['10.0.0.0', 8], ['100.64.0.0', 10], ['127.0.0.0', 8],
                  ['169.254.0.0', 16], ['172.16.0.0', 12], ['192.0.0.0', 24],
                  ['192.0.2.0', 24], ['192.168.0.0', 16], ['198.18.0.0', 15],
                  ['198.51.100.0', 24], ['203.0.113.0', 24], ['224.0.0.0', 4],
                  ['240.0.0.0', 4]] as [$net, $bits]) {
            $mask = $bits === 0 ? 0 : (~0 << (32 - $bits));
            if (($long & $mask) === (ip2long($net) & $mask)) { return true; }
        }
        return false;
    }
    if (filter_var($ip, FILTER_VALIDATE_IP, FILTER_FLAG_IPV6)) {
        $bin = inet_pton(AF_INET6, $ip);
        if ($bin === false) { return true; }
        if ($bin === inet_pton(AF_INET6, '::1')) { return true; }          // loopback
        $b0 = ord($bin[0]); $b1 = ord($bin[1]);
        if (($b0 & 0xfe) === 0xfc) { return true; }                          // fc00::/7 unique-local
        if ($b0 === 0xfe && ($b1 & 0xc0) === 0x80) { return true; }         // fe80::/10 link-local
        if ($b0 === 0xff) { return true; }                                   // multicast
        if (substr($bin, 0, 12) === "\0\0\0\0\0\0\0\0\0\0\xff\xff") {       // v4-mapped
            return gg_engine_ip_blocked(inet_ntop(substr($bin, 12)), false);
        }
        return false;
    }
    return true;
}
function gg_engine_resolve(string $host, bool $allowPrivate): ?string {
    if (filter_var($host, FILTER_VALIDATE_IP)) {
        return gg_engine_ip_blocked($host, $allowPrivate) ? null : $host;
    }
    $ips = [];
    $a = @gethostbynamel($host);
    if (is_array($a)) { $ips = array_merge($ips, $a); }
    if (function_exists('dns_get_record')) {
        foreach ((@dns_get_record($host, DNS_AAAA) ?: []) as $r) {
            if (!empty($r['ipv6'])) { $ips[] = $r['ipv6']; }
        }
    }
    foreach ($ips as $ip) {
        if (!gg_engine_ip_blocked($ip, $allowPrivate)) { return $ip; }
    }
    return null;
}

/* ---------- probe / health (admin session only) ----------
 * The panel itself never calls this; it is a manual diagnostic for the
 * logged-in admin. Unauthenticated requests get the same plain 404 as a
 * bad session id, so the endpoint is not a public fingerprint. */
$method = strtoupper((string)($_SERVER['REQUEST_METHOD'] ?? 'GET'));
$segments = gg_engine_segments();
if (isset($_GET['probe'])) {
    if (empty($_COOKIE['ggc_session'])) { gg_engine_reply(404, 'not found'); }
    session_name('ggc_session'); // same session as index.php
    session_set_cookie_params([
        'httponly' => true,
        'samesite' => 'Lax',
        'secure' => (!empty($_SERVER['HTTPS']) && $_SERVER['HTTPS'] !== 'off'),
    ]);
    @session_start();
    $isAdmin = !empty($_SESSION['admin']);
    if (session_status() === PHP_SESSION_ACTIVE) { session_write_close(); }
    if (!$isAdmin) { gg_engine_reply(404, 'not found'); }
    $store = gg_engine_store();
    $cfg = gg_engine_settings($store);
    header('Content-Type: application/json');
    header('Cache-Control: no-store');
    header('X-Content-Type-Options: nosniff');
    header('X-Frame-Options: DENY');
    header('Referrer-Policy: no-referrer');
    echo json_encode([
        'engine' => 'grandgetta-c-php',
        'beta' => true,
        'enabled' => $cfg['enabled'],
        'transport' => 'xhttp-packet-up',
        'protocols' => ['vless', 'trojan'],
        'tcp_only' => true,
        'path_info' => isset($_SERVER['PATH_INFO']),
        'stream_socket_client' => function_exists('stream_socket_client'),
        'stream_select' => function_exists('stream_select'),
        'set_time_limit' => !in_array('set_time_limit',
            array_map('trim', explode(',', (string)ini_get('disable_functions'))), true),
        'max_execution_time' => (int)ini_get('max_execution_time'),
        'data_writable' => is_writable(GG_DATA_DIR),
        'sapi' => php_sapi_name(),
    ]);
    exit;
}
if (!$segments) {
    gg_engine_reply(404, 'not found');
}
$sid = strtolower((string)$segments[0]);
if (!preg_match('/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/', $sid)) {
    gg_engine_reply(404, 'not found');
}
if (!is_dir(GG_ENGINE_DIR)) { @mkdir(GG_ENGINE_DIR, 0755, true); }
$store = gg_engine_store();
$cfg = gg_engine_settings($store);
if (!$cfg['enabled']) { gg_engine_reply(503, 'engine disabled'); }

/* ---------- uplink: POST engine.php/{sid}/{seq} ---------- */
if ($method === 'POST') {
    if (!isset($segments[1]) || !ctype_digit((string)$segments[1])) {
        gg_engine_reply(400, 'bad packet');
    }
    $seq = (int)$segments[1];
    if ($seq > GG_MAX_SEQ) { gg_engine_reply(400, 'bad seq'); }
    $metaFile = GG_ENGINE_DIR . '/' . $sid . '.meta';
    $hasMeta = is_file($metaFile);
    // Only seq 0 may precede the downlink GET; anything later needs a
    // live session meta, so unauthenticated POSTs cannot queue packets
    // for invented session ids.
    if ($seq > 0 && !$hasMeta) { gg_engine_reply(409, 'no session'); }
    $authed = $hasMeta && gg_engine_meta_user($metaFile);
    if ($hasMeta && !$authed
        && time() - (int)@filemtime($metaFile) > GG_PREAUTH_TTL) {
        gg_engine_reply(409, 'no session');
    }
    $files = @glob(GG_ENGINE_DIR . '/*') ?: [];
    if (count($files) > GG_MAX_FILES) {
        gg_engine_cleanup_old();
        if (count(@glob(GG_ENGINE_DIR . '/*') ?: []) > GG_MAX_FILES) {
            gg_engine_reply(503, 'engine busy');
        }
    }
    $packetCap = $authed ? GG_MAX_PACKET : GG_PREAUTH_MAX_PACKET;
    $declared = (int)($_SERVER['CONTENT_LENGTH'] ?? 0);
    if ($declared > $packetCap) { gg_engine_reply(413, 'packet too large'); }
    $body = file_get_contents('php://input');
    if ($body === false || strlen($body) > $packetCap) {
        gg_engine_reply(413, 'packet too large');
    }
    if (!$authed) {
        $queued = 0;
        foreach ((@glob(GG_ENGINE_DIR . '/' . $sid . '-*.pkt') ?: []) as $f) {
            $queued += (int)@filesize($f);
        }
        if ($queued + strlen($body) > GG_PREAUTH_MAX_TOTAL) {
            gg_engine_reply(413, 'packet too large');
        }
    }
    $target = GG_ENGINE_DIR . '/' . $sid . '-' . $seq . '.pkt';
    if (!is_file($target)) {
        $tmp = $target . '.tmp' . bin2hex(random_bytes(4));
        file_put_contents($tmp, $body);
        @chmod($tmp, 0600);
        if (!@rename($tmp, $target)) { @unlink($tmp); }
    }
    gg_engine_padding();
    gg_engine_reply(200, '');
}
if ($method !== 'GET') { gg_engine_reply(405, 'method not allowed'); }

/* ---------- downlink: GET engine.php/{sid} (session holder) ---------- */
$metaFile = GG_ENGINE_DIR . '/' . $sid . '.meta';
gg_engine_cleanup_old();
$admission = gg_engine_admission_lock();
$active = 0;
foreach ((@glob(GG_ENGINE_DIR . '/*.meta') ?: []) as $m) {
    if ($m === $metaFile) { continue; }
    if (@filemtime($m) > time() - $cfg['max_seconds'] - 60) { $active++; }
}
if ($active >= $cfg['max_sessions']) {
    gg_engine_admission_unlock($admission);
    gg_engine_reply(503, 'engine full');
}
file_put_contents($metaFile, json_encode(['t' => time(), 'pid' => getmypid()]));
@chmod($metaFile, 0600);
gg_engine_admission_unlock($admission);

$started = time();
$deadline = $started + $cfg['max_seconds'];
$nextSeq = 0;
$buffer = '';
$user = null;
$targetSock = null;
$upBytes = 0;
$downBytes = 0;
$accountedUp = 0;
$accountedDown = 0;
$lastAccount = time();
$lastActivity = time();
$headerSent = false;

$cleanup = function () use ($sid, $metaFile) {
    foreach ((@glob(GG_ENGINE_DIR . '/' . $sid . '-*.pkt') ?: []) as $f) { @unlink($f); }
    @unlink($metaFile);
};
/* Read next uplink packet in order; null on timeout. */
$readPacket = function (float $waitSec) use (&$nextSeq, $sid) {
    $until = microtime(true) + $waitSec;
    while (true) {
        $f = GG_ENGINE_DIR . '/' . $sid . '-' . $nextSeq . '.pkt';
        if (is_file($f)) {
            $data = @file_get_contents($f);
            @unlink($f);
            $nextSeq++;
            return $data === false ? '' : $data;
        }
        if (microtime(true) >= $until) { return null; }
        usleep(10000);
    }
};

try {
    /* Send the downlink response headers immediately, before reading any
     * uplink. XHTTP packet-up clients (Xray splithttp) may hold their
     * first uplink POST until the download GET response starts; waiting
     * for the uplink header first deadlocks the session until the header
     * timeout — small requests sometimes won the race, large uploads
     * (whose first POST is not sent eagerly) reliably hung in 0.2.0.
     * Errors after this point can no longer set an HTTP status, so they
     * just close the stream (empty downlink = failed connection). */
    @set_time_limit($cfg['max_seconds'] + 30);
    while (ob_get_level() > 0) { ob_end_flush(); }
    header('Content-Type: application/octet-stream');
    header('Cache-Control: no-store');
    header('X-Accel-Buffering: no');
    gg_engine_padding();
    flush();
    $headerSent = true;

    /* --- parse VLESS / Trojan header from the uplink stream --- */
    $proto = null; $host = ''; $port = 0; $payload = '';
    while (true) {
        if ($proto === null && $buffer !== '') {
            if ($buffer[0] === "\x00") { $proto = 'vless'; }
            elseif (strlen($buffer) >= 58) {
                if (preg_match('/^[0-9a-f]{56}\r\n/', $buffer)) { $proto = 'trojan'; }
                else { throw new RuntimeException('bad protocol'); }
            }
        }
        if ($proto === 'vless' && strlen($buffer) >= 18) {
            $addonLen = ord($buffer[17]);
            $need = 18 + $addonLen + 1 + 2 + 1;
            if (strlen($buffer) >= $need) {
                $cmd = ord($buffer[18 + $addonLen]);
                if ($cmd !== 1) { throw new RuntimeException('tcp only'); }
                $port = unpack('n', substr($buffer, 19 + $addonLen, 2))[1];
                $atype = ord($buffer[21 + $addonLen]);
                $off = 22 + $addonLen;
                if ($atype === 1) {
                    if (strlen($buffer) < $off + 4) { goto more; }
                    $host = inet_ntop(substr($buffer, $off, 4)); $off += 4;
                } elseif ($atype === 2) {
                    if (strlen($buffer) < $off + 1) { goto more; }
                    $len = ord($buffer[$off]);
                    if (strlen($buffer) < $off + 1 + $len) { goto more; }
                    $host = substr($buffer, $off + 1, $len); $off += 1 + $len;
                } elseif ($atype === 3) {
                    if (strlen($buffer) < $off + 16) { goto more; }
                    $host = inet_ntop(substr($buffer, $off, 16)); $off += 16;
                } else { throw new RuntimeException('bad address'); }
                $uuidHex = bin2hex(substr($buffer, 1, 16));
                $user = gg_engine_find_user($store, function ($u) use ($uuidHex) {
                    return hash_equals(gg_engine_uuid_hex($u), $uuidHex);
                });
                $payload = substr($buffer, $off);
                break;
            }
        }
        if ($proto === 'trojan' && strlen($buffer) >= 60) {
            $off = 58;
            $cmd = ord($buffer[$off]);
            if ($cmd !== 1) { throw new RuntimeException('tcp only'); }
            $atype = ord($buffer[$off + 1]);
            $off += 2;
            if ($atype === 1) {
                if (strlen($buffer) < $off + 4 + 2 + 2) { goto more; }
                $host = inet_ntop(substr($buffer, $off, 4)); $off += 4;
            } elseif ($atype === 3) {
                if (strlen($buffer) < $off + 1) { goto more; }
                $len = ord($buffer[$off]);
                if (strlen($buffer) < $off + 1 + $len + 2 + 2) { goto more; }
                $host = substr($buffer, $off + 1, $len); $off += 1 + $len;
            } elseif ($atype === 4) {
                if (strlen($buffer) < $off + 16 + 2 + 2) { goto more; }
                $host = inet_ntop(substr($buffer, $off, 16)); $off += 16;
            } else { throw new RuntimeException('bad address'); }
            $port = unpack('n', substr($buffer, $off, 2))[1];
            $off += 2;
            if (substr($buffer, $off, 2) !== "\r\n") { throw new RuntimeException('bad trojan'); }
            $off += 2;
            $passHash = substr($buffer, 0, 56);
            $user = gg_engine_find_user($store, function ($u) use ($passHash) {
                return hash_equals(hash('sha224', (string)($u['token'] ?? '')), $passHash);
            });
            $payload = substr($buffer, $off);
            break;
        }
        more:
        if (time() - $started > 20) { throw new RuntimeException('header timeout'); }
        $pkt = $readPacket(5.0);
        if ($pkt === null) { continue; }
        $upBytes += strlen($pkt);
        $buffer .= $pkt;
        /* The first packet carries header + payload together and may be
         * up to GG_MAX_PACKET; the header itself is < ~600 bytes and is
         * parsed at the top of the next iteration. Capping the buffer at
         * 64 KB here (0.2.0) rejected every session whose first packet
         * exceeded 64 KB — i.e. any large upload. The packet cap already
         * bounds memory: an incomplete header is < ~600 bytes, so the
         * buffer can never legitimately exceed one max packet + that. */
        if (strlen($buffer) > GG_MAX_PACKET + 65536) {
            throw new RuntimeException('header too large');
        }
    }

    if (!$user || gg_engine_user_state($user) !== 'active') {
        throw new RuntimeException('user not active');
    }
    if ($port < 1 || $port > 65535 || $host === '') {
        throw new RuntimeException('bad target');
    }
    if ($cfg['block_smtp'] && $port === 25) { throw new RuntimeException('smtp blocked'); }
    $ip = gg_engine_resolve($host, $cfg['allow_private']);
    if ($ip === null) { throw new RuntimeException('target blocked or unresolvable'); }

    $admission = gg_engine_admission_lock();
    $perUser = 0;
    foreach ((@glob(GG_ENGINE_DIR . '/*.meta') ?: []) as $m) {
        if ($m === $metaFile) { continue; }
        $meta = json_decode((string)@file_get_contents($m), true);
        if (($meta['user'] ?? '') === $user['id']
            && @filemtime($m) > time() - $cfg['max_seconds'] - 60) { $perUser++; }
    }
    if ($perUser >= $cfg['max_per_user']) {
        gg_engine_admission_unlock($admission);
        throw new RuntimeException('too many sessions');
    }
    file_put_contents($metaFile, json_encode(
        ['t' => $started, 'pid' => getmypid(), 'user' => $user['id']]));
    gg_engine_admission_unlock($admission);

    $remote = (filter_var($ip, FILTER_VALIDATE_IP, FILTER_FLAG_IPV6) ? "tcp://[$ip]" : "tcp://$ip")
        . ':' . $port;
    $errno = 0; $errstr = '';
    $targetSock = @stream_socket_client($remote, $errno, $errstr, 10);
    if (!$targetSock) { throw new RuntimeException('connect failed'); }
    stream_set_blocking($targetSock, false);

    /* --- stream the downlink (headers already sent above) --- */
    if ($proto === 'vless') { echo "\x00\x00"; $downBytes += 2; }
    flush();
    gg_engine_account((string)$user['id'], 0, 0, true);

    $toTarget = $payload;
    $quotaBytes = (float)($user['gb'] ?? 0) > 0
        ? (int)(((float)$user['gb'] - (float)($user['used_gb'] ?? 0)) * 1e9) : PHP_INT_MAX;

    while (time() < $deadline) {
        if (connection_aborted()) { break; }
        if (time() - $lastActivity > 30) { break; }
        if ($upBytes + $downBytes >= $quotaBytes) { break; }

        $read = [$targetSock];
        $write = $toTarget !== '' ? [$targetSock] : null;
        $except = null;
        $ready = @stream_select($read, $write, $except, 0, 30000);
        if ($ready === false) { break; }
        if ($write) {
            $n = @fwrite($targetSock, $toTarget);
            if ($n === false) { break; }
            if ($n > 0) { $toTarget = substr($toTarget, $n); $lastActivity = time(); }
        }
        if ($read) {
            $data = @fread($targetSock, 65536);
            if ($data === false || ($data === '' && feof($targetSock))) { break; }
            if ($data !== '') {
                echo $data;
                flush();
                $downBytes += strlen($data);
                $lastActivity = time();
            }
        }
        /* Drain uplink packets that arrived, but stop at ~1 MB buffered
         * for a slow target (backpressure): packets stay on disk until
         * the target catches up instead of killing the session. */
        while (strlen($toTarget) < 1048576) {
            $f = GG_ENGINE_DIR . '/' . $sid . '-' . $nextSeq . '.pkt';
            if (!is_file($f)) { break; }
            $pkt = @file_get_contents($f);
            @unlink($f);
            $nextSeq++;
            if ($pkt !== false && $pkt !== '') {
                $toTarget .= $pkt;
                $upBytes += strlen($pkt);
                $lastActivity = time();
            }
        }
        @touch($metaFile);
        if (time() - $lastAccount >= 20) {
            gg_engine_account((string)$user['id'],
                $upBytes - $accountedUp, $downBytes - $accountedDown, false);
            $accountedUp = $upBytes;
            $accountedDown = $downBytes;
            $lastAccount = time();
        }
    }
} catch (Throwable $ex) {
    if (!$headerSent) {
        $cleanup();
        gg_engine_reply(400, 'engine: ' . $ex->getMessage());
    }
} finally {
    if (is_resource($targetSock)) { fclose($targetSock); }
    if ($user && ($upBytes > $accountedUp || $downBytes > $accountedDown)) {
        gg_engine_account((string)$user['id'],
            $upBytes - $accountedUp, $downBytes - $accountedDown, false);
    }
    $cleanup();
}
