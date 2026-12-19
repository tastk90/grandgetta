<?php
/*
 * Grandgetta C — BETA
 * نسخهٔ سبک Grandgetta برای هاست اشتراکی cPanel (فقط PHP)
 * Beyond the ordinary. A different kind of infrastructure.
 *
 * موتور PHP (بتا، پیش‌فرض خاموش): VLESS/Trojan روی XHTTP packet-up در
 * engine.php بازنویسی شده تا با درخواست/پاسخ HTTP از PHP هاست اشتراکی
 * رد شود؛ فقط TCP، بدون REALITY/WebSocket خام/UDP/Kill Switch. هر
 * نشست هم‌زمان حدود ۲ worker PHP می‌خواهد (یکی دان‌لینک، یکی آپ‌لینک)
 * و هاست ممکن است درخواست بلند را بکشد.
 * Honest limit: the PHP engine is XHTTP packet-up only (TCP, no UDP,
 * no REALITY/raw WebSocket/Kill Switch), ~2 PHP workers per concurrent
 * session (downlink + uplink), and the host may kill long requests
 * or forbid proxying entirely.
 */
declare(strict_types=1);
ini_set('display_errors', '0');
ini_set('display_startup_errors', '0');

const GG_VERSION = '0.2.2-beta';
const GG_DATA_DIR = __DIR__ . '/data';
const GG_STORE = GG_DATA_DIR . '/store.json';
const GG_LOCK = GG_DATA_DIR . '/store.lock';

ini_set('session.use_strict_mode', '1');
ini_set('session.use_only_cookies', '1');
session_name('ggc_session');
session_set_cookie_params([
    'httponly' => true,
    'samesite' => 'Lax',
    'secure' => (!empty($_SERVER['HTTPS']) && $_SERVER['HTTPS'] !== 'off')
        || (($_SERVER['HTTP_X_FORWARDED_PROTO'] ?? '') === 'https'),
    'path' => rtrim(dirname($_SERVER['SCRIPT_NAME'] ?? '/'), '/') . '/',
]);
session_start();

/* ---------- store ---------- */
function gg_defaults(): array {
    return [
        'admin' => ['hash' => ''],
        'settings' => [
            'title' => 'Grandgetta C',
            'lang' => 'fa',
            'theme' => 'light',
            'goal' => '',
            'support_url' => '',
            'engine_enabled' => false,
            'engine_allow_private' => false,
            'engine_block_smtp' => true,
            'engine_max_seconds' => 120,
            'engine_max_sessions' => 50,
            'engine_max_per_user' => 10,
            'modules' => [
                'users' => true, 'routes' => true, 'engine' => true, 'exits' => true,
                'vpngate' => true, 'proxy' => true, 'sponsor' => true,
                'rescue' => true, 'agent' => true, 'charts' => true,
            ],
        ],
        'users' => [],      // id,name,token,gb,used_gb,days,created,enabled,configs,route_id,note
        'routes' => [],     // id,name,configs,note
        'exits' => [],      // id,name,type,address,port,enabled,last_check,last_ok
        'sponsors' => [],   // id,name,text,url,image,config,enabled
        'proxy' => ['type' => 'socks5', 'host' => '', 'port' => 1080, 'user' => '', 'pass' => '', 'last' => null],
        'rescue' => ['enabled' => false, 'invite_hash' => '', 'invite_expires' => 0, 'last_ping' => 0, 'peer' => ''],
        'agent' => ['tokens' => [], 'log' => []], // tokens: id,name,hash,scope,created,last_used
        'counters' => ['sub_views' => 0, 'sponsor_views' => 0, 'sponsor_clicks' => 0, 'reports' => 0, 'minute' => '', 'minute_count' => 0],
        'engine_stats' => ['sessions' => 0, 'bytes_up' => 0, 'bytes_down' => 0, 'last_session' => 0],
        'activity' => [],
        'login_fails' => [],
    ];
}
function gg_protect_data_dir(): void {
    // Zip-extract insurance: if the deny-all files were dropped, rewrite
    // them. (Apache/LiteSpeed honour .htaccess; nginx needs a manual
    // `location ^~ /data/ { deny all; }` — documented in the README.)
    if (!is_dir(GG_DATA_DIR)) { @mkdir(GG_DATA_DIR, 0755, true); }
    if (!is_file(GG_DATA_DIR . '/.htaccess')) {
        @file_put_contents(GG_DATA_DIR . '/.htaccess',
            "Require all denied\n<IfModule mod_access_compat.c>\nDeny from all\n</IfModule>\nOptions -Indexes\n");
    }
    if (!is_file(GG_DATA_DIR . '/index.html')) {
        @file_put_contents(GG_DATA_DIR . '/index.html', "not found\n");
    }
}
function gg_load(): array {
    gg_protect_data_dir();
    if (!is_file(GG_STORE)) { return gg_defaults(); }
    $raw = @file_get_contents(GG_STORE);
    $data = $raw ? json_decode($raw, true) : null;
    if (!is_array($data)) {
        // A store that exists but does not decode must NOT reopen the
        // installer (that would hand the panel to the first visitor).
        http_response_code(500);
        header('Content-Type: text/plain; charset=utf-8');
        echo 'store.json is corrupt; restore a backup or remove it manually to reinstall.';
        exit;
    }
    return array_replace_recursive(gg_defaults(), $data);
}
function gg_save(array $store): bool {
    gg_protect_data_dir();
    $lock = @fopen(GG_LOCK, 'c');
    if ($lock) { flock($lock, LOCK_EX); }
    $tmp = GG_STORE . '.tmp' . bin2hex(random_bytes(4));
    $ok = file_put_contents($tmp, json_encode($store, JSON_UNESCAPED_UNICODE | JSON_PRETTY_PRINT)) !== false;
    if ($ok) { @chmod($tmp, 0600); $ok = rename($tmp, GG_STORE); }
    if ($lock) { flock($lock, LOCK_UN); fclose($lock); }
    return $ok;
}
$STORE = gg_load();
function gg_persist(): void { global $STORE; gg_save($STORE); }
function gg_log(string $what): void {
    global $STORE;
    array_unshift($STORE['activity'], ['t' => time(), 'what' => $what]);
    $STORE['activity'] = array_slice($STORE['activity'], 0, 200);
}

/* ---------- helpers ---------- */
function e($v): string { return htmlspecialchars((string)$v, ENT_QUOTES | ENT_SUBSTITUTE, 'UTF-8'); }
function gg_is_https(): bool {
    return !empty($_SERVER['HTTPS']) && $_SERVER['HTTPS'] !== 'off';
}
function gg_security_headers(): void {
    // No inline scripts anywhere; the only inline style is numeric chart
    // bar widths, hence style-src-attr. Fonts/CSS/JS are local files.
    header("Content-Security-Policy: default-src 'none'; script-src 'self'; style-src 'self'; "
        . "style-src-attr 'unsafe-inline'; img-src 'self' https:; font-src 'self'; "
        . "connect-src 'none'; form-action 'self'; base-uri 'none'; "
        . "frame-ancestors 'none'; object-src 'none'");
    header('X-Content-Type-Options: nosniff');
    header('X-Frame-Options: DENY');
    header('Referrer-Policy: no-referrer');
    header('Permissions-Policy: camera=(), microphone=(), geolocation=(), payment=(), usb=(), clipboard-write=(self)');
    header('Cache-Control: no-store');
    if (gg_is_https()) {
        // Direct HTTPS only; includeSubDomains is the host owner's call.
        header('Strict-Transport-Security: max-age=31536000');
    }
}
function gg_https_url($u): string {
    $u = trim((string)$u);
    return preg_match('#^https://[^\s"\'<>\\\\]+$#', $u) && filter_var($u, FILTER_VALIDATE_URL) ? $u : '';
}
function gg_host(): string {
    $host = (string)($_SERVER['HTTP_HOST'] ?? 'localhost');
    return preg_match('/^(\[[0-9a-fA-F:]+\]|[A-Za-z0-9.\-]+)(:\d{1,5})?$/', $host) ? $host : 'localhost';
}
/* Atomic login gate: the attempt is recorded under lock BEFORE
 * password_verify, so parallel guesses cannot race past the limit
 * (the old check-then-append on the shared store recorded 3 of 24
 * parallel failures). Returns true when this attempt may proceed. */
function gg_login_gate(string $ip): bool {
    gg_protect_data_dir();
    $f = GG_DATA_DIR . '/login_gate.json';
    $h = @fopen($f . '.lock', 'c');
    if ($h) { flock($h, LOCK_EX); }
    $d = json_decode((string)@file_get_contents($f), true);
    $d = is_array($d) ? array_values(array_filter($d,
        fn($x) => is_array($x) && time() - (int)($x['t'] ?? 0) < 900)) : [];
    $mine = count(array_filter($d, fn($x) => ($x['ip'] ?? '') === $ip));
    if ($mine < 8) {
        $d[] = ['ip' => $ip, 't' => time()];
        @file_put_contents($f, json_encode(array_slice($d, -1000)));
        @chmod($f, 0600);
    }
    if ($h) { flock($h, LOCK_UN); fclose($h); }
    return $mine < 8;
}
function gg_login_gate_clear(string $ip): void {
    $f = GG_DATA_DIR . '/login_gate.json';
    $h = @fopen($f . '.lock', 'c');
    if ($h) { flock($h, LOCK_EX); }
    $d = json_decode((string)@file_get_contents($f), true);
    if (is_array($d)) {
        $d = array_values(array_filter($d, fn($x) => ($x['ip'] ?? '') !== $ip));
        @file_put_contents($f, json_encode($d));
    }
    if ($h) { flock($h, LOCK_UN); fclose($h); }
}
function gg_id(): string { return bin2hex(random_bytes(6)); }
function gg_token(): string { return bin2hex(random_bytes(16)); }
function gg_csrf(): string {
    if (empty($_SESSION['csrf'])) { $_SESSION['csrf'] = bin2hex(random_bytes(16)); }
    return $_SESSION['csrf'];
}
function gg_csrf_ok(): bool {
    return isset($_POST['csrf']) && hash_equals(gg_csrf(), (string)$_POST['csrf']);
}
function gg_is_admin(): bool {
    if (empty($_SESSION['admin'])) { return false; }
    if (time() - (int)($_SESSION['seen'] ?? 0) > 7200) {
        $_SESSION = [];
        return false;
    }
    $_SESSION['seen'] = time();
    return true;
}
function gg_base_url(): string {
    $https = (!empty($_SERVER['HTTPS']) && $_SERVER['HTTPS'] !== 'off')
        || (($_SERVER['HTTP_X_FORWARDED_PROTO'] ?? '') === 'https');
    $host = gg_host();
    $path = strtok($_SERVER['REQUEST_URI'] ?? '/', '?');
    return ($https ? 'https' : 'http') . '://' . $host . $path;
}
function gg_sub_url(array $user): string { return gg_base_url() . '?sub=' . $user['token']; }
function gg_flash(string $msg, string $kind = 'ok'): void { $_SESSION['flash'] = ['msg' => $msg, 'kind' => $kind]; }
function gg_redirect(string $page): void {
    header('Location: ?page=' . urlencode($page));
    exit;
}
function gg_find(array $list, string $id): ?int {
    foreach ($list as $i => $row) { if (($row['id'] ?? '') === $id) { return $i; } }
    return null;
}
function gg_user_by_token(string $token): ?array {
    global $STORE;
    foreach ($STORE['users'] as $u) {
        if (hash_equals((string)$u['token'], $token)) { return $u; }
    }
    return null;
}
function gg_user_state(array $u): string {
    if (empty($u['enabled'])) { return 'disabled'; }
    if ((int)$u['days'] > 0 && time() > (int)$u['created'] + (int)$u['days'] * 86400) { return 'expired'; }
    if ((float)$u['gb'] > 0 && (float)$u['used_gb'] >= (float)$u['gb']) { return 'volume'; }
    return 'active';
}
function gg_config_lines(string $text): array {
    $out = [];
    foreach (preg_split('/\r\n|\r|\n/', $text) as $line) {
        $line = trim($line);
        if ($line !== '') { $out[] = $line; }
    }
    return $out;
}
function gg_valid_config(string $line): bool {
    return (bool)preg_match('#^(vless|vmess|trojan|ss|ssr|hysteria2|hy2|tuic|wireguard|socks|http)://#i', $line);
}
function gg_user_configs(array $u): array {
    global $STORE;
    $lines = [];
    if (gg_engine_on() && gg_user_state($u) === 'active') { $lines[] = gg_engine_config($u); }
    if (!empty($u['route_id'])) {
        $i = gg_find($STORE['routes'], (string)$u['route_id']);
        if ($i !== null) { $lines = array_merge($lines, gg_config_lines((string)$STORE['routes'][$i]['configs'])); }
    }
    $lines = array_merge($lines, gg_config_lines((string)$u['configs']));
    return array_values(array_filter($lines, 'gg_valid_config'));
}
/* ---------- PHP engine (engine.php, XHTTP packet-up, BETA) ---------- */
/* Keep derivation in sync with gg_engine_uuid_hex() in engine.php. */
function gg_engine_uuid(array $u): string {
    $h = substr(hash('sha256', 'ggc-engine:' . (string)$u['token']), 0, 32);
    return substr($h, 0, 8) . '-' . substr($h, 8, 4) . '-' . substr($h, 12, 4)
        . '-' . substr($h, 16, 4) . '-' . substr($h, 20, 12);
}
function gg_engine_on(): bool {
    global $STORE;
    return !empty($STORE['settings']['engine_enabled']) && gg_module_on('engine');
}
function gg_engine_host_port(): array {
    $https = (!empty($_SERVER['HTTPS']) && $_SERVER['HTTPS'] !== 'off')
        || (($_SERVER['HTTP_X_FORWARDED_PROTO'] ?? '') === 'https');
    $hostHeader = (string)($_SERVER['HTTP_HOST'] ?? 'localhost');
    $host = $hostHeader; $port = $https ? 443 : 80;
    if (preg_match('/^(.+):(\d+)$/', $hostHeader, $m)) { $host = $m[1]; $port = (int)$m[2]; }
    $dir = rtrim(str_replace('\\', '/', dirname(strtok($_SERVER['REQUEST_URI'] ?? '/', '?'))), '/');
    return [$https, $host, $port, $dir . '/engine.php'];
}
function gg_engine_config(array $u): string {
    [$https, $host, $port, $path] = gg_engine_host_port();
    $q = 'type=xhttp&security=' . ($https ? 'tls' : 'none') . '&encryption=none&mode=packet-up'
        . '&host=' . urlencode($host) . ($https ? '&sni=' . urlencode($host) : '')
        . '&path=' . urlencode($path);
    return 'vless://' . gg_engine_uuid($u) . '@' . $host . ':' . $port . '?' . $q
        . '#' . urlencode($u['name'] . ' | Grandgetta C Engine BETA');
}
function gg_sponsor_now(): ?array {
    global $STORE;
    if (empty($STORE['settings']['modules']['sponsor'])) { return null; }
    $active = array_values(array_filter($STORE['sponsors'], function ($s) { return !empty($s['enabled']); }));
    if (!$active) { return null; }
    // چرخش ساعتی قطعی / deterministic hourly rotation
    return $active[intdiv(time(), 3600) % count($active)];
}
function gg_counter(string $key): void {
    global $STORE;
    $minute = date('Y-m-d H:i');
    if (($STORE['counters']['minute'] ?? '') !== $minute) {
        $STORE['counters']['minute'] = $minute;
        $STORE['counters']['minute_count'] = 0;
    }
    if ((int)$STORE['counters']['minute_count'] >= 120) { return; } // ضد شمارش جعلی
    $STORE['counters']['minute_count']++;
    $STORE['counters'][$key] = (int)($STORE['counters'][$key] ?? 0) + 1;
    gg_persist();
}
function gg_fmt_date(int $ts): string { return $ts > 0 ? date('Y-m-d', $ts) : '—'; }
function gg_days_left(array $u): ?int {
    if ((int)$u['days'] <= 0) { return null; }
    return (int)ceil(((int)$u['created'] + (int)$u['days'] * 86400 - time()) / 86400);
}

/* ---------- i18n fa/en/ru ---------- */
function gg_lang(): string {
    global $STORE;
    $l = $_GET['lang'] ?? ($STORE['settings']['lang'] ?? 'fa');
    return in_array($l, ['fa', 'en', 'ru'], true) ? $l : 'fa';
}
function t(string $key): string {
    static $dict = [
        'beta' => ['fa' => 'بتا', 'en' => 'BETA', 'ru' => 'БЕТА'],
        'dashboard' => ['fa' => 'داشبورد', 'en' => 'Dashboard', 'ru' => 'Панель'],
        'users' => ['fa' => 'کاربران', 'en' => 'Users', 'ru' => 'Пользователи'],
        'routes' => ['fa' => 'مسیرها', 'en' => 'Routes', 'ru' => 'Маршруты'],
        'engine' => ['fa' => 'موتور PHP (بتا)', 'en' => 'PHP engine (beta)', 'ru' => 'PHP-движок (бета)'],
        'exits' => ['fa' => 'خروجی‌ها (GrandBridge)', 'en' => 'Exits (GrandBridge)', 'ru' => 'Выходы (GrandBridge)'],
        'vpngate' => ['fa' => 'آی‌پی خانگی رایگان (VPNGate)', 'en' => 'Free home IP (VPNGate)', 'ru' => 'Домашний IP (VPNGate)'],
        'proxy' => ['fa' => 'پروکسی خروجی', 'en' => 'Exit proxy', 'ru' => 'Выходной прокси'],
        'sponsor' => ['fa' => 'اسپانسر و درآمد', 'en' => 'Sponsor & revenue', 'ru' => 'Спонсор и доход'],
        'rescue' => ['fa' => 'نجات (GrandRescue)', 'en' => 'Rescue (GrandRescue)', 'ru' => 'Спасение (GrandRescue)'],
        'agent' => ['fa' => 'دستیار هوشمند (API)', 'en' => 'AI agent (API)', 'ru' => 'ИИ-агент (API)'],
        'charts' => ['fa' => 'نمودارها', 'en' => 'Charts', 'ru' => 'Графики'],
        'settings' => ['fa' => 'تنظیمات', 'en' => 'Settings', 'ru' => 'Настройки'],
        'backup' => ['fa' => 'پشتیبان و بازیابی', 'en' => 'Backup & restore', 'ru' => 'Резервная копия'],
        'health' => ['fa' => 'سلامت هاست', 'en' => 'Host health', 'ru' => 'Состояние хостинга'],
        'help' => ['fa' => 'راهنما', 'en' => 'Help', 'ru' => 'Справка'],
        'logout' => ['fa' => 'خروج', 'en' => 'Log out', 'ru' => 'Выйти'],
        'login' => ['fa' => 'ورود مدیر', 'en' => 'Admin login', 'ru' => 'Вход администратора'],
        'password' => ['fa' => 'رمز عبور', 'en' => 'Password', 'ru' => 'Пароль'],
        'save' => ['fa' => 'ذخیره', 'en' => 'Save', 'ru' => 'Сохранить'],
        'add' => ['fa' => 'افزودن', 'en' => 'Add', 'ru' => 'Добавить'],
        'delete' => ['fa' => 'حذف', 'en' => 'Delete', 'ru' => 'Удалить'],
        'edit' => ['fa' => 'ویرایش', 'en' => 'Edit', 'ru' => 'Изменить'],
        'name' => ['fa' => 'نام', 'en' => 'Name', 'ru' => 'Имя'],
        'active' => ['fa' => 'فعال', 'en' => 'Active', 'ru' => 'Активен'],
        'disabled' => ['fa' => 'غیرفعال', 'en' => 'Disabled', 'ru' => 'Отключён'],
        'expired' => ['fa' => 'منقضی', 'en' => 'Expired', 'ru' => 'Истёк'],
        'volume' => ['fa' => 'حجم تمام‌شده', 'en' => 'Volume used up', 'ru' => 'Трафик исчерпан'],
        'copy' => ['fa' => 'کپی لینک اشتراک', 'en' => 'Copy subscription link', 'ru' => 'Копировать ссылку'],
        'copied' => ['fa' => 'کپی شد', 'en' => 'Copied', 'ru' => 'Скопировано'],
        'goal_q' => ['fa' => 'هدف تو از این پنل چیست؟', 'en' => 'What is your goal with this panel?', 'ru' => 'Какова ваша цель?'],
        'details' => ['fa' => 'جزئیات دقیق', 'en' => 'Exact details', 'ru' => 'Подробности'],
        'main' => ['fa' => 'اصلی', 'en' => 'Main', 'ru' => 'Главное'],
        'exit_g' => ['fa' => 'خروجی', 'en' => 'Exit', 'ru' => 'Выход'],
        'income' => ['fa' => 'درآمد', 'en' => 'Income', 'ru' => 'Доход'],
        'system' => ['fa' => 'سیستم', 'en' => 'System', 'ru' => 'Система'],
        'shared_note' => [
            'fa' => 'نسخهٔ هاست اشتراکی (cPanel) بتا: موتور PHP با VLESS روی XHTTP داخل خود هاست بازنویسی شده (پیش‌فرض خاموش)؛ فقط TCP است و هر نشست هم‌زمان حدود ۲ worker PHP می‌خواهد (دان‌لینک + آپ‌لینک). کانفیگ سرور اصلی هم کنارش کار می‌کند.',
            'en' => 'Shared-hosting edition (cPanel), beta: a PHP engine (VLESS over XHTTP) rewritten for shared hosting, off by default; TCP only, ~2 PHP workers per concurrent session (downlink + uplink). Main-server configs still work beside it.',
            'ru' => 'Версия для shared-хостинга (cPanel), бета: PHP-движок VLESS через XHTTP, по умолчанию выключен; только TCP, ~2 PHP-воркера на одновременную сессию (даунлинк + аплинк).',
        ],
    ];
    $l = gg_lang();
    return $dict[$key][$l] ?? $dict[$key]['fa'] ?? $key;
}
function gg_goals(): array {
    return [
        'personal' => ['fa' => 'شخصی', 'en' => 'Personal', 'ru' => 'Личное', 'simple' => true,
            'd_fa' => 'چیدمان ساده؛ داشبورد، کاربران، اشتراک و تنظیمات. بخش فروش و تبلیغات دیده نمی‌شود. سقف تقریبی: تا ۲۰ کاربر. هر وقت خواستی از تنظیمات عوضش کن، داده‌ای پاک نمی‌شود.'],
        'team' => ['fa' => 'تیمی / خانوادگی', 'en' => 'Team / family', 'ru' => 'Команда / семья', 'simple' => true,
            'd_fa' => 'چیدمان ساده برای خانواده یا تیم کوچک؛ بدون بخش فروش و تبلیغات. سقف تقریبی: تا ۱۰۰ کاربر. قابل تغییر از تنظیمات.'],
        'seller' => ['fa' => 'فروشنده', 'en' => 'Seller', 'ru' => 'Продавец', 'simple' => false,
            'd_fa' => 'چیدمان کامل؛ کاربران، مسیرها، اسپانسر و درآمد، نمودارها و پشتیبان دیده می‌شود. سقف تقریبی: تا ۱۰۰۰ کاربر روی هاست اشتراکی.'],
        'reseller' => ['fa' => 'نماینده', 'en' => 'Reseller', 'ru' => 'Реселлер', 'simple' => false,
            'd_fa' => 'چیدمان کامل با مسیرها و اسپانسر؛ برای فروش زیرمجموعه‌ای. سقف تقریبی: تا ۱۰۰۰ کاربر.'],
        'professional' => ['fa' => 'حرفه‌ای', 'en' => 'Professional', 'ru' => 'Профессионально', 'simple' => false,
            'd_fa' => 'همهٔ بخش‌ها: خروجی‌ها، VPNGate، پروکسی، نجات، دستیار API، نمودار و سلامت هاست. سقف تقریبی: تا ۵۰۰۰ کاربر (JSON).'],
        'custom' => ['fa' => 'سفارشی', 'en' => 'Custom', 'ru' => 'Своё', 'simple' => false,
            'd_fa' => 'خودت از تنظیمات انتخاب می‌کنی کدام ماژول‌ها روشن باشند؛ هر ماژول خاموش یعنی بدون مصرف و بدون نمایش.'],
    ];
}
function gg_simple_mode(): bool {
    global $STORE;
    $g = gg_goals()[$STORE['settings']['goal'] ?? ''] ?? null;
    return $g ? (bool)$g['simple'] : false;
}
function gg_module_on(string $m): bool {
    global $STORE;
    if (empty($STORE['settings']['modules'][$m])) { return false; }
    if (gg_simple_mode() && in_array($m, ['sponsor', 'exits', 'rescue', 'agent', 'charts'], true)) { return false; }
    return true;
}

/* ---------- subscription endpoint ---------- */
function gg_is_browser(): bool {
    $ua = $_SERVER['HTTP_USER_AGENT'] ?? '';
    return (bool)preg_match('/Mozilla|Chrome|Safari|Firefox|Edg\//i', $ua)
        && !preg_match('/v2ray|sing-box|hiddify|streisand|shadowrocket|clash|happ|v2box|nekoray/i', $ua);
}
function gg_handle_sub(string $token): void {
    global $STORE;
    $u = gg_user_by_token($token);
    if (!$u) { http_response_code(404); header('Content-Type: text/plain; charset=utf-8'); echo 'not found'; exit; }
    $state = gg_user_state($u);
    $format = $_GET['format'] ?? '';
    $wantHtml = $format === 'html' || ($format === '' && gg_is_browser());
    if ($state === 'active') { gg_counter('sub_views'); }
    $configs = $state === 'active' ? gg_user_configs($u) : [];
    $sponsor = gg_sponsor_now();
    if ($state === 'active' && $sponsor && !empty($sponsor['config']) && gg_valid_config(trim((string)$sponsor['config']))) {
        $configs[] = trim((string)$sponsor['config']);
    }
    if (!$wantHtml) {
        $total = (float)$u['gb'] > 0 ? (int)((float)$u['gb'] * 1073741824) : 0;
        $used = (int)((float)$u['used_gb'] * 1073741824);
        $expire = (int)$u['days'] > 0 ? (int)$u['created'] + (int)$u['days'] * 86400 : 0;
        gg_security_headers();
        header('Content-Type: text/plain; charset=utf-8');
        header('Subscription-Userinfo: upload=0; download=' . $used . '; total=' . $total . '; expire=' . $expire);
        header('Profile-Title: base64:' . base64_encode((string)$STORE['settings']['title']));
        header('Profile-Update-Interval: 12');
        $supportUrl = gg_https_url($STORE['settings']['support_url'] ?? '');
        if ($supportUrl !== '') { header('Support-Url: ' . $supportUrl); }
        if ($state !== 'active') { http_response_code(403); }
        $plain = implode("\n", $configs);
        echo $format === 'plain' ? $plain : base64_encode($plain);
        exit;
    }
    gg_render_sub_page($u, $state, $configs, $sponsor);
    exit;
}
function gg_render_sub_page(array $u, string $state, array $configs, ?array $sponsor): void {
    global $STORE;
    $lang = gg_lang();
    $dir = $lang === 'fa' ? 'rtl' : 'ltr';
    $pct = (float)$u['gb'] > 0 ? min(100, (float)$u['used_gb'] / (float)$u['gb'] * 100) : 0;
    $left = gg_days_left($u);
    $subUrl = gg_sub_url($u);
    gg_security_headers();
    header('Content-Type: text/html; charset=utf-8');
    echo '<!DOCTYPE html><html lang="' . e($lang) . '" dir="' . $dir . '"><head><meta charset="utf-8">';
    echo '<meta name="viewport" content="width=device-width,initial-scale=1">';
    echo '<title>' . e($STORE['settings']['title']) . ' — ' . e(t('beta')) . '</title>';
    echo '<link rel="stylesheet" href="assets/style.css"></head><body class="sub-body">';
    echo '<main class="sub-card">';
    echo '<div class="brand-row">' . gg_logo_svg() . '<div><strong>' . e($STORE['settings']['title']) . '</strong>';
    echo '<span class="beta-badge">' . e(t('beta')) . '</span><div class="muted small">Grandgetta C · ' . GG_VERSION . '</div></div></div>';
    echo '<h1>' . e($u['name']) . '</h1>';
    echo '<p class="state state-' . e($state) . '">' . e(t($state === 'volume' ? 'volume' : $state)) . '</p>';
    echo '<div class="ring-wrap"><svg viewBox="0 0 120 120" class="ring"><circle cx="60" cy="60" r="52" class="ring-bg"/>';
    echo '<circle cx="60" cy="60" r="52" class="ring-fg"' . ($pct > 0 ? ' stroke-dasharray="' . (326.7 * $pct / 100) . ' 326.7"' : ' stroke-dasharray="0 326.7" opacity="0"') . '/></svg>';
    echo '<div class="ring-text"><strong>' . e(number_format($pct, 0)) . '٪</strong><span>'
        . e($u['used_gb']) . ' / ' . ((float)$u['gb'] > 0 ? e($u['gb']) : '∞') . ' GB</span></div></div>';
    echo '<div class="stat-grid">';
    echo '<div class="stat"><span>' . ($lang === 'fa' ? 'روز باقی‌مانده' : 'Days left') . '</span><strong>' . ($left === null ? '∞' : e($left)) . '</strong></div>';
    echo '<div class="stat"><span>' . ($lang === 'fa' ? 'تعداد کانفیگ' : 'Configs') . '</span><strong>' . count($configs) . '</strong></div>';
    echo '<div class="stat"><span>' . ($lang === 'fa' ? 'انقضا' : 'Expires') . '</span><strong>'
        . ((int)$u['days'] > 0 ? gg_fmt_date((int)$u['created'] + (int)$u['days'] * 86400) : '∞') . '</strong></div></div>';
    if ($state === 'active' && !$configs) {
        echo '<p class="warn">' . ($lang === 'fa'
            ? 'هنوز کانفیگی برای این اشتراک نیست؛ مدیر باید کانفیگ یا مسیر اضافه کند یا موتور را روشن کند. تا آن وقت چیزی برای واردکردن به اپ نیست.'
            : ($lang === 'ru'
                ? 'Для этой подписки пока нет конфигов; администратор должен добавить конфиг или маршрут либо включить движок. Пока импортировать нечего.'
                : 'This subscription has no configs yet; the admin must add a config or route, or enable the engine. There is nothing to import yet.')) . '</p>';
    } elseif ($state === 'active') {
        echo '<div class="qr" id="qr" data-text="' . e($subUrl) . '"></div>';
        echo '<button class="btn primary big" data-copy="' . e($subUrl) . '">' . e(t('copy')) . '</button>';
        echo '<div class="app-row">';
        foreach (['Hiddify' => 'hiddify://import/', 'Streisand' => 'streisand://import/', 'sing-box' => 'sing-box://import-remote-profile?url=', 'Happ' => 'happ://add/', 'V2Box' => 'v2box://install-sub?url='] as $app => $scheme) {
            echo '<a class="btn ghost" href="' . e($scheme . urlencode($subUrl)) . '">' . e($app) . '</a>';
        }
        echo '</div>';
        echo '<details class="configs"><summary>' . ($lang === 'fa' ? 'کانفیگ‌ها' : 'Configs') . ' (' . count($configs) . ')</summary>';
        foreach ($configs as $i => $c) {
            $label = urldecode((string)(parse_url($c, PHP_URL_FRAGMENT) ?? ('#' . ($i + 1))));
            echo '<div class="config-row"><span>' . e($label) . '</span><button class="btn small" data-copy="' . e($c) . '">' . e(t('copy')) . '</button></div>';
        }
        echo '</details>';
    } else {
        echo '<p class="warn">' . ($lang === 'fa'
            ? 'اشتراک در این وضعیت کانفیگ نمی‌دهد. با مدیر تماس بگیر.'
            : 'This subscription is not delivering configs in its current state. Contact the admin.') . '</p>';
    }
    if ($sponsor) {
        gg_counter('sponsor_views');
        echo '<a class="sponsor-card" href="?sponsor_click=1" target="_blank" rel="noopener nofollow">';
        echo '<span class="sponsor-label">' . ($lang === 'fa' ? 'اسپانسر' : 'Sponsor') . '</span>';
        $sponsorImg = gg_https_url($sponsor['image'] ?? '');
        if ($sponsorImg !== '') { echo '<img src="' . e($sponsorImg) . '" alt="" referrerpolicy="no-referrer" loading="lazy">'; }
        echo '<strong>' . e($sponsor['name']) . '</strong><span>' . e($sponsor['text']) . '</span></a>';
        echo '<form method="post" action="?report=1" class="report-form"><input type="hidden" name="csrf" value="' . gg_csrf() . '"><button class="link-btn" type="submit">'
            . ($lang === 'fa' ? 'گزارش اسپانسر نامناسب' : 'Report this sponsor') . '</button></form>';
    }
    $supportUrl = gg_https_url($STORE['settings']['support_url'] ?? '');
    if ($supportUrl !== '') {
        echo '<a class="btn support" href="' . e($supportUrl) . '" target="_blank" rel="noopener nofollow">'
            . ($lang === 'fa' ? 'حمایت از اینترنت آزاد' : 'Support free internet') . '</a>';
    }
    echo '<p class="muted small">' . e(t('shared_note')) . '</p>';
    echo '</main><script src="assets/qr.js"></script><script src="assets/app.js"></script></body></html>';
}
function gg_logo_svg(): string {
    // مکعب با حفرهٔ تونل و نقطهٔ لایم — موقت تا انتخاب نهایی
    return '<svg class="logo" viewBox="0 0 48 48" aria-hidden="true">'
        . '<path d="M24 4 42 14v20L24 44 6 34V14Z" fill="#173F3B"/>'
        . '<path d="M24 4v20M6 14l18 10 18-10" stroke="#D6E66A" stroke-width="2" fill="none"/>'
        . '<circle cx="24" cy="24" r="5" fill="#F3F5EF"/><circle cx="38" cy="38" r="4" fill="#D6E66A"/></svg>';
}

/* ---------- agent API + rescue ping + sponsor click/report ---------- */
function gg_agent_auth(string $needScope): ?array {
    global $STORE;
    if (!gg_module_on('agent')) { return null; }
    $auth = $_SERVER['HTTP_AUTHORIZATION'] ?? '';
    if (!preg_match('/^Bearer\s+(.+)$/', $auth, $m)) { return null; }
    foreach ($STORE['agent']['tokens'] as $i => $tok) {
        if (hash_equals((string)$tok['hash'], hash('sha256', trim($m[1])))) {
            if ($needScope === 'write' && $tok['scope'] !== 'write') { return null; }
            $STORE['agent']['tokens'][$i]['last_used'] = time();
            return $tok;
        }
    }
    return null;
}
function gg_handle_api(string $what): void {
    global $STORE;
    gg_security_headers();
    header('Content-Type: application/json; charset=utf-8');
    $method = $_SERVER['REQUEST_METHOD'] ?? 'GET';
    $tok = gg_agent_auth($method === 'GET' ? 'read' : 'write');
    if (!$tok) { http_response_code(401); echo json_encode(['error' => 'unauthorized or module off']); exit; }
    $log = function (string $action) use (&$STORE, $tok) {
        array_unshift($STORE['agent']['log'], ['t' => time(), 'token' => $tok['name'], 'action' => $action]);
        $STORE['agent']['log'] = array_slice($STORE['agent']['log'], 0, 200);
    };
    if ($what === 'users' && $method === 'GET') {
        $out = [];
        foreach ($STORE['users'] as $u) {
            $out[] = ['id' => $u['id'], 'name' => $u['name'], 'state' => gg_user_state($u),
                'gb' => $u['gb'], 'used_gb' => $u['used_gb'], 'days_left' => gg_days_left($u),
                'configs' => count(gg_user_configs($u))];
        }
        $log('list users');
        gg_persist();
        echo json_encode(['users' => $out], JSON_UNESCAPED_UNICODE);
        exit;
    }
    if ($what === 'users' && $method === 'POST') {
        $in = json_decode((string)file_get_contents('php://input'), true) ?: [];
        $name = trim((string)($in['name'] ?? ''));
        if ($name === '') { http_response_code(422); echo json_encode(['error' => 'name required']); exit; }
        $u = ['id' => gg_id(), 'name' => $name, 'token' => gg_token(),
            'gb' => (float)($in['gb'] ?? 0), 'used_gb' => 0, 'days' => (int)($in['days'] ?? 30),
            'created' => time(), 'enabled' => true, 'configs' => (string)($in['configs'] ?? ''),
            'route_id' => '', 'note' => 'via agent'];
        $STORE['users'][] = $u;
        $log('create user ' . $name);
        gg_persist();
        echo json_encode(['id' => $u['id'], 'sub_url' => gg_sub_url($u)], JSON_UNESCAPED_UNICODE);
        exit;
    }
    if ($what === 'status') {
        echo json_encode(['version' => GG_VERSION, 'edition' => 'Grandgetta C (cPanel shared hosting) BETA',
            'users' => count($STORE['users']),
            'active' => count(array_filter($STORE['users'], function ($u) { return gg_user_state($u) === 'active'; }))]);
        exit;
    }
    http_response_code(404);
    echo json_encode(['error' => 'unknown endpoint']);
    exit;
}
function gg_handle_misc(): bool {
    global $STORE;
    if (isset($_GET['sponsor_click'])) {
        $s = gg_sponsor_now();
        $sponsorUrl = $s ? gg_https_url($s['url'] ?? '') : '';
        if ($sponsorUrl !== '') {
            gg_counter('sponsor_clicks');
            header('Referrer-Policy: no-referrer');
            header('Location: ' . $sponsorUrl);
        } else { http_response_code(404); echo 'no sponsor'; }
        return true;
    }
    if (isset($_GET['report']) && ($_SERVER['REQUEST_METHOD'] ?? '') === 'POST') {
        if (!gg_csrf_ok()) { http_response_code(403); echo 'bad request'; return true; }
        gg_counter('reports');
        gg_log('اسپانسر توسط بازدیدکننده گزارش شد');
        gg_persist();
        gg_security_headers();
        header('Content-Type: text/html; charset=utf-8');
        echo '<meta charset="utf-8"><p>گزارش ثبت شد. ممنون. / Report recorded. Thank you.</p>';
        return true;
    }
    if (isset($_GET['rescue_ping']) && ($_SERVER['REQUEST_METHOD'] ?? '') === 'POST') {
        gg_security_headers();
        header('Content-Type: application/json');
        $token = (string)($_POST['token'] ?? '');
        $r = $STORE['rescue'];
        $ok = gg_module_on('rescue') && !empty($r['enabled']) && $r['invite_hash'] !== ''
            && time() < (int)$r['invite_expires']
            && hash_equals((string)$r['invite_hash'], hash('sha256', $token));
        if (!$ok) { http_response_code(401); echo json_encode(['ok' => false]); return true; }
        $STORE['rescue']['last_ping'] = time();
        $STORE['rescue']['peer'] = substr((string)($_POST['peer'] ?? ''), 0, 120);
        gg_log('خبر زنده‌بودن نجات رسید');
        gg_persist();
        echo json_encode(['ok' => true, 'users' => count($STORE['users']),
            'note' => 'panel-level rescue only; shared hosting cannot move VPN traffic']);
        return true;
    }
    return false;
}

/* ---------- actions ---------- */
function gg_handle_action(): void {
    global $STORE;
    if (($_SERVER['REQUEST_METHOD'] ?? '') !== 'POST' || !isset($_POST['action'])) { return; }
    $action = (string)$_POST['action'];
    $page = (string)($_POST['page'] ?? 'dashboard');

    if ($action === 'setup') {
        if (!gg_csrf_ok()) { gg_flash('درخواست نامعتبر (CSRF). دوباره تلاش کن.', 'err'); gg_redirect('setup'); }
        if (!empty($STORE['admin']['hash'])) { gg_flash('قبلاً نصب شده است.', 'err'); gg_redirect('dashboard'); }
        $pass = (string)($_POST['password'] ?? '');
        if (strlen($pass) < 8) { gg_flash('رمز حداقل ۸ حرف باشد.', 'err'); gg_redirect('setup'); }
        $STORE['admin']['hash'] = password_hash($pass, PASSWORD_DEFAULT);
        $STORE['settings']['title'] = trim((string)($_POST['title'] ?? 'Grandgetta C')) ?: 'Grandgetta C';
        if (!empty($_POST['demo'])) {
            $STORE['users'][] = ['id' => gg_id(), 'name' => 'کاربر نمونه (دمو)', 'token' => gg_token(),
                'gb' => 50, 'used_gb' => 12.5, 'days' => 30, 'created' => time(), 'enabled' => true,
                'configs' => "vless://00000000-0000-4000-8000-000000000000@example.invalid:443?type=ws&security=tls#Demo-Config",
                'route_id' => '', 'note' => 'demo — کانفیگ واقعی نیست'];
        }
        gg_log('پنل نصب شد (Grandgetta C بتا)');
        gg_persist();
        session_regenerate_id(true);
        unset($_SESSION['csrf']);
        $_SESSION['admin'] = true;
        $_SESSION['seen'] = time();
        gg_flash('نصب شد. حالا هدف پنل را انتخاب کن.');
        gg_redirect('goal');
    }
    if ($action === 'login') {
        if (!gg_csrf_ok()) { gg_flash('درخواست نامعتبر (CSRF). دوباره تلاش کن.', 'err'); gg_redirect('login'); }
        $ip = $_SERVER['REMOTE_ADDR'] ?? '?';
        if (!gg_login_gate($ip)) { gg_flash('تلاش زیاد؛ ۱۵ دقیقه صبر کن.', 'err'); gg_redirect('login'); }
        if (!empty($STORE['admin']['hash']) && password_verify((string)($_POST['password'] ?? ''), (string)$STORE['admin']['hash'])) {
            gg_login_gate_clear($ip);
            session_regenerate_id(true);
            unset($_SESSION['csrf']);
            $_SESSION['admin'] = true;
            $_SESSION['seen'] = time();
            gg_redirect(empty($STORE['settings']['goal']) ? 'goal' : 'dashboard');
        }
        gg_flash('رمز اشتباه است.', 'err');
        gg_redirect('login');
    }
    if (!gg_is_admin()) { gg_redirect('login'); }
    if (!gg_csrf_ok()) { gg_flash('درخواست نامعتبر (CSRF). دوباره تلاش کن.', 'err'); gg_redirect($page); }

    switch ($action) {
        case 'logout':
            $_SESSION = [];
            $params = session_get_cookie_params();
            setcookie(session_name(), '', time() - 42000, $params['path'],
                $params['domain'] ?? '', !empty($params['secure']), !empty($params['httponly']));
            session_destroy();
            header('Location: ?page=login');
            exit;
        case 'goal':
            $g = (string)($_POST['goal'] ?? '');
            if (isset(gg_goals()[$g])) {
                $STORE['settings']['goal'] = $g;
                gg_log('هدف انتخاب شد: ' . $g);
                gg_persist();
                gg_flash('هدف ثبت شد: ' . gg_goals()[$g]['fa']);
            }
            gg_redirect('dashboard');
        case 'user_save':
            $id = (string)($_POST['id'] ?? '');
            $row = [
                'name' => trim((string)($_POST['name'] ?? '')) ?: 'بدون نام',
                'gb' => max(0, (float)($_POST['gb'] ?? 0)),
                'used_gb' => max(0, (float)($_POST['used_gb'] ?? 0)),
                'days' => max(0, (int)($_POST['days'] ?? 30)),
                'enabled' => !empty($_POST['enabled']),
                'configs' => (string)($_POST['configs'] ?? ''),
                'route_id' => (string)($_POST['route_id'] ?? ''),
                'note' => trim((string)($_POST['note'] ?? '')),
            ];
            $bad = 0;
            foreach (gg_config_lines($row['configs']) as $l) { if (!gg_valid_config($l)) { $bad++; } }
            if ($id !== '' && ($i = gg_find($STORE['users'], $id)) !== null) {
                $STORE['users'][$i] = array_merge($STORE['users'][$i], $row);
                gg_log('کاربر ویرایش شد: ' . $row['name']);
            } else {
                $row += ['id' => gg_id(), 'token' => gg_token(), 'created' => time()];
                $STORE['users'][] = $row;
                gg_log('کاربر ساخته شد: ' . $row['name']);
            }
            gg_persist();
            gg_flash($bad > 0 ? "ذخیره شد؛ $bad خط کانفیگ نامعتبر نادیده گرفته می‌شود." : 'کاربر ذخیره شد.', $bad > 0 ? 'err' : 'ok');
            gg_redirect('users');
        case 'user_delete':
            $i = gg_find($STORE['users'], (string)($_POST['id'] ?? ''));
            if ($i !== null) { gg_log('کاربر حذف شد: ' . $STORE['users'][$i]['name']); array_splice($STORE['users'], $i, 1); gg_persist(); }
            gg_flash('کاربر حذف شد.');
            gg_redirect('users');
        case 'user_token':
            $i = gg_find($STORE['users'], (string)($_POST['id'] ?? ''));
            if ($i !== null) { $STORE['users'][$i]['token'] = gg_token(); gg_log('لینک جدید ساخته شد: ' . $STORE['users'][$i]['name']); gg_persist(); }
            gg_flash('لینک اشتراک جدید ساخته شد؛ لینک قبلی باطل است.');
            gg_redirect('users');
        case 'user_extend':
            $i = gg_find($STORE['users'], (string)($_POST['id'] ?? ''));
            if ($i !== null) {
                $STORE['users'][$i]['created'] = time();
                $STORE['users'][$i]['used_gb'] = 0;
                $STORE['users'][$i]['enabled'] = true;
                gg_log('کاربر تمدید شد: ' . $STORE['users'][$i]['name']);
                gg_persist();
            }
            gg_flash('تمدید شد؛ حجم و زمان از نو شروع شد.');
            gg_redirect('users');
        case 'users_bulk':
            $n = 0;
            foreach (gg_config_lines((string)($_POST['bulk'] ?? '')) as $line) {
                $p = array_map('trim', explode(',', $line));
                if ($p[0] === '') { continue; }
                $STORE['users'][] = ['id' => gg_id(), 'name' => $p[0], 'token' => gg_token(),
                    'gb' => (float)($p[1] ?? 0), 'used_gb' => 0, 'days' => (int)($p[2] ?? 30),
                    'created' => time(), 'enabled' => true, 'configs' => '', 'route_id' => '', 'note' => 'bulk'];
                $n++;
            }
            gg_log("ساخت گروهی: $n کاربر");
            gg_persist();
            gg_flash("$n کاربر ساخته شد.");
            gg_redirect('users');
        case 'route_save':
            $id = (string)($_POST['id'] ?? '');
            $row = ['name' => trim((string)($_POST['name'] ?? '')) ?: 'مسیر',
                'configs' => (string)($_POST['configs'] ?? ''), 'note' => trim((string)($_POST['note'] ?? ''))];
            if ($id !== '' && ($i = gg_find($STORE['routes'], $id)) !== null) {
                $STORE['routes'][$i] = array_merge($STORE['routes'][$i], $row);
            } else { $row['id'] = gg_id(); $STORE['routes'][] = $row; }
            gg_log('مسیر ذخیره شد: ' . $row['name']);
            gg_persist();
            gg_flash('مسیر ذخیره شد.');
            gg_redirect('routes');
        case 'route_delete':
            $i = gg_find($STORE['routes'], (string)($_POST['id'] ?? ''));
            if ($i !== null) { array_splice($STORE['routes'], $i, 1); gg_persist(); }
            gg_redirect('routes');
        case 'exit_save':
            $id = (string)($_POST['id'] ?? '');
            $types = ['socks5', 'http', 'ssh', 'warp', 'tor', 'vpngate', 'webrtc', 'firefox-personal'];
            $row = ['name' => trim((string)($_POST['name'] ?? '')) ?: 'خروجی',
                'type' => in_array($_POST['type'] ?? '', $types, true) ? $_POST['type'] : 'socks5',
                'address' => trim((string)($_POST['address'] ?? '')),
                'port' => max(1, min(65535, (int)($_POST['port'] ?? 1080))),
                'enabled' => !empty($_POST['enabled']), 'last_check' => 0, 'last_ok' => null];
            if ($id !== '' && ($i = gg_find($STORE['exits'], $id)) !== null) {
                $row['last_check'] = $STORE['exits'][$i]['last_check'] ?? 0;
                $row['last_ok'] = $STORE['exits'][$i]['last_ok'] ?? null;
                $STORE['exits'][$i] = array_merge($STORE['exits'][$i], $row);
            } else { $row['id'] = gg_id(); $STORE['exits'][] = $row; }
            gg_log('خروجی ذخیره شد: ' . $row['name']);
            gg_persist();
            gg_flash('خروجی ذخیره شد. یادت باشد: روی هاست اشتراکی ترافیک کاربر به این خروجی وصل نمی‌شود.');
            gg_redirect('exits');
        case 'exit_delete':
            $i = gg_find($STORE['exits'], (string)($_POST['id'] ?? ''));
            if ($i !== null) { array_splice($STORE['exits'], $i, 1); gg_persist(); }
            gg_redirect('exits');
        case 'exit_check':
            $i = gg_find($STORE['exits'], (string)($_POST['id'] ?? ''));
            if ($i !== null) {
                $ex = $STORE['exits'][$i];
                $errno = 0; $errstr = '';
                $fp = @fsockopen($ex['address'], (int)$ex['port'], $errno, $errstr, 3);
                $STORE['exits'][$i]['last_check'] = time();
                $STORE['exits'][$i]['last_ok'] = (bool)$fp;
                if ($fp) { fclose($fp); }
                gg_persist();
                gg_flash($fp ? 'خروجی پاسخ داد (TCP).' : 'خروجی پاسخ نداد: ' . $errstr, $fp ? 'ok' : 'err');
            }
            gg_redirect('exits');
        case 'sponsor_save':
            if (count($STORE['sponsors']) >= 10 && empty($_POST['id'])) {
                gg_flash('حداکثر ۱۰ اسپانسر.', 'err'); gg_redirect('sponsor');
            }
            $url = trim((string)($_POST['url'] ?? ''));
            $img = trim((string)($_POST['image'] ?? ''));
            if (($url !== '' && gg_https_url($url) === '') || ($img !== '' && gg_https_url($img) === '')) {
                gg_flash('لینک و عکس اسپانسر فقط https.', 'err'); gg_redirect('sponsor');
            }
            $id = (string)($_POST['id'] ?? '');
            $row = ['name' => trim((string)($_POST['name'] ?? '')) ?: 'اسپانسر',
                'text' => trim((string)($_POST['text'] ?? '')), 'url' => $url, 'image' => $img,
                'config' => trim((string)($_POST['config'] ?? '')), 'enabled' => !empty($_POST['enabled'])];
            if ($id !== '' && ($i = gg_find($STORE['sponsors'], $id)) !== null) {
                $STORE['sponsors'][$i] = array_merge($STORE['sponsors'][$i], $row);
            } else { $row['id'] = gg_id(); $STORE['sponsors'][] = $row; }
            gg_log('اسپانسر ذخیره شد: ' . $row['name']);
            gg_persist();
            gg_flash('اسپانسر ذخیره شد؛ برچسب «اسپانسر» همیشه دیده می‌شود.');
            gg_redirect('sponsor');
        case 'sponsor_delete':
            $i = gg_find($STORE['sponsors'], (string)($_POST['id'] ?? ''));
            if ($i !== null) { array_splice($STORE['sponsors'], $i, 1); gg_persist(); }
            gg_redirect('sponsor');
        case 'sponsor_free_user':
            $u = ['id' => gg_id(), 'name' => 'اشتراک رایگان اسپانسری', 'token' => gg_token(),
                'gb' => max(0, (float)($_POST['gb'] ?? 5)), 'used_gb' => 0,
                'days' => max(1, (int)($_POST['days'] ?? 7)), 'created' => time(), 'enabled' => true,
                'configs' => (string)($_POST['configs'] ?? ''), 'route_id' => '', 'note' => 'sponsored-free'];
            $STORE['users'][] = $u;
            gg_log('اشتراک رایگان اسپانسری ساخته شد');
            gg_persist();
            $_SESSION['once_link'] = gg_sub_url($u);
            gg_flash('اشتراک رایگان اسپانسری ساخته شد.');
            gg_redirect('sponsor');
        case 'proxy_save':
            $STORE['proxy'] = ['type' => in_array($_POST['type'] ?? '', ['socks5', 'http'], true) ? $_POST['type'] : 'socks5',
                'host' => trim((string)($_POST['host'] ?? '')), 'port' => max(1, min(65535, (int)($_POST['port'] ?? 1080))),
                'user' => trim((string)($_POST['user'] ?? '')),
                'pass' => (string)($_POST['pass'] ?? '') !== '' ? (string)$_POST['pass'] : ($STORE['proxy']['pass'] ?? ''),
                'last' => $STORE['proxy']['last'] ?? null];
            gg_log('پروکسی خروجی ذخیره شد');
            gg_persist();
            gg_flash('پروکسی ذخیره شد؛ رمز هیچ‌وقت نمایش داده نمی‌شود.');
            gg_redirect('proxy');
        case 'proxy_test':
            $p = $STORE['proxy'];
            $result = gg_proxy_test($p);
            $STORE['proxy']['last'] = ['t' => time(), 'ok' => $result['ok'], 'info' => $result['info']];
            gg_log('تست پروکسی: ' . ($result['ok'] ? 'ok' : 'fail'));
            gg_persist();
            gg_flash($result['info'], $result['ok'] ? 'ok' : 'err');
            gg_redirect('proxy');
        case 'vpngate_fetch':
            $list = gg_vpngate_fetch();
            if ($list === null) {
                gg_flash('فهرست VPNGate گرفته نشد؛ شاید هاست خروجی اینترنت را بسته باشد.', 'err');
            } else {
                $_SESSION['vpngate'] = $list;
                gg_flash(count($list) . ' داوطلب VPNGate گرفته شد. اتصال و مسیریابی روی هاست اشتراکی ممکن نیست؛ فقط فایل OpenVPN را می‌گیری.');
            }
            gg_redirect('vpngate');
        case 'rescue_invite':
            $token = gg_token();
            $STORE['rescue'] = ['enabled' => true, 'invite_hash' => hash('sha256', $token),
                'invite_expires' => time() + 900, 'last_ping' => $STORE['rescue']['last_ping'] ?? 0,
                'peer' => $STORE['rescue']['peer'] ?? ''];
            gg_log('دعوت نجات ساخته شد (۱۵ دقیقه)');
            gg_persist();
            $_SESSION['once_token'] = $token;
            gg_flash('دعوت نجات ساخته شد؛ فقط همین یک بار دیده می‌شود و ۱۵ دقیقه اعتبار دارد.');
            gg_redirect('rescue');
        case 'rescue_off':
            $STORE['rescue']['enabled'] = false;
            $STORE['rescue']['invite_hash'] = '';
            gg_log('نجات خاموش شد');
            gg_persist();
            gg_redirect('rescue');
        case 'agent_token':
            $token = 'ggc_' . gg_token();
            $STORE['agent']['tokens'][] = ['id' => gg_id(),
                'name' => trim((string)($_POST['name'] ?? '')) ?: 'agent',
                'hash' => hash('sha256', $token),
                'scope' => ($_POST['scope'] ?? 'read') === 'write' ? 'write' : 'read',
                'created' => time(), 'last_used' => 0];
            gg_log('توکن دستیار ساخته شد');
            gg_persist();
            $_SESSION['once_token'] = $token;
            gg_flash('توکن دستیار ساخته شد؛ فقط همین یک بار دیده می‌شود.');
            gg_redirect('agent');
        case 'agent_revoke':
            $i = gg_find($STORE['agent']['tokens'], (string)($_POST['id'] ?? ''));
            if ($i !== null) { array_splice($STORE['agent']['tokens'], $i, 1); gg_log('توکن دستیار باطل شد'); gg_persist(); }
            gg_redirect('agent');
        case 'engine_save':
            $STORE['settings']['engine_enabled'] = !empty($_POST['engine_enabled']);
            $STORE['settings']['engine_allow_private'] = !empty($_POST['engine_allow_private']);
            $STORE['settings']['engine_block_smtp'] = !empty($_POST['engine_block_smtp']);
            $STORE['settings']['engine_max_seconds'] =
                max(10, min(600, (int)($_POST['engine_max_seconds'] ?? 120)));
            $STORE['settings']['engine_max_sessions'] =
                max(1, min(500, (int)($_POST['engine_max_sessions'] ?? 50)));
            $STORE['settings']['engine_max_per_user'] =
                max(1, min(100, (int)($_POST['engine_max_per_user'] ?? 10)));
            gg_log('تنظیمات موتور PHP ذخیره شد: '
                . ($STORE['settings']['engine_enabled'] ? 'روشن' : 'خاموش'));
            gg_persist();
            gg_flash('تنظیمات موتور ذخیره شد.');
            gg_redirect('engine');
        case 'settings_save':
            $STORE['settings']['title'] = trim((string)($_POST['title'] ?? '')) ?: 'Grandgetta C';
            $STORE['settings']['lang'] = in_array($_POST['lang'] ?? '', ['fa', 'en', 'ru'], true) ? $_POST['lang'] : 'fa';
            $STORE['settings']['theme'] = in_array($_POST['theme'] ?? '', ['light', 'dark'], true) ? $_POST['theme'] : 'light';
            $STORE['settings']['support_url'] = gg_https_url($_POST['support_url'] ?? '');
            foreach (array_keys($STORE['settings']['modules']) as $m) {
                $STORE['settings']['modules'][$m] = !empty($_POST['module_' . $m]);
            }
            gg_log('تنظیمات ذخیره شد');
            gg_persist();
            gg_flash('تنظیمات ذخیره شد.');
            gg_redirect('settings');
        case 'password_change':
            $new = (string)($_POST['password'] ?? '');
            if (!password_verify((string)($_POST['current_password'] ?? ''), (string)$STORE['admin']['hash'])) {
                gg_flash('رمز فعلی اشتباه است.', 'err'); gg_redirect('settings');
            }
            if (strlen($new) < 8) { gg_flash('رمز حداقل ۸ حرف باشد.', 'err'); gg_redirect('settings'); }
            $STORE['admin']['hash'] = password_hash($new, PASSWORD_DEFAULT);
            gg_log('رمز مدیر عوض شد');
            gg_persist();
            session_regenerate_id(true);
            unset($_SESSION['csrf']);
            $_SESSION['admin'] = true;
            $_SESSION['seen'] = time();
            gg_flash('رمز عوض شد.');
            gg_redirect('settings');
        case 'backup_import':
            $raw = '';
            if (!empty($_FILES['backup']['tmp_name']) && is_uploaded_file($_FILES['backup']['tmp_name'])) {
                $raw = (string)file_get_contents($_FILES['backup']['tmp_name']);
            } else {
                $raw = (string)($_POST['backup_text'] ?? '');
            }
            $data = json_decode($raw, true);
            if (!is_array($data)
                || !is_array($data['users'] ?? null)
                || !is_array($data['settings'] ?? null)) {
                gg_flash('فایل پشتیبان معتبر نیست.', 'err'); gg_redirect('backup');
            }
            $hash = $STORE['admin']['hash'];
            $STORE = array_replace_recursive(gg_defaults(), $data);
            $STORE['admin']['hash'] = $hash; // رمز فعلی می‌ماند
            // Section types: a crafted backup must not plant a string
            // where code expects a list/map (later TypeErrors / odd
            // states). Non-array user rows are dropped, not kept.
            $STORE['users'] = array_values(array_filter(
                is_array($STORE['users'] ?? null) ? $STORE['users'] : [], 'is_array'));
            if (!is_array($STORE['settings'] ?? null)) {
                $STORE['settings'] = gg_defaults()['settings'];
            }
            if (!is_array($STORE['settings']['modules'] ?? null)) {
                $STORE['settings']['modules'] = gg_defaults()['settings']['modules'];
            }
            // A restored backup never silently re-enables the engine or
            // private destinations, and never imports agent tokens:
            // the admin re-enables / re-issues them explicitly.
            $STORE['settings']['engine_enabled'] = false;
            $STORE['settings']['engine_allow_private'] = false;
            $STORE['settings']['engine_block_smtp'] =
                ($STORE['settings']['engine_block_smtp'] ?? true) !== false;
            $STORE['settings']['engine_max_seconds'] = max(10, min(600,
                (int)($STORE['settings']['engine_max_seconds'] ?? 120)));
            $STORE['settings']['engine_max_sessions'] = max(1, min(500,
                (int)($STORE['settings']['engine_max_sessions'] ?? 50)));
            $STORE['settings']['engine_max_per_user'] = max(1, min(100,
                (int)($STORE['settings']['engine_max_per_user'] ?? 10)));
            if (!is_array($STORE['agent'] ?? null)) {
                $STORE['agent'] = ['tokens' => [], 'log' => []];
            }
            $STORE['agent']['tokens'] = [];
            if (!is_array($STORE['agent']['log'] ?? null)) { $STORE['agent']['log'] = []; }
            // Imported values get the same validation as save-time ones;
            // a crafted backup must not plant javascript: hrefs etc.
            $STORE['settings']['support_url'] = gg_https_url($STORE['settings']['support_url'] ?? '');
            $STORE['settings']['theme'] = in_array($STORE['settings']['theme'] ?? '', ['light', 'dark'], true)
                ? $STORE['settings']['theme'] : 'light';
            $STORE['settings']['lang'] = in_array($STORE['settings']['lang'] ?? '', ['fa', 'en', 'ru'], true)
                ? $STORE['settings']['lang'] : 'fa';
            $STORE['settings']['title'] = is_string($STORE['settings']['title'] ?? null)
                ? $STORE['settings']['title'] : 'Grandgetta C';
            if (is_array($STORE['sponsors'] ?? null)) {
                foreach ($STORE['sponsors'] as &$sp) {
                    if (!is_array($sp)) { $sp = []; continue; }
                    $sp['url'] = gg_https_url($sp['url'] ?? '');
                    $sp['image'] = gg_https_url($sp['image'] ?? '');
                }
                unset($sp);
            }
            gg_log('پشتیبان بازیابی شد');
            gg_persist();
            gg_flash('پشتیبان بازیابی شد؛ رمز مدیر فعلی حفظ شد، موتور خاموش ماند و توکن‌های دستیار وارد نشدند.');
            gg_redirect('backup');
        default:
            gg_redirect($page);
    }
}
function gg_proxy_test(array $p): array {
    if (empty($p['host'])) { return ['ok' => false, 'info' => 'اول پروکسی را ذخیره کن.']; }
    if (!function_exists('curl_init')) {
        $errno = 0; $errstr = '';
        $fp = @fsockopen($p['host'], (int)$p['port'], $errno, $errstr, 4);
        if ($fp) { fclose($fp); }
        return ['ok' => (bool)$fp, 'info' => $fp
            ? 'پورت پروکسی پاسخ داد (curl روی هاست نیست؛ تست خروج واقعی نشد).'
            : 'پروکسی پاسخ نداد: ' . $errstr];
    }
    $ch = curl_init('https://api.ipify.org?format=json');
    curl_setopt_array($ch, [
        CURLOPT_RETURNTRANSFER => true, CURLOPT_TIMEOUT => 10,
        CURLOPT_PROXY => $p['host'] . ':' . (int)$p['port'],
        CURLOPT_PROXYTYPE => $p['type'] === 'socks5' ? CURLPROXY_SOCKS5_HOSTNAME : CURLPROXY_HTTP,
    ]);
    if (!empty($p['user'])) { curl_setopt($ch, CURLOPT_PROXYUSERPWD, $p['user'] . ':' . $p['pass']); }
    $body = curl_exec($ch);
    $err = curl_error($ch);
    curl_close($ch);
    if ($body === false || $body === '') { return ['ok' => false, 'info' => 'تست پروکسی ناموفق: ' . $err]; }
    $ip = json_decode((string)$body, true)['ip'] ?? trim((string)$body);
    return ['ok' => true, 'info' => 'پروکسی کار می‌کند؛ آی‌پی خروج: ' . $ip . ' (ترافیک کاربر هنوز به آن وصل نیست)'];
}
function gg_vpngate_fetch(): ?array {
    $ctx = stream_context_create(['http' => ['timeout' => 12, 'user_agent' => 'Grandgetta-C-BETA'],
        'ssl' => ['verify_peer' => true, 'verify_peer_name' => true]]);
    $raw = @file_get_contents('https://www.vpngate.net/api/iphone/', false, $ctx);
    if ($raw === false) { return null; }
    $out = [];
    foreach (preg_split('/\r\n|\r|\n/', $raw) as $line) {
        if ($line === '' || $line[0] === '*' || str_starts_with($line, '#HostName')) { continue; }
        $c = str_getcsv($line);
        if (count($c) < 15) { continue; }
        $out[] = ['host' => $c[0], 'ip' => $c[1], 'country' => $c[5], 'sessions' => $c[7],
            'ping' => $c[3], 'speed' => $c[4], 'ovpn' => $c[14]];
        if (count($out) >= 20) { break; }
    }
    return $out ?: null;
}

/* ---------- layout ---------- */
function gg_nav_items(): array {
    $items = [
        ['main', 'dashboard'], ['main', 'users'],
    ];
    if (gg_module_on('routes')) { $items[] = ['main', 'routes']; }
    if (gg_module_on('engine')) { $items[] = ['main', 'engine']; }
    if (gg_module_on('charts')) { $items[] = ['main', 'charts']; }
    if (gg_module_on('exits')) { $items[] = ['exit_g', 'exits']; }
    if (gg_module_on('vpngate')) { $items[] = ['exit_g', 'vpngate']; }
    if (gg_module_on('proxy')) { $items[] = ['exit_g', 'proxy']; }
    if (gg_module_on('sponsor')) { $items[] = ['income', 'sponsor']; }
    if (gg_module_on('rescue')) { $items[] = ['system', 'rescue']; }
    if (gg_module_on('agent')) { $items[] = ['system', 'agent']; }
    $items[] = ['system', 'backup'];
    $items[] = ['system', 'health'];
    $items[] = ['system', 'settings'];
    $items[] = ['system', 'help'];
    return $items;
}
function gg_layout_start(string $page, string $title): void {
    global $STORE;
    $lang = gg_lang();
    $dir = $lang === 'fa' ? 'rtl' : 'ltr';
    $theme = $STORE['settings']['theme'] ?? 'light';
    gg_security_headers();
    header('Content-Type: text/html; charset=utf-8');
    echo '<!DOCTYPE html><html lang="' . e($lang) . '" dir="' . $dir . '" data-theme="' . e($theme) . '"><head><meta charset="utf-8">';
    echo '<meta name="viewport" content="width=device-width,initial-scale=1">';
    echo '<title>' . e($title) . ' — ' . e($STORE['settings']['title']) . ' (' . e(t('beta')) . ')</title>';
    echo '<link rel="stylesheet" href="assets/style.css"></head><body>';
    if (gg_is_admin() && $page !== 'goal') {
        echo '<aside class="sidebar"><div class="brand-row light">' . gg_logo_svg()
            . '<div><strong>' . e($STORE['settings']['title']) . '</strong> <span class="beta-badge">' . e(t('beta')) . '</span>'
            . '<div class="brand-tag">Beyond the ordinary.</div></div></div><nav>';
        $group = '';
        foreach (gg_nav_items() as [$g, $p]) {
            if ($g !== $group) { echo '<div class="nav-group">' . e(t($g)) . '</div>'; $group = $g; }
            echo '<a class="nav-item' . ($p === $page ? ' active' : '') . '" href="?page=' . $p . '">' . e(t($p)) . '</a>';
        }
        echo '</nav><form method="post" class="logout"><input type="hidden" name="csrf" value="' . gg_csrf() . '">'
            . '<input type="hidden" name="action" value="logout"><button class="nav-item" type="submit">' . e(t('logout')) . '</button></form>';
        echo '<div class="side-note">Grandgetta C ' . GG_VERSION . '<br>cPanel / shared hosting</div></aside>';
        echo '<div class="mobile-bar"><a href="?page=dashboard">' . e(t('dashboard')) . '</a>'
            . '<a href="?page=users">' . e(t('users')) . '</a>'
            . (gg_module_on('sponsor') ? '<a href="?page=sponsor">' . e(t('sponsor')) . '</a>' : '')
            . '<a href="?page=settings">' . e(t('settings')) . '</a></div>';
    }
    echo '<main class="content' . (gg_is_admin() && $page !== 'goal' ? '' : ' content-center') . '">';
    if (!empty($_SESSION['flash'])) {
        echo '<div class="flash ' . e($_SESSION['flash']['kind']) . '">' . e($_SESSION['flash']['msg']) . '</div>';
        unset($_SESSION['flash']);
    }
    if (!empty($_SESSION['once_token'])) {
        echo '<div class="flash ok"><strong>توکن (فقط یک بار):</strong> <code class="once">' . e($_SESSION['once_token']) . '</code> '
            . '<button class="btn small" data-copy="' . e($_SESSION['once_token']) . '">' . e(t('copy')) . '</button></div>';
        unset($_SESSION['once_token']);
    }
    if (!empty($_SESSION['once_link'])) {
        echo '<div class="flash ok"><strong>لینک:</strong> <code class="once">' . e($_SESSION['once_link']) . '</code> '
            . '<button class="btn small" data-copy="' . e($_SESSION['once_link']) . '">' . e(t('copy')) . '</button></div>';
        unset($_SESSION['once_link']);
    }
}
function gg_layout_end(): void {
    echo '</main><script src="assets/qr.js"></script><script src="assets/app.js"></script></body></html>';
}
function gg_form_open(string $action, string $page): string {
    return '<form method="post"><input type="hidden" name="csrf" value="' . gg_csrf() . '">'
        . '<input type="hidden" name="action" value="' . e($action) . '">'
        . '<input type="hidden" name="page" value="' . e($page) . '">';
}
function gg_card(string $title, string $body): void {
    echo '<section class="card"><h2>' . e($title) . '</h2>' . $body . '</section>';
}

/* ---------- pages ---------- */
function gg_page_setup(): void {
    gg_layout_start('setup', 'نصب Grandgetta C');
    echo '<div class="auth-card"><div class="brand-row">' . gg_logo_svg()
        . '<div><strong>Grandgetta C</strong> <span class="beta-badge">' . e(t('beta')) . '</span>'
        . '<div class="muted small">نسخهٔ هاست اشتراکی cPanel · ' . GG_VERSION . '</div></div></div>';
    echo '<h1>نصب پنل</h1><p class="muted">' . e(t('shared_note')) . '</p>';
    echo '<form method="post"><input type="hidden" name="csrf" value="' . gg_csrf() . '"><input type="hidden" name="action" value="setup">';
    echo '<label>نام پنل<input name="title" value="Grandgetta C" required></label>';
    echo '<label>رمز مدیر (حداقل ۸ حرف)<input type="password" name="password" required minlength="8" autocomplete="new-password"></label>';
    echo '<label class="check"><input type="checkbox" name="demo" value="1"> کاربر نمونهٔ دمو بساز</label>';
    echo '<button class="btn primary big" type="submit">نصب کن</button></form></div>';
    gg_layout_end();
}
function gg_page_login(): void {
    global $STORE;
    gg_layout_start('login', t('login'));
    echo '<div class="auth-card"><div class="brand-row">' . gg_logo_svg()
        . '<div><strong>' . e($STORE['settings']['title']) . '</strong> <span class="beta-badge">' . e(t('beta')) . '</span>'
        . '<div class="muted small">Grandgetta C · cPanel</div></div></div>';
    echo '<h1>' . e(t('login')) . '</h1>';
    echo '<form method="post"><input type="hidden" name="csrf" value="' . gg_csrf() . '"><input type="hidden" name="action" value="login">';
    echo '<label>' . e(t('password')) . '<input type="password" name="password" required autocomplete="current-password"></label>';
    echo '<button class="btn primary big" type="submit">' . e(t('login')) . '</button></form></div>';
    gg_layout_end();
}
function gg_page_goal(): void {
    global $STORE;
    gg_layout_start('goal', t('goal_q'));
    echo '<div class="goal-wrap"><div class="brand-row">' . gg_logo_svg()
        . '<div><strong>' . e($STORE['settings']['title']) . '</strong> <span class="beta-badge">' . e(t('beta')) . '</span></div></div>';
    echo '<h1>' . e(t('goal_q')) . '</h1>';
    echo '<p class="muted">پنل خودش را با هدفت تنظیم می‌کند؛ بعداً از تنظیمات قابل تغییر است و داده‌ای پاک نمی‌شود.</p>';
    echo '<div class="goal-grid">';
    foreach (gg_goals() as $key => $g) {
        echo '<div class="goal-card"><h2>' . e($g[gg_lang()] ?? $g['fa']) . '</h2>';
        echo '<button class="btn ghost small" type="button" data-detail="d-' . e($key) . '">' . e(t('details')) . '</button>';
        echo '<p class="goal-detail" id="d-' . e($key) . '" hidden>' . e($g['d_fa']) . '</p>';
        echo gg_form_open('goal', 'goal') . '<input type="hidden" name="goal" value="' . e($key) . '">';
        echo '<button class="btn primary" type="submit">انتخاب</button></form></div>';
    }
    echo '</div></div>';
    gg_layout_end();
}
function gg_page_dashboard(): void {
    global $STORE;
    gg_layout_start('dashboard', t('dashboard'));
    $users = $STORE['users'];
    $active = count(array_filter($users, function ($u) { return gg_user_state($u) === 'active'; }));
    $expiring = 0; $used = 0; $totalGb = 0;
    foreach ($users as $u) {
        $left = gg_days_left($u);
        if ($left !== null && $left <= 3 && $left >= 0) { $expiring++; }
        $used += (float)$u['used_gb'];
        $totalGb += (float)$u['gb'];
    }
    $brokenExits = count(array_filter($STORE['exits'], function ($x) {
        return !empty($x['enabled']) && ($x['last_ok'] ?? null) === false;
    }));
    echo '<h1>' . e(t('dashboard')) . ' <span class="beta-badge">' . e(t('beta')) . '</span></h1>';
    echo '<p class="warn-box">' . e(t('shared_note')) . '</p>';
    echo '<div class="stat-grid wide">';
    echo '<div class="stat"><span>کاربران فعال</span><strong>' . $active . ' / ' . count($users) . '</strong></div>';
    echo '<div class="stat"><span>مصرف ثبت‌شده</span><strong>' . e(number_format($used, 1)) . ' GB</strong></div>';
    echo '<div class="stat"><span>نزدیک انقضا (۳ روز)</span><strong>' . $expiring . '</strong></div>';
    echo '<div class="stat"><span>خروجی خراب</span><strong>' . $brokenExits . '</strong></div>';
    echo '<div class="stat"><span>بازدید اشتراک</span><strong>' . (int)$STORE['counters']['sub_views'] . '</strong></div>';
    echo '<div class="stat"><span>کلیک اسپانسر</span><strong>' . (int)$STORE['counters']['sponsor_clicks'] . '</strong></div>';
    echo '</div>';
    if ($expiring > 0 || $brokenExits > 0) {
        echo '<section class="card action-card"><h2>اقدام لازم</h2><ul>';
        if ($expiring > 0) { echo '<li>' . $expiring . ' کاربر نزدیک انقضاست؛ از بخش کاربران تمدید کن.</li>'; }
        if ($brokenExits > 0) { echo '<li>' . $brokenExits . ' خروجی در آخرین تست پاسخ نداده است.</li>'; }
        echo '</ul></section>';
    }
    echo '<section class="card"><h2>آخرین فعالیت‌ها</h2>';
    if (!$STORE['activity']) { echo '<p class="muted">هنوز فعالیتی نیست.</p>'; }
    foreach (array_slice($STORE['activity'], 0, 10) as $a) {
        echo '<div class="row"><span>' . e($a['what']) . '</span><span class="muted small">' . gg_fmt_date((int)$a['t']) . '</span></div>';
    }
    echo '</section>';
    gg_layout_end();
}
function gg_page_users(): void {
    global $STORE;
    gg_layout_start('users', t('users'));
    $q = trim((string)($_GET['q'] ?? ''));
    $editId = (string)($_GET['edit'] ?? '');
    $edit = null;
    if ($editId !== '' && ($i = gg_find($STORE['users'], $editId)) !== null) { $edit = $STORE['users'][$i]; }
    echo '<h1>' . e(t('users')) . '</h1>';
    echo '<form method="get" class="search"><input type="hidden" name="page" value="users">'
        . '<input name="q" value="' . e($q) . '" placeholder="جست‌وجوی نام…"><button class="btn" type="submit">جست‌وجو</button></form>';
    echo '<section class="card"><h2>' . ($edit ? 'ویرایش کاربر' : 'کاربر جدید') . '</h2>';
    echo gg_form_open('user_save', 'users');
    if ($edit) { echo '<input type="hidden" name="id" value="' . e($edit['id']) . '">'; }
    echo '<div class="form-grid">';
    echo '<label>' . e(t('name')) . '<input name="name" required value="' . e($edit['name'] ?? '') . '"></label>';
    echo '<label>حجم (GB، صفر = نامحدود)<input type="number" step="0.1" min="0" name="gb" value="' . e($edit['gb'] ?? 50) . '"></label>';
    echo '<label>مصرف‌شده (GB)<input type="number" step="0.1" min="0" name="used_gb" value="' . e($edit['used_gb'] ?? 0) . '"></label>';
    echo '<label>روز (صفر = نامحدود)<input type="number" min="0" name="days" value="' . e($edit['days'] ?? 30) . '"></label>';
    echo '<label>مسیر<select name="route_id"><option value="">— بدون مسیر —</option>';
    foreach ($STORE['routes'] as $r) {
        echo '<option value="' . e($r['id']) . '"' . (($edit['route_id'] ?? '') === $r['id'] ? ' selected' : '') . '>' . e($r['name']) . '</option>';
    }
    echo '</select></label>';
    echo '<label>یادداشت<input name="note" value="' . e($edit['note'] ?? '') . '"></label>';
    echo '</div>';
    echo '<label>کانفیگ‌ها (هر خط یک کانفیگ از سرور اصلی)<textarea name="configs" rows="5" dir="ltr" placeholder="vless://…">' . e($edit['configs'] ?? '') . '</textarea></label>';
    echo '<label class="check"><input type="checkbox" name="enabled" value="1"' . (($edit['enabled'] ?? true) ? ' checked' : '') . '> ' . e(t('active')) . '</label>';
    echo '<button class="btn primary" type="submit">' . e(t('save')) . '</button></form></section>';

    echo '<section class="card"><h2>ساخت گروهی</h2><p class="muted small">هر خط: نام,حجم گیگ,روز — مثال: ali,50,30</p>';
    echo gg_form_open('users_bulk', 'users') . '<textarea name="bulk" rows="3" dir="ltr"></textarea>'
        . '<button class="btn" type="submit">بساز</button></form></section>';

    echo '<section class="card"><h2>فهرست کاربران (' . count($STORE['users']) . ')</h2>';
    $shown = 0;
    foreach ($STORE['users'] as $u) {
        if ($q !== '' && mb_stripos($u['name'], $q) === false) { continue; }
        $shown++;
        $state = gg_user_state($u);
        $left = gg_days_left($u);
        echo '<div class="user-row"><div class="user-main"><strong>' . e($u['name']) . '</strong> '
            . '<span class="state state-' . e($state) . '">' . e(t($state)) . '</span>'
            . '<div class="muted small">' . e($u['used_gb']) . ' / ' . ((float)$u['gb'] > 0 ? e($u['gb']) : '∞') . ' GB · '
            . ($left === null ? '∞ روز' : $left . ' روز مانده') . ' · ' . count(gg_user_configs($u)) . ' کانفیگ</div></div>';
        echo '<div class="user-actions"><button class="btn small" data-copy="' . e(gg_sub_url($u)) . '">' . e(t('copy')) . '</button>';
        echo '<a class="btn small ghost" href="?page=users&edit=' . e($u['id']) . '">' . e(t('edit')) . '</a>';
        echo gg_form_open('user_extend', 'users') . '<input type="hidden" name="id" value="' . e($u['id']) . '"><button class="btn small ghost" type="submit">تمدید</button></form>';
        echo gg_form_open('user_token', 'users') . '<input type="hidden" name="id" value="' . e($u['id']) . '"><button class="btn small ghost" type="submit">لینک جدید</button></form>';
        echo gg_form_open('user_delete', 'users') . '<input type="hidden" name="id" value="' . e($u['id']) . '"><button class="btn small danger" type="submit" data-confirm="حذف شود؟">' . e(t('delete')) . '</button></form>';
        echo '</div></div>';
    }
    if ($shown === 0) { echo '<p class="muted">کاربری نیست.</p>'; }
    echo '</section>';
    gg_layout_end();
}

function gg_page_engine(): void {
    global $STORE;
    gg_layout_start('engine', t('engine'));
    $s = $STORE['settings'];
    $stats = $STORE['engine_stats'] ?? ['sessions' => 0, 'bytes_up' => 0, 'bytes_down' => 0];
    $activeSessions = 0;
    foreach ((@glob(GG_DATA_DIR . '/engine/*.meta') ?: []) as $m) {
        if (@filemtime($m) > time() - (int)($s['engine_max_seconds'] ?? 120) - 60) { $activeSessions++; }
    }
    echo '<h1>' . e(t('engine')) . ' <span class="beta-badge">' . e(t('beta')) . '</span></h1>';
    echo '<p class="warn-box">موتور برای هاست اشتراکی بازنویسی شده: VLESS و Trojan روی '
        . 'XHTTP packet-up با PHP خالص، بدون باینری و بدون روت. ترافیک واقعاً از همین هاست '
        . 'رد می‌شود و آی‌پی خروج، آی‌پی هاست است. خیلی از هاست‌های اشتراکی پروکسی را در '
        . 'قوانینشان ممنوع کرده‌اند و ممکن است حساب را تعلیق کنند؛ برای همین پیش‌فرض خاموش است.</p>';
    echo '<div class="stat-grid wide">';
    echo '<div class="stat"><span>وضعیت موتور</span><strong>'
        . (gg_engine_on() ? 'روشن' : 'خاموش') . '</strong></div>';
    echo '<div class="stat"><span>نشست زنده</span><strong>' . $activeSessions . '</strong></div>';
    echo '<div class="stat"><span>کل نشست‌ها</span><strong>' . (int)$stats['sessions'] . '</strong></div>';
    echo '<div class="stat"><span>ترافیک موتور</span><strong>'
        . e(number_format(((int)$stats['bytes_up'] + (int)$stats['bytes_down']) / 1e9, 3)) . ' GB</strong></div>';
    echo '</div>';
    echo '<section class="card"><h2>تنظیمات موتور</h2>' . gg_form_open('engine_save', 'engine');
    echo '<label class="check"><input type="checkbox" name="engine_enabled" value="1"'
        . (!empty($s['engine_enabled']) ? ' checked' : '') . '> موتور روشن باشد (کانفیگ موتور به اشتراک کاربران فعال اضافه می‌شود)</label>';
    echo '<label class="check"><input type="checkbox" name="engine_block_smtp" value="1"'
        . (($s['engine_block_smtp'] ?? true) ? ' checked' : '') . '> پورت ۲۵ (SMTP) بسته باشد — ضد اسپم</label>';
    echo '<label class="check"><input type="checkbox" name="engine_allow_private" value="1"'
        . (!empty($s['engine_allow_private']) ? ' checked' : '') . '> اجازهٔ مقصد خصوصی/داخلی (خطرناک؛ فقط برای تست)</label>';
    echo '<div class="form-grid">'
        . '<label>حداکثر عمر هر نشست (ثانیه)<input type="number" name="engine_max_seconds" min="10" max="600" value="' . (int)($s['engine_max_seconds'] ?? 120) . '"></label>'
        . '<label>حداکثر نشست هم‌زمان<input type="number" name="engine_max_sessions" min="1" max="500" value="' . (int)($s['engine_max_sessions'] ?? 50) . '"></label>'
        . '<label>حداکثر نشست هر کاربر<input type="number" name="engine_max_per_user" min="1" max="100" value="' . (int)($s['engine_max_per_user'] ?? 10) . '"></label></div>';
    echo '<button class="btn primary" type="submit">' . e(t('save')) . '</button></form></section>';
    echo '<section class="card"><h2>این هاست چه می‌دهد؟</h2>';
    $rows = [
        'PHP' => PHP_VERSION . ' (' . php_sapi_name() . ')',
        'PATH_INFO (engine.php/{نشست})' => isset($_SERVER['PATH_INFO']) ? 'می‌رسد' : 'در این درخواست نیست؛ با کانفیگ واقعی تست کن',
        'stream_socket_client' => function_exists('stream_socket_client') ? 'هست' : 'نیست — موتور کار نمی‌کند',
        'max_execution_time' => (string)ini_get('max_execution_time') . ' ثانیه',
        'پوشهٔ data قابل نوشتن' => is_writable(GG_DATA_DIR) ? 'بله' : 'نه',
        'HTTPS' => (!empty($_SERVER['HTTPS']) && $_SERVER['HTTPS'] !== 'off') ? 'روشن' : 'خاموش — برای کانفیگ واقعی SSL لازم است',
    ];
    foreach ($rows as $k => $v) {
        echo '<div class="row"><span>' . e($k) . '</span><strong>' . e($v) . '</strong></div>';
    }
    echo '<p class="muted small">هر نشست زنده حدود ۲ worker PHP می‌خواهد: یکی دان‌لینک را '
        . 'تا پایان نگه می‌دارد و بسته‌های آپ‌لینک به worker آزاد دوم نیاز دارند؛ پس سقف '
        . 'واقعی هم‌زمانی حدود نصف سقف worker هاست است و استخر تمام‌شده بسته‌ها را گیر '
        . 'می‌اندازد. اگر هاست درخواست بلند را بکشد، نشست قطع می‌شود و اپ باید دوباره '
        . 'وصل شود.</p></section>';
    echo '<section class="card"><h2>کانفیگ موتور کاربران</h2>';
    if (!gg_engine_on()) { echo '<p class="muted">موتور خاموش است؛ کانفیگ‌ها بعد از روشن‌کردن ساخته و به اشتراک اضافه می‌شوند.</p>'; }
    foreach ($STORE['users'] as $u) {
        if (gg_user_state($u) !== 'active') { continue; }
        $cfg = gg_engine_config($u);
        echo '<div class="row"><span>' . e($u['name']) . '</span>'
            . '<button class="btn small" data-copy="' . e($cfg) . '">کپی کانفیگ موتور</button></div>'
            . '<code class="once" dir="ltr">' . e($cfg) . '</code>';
    }
    echo '</section><section class="card"><h2>محدودیت‌های صادقانه موتور</h2><ul class="limits">'
        . '<li>فقط TCP؛ UDP و DNS خام رد می‌شود (در اپ DNS روی TCP یا DoH بگذار).</li>'
        . '<li>REALITY و WebSocket خام و Kill Switch و جلوگیری از نشت DNS روی PHP اشتراکی ممکن نیست.</li>'
        . '<li>هر نشست هم‌زمان حدود ۲ worker PHP می‌خواهد (دان‌لینک + آپ‌لینک).</li>'
        . '<li>سرعت و پایداری به هاست بستگی دارد؛ برای فروش جدی جای سرور اصلی را نمی‌گیرد.</li>'
        . '<li>مصرف موتور واقعی شمرده و از حجم کاربر کم می‌شود؛ مقصد خصوصی و SMTP پیش‌فرض بسته‌اند.</li>'
        . '<li>بتا است؛ اول با یک کاربر تست کن، بعد به بقیه بده.</li></ul></section>';
    gg_layout_end();
}
function gg_page_routes(): void {
    global $STORE;
    gg_layout_start('routes', t('routes'));
    echo '<h1>' . e(t('routes')) . '</h1><p class="muted">مسیر یعنی یک دسته کانفیگ آماده که به چند کاربر وصل می‌شود؛ کانفیگ شخصی کاربر هم به آن اضافه می‌شود.</p>';
    echo '<section class="card"><h2>مسیر جدید</h2>' . gg_form_open('route_save', 'routes');
    echo '<label>' . e(t('name')) . '<input name="name" required></label>';
    echo '<label>کانفیگ‌ها<textarea name="configs" rows="5" dir="ltr" placeholder="vless://…"></textarea></label>';
    echo '<label>یادداشت<input name="note"></label><button class="btn primary" type="submit">' . e(t('save')) . '</button></form></section>';
    echo '<section class="card"><h2>مسیرها (' . count($STORE['routes']) . ')</h2>';
    foreach ($STORE['routes'] as $r) {
        $n = count(array_filter($STORE['users'], function ($u) use ($r) { return ($u['route_id'] ?? '') === $r['id']; }));
        echo '<div class="row"><span><strong>' . e($r['name']) . '</strong> <span class="muted small">'
            . count(gg_config_lines((string)$r['configs'])) . ' کانفیگ · ' . $n . ' کاربر</span></span>';
        echo gg_form_open('route_delete', 'routes') . '<input type="hidden" name="id" value="' . e($r['id']) . '">'
            . '<button class="btn small danger" type="submit" data-confirm="حذف شود؟">' . e(t('delete')) . '</button></form></div>';
    }
    if (!$STORE['routes']) { echo '<p class="muted">مسیری نیست.</p>'; }
    echo '</section>';
    gg_layout_end();
}
function gg_page_exits(): void {
    global $STORE;
    gg_layout_start('exits', t('exits'));
    echo '<h1>' . e(t('exits')) . '</h1>';
    echo '<p class="warn-box">روی هاست اشتراکی ترافیک کاربر به این خروجی‌ها وصل نمی‌شود (موتور و مسیریابی نیست). اینجا فقط ثبت، تست پاسخ‌گویی و مدیریت خروجی‌هاست؛ اتصال واقعی روی سرور اصلی Grandgetta انجام می‌شود. خروجی Firefox فقط مصرف شخصی است، فروش و اشتراک آن مجاز نیست.</p>';
    echo '<section class="card"><h2>خروجی جدید</h2>' . gg_form_open('exit_save', 'exits');
    echo '<div class="form-grid"><label>' . e(t('name')) . '<input name="name" required></label>';
    echo '<label>نوع<select name="type">';
    foreach (['socks5', 'http', 'ssh', 'warp', 'tor', 'vpngate', 'webrtc', 'firefox-personal'] as $ty) {
        echo '<option value="' . $ty . '">' . $ty . '</option>';
    }
    echo '</select></label><label>نشانی<input name="address" dir="ltr" required placeholder="host.example.com"></label>';
    echo '<label>پورت<input type="number" name="port" value="1080" min="1" max="65535"></label></div>';
    echo '<label class="check"><input type="checkbox" name="enabled" value="1" checked> ' . e(t('active')) . '</label>';
    echo '<button class="btn primary" type="submit">' . e(t('save')) . '</button></form></section>';
    echo '<section class="card"><h2>خروجی‌ها (' . count($STORE['exits']) . ')</h2>';
    foreach ($STORE['exits'] as $x) {
        $ok = $x['last_ok'] ?? null;
        echo '<div class="row"><span><strong>' . e($x['name']) . '</strong> <span class="muted small" dir="ltr">'
            . e($x['type']) . '://' . e($x['address']) . ':' . e($x['port']) . '</span> '
            . ($ok === null ? '<span class="muted small">تست نشده</span>' : ($ok ? '<span class="state state-active">پاسخ داد</span>' : '<span class="state state-expired">پاسخ نداد</span>'))
            . '</span><span class="user-actions">';
        echo gg_form_open('exit_check', 'exits') . '<input type="hidden" name="id" value="' . e($x['id']) . '"><button class="btn small" type="submit">تست</button></form>';
        echo gg_form_open('exit_delete', 'exits') . '<input type="hidden" name="id" value="' . e($x['id']) . '"><button class="btn small danger" type="submit" data-confirm="حذف شود؟">' . e(t('delete')) . '</button></form>';
        echo '</span></div>';
    }
    if (!$STORE['exits']) { echo '<p class="muted">خروجی‌ای نیست.</p>'; }
    echo '</section>';
    gg_layout_end();
}
function gg_page_vpngate(): void {
    gg_layout_start('vpngate', t('vpngate'));
    echo '<h1>' . e(t('vpngate')) . '</h1>';
    echo '<p class="warn-box">VPNGate داوطلب‌های غریبه‌اند؛ ترافیک از رایانهٔ یک غریبه رد می‌شود، پس برای کار حساس و رمزها مناسب نیست. روی هاست اشتراکی اتصال OpenVPN و مسیریابی کاربر ممکن نیست؛ اینجا فقط فهرست داوطلب‌ها و فایل اتصال را می‌گیری تا روی سرور اصلی یا دستگاه خودت استفاده کنی.</p>';
    echo '<section class="card">' . gg_form_open('vpngate_fetch', 'vpngate')
        . '<button class="btn primary" type="submit">گرفتن فهرست داوطلب‌ها</button></form>';
    $list = $_SESSION['vpngate'] ?? [];
    if ($list) {
        echo '<div class="table-wrap"><table><thead><tr><th>کشور</th><th>میزبان</th><th>پینگ</th><th>نشست</th><th>فایل</th></tr></thead><tbody>';
        foreach ($list as $i => $v) {
            echo '<tr><td>' . e($v['country']) . '</td><td dir="ltr">' . e($v['host']) . '</td><td>' . e($v['ping']) . '</td><td>' . e($v['sessions']) . '</td>';
            echo '<td><a class="btn small" href="?vpngate_ovpn=' . $i . '&csrf=' . gg_csrf() . '">دانلود .ovpn</a></td></tr>';
        }
        echo '</tbody></table></div>';
    }
    echo '</section>';
    gg_layout_end();
}
function gg_page_proxy(): void {
    global $STORE;
    gg_layout_start('proxy', t('proxy'));
    $p = $STORE['proxy'];
    echo '<h1>' . e(t('proxy')) . '</h1>';
    echo '<p class="warn-box">پروکسی اینجا فقط تست می‌شود و آی‌پی خروجش دیده می‌شود؛ ترافیک کاربران روی هاست اشتراکی به آن وصل نمی‌شود. رمز پروکسی هیچ‌وقت در پنل نمایش داده نمی‌شود.</p>';
    echo '<section class="card">' . gg_form_open('proxy_save', 'proxy');
    echo '<div class="form-grid"><label>نوع<select name="type">'
        . '<option value="socks5"' . ($p['type'] === 'socks5' ? ' selected' : '') . '>SOCKS5</option>'
        . '<option value="http"' . ($p['type'] === 'http' ? ' selected' : '') . '>HTTP</option></select></label>';
    echo '<label>میزبان<input name="host" dir="ltr" value="' . e($p['host']) . '"></label>';
    echo '<label>پورت<input type="number" name="port" value="' . e($p['port']) . '"></label>';
    echo '<label>نام کاربری<input name="user" dir="ltr" value="' . e($p['user']) . '"></label>';
    echo '<label>رمز (خالی = بدون تغییر)<input type="password" name="pass" autocomplete="new-password"></label></div>';
    echo '<button class="btn primary" type="submit">' . e(t('save')) . '</button></form>';
    echo gg_form_open('proxy_test', 'proxy') . '<button class="btn" type="submit">تست واقعی پروکسی</button></form>';
    if (!empty($p['last'])) {
        echo '<p class="' . (!empty($p['last']['ok']) ? 'ok-text' : 'err-text') . '">آخرین تست: ' . e($p['last']['info']) . '</p>';
    }
    echo '</section>';
    gg_layout_end();
}
function gg_page_sponsor(): void {
    global $STORE;
    gg_layout_start('sponsor', t('sponsor'));
    echo '<h1>' . e(t('sponsor')) . '</h1>';
    echo '<p class="muted">حداکثر ۱۰ اسپانسر، چرخش ساعتی، برچسب «اسپانسر» همیشه دیده می‌شود، فقط لینک https، آمار فقط کلی و بدون ردیابی کاربر. پیش‌فرض خاموش است تا خودت روشنش کنی.</p>';
    echo '<div class="stat-grid"><div class="stat"><span>نمایش اسپانسر</span><strong>' . (int)$STORE['counters']['sponsor_views'] . '</strong></div>'
        . '<div class="stat"><span>کلیک</span><strong>' . (int)$STORE['counters']['sponsor_clicks'] . '</strong></div>'
        . '<div class="stat"><span>گزارش نامناسب</span><strong>' . (int)$STORE['counters']['reports'] . '</strong></div></div>';
    echo '<section class="card"><h2>اسپانسر جدید</h2>' . gg_form_open('sponsor_save', 'sponsor');
    echo '<div class="form-grid"><label>' . e(t('name')) . '<input name="name" required></label>';
    echo '<label>لینک https<input name="url" dir="ltr" placeholder="https://…"></label>';
    echo '<label>عکس https (اختیاری)<input name="image" dir="ltr" placeholder="https://…"></label></div>';
    echo '<label>متن<input name="text"></label>';
    echo '<label>کانفیگ اسپانسری (اختیاری؛ به اشتراک اضافه می‌شود)<input name="config" dir="ltr" placeholder="vless://…#Sponsor"></label>';
    echo '<label class="check"><input type="checkbox" name="enabled" value="1"> ' . e(t('active')) . '</label>';
    echo '<button class="btn primary" type="submit">' . e(t('save')) . '</button></form></section>';
    echo '<section class="card"><h2>اسپانسرها (' . count($STORE['sponsors']) . ' / ۱۰)</h2>';
    foreach ($STORE['sponsors'] as $s) {
        echo '<div class="row"><span><span class="sponsor-label">اسپانسر</span> <strong>' . e($s['name']) . '</strong> '
            . '<span class="muted small">' . e($s['text']) . '</span> '
            . (!empty($s['enabled']) ? '<span class="state state-active">' . e(t('active')) . '</span>' : '<span class="state state-disabled">' . e(t('disabled')) . '</span>')
            . '</span>';
        echo gg_form_open('sponsor_delete', 'sponsor') . '<input type="hidden" name="id" value="' . e($s['id']) . '"><button class="btn small danger" type="submit" data-confirm="حذف شود؟">' . e(t('delete')) . '</button></form></div>';
    }
    if (!$STORE['sponsors']) { echo '<p class="muted">اسپانسری نیست.</p>'; }
    echo '</section>';
    echo '<section class="card"><h2>اشتراک رایگان اسپانسری</h2>' . gg_form_open('sponsor_free_user', 'sponsor');
    echo '<div class="form-grid"><label>حجم (GB)<input type="number" name="gb" value="5" step="0.1" min="0"></label>'
        . '<label>روز<input type="number" name="days" value="7" min="1"></label></div>';
    echo '<label>کانفیگ‌ها<textarea name="configs" rows="3" dir="ltr"></textarea></label>';
    echo '<button class="btn primary" type="submit">بساز و لینک بده</button></form></section>';
    echo '<section class="card"><h2>شبیه‌ساز درآمد</h2><p class="muted small">عددها فرضی‌اند و قول درآمد نیستند.</p>';
    echo '<div class="form-grid"><label>کاربر در ماه<input type="number" id="sim-users" value="100"></label>'
        . '<label>قیمت هر کاربر (تومان)<input type="number" id="sim-price" value="50000"></label>'
        . '<label>درصد خرید<input type="number" id="sim-rate" value="10"></label></div>';
    echo '<p>برآورد ماهانه: <strong id="sim-out">—</strong> تومان</p></section>';
    gg_layout_end();
}
function gg_page_rescue(): void {
    global $STORE;
    gg_layout_start('rescue', t('rescue'));
    $r = $STORE['rescue'];
    echo '<h1>' . e(t('rescue')) . '</h1>';
    echo '<p class="warn-box">نجات در نسخهٔ هاست اشتراکی فقط در سطح پنل است: دعوت یک‌بارمصرف ۱۵ دقیقه‌ای، فقط هش توکن ذخیره می‌شود و پنل پشتیبان می‌تواند زنده‌بودن را خبر بدهد. جابه‌جایی خودکار ترافیک VPN روی هاست اشتراکی ممکن نیست.</p>';
    echo '<section class="card"><p>وضعیت: <strong>' . (!empty($r['enabled']) ? 'روشن' : 'خاموش') . '</strong>'
        . ' · آخرین خبر زنده‌بودن: ' . ((int)($r['last_ping'] ?? 0) > 0 ? gg_fmt_date((int)$r['last_ping']) : '—')
        . (!empty($r['peer']) ? ' · ' . e($r['peer']) : '') . '</p>';
    echo gg_form_open('rescue_invite', 'rescue') . '<button class="btn primary" type="submit">ساخت دعوت نجات (۱۵ دقیقه)</button></form>';
    echo gg_form_open('rescue_off', 'rescue') . '<button class="btn danger" type="submit">خاموش و باطل کن</button></form>';
    echo '<p class="muted small" dir="ltr">POST ?rescue_ping=1 &nbsp; token=… &nbsp; peer=name</p></section>';
    gg_layout_end();
}
function gg_page_agent(): void {
    global $STORE;
    gg_layout_start('agent', t('agent'));
    echo '<h1>' . e(t('agent')) . '</h1>';
    echo '<p class="muted">دستیار روی سرور تو نیست؛ توکن محدود می‌سازی، دستیار هرجا که هست با آن به API وصل می‌شود و هیچ مصرفی روی هاست ندارد. خاموش‌کردن ماژول، همهٔ توکن‌ها را از کار می‌اندازد. توکن فقط یک بار دیده می‌شود و فقط هش آن ذخیره می‌شود.</p>';
    echo '<section class="card"><h2>توکن جدید</h2>' . gg_form_open('agent_token', 'agent');
    echo '<div class="form-grid"><label>' . e(t('name')) . '<input name="name" required></label>'
        . '<label>دسترسی<select name="scope"><option value="read">فقط خواندن</option><option value="write">خواندن و نوشتن</option></select></label></div>';
    echo '<button class="btn primary" type="submit">بساز</button></form>';
    echo '<p class="muted small" dir="ltr">GET ?api=status · GET ?api=users · POST ?api=users &nbsp; Authorization: Bearer TOKEN</p></section>';
    echo '<section class="card"><h2>توکن‌ها</h2>';
    foreach ($STORE['agent']['tokens'] as $tok) {
        echo '<div class="row"><span><strong>' . e($tok['name']) . '</strong> <span class="muted small">' . e($tok['scope'])
            . ' · ساخته ' . gg_fmt_date((int)$tok['created']) . ' · آخرین استفاده ' . ((int)$tok['last_used'] > 0 ? gg_fmt_date((int)$tok['last_used']) : '—') . '</span></span>';
        echo gg_form_open('agent_revoke', 'agent') . '<input type="hidden" name="id" value="' . e($tok['id']) . '"><button class="btn small danger" type="submit">باطل کن</button></form></div>';
    }
    if (!$STORE['agent']['tokens']) { echo '<p class="muted">توکنی نیست.</p>'; }
    echo '</section><section class="card"><h2>گزارش فعالیت دستیار</h2>';
    foreach (array_slice($STORE['agent']['log'], 0, 15) as $l) {
        echo '<div class="row"><span>' . e($l['token']) . ' — ' . e($l['action']) . '</span><span class="muted small">' . gg_fmt_date((int)$l['t']) . '</span></div>';
    }
    if (!$STORE['agent']['log']) { echo '<p class="muted">فعالیتی نیست.</p>'; }
    echo '</section>';
    gg_layout_end();
}
function gg_page_charts(): void {
    global $STORE;
    gg_layout_start('charts', t('charts'));
    echo '<h1>' . e(t('charts')) . '</h1>';
    $states = ['active' => 0, 'expired' => 0, 'disabled' => 0, 'volume' => 0];
    foreach ($STORE['users'] as $u) { $states[gg_user_state($u)]++; }
    $max = max(1, max($states));
    echo '<section class="card"><h2>کاربران بر اساس وضعیت</h2>';
    foreach ($states as $k => $v) {
        echo '<div class="bar-row"><span>' . e(t($k)) . '</span><div class="bar"><i style="width:' . ($v / $max * 100) . '%"></i></div><strong>' . $v . '</strong></div>';
    }
    echo '</section><section class="card"><h2>بیشترین مصرف</h2>';
    $sorted = $STORE['users'];
    usort($sorted, function ($a, $b) { return (float)$b['used_gb'] <=> (float)$a['used_gb']; });
    $maxUsed = max(0.1, (float)($sorted[0]['used_gb'] ?? 0));
    foreach (array_slice($sorted, 0, 10) as $u) {
        echo '<div class="bar-row"><span>' . e($u['name']) . '</span><div class="bar"><i style="width:'
            . ((float)$u['used_gb'] / $maxUsed * 100) . '%"></i></div><strong>' . e($u['used_gb']) . ' GB</strong></div>';
    }
    if (!$sorted) { echo '<p class="muted">کاربری نیست.</p>'; }
    echo '<p class="muted small">مصرف موتور PHP واقعی شمرده می‌شود؛ مصرف کانفیگ‌های سرور اصلی را مدیر یا سرور اصلی ثبت می‌کند.</p></section>';
    gg_layout_end();
}

function gg_page_settings(): void {
    global $STORE;
    gg_layout_start('settings', t('settings'));
    $s = $STORE['settings'];
    echo '<h1>' . e(t('settings')) . '</h1>';
    echo '<section class="card">' . gg_form_open('settings_save', 'settings');
    echo '<div class="form-grid"><label>نام پنل<input name="title" value="' . e($s['title']) . '"></label>';
    echo '<label>زبان<select name="lang">';
    foreach (['fa' => 'فارسی', 'en' => 'English', 'ru' => 'Русский'] as $k => $v) {
        echo '<option value="' . $k . '"' . ($s['lang'] === $k ? ' selected' : '') . '>' . $v . '</option>';
    }
    echo '</select></label><label>پوسته<select name="theme">'
        . '<option value="light"' . ($s['theme'] === 'light' ? ' selected' : '') . '>روشن</option>'
        . '<option value="dark"' . ($s['theme'] === 'dark' ? ' selected' : '') . '>تاریک</option></select></label>';
    echo '<label>لینک حمایت https<input name="support_url" dir="ltr" value="' . e($s['support_url']) . '"></label></div>';
    echo '<h2>ماژول‌ها</h2><p class="muted small">هر ماژول خاموش یعنی بدون نمایش و بدون مصرف؛ داده‌اش پاک نمی‌شود.</p><div class="module-grid">';
    foreach (array_keys($s['modules']) as $m) {
        echo '<label class="check"><input type="checkbox" name="module_' . e($m) . '" value="1"'
            . (!empty($s['modules'][$m]) ? ' checked' : '') . '> ' . e(t($m)) . '</label>';
    }
    echo '</div><button class="btn primary" type="submit">' . e(t('save')) . '</button></form></section>';
    echo '<section class="card"><h2>هدف پنل</h2><p class="muted">هدف فعلی: <strong>'
        . e(gg_goals()[$s['goal'] ?? '']['fa'] ?? 'انتخاب نشده') . '</strong></p>'
        . '<a class="btn" href="?page=goal">تغییر هدف</a></section>';
    echo '<section class="card"><h2>رمز مدیر</h2>' . gg_form_open('password_change', 'settings')
        . '<label>رمز فعلی<input type="password" name="current_password" required autocomplete="current-password"></label>'
        . '<label>رمز جدید<input type="password" name="password" minlength="8" required autocomplete="new-password"></label>'
        . '<button class="btn" type="submit">عوض کن</button></form></section>';
    gg_layout_end();
}
function gg_page_backup(): void {
    gg_layout_start('backup', t('backup'));
    echo '<h1>' . e(t('backup')) . '</h1>';
    echo '<section class="card"><h2>گرفتن پشتیبان</h2><p class="muted">همهٔ کاربران، مسیرها، اسپانسرها و تنظیمات در یک فایل JSON. فایل پشتیبان مثل رمز عبور است؛ جایی امن نگهش دار.</p>'
        . '<a class="btn primary" href="?backup_download=1&csrf=' . gg_csrf() . '">دانلود پشتیبان</a></section>';
    echo '<section class="card"><h2>بازیابی</h2><p class="muted">رمز مدیر فعلی حفظ می‌شود و بقیه از فایل می‌آید.</p>'
        . '<form method="post" enctype="multipart/form-data"><input type="hidden" name="csrf" value="' . gg_csrf() . '">'
        . '<input type="hidden" name="action" value="backup_import"><input type="hidden" name="page" value="backup">'
        . '<label>فایل پشتیبان<input type="file" name="backup" accept=".json,application/json"></label>'
        . '<button class="btn" type="submit" data-confirm="بازیابی شود؟ دادهٔ فعلی جایگزین می‌شود.">بازیابی کن</button></form></section>';
    gg_layout_end();
}
function gg_page_health(): void {
    global $STORE;
    gg_layout_start('health', t('health'));
    echo '<h1>' . e(t('health')) . '</h1>';
    $rows = [
        'نسخهٔ Grandgetta C' => GG_VERSION . ' (BETA)',
        'PHP' => PHP_VERSION . (version_compare(PHP_VERSION, '8.0', '>=') ? '' : ' — کمتر از ۸؛ از cPanel نسخهٔ PHP را بالا ببر'),
        'curl' => function_exists('curl_init') ? 'هست' : 'نیست (تست پروکسی محدود می‌شود)',
        'openssl' => extension_loaded('openssl') ? 'هست' : 'نیست',
        'json' => extension_loaded('json') ? 'هست' : 'نیست',
        'پوشهٔ data قابل نوشتن' => is_writable(GG_DATA_DIR) ? 'بله' : 'نه — مجوز پوشهٔ data را در cPanel درست کن',
        'HTTPS' => (!empty($_SERVER['HTTPS']) && $_SERVER['HTTPS'] !== 'off') ? 'روشن' : 'خاموش — از cPanel گواهی SSL بگیر',
        'حافظهٔ مجاز' => (string)ini_get('memory_limit'),
        'کاربران' => (string)count($STORE['users']),
        'ذخیره‌سازی' => 'JSON در پوشهٔ data (بدون نیاز به دیتابیس)',
    ];
    echo '<section class="card">';
    foreach ($rows as $k => $v) {
        echo '<div class="row"><span>' . e($k) . '</span><strong>' . e($v) . '</strong></div>';
    }
    echo '</section><section class="card"><h2>محدودیت‌های صادقانه هاست اشتراکی</h2><ul class="limits">'
        . '<li>باینری Xray/sing-box اینجا اجرا نمی‌شود؛ موتور PHP بتا (VLESS روی XHTTP، فقط TCP) جای آن بازنویسی شده و پیش‌فرض خاموش است.</li>'
        . '<li>Kill Switch و جلوگیری از نشت DNS و UDP روی PHP اشتراکی ممکن نیست.</li>'
        . '<li>مصرف موتور PHP واقعی شمرده می‌شود؛ مصرف کانفیگ‌های سرور اصلی را مدیر یا سرور اصلی ثبت می‌کند.</li>'
        . '<li>VPNGate و پروکسی و خروجی‌ها فقط ثبت و تست می‌شوند، به ترافیک وصل نیستند.</li>'
        . '<li>اگر هاست خروجی اینترنت را ببندد، فهرست VPNGate و تست پروکسی کار نمی‌کند.</li>'
        . '<li>این نسخه بتا است؛ قبل از استفادهٔ جدی پشتیبان بگیر.</li></ul></section>';
    gg_layout_end();
}
function gg_page_help(): void {
    gg_layout_start('help', t('help'));
    echo '<h1>' . e(t('help')) . '</h1><section class="card"><ol class="help-list">'
        . '<li>در cPanel یک زیردامنه یا پوشه بساز و فایل‌های Grandgetta C را همان‌جا آپلود و Extract کن.</li>'
        . '<li>نسخهٔ PHP را روی ۸ یا بالاتر بگذار و برای دامنه SSL روشن کن.</li>'
        . '<li>نشانی پنل را باز کن، رمز مدیر بساز و هدف پنل را انتخاب کن.</li>'
        . '<li>از سرور اصلی‌ات کانفیگ بگیر و در بخش کاربران یا مسیرها بچسبان.</li>'
        . '<li>لینک اشتراک هر کاربر را بفرست؛ در مرورگر صفحهٔ اشتراک و در اپ‌ها کانفیگ‌ها باز می‌شود.</li>'
        . '<li>مرتب از بخش پشتیبان فایل بگیر.</li></ol>'
        . '<p class="muted">' . e(t('shared_note')) . '</p>'
        . '<p><a href="https://github.com/tastk90/grandgetta" target="_blank" rel="noopener">Grandgetta اصلی روی گیت‌هاب</a> — نسخهٔ کامل برای سرور و VPS.</p></section>';
    gg_layout_end();
}

/* ---------- router ---------- */
if (gg_handle_misc()) { exit; }
if (isset($_GET['sub'])) { gg_handle_sub((string)$_GET['sub']); }
if (isset($_GET['api'])) { gg_handle_api((string)$_GET['api']); }
if (isset($_GET['vpngate_ovpn'])) {
    if (!gg_is_admin() || !hash_equals(gg_csrf(), (string)($_GET['csrf'] ?? ''))) {
        http_response_code(403); exit;
    }
    gg_security_headers();
    $list = $_SESSION['vpngate'] ?? [];
    $i = (int)$_GET['vpngate_ovpn'];
    if (!isset($list[$i])) { http_response_code(404); exit; }
    header('Content-Type: application/x-openvpn-profile');
    header('Content-Disposition: attachment; filename="vpngate-' . preg_replace('/[^A-Za-z0-9.-]/', '', $list[$i]['host']) . '.ovpn"');
    echo base64_decode((string)$list[$i]['ovpn']);
    exit;
}
if (isset($_GET['backup_download'])) {
    if (!gg_is_admin() || !hash_equals(gg_csrf(), (string)($_GET['csrf'] ?? ''))) {
        http_response_code(403); exit;
    }
    gg_security_headers();
    $copy = $STORE;
    unset($copy['admin']['hash'], $copy['login_fails']);
    header('Content-Type: application/json');
    header('Content-Disposition: attachment; filename="grandgetta-c-backup-' . date('Ymd') . '.json"');
    echo json_encode($copy, JSON_UNESCAPED_UNICODE | JSON_PRETTY_PRINT);
    exit;
}
gg_handle_action();
$page = (string)($_GET['page'] ?? 'dashboard');
if (empty($STORE['admin']['hash'])) { gg_page_setup(); exit; }
if (!gg_is_admin()) { gg_page_login(); exit; }
if ($page === 'goal' || empty($STORE['settings']['goal'])) { gg_page_goal(); exit; }
switch ($page) {
    case 'users': gg_page_users(); break;
    case 'routes': gg_module_on('routes') ? gg_page_routes() : gg_page_dashboard(); break;
    case 'engine': gg_module_on('engine') ? gg_page_engine() : gg_page_dashboard(); break;
    case 'exits': gg_module_on('exits') ? gg_page_exits() : gg_page_dashboard(); break;
    case 'vpngate': gg_module_on('vpngate') ? gg_page_vpngate() : gg_page_dashboard(); break;
    case 'proxy': gg_module_on('proxy') ? gg_page_proxy() : gg_page_dashboard(); break;
    case 'sponsor': gg_module_on('sponsor') ? gg_page_sponsor() : gg_page_dashboard(); break;
    case 'rescue': gg_module_on('rescue') ? gg_page_rescue() : gg_page_dashboard(); break;
    case 'agent': gg_module_on('agent') ? gg_page_agent() : gg_page_dashboard(); break;
    case 'charts': gg_module_on('charts') ? gg_page_charts() : gg_page_dashboard(); break;
    case 'settings': gg_page_settings(); break;
    case 'backup': gg_page_backup(); break;
    case 'health': gg_page_health(); break;
    case 'help': gg_page_help(); break;
    default: gg_page_dashboard();
}
