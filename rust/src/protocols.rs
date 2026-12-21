//! Protocol parity (Slice E): the full 18-protocol inbound table for
//! the standalone Grandgetta panel.
//!
//! Before this module the standalone panel (Rust `serve` + sing-box
//! user/sandbox mode) served exactly one inbound — VLESS — and the
//! subscription was one plain VLESS link. The full install delegates
//! inbounds to the bundled 3x-ui/Xray panel, whose bootstrap matrix
//! covered Reality/XHTTP/gRPC/Trojan/SS2022/Hysteria2/WireGuard/
//! SOCKS/HTTP/MTProto; VMess, ShadowTLS, AnyTLS, NaiveProxy, MASQUE,
//! AmneziaWG, TUN, Mixed and Tunnel had no Grandgetta creation path,
//! and TUIC was client-export only.
//!
//! `grandgetta protocols gen` writes, from the panel user list:
//!   sing-box.json      server config (sing-box 1.14.9 pinned) with
//!                      one inbound per enabled protocol, per-user
//!                      credentials, only for ACTIVE users (cap /
//!                      expiry / disabled users are excluded, so
//!                      enforcement survives engine restarts);
//!   xray-masque.json   MASQUE server (Xray 26.11.9 pinned; sing-box
//!                      1.14 has no MASQUE server, that lands in
//!                      sing-box 1.15) with loopback stats API;
//!   amneziawg/awg0.conf + per-user client .conf (AmneziaWG has no
//!                      official release binary: kernel module or
//!                      amneziawg-go built from source, on demand);
//!   mtproto.env        mtg FakeTLS secret/port (download-on-demand);
//!   users/<name>/      links.txt, sing-box.json (client), clash.yaml,
//!                      wireguard.conf, amneziawg.conf,
//!                      masque-client.json (Xray) as applicable;
//!   summary.json       masked summary (ports, warnings, enforcement)
//!                      — never any credential;
//!   state.json         persisted per-user/server credentials, 0600.
//!
//! Counting honesty: the official sing-box build has no v2ray_api,
//! so per-user traffic counting is NOT available for sing-box
//! inbounds; cap/expiry enforcement there is exclusion on regen
//! (run gen after engine-sync folds counters from engines that do
//! count). Xray MASQUE counts per user via its stats API. WireGuard
//! peers count via `wg show <iface> transfer`; AmneziaWG via
//! `awg show`. MTProto (mtg simple-run) and Tunnel (direct) have no
//! per-user identity at all. Every surface (UI, docs, summary.json)
//! states this plainly instead of implying a cap that cannot run.
//!
//! New/heavy protocols default OFF (toggles + gen enable list);
//! a disabled protocol generates nothing and costs zero RAM.

use crate::helpers::{arr_str, obj, parse_json, write_secret_file, J};
use crate::traffic::user_active;
use std::path::{Path, PathBuf};

pub struct Proto {
    pub id: &'static str,
    pub name: &'static str,
    pub group: &'static str,
    pub engine: &'static str,
    pub transport: &'static str,
    pub needs_udp: bool,
    pub needs_cert: bool,
    pub needs_root: bool,
    pub default_on: bool,
    pub port_offset: u16,
    pub counting: &'static str,
    pub counting_fa: &'static str,
    pub counting_ru: &'static str,
    pub exports: &'static str,
    pub note_fa: &'static str,
}

const SB_COUNT: &str = "no per-user counting on official sing-box (no v2ray_api); cap/expiry enforced by exclusion on regen";
const SB_COUNT_FA: &str = "شمارش جدا برای هر کاربر روی sing-box رسمی نیست (v2ray_api ندارد)؛ سقف حجم و انقضا هنگام بازسازی کانفیگ، با حذف کاربر تمام‌شده، اعمال می‌شود";
const SB_COUNT_RU: &str = "нет поимённого учёта трафика в официальном sing-box (нет v2ray_api); лимит и срок применяются при перегенерации — исчерпавший пользователь исключается";
pub const PROTOCOLS: &[Proto] = &[
    Proto { id: "vless", name: "VLESS + Reality", group: "proxy", engine: "sing-box / Xray", transport: "TCP", needs_udp: false, needs_cert: false, needs_root: false, default_on: true, port_offset: 0, counting: SB_COUNT, counting_fa: SB_COUNT_FA, counting_ru: SB_COUNT_RU, exports: "link, sing-box, Clash", note_fa: "کانفیگ اصلی؛ Reality بدون نیاز به دامنه و گواهی" },
    Proto { id: "vmess", name: "VMess", group: "proxy", engine: "sing-box / Xray", transport: "TCP", needs_udp: false, needs_cert: false, needs_root: false, default_on: false, port_offset: 1, counting: SB_COUNT, counting_fa: SB_COUNT_FA, counting_ru: SB_COUNT_RU, exports: "link, sing-box, Clash", note_fa: "AEAD؛ با گواهی TLS هم می‌شود، بدون آن هم رمزنگاری خودش را دارد" },
    Proto { id: "trojan", name: "Trojan", group: "proxy", engine: "sing-box / Xray", transport: "TCP/TLS", needs_udp: false, needs_cert: true, needs_root: false, default_on: true, port_offset: 2, counting: SB_COUNT, counting_fa: SB_COUNT_FA, counting_ru: SB_COUNT_RU, exports: "link, sing-box, Clash", note_fa: "TLS لازم دارد؛ دامنه و گواهی معتبر" },
    Proto { id: "shadowsocks", name: "Shadowsocks 2022", group: "proxy", engine: "sing-box / Xray", transport: "TCP+UDP", needs_udp: false, needs_cert: false, needs_root: false, default_on: true, port_offset: 3, counting: SB_COUNT, counting_fa: SB_COUNT_FA, counting_ru: SB_COUNT_RU, exports: "link, sing-box, Clash", note_fa: "2022-blake3، چندکاربره با کلید سرور + کلید هر کاربر" },
    Proto { id: "shadowtls", name: "ShadowTLS v3", group: "tls-camouflage", engine: "sing-box", transport: "TCP", needs_udp: false, needs_cert: false, needs_root: false, default_on: false, port_offset: 4, counting: SB_COUNT, counting_fa: SB_COUNT_FA, counting_ru: SB_COUNT_RU, exports: "sing-box, Clash (plugin)", note_fa: "دست‌دادن TLS را از سایت واقعی قرض می‌گیرد؛ پشتش Shadowsocks 2022 لوکال است؛ لینک اشتراک استاندارد ندارد" },
    Proto { id: "anytls", name: "AnyTLS", group: "tls-camouflage", engine: "sing-box", transport: "TCP/TLS", needs_udp: false, needs_cert: true, needs_root: false, default_on: false, port_offset: 5, counting: SB_COUNT, counting_fa: SB_COUNT_FA, counting_ru: SB_COUNT_RU, exports: "link, sing-box, Clash", note_fa: "TLS لازم دارد؛ پدینگ برای پنهان‌کردن طول بسته‌ها" },
    Proto { id: "naive", name: "NaiveProxy", group: "tls-camouflage", engine: "sing-box", transport: "TCP/TLS (HTTP/2)", needs_udp: false, needs_cert: true, needs_root: false, default_on: false, port_offset: 6, counting: SB_COUNT, counting_fa: SB_COUNT_FA, counting_ru: SB_COUNT_RU, exports: "link (naive+https), sing-box", note_fa: "شبیه HTTPS معمولی؛ گواهی معتبر لازم است، کلاینت‌ها محدودند (sing-box/NaiveProxy)" },
    Proto { id: "hysteria2", name: "Hysteria2", group: "udp-quic", engine: "sing-box / Xray", transport: "UDP/QUIC", needs_udp: true, needs_cert: true, needs_root: false, default_on: true, port_offset: 7, counting: SB_COUNT, counting_fa: SB_COUNT_FA, counting_ru: SB_COUNT_RU, exports: "link, sing-box, Clash", note_fa: "سریع روی لینک‌های پراتلاف؛ UDP و گواهی لازم دارد؛ روی NAT بدون UDP کار نمی‌کند" },
    Proto { id: "tuic", name: "TUIC v5", group: "udp-quic", engine: "sing-box", transport: "UDP/QUIC", needs_udp: true, needs_cert: true, needs_root: false, default_on: false, port_offset: 8, counting: SB_COUNT, counting_fa: SB_COUNT_FA, counting_ru: SB_COUNT_RU, exports: "link, sing-box, Clash", note_fa: "QUIC؛ UDP و گواهی لازم دارد" },
    Proto { id: "masque", name: "MASQUE (CONNECT-IP)", group: "udp-quic", engine: "Xray 26.11.9+", transport: "UDP/QUIC + TCP (HTTP/3+HTTP/2)", needs_udp: false, needs_cert: true, needs_root: false, default_on: false, port_offset: 9, counting: "per-user counters via Xray stats API (loopback; uplink verified locally, full data leg in CI); cap/expiry enforced by exclusion on regen", counting_fa: "شمارش هر کاربر با API آمار Xray (لوپ‌بک؛ آپ‌لینک محلی تأیید شده، مسیر دادهٔ کامل در CI)؛ سقف حجم و انقضا هنگام بازسازی، با حذف کاربر تمام‌شده، اعمال می‌شود", counting_ru: "поимённый учёт через stats API Xray (loopback; аплинк проверен локально, полный путь данных — в CI); лимит и срок применяются при перегенерации исключением", exports: "Xray client JSON (no share link exists)", note_fa: "VPN روی HTTP؛ لینک اشتراک ندارد، فقط کانفیگ JSON کلاینت Xray؛ گواهی لازم دارد" },
    Proto { id: "wireguard", name: "WireGuard", group: "vpn", engine: "sing-box endpoint", transport: "UDP", needs_udp: true, needs_cert: false, needs_root: false, default_on: true, port_offset: 10, counting: "per-peer counters via wg show transfer; cap/expiry by exclusion on regen", counting_fa: "شمارش هر همتا با wg show transfer؛ سقف حجم و انقضا هنگام بازسازی، با حذف کاربر تمام‌شده، اعمال می‌شود", counting_ru: "учёт по пирам через wg show transfer; лимит и срок применяются при перегенерации исключением", exports: ".conf, sing-box, Clash", note_fa: "VPN نیتیو؛ UDP لازم دارد؛ هر کاربر کلید و آی‌پی جدا" },
    Proto { id: "amneziawg", name: "AmneziaWG", group: "vpn", engine: "kernel module / amneziawg-go (on demand)", transport: "UDP", needs_udp: true, needs_cert: false, needs_root: true, default_on: false, port_offset: 11, counting: "per-peer counters via awg show transfer; cap/expiry by exclusion on regen", counting_fa: "شمارش هر همتا با awg show transfer؛ سقف حجم و انقضا هنگام بازسازی، با حذف کاربر تمام‌شده، اعمال می‌شود", counting_ru: "учёт по пирам через awg show transfer; лимит и срок применяются при перегенерации исключением", exports: ".conf (AmneziaVPN), Clash (Mihomo)", note_fa: "WireGuard با پارامترهای ضدشناسایی؛ باینری رسمی آماده ندارد: ماژول کرنل یا ساخت از سورس، فقط وقتی روشنش کنی؛ روت لازم دارد" },
    Proto { id: "tun", name: "TUN", group: "vpn", engine: "sing-box", transport: "local interface", needs_udp: false, needs_cert: false, needs_root: true, default_on: false, port_offset: 0, counting: "no per-user identity (local traffic capture); no counting, no cap", counting_fa: "هویت کاربر ندارد (ترافیک خود دستگاه گرفته می‌شود)؛ شمارش و سقف حجم ندارد", counting_ru: "нет идентичности пользователя (захват локального трафика); нет учёта и лимита", exports: "sing-box client/server JSON", note_fa: "ترافیک خود دستگاه را می‌گیرد؛ فقط با روت/CAP_NET_ADMIN؛ بدون روت غیرفعال است و الکی روشن نشان داده نمی‌شود" },
    Proto { id: "http", name: "HTTP proxy", group: "utility", engine: "sing-box", transport: "TCP", needs_udp: false, needs_cert: false, needs_root: false, default_on: true, port_offset: 12, counting: SB_COUNT, counting_fa: SB_COUNT_FA, counting_ru: SB_COUNT_RU, exports: "link, sing-box, Clash", note_fa: "پروکسی ساده با نام‌کاربری/رمز؛ رمزنگاری ندارد، فقط برای اپ‌های خاص" },
    Proto { id: "mixed", name: "Mixed (HTTP+SOCKS)", group: "utility", engine: "sing-box", transport: "TCP", needs_udp: false, needs_cert: false, needs_root: false, default_on: false, port_offset: 13, counting: SB_COUNT, counting_fa: SB_COUNT_FA, counting_ru: SB_COUNT_RU, exports: "sing-box, Clash (socks5/http entries)", note_fa: "یک پورت برای هر دو HTTP و SOCKS؛ رمزنگاری ندارد" },
    Proto { id: "socks", name: "SOCKS5", group: "utility", engine: "sing-box", transport: "TCP+UDP", needs_udp: false, needs_cert: false, needs_root: false, default_on: true, port_offset: 14, counting: SB_COUNT, counting_fa: SB_COUNT_FA, counting_ru: SB_COUNT_RU, exports: "link, sing-box, Clash", note_fa: "پروکسی ساده با نام‌کاربری/رمز؛ رمزنگاری ندارد" },
    Proto { id: "tunnel", name: "Tunnel (port-forward)", group: "utility", engine: "sing-box direct", transport: "TCP+UDP", needs_udp: false, needs_cert: false, needs_root: false, default_on: false, port_offset: 15, counting: "no authentication exists on a direct tunnel; no counting, no cap — anyone who can reach the port is forwarded", counting_fa: "تونل مستقیم احراز هویت ندارد؛ شمارش و سقف حجم ندارد — هرکس به پورت برسد فوروارد می‌شود", counting_ru: "у прямого туннеля нет аутентификации; нет учёта и лимита — любой, кто достиг порта, пробрасывается", exports: "none (plain host:port)", note_fa: "فوروارد مستقیم به یک مقصد ثابت؛ احراز هویت ندارد، هرکس به پورت برسد رد می‌شود — فقط با فایروال/شبکهٔ خصوصی" },
    Proto { id: "mtproto", name: "MTProto", group: "utility", engine: "mtg (on demand)", transport: "TCP", needs_udp: false, needs_cert: false, needs_root: false, default_on: true, port_offset: 16, counting: "one shared FakeTLS secret (mtg simple-run); no per-user identity, counting or cap", counting_fa: "یک سکرت FakeTLS مشترک (mtg simple-run)؛ کاربر جدا، شمارش و سقف حجم ندارد", counting_ru: "один общий секрет FakeTLS (mtg simple-run); нет отдельных пользователей, учёта и лимита", exports: "tg://proxy link", note_fa: "فقط پروکسی تلگرام؛ یک سکرت مشترک، کاربر جدا و سقف حجم ندارد" },
];

pub fn proto(id: &str) -> Option<&'static Proto> { PROTOCOLS.iter().find(|p| p.id == id) }

pub fn is_root() -> bool {
    // Auto-detected, never a manual toggle: euid 0 or CAP_NET_ADMIN
    // (bit 12) in the effective capability set.
    if let Ok(s) = std::fs::read_to_string("/proc/self/status") {
        for line in s.lines() {
            if let Some(v) = line.strip_prefix("Uid:") {
                if v.split_whitespace().next() == Some("0") { return true; }
            }
            if let Some(v) = line.strip_prefix("CapEff:") {
                if let Ok(caps) = u64::from_str_radix(v.trim(), 16) {
                    if caps & (1u64 << 12) != 0 { return true; }
                }
            }
        }
    }
    false
}

pub fn registry_json(root: bool, enabled: &[String]) -> J {
    obj(vec![
        ("protocols", J::Arr(PROTOCOLS.iter().map(|p| obj(vec![
            ("id", J::s(p.id)), ("name", J::s(p.name)), ("group", J::s(p.group)),
            ("engine", J::s(p.engine)), ("transport", J::s(p.transport)),
            ("needs_udp", J::Bool(p.needs_udp)), ("needs_cert", J::Bool(p.needs_cert)),
            ("needs_root", J::Bool(p.needs_root)),
            ("available", J::Bool(!p.needs_root || root)),
            ("unavailable_reason", if p.needs_root && !root {
                J::s("needs root / CAP_NET_ADMIN on this server; disabled in no-root mode")
            } else { J::Null }),
            ("default_on", J::Bool(p.default_on)),
            ("enabled", J::Bool(enabled.iter().any(|e| e == p.id))),
            ("counting", J::s(p.counting)), ("counting_fa", J::s(p.counting_fa)),
            ("counting_ru", J::s(p.counting_ru)), ("exports", J::s(p.exports)),
            ("note_fa", J::s(p.note_fa)),
        ])).collect())),
        ("root", J::Bool(root)),
        ("count", J::Num(PROTOCOLS.len() as f64)),
    ])
}

// ---------- credential state (0600, masked everywhere else) ----------
fn b64url(data: &[u8]) -> String {
    crate::crypto::b64(data).replace('+', "-").replace('/', "_").trim_end_matches('=').to_string()
}
fn reality_keypair() -> (String, String) {
    let mut privb = [0u8; 32];
    privb.copy_from_slice(&crate::crypto::rand_bytes(32));
    let mut base = [0u8; 32]; base[0] = 9;
    (b64url(&privb), b64url(&crate::crypto::x25519(&privb, &base)))
}
fn hex(data: &[u8]) -> String { data.iter().map(|b| format!("{b:02x}")).collect() }
fn rand_u32() -> u32 {
    let b = crate::crypto::rand_bytes(4);
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

fn ensure_server(state: &mut J, mtproto_domain: &str) {
    if state.get("server").is_some() { return; }
    let (rpriv, rpub) = reality_keypair();
    let (wg_priv, wg_pub) = crate::crypto::wg_keypair();
    let (awg_priv, awg_pub) = crate::crypto::wg_keypair();
    let s1 = 15 + (rand_u32() % 120) as i64;
    let mut s2 = 15 + (rand_u32() % 120) as i64;
    if s1 + 56 == s2 { s2 += 1; }
    let mut hs: Vec<i64> = Vec::new();
    while hs.len() < 4 {
        let h = 5 + (rand_u32() % 2_000_000_000) as i64;
        if !hs.contains(&h) { hs.push(h); }
    }
    // FakeTLS fronts a real, unrelated site; the panel domain would
    // both break fronting and fingerprint the server.
    let mt_domain = if mtproto_domain.is_empty() { "www.microsoft.com" } else { mtproto_domain };
    state.set("server", obj(vec![
        ("reality_private_key", J::s(&rpriv)), ("reality_public_key", J::s(&rpub)),
        ("reality_short_id", J::s(&hex(&crate::crypto::rand_bytes(4)))),
        ("ss_server_key", J::s(&crate::crypto::b64(&crate::crypto::rand_bytes(16)))),
        ("wg_private_key", J::s(&wg_priv)), ("wg_public_key", J::s(&wg_pub)),
        ("awg_private_key", J::s(&awg_priv)), ("awg_public_key", J::s(&awg_pub)),
        ("awg_params", obj(vec![
            ("jc", J::Num(4.0)), ("jmin", J::Num(40.0)), ("jmax", J::Num(70.0)),
            ("s1", J::Num(s1 as f64)), ("s2", J::Num(s2 as f64)),
            ("h1", J::Num(hs[0] as f64)), ("h2", J::Num(hs[1] as f64)),
            ("h3", J::Num(hs[2] as f64)), ("h4", J::Num(hs[3] as f64)),
        ])),
        ("mtproto_secret", J::s(&format!("ee{}{}", hex(&crate::crypto::rand_bytes(16)),
            hex(mt_domain.as_bytes())))),
    ]));
}

fn ensure_user(state: &mut J, name: &str) -> J {
    let users = match state.get_mut("users") {
        Some(u) => u,
        None => { state.set("users", obj(vec![])); state.get_mut("users").unwrap() }
    };
    if let Some(u) = users.get(name) { return u.clone(); }
    let (wg_priv, wg_pub) = crate::crypto::wg_keypair();
    let (awg_priv, awg_pub) = crate::crypto::wg_keypair();
    let cred = obj(vec![
        ("password", J::s(&crate::crypto::token_urlsafe(24))),
        ("ss_key", J::s(&crate::crypto::b64(&crate::crypto::rand_bytes(16)))),
        ("wg_private_key", J::s(&wg_priv)), ("wg_public_key", J::s(&wg_pub)),
        ("awg_private_key", J::s(&awg_priv)), ("awg_public_key", J::s(&awg_pub)),
    ]);
    users.set(name, cred.clone());
    cred
}

pub struct GenOpts {
    pub host: String,
    pub domain: String,
    pub cert: String,
    pub key: String,
    pub listen: String,
    pub port_base: u16,
    pub enable: Vec<String>,
    pub root: bool,
    pub tunnel_target: String,
    pub mtproto_domain: String,
    pub reality_dest: String,
    pub now: u64,
}

fn port(opts: &GenOpts, id: &str) -> u16 {
    opts.port_base.saturating_add(proto(id).map(|p| p.port_offset).unwrap_or(0))
}
fn tls_in(opts: &GenOpts, alpn: &[&str]) -> J {
    obj(vec![("enabled", J::Bool(true)), ("server_name", J::s(&opts.domain)),
        ("certificate_path", J::s(&opts.cert)), ("key_path", J::s(&opts.key)),
        ("alpn", arr_str(alpn))])
}
fn listen_fields(opts: &GenOpts, id: &str) -> Vec<(String, J)> {
    vec![("listen".into(), J::s(&opts.listen)),
         ("listen_port".into(), J::Num(port(opts, id) as f64))]
}
fn inbound(opts: &GenOpts, id: &str, ty: &str, mut extra: Vec<(String, J)>) -> J {
    let mut m = vec![("type".into(), J::s(ty)), ("tag".into(), J::s(&format!("{id}-in")))];
    m.extend(listen_fields(opts, id));
    m.append(&mut extra);
    J::Obj(m)
}
fn users_pw(active: &[(&J, J)]) -> J {
    J::Arr(active.iter().map(|(u, c)| obj(vec![
        ("name", J::s(u.get("name").map(|v| v.as_str()).unwrap_or(""))),
        ("password", J::s(c.get("password").map(|v| v.as_str()).unwrap_or(""))),
    ])).collect())
}
fn users_auth(active: &[(&J, J)]) -> J {
    J::Arr(active.iter().map(|(u, c)| obj(vec![
        ("username", J::s(u.get("name").map(|v| v.as_str()).unwrap_or(""))),
        ("password", J::s(c.get("password").map(|v| v.as_str()).unwrap_or(""))),
    ])).collect())
}
fn safe_name(name: &str) -> String {
    name.chars().map(|c| if c.is_ascii_alphanumeric() || "-_.".contains(c) { c } else { '-' }).collect()
}
fn pct(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || "-_.~".contains(b as char) {
        (b as char).to_string()
    } else { format!("%{b:02X}") }).collect()
}

/// Generate everything into `out_dir`. Returns the masked summary.
pub fn generate(users: &[J], out_dir: &Path, opts: &GenOpts) -> Result<J, String> {
    for id in &opts.enable {
        let p = proto(id).ok_or_else(|| format!("unknown protocol {id:?} (see: grandgetta protocols)"))?;
        if p.needs_root && !opts.root {
            return Err(format!("{} needs root / CAP_NET_ADMIN; refusing to fake-enable it in no-root mode", p.name));
        }
        if p.needs_cert && (opts.cert.is_empty() || opts.key.is_empty()) {
            return Err(format!("{} needs a TLS certificate: pass --domain/--cert/--key (Let's Encrypt paths work)", p.name));
        }
        if p.needs_cert && opts.domain.is_empty() {
            return Err(format!("{} needs --domain for the TLS server name", p.name));
        }
    }
    if opts.enable.iter().any(|e| e == "tunnel") && opts.tunnel_target.is_empty() {
        return Err("tunnel needs --tunnel-target host:port (the fixed destination it forwards to)".into());
    }
    if opts.port_base < 1024 && !opts.root {
        return Err("port-base below 1024 needs root; use a high port-base in no-root mode".into());
    }
    std::fs::create_dir_all(out_dir).map_err(|e| format!("create {}: {e}", out_dir.display()))?;
    #[cfg(unix)]
    { use std::os::unix::fs::PermissionsExt;
      std::fs::set_permissions(out_dir, std::fs::Permissions::from_mode(0o700))
          .map_err(|e| format!("chmod 700 {}: {e}", out_dir.display()))?; }

    let state_path = out_dir.join("state.json");
    let mut state = std::fs::read_to_string(&state_path).ok()
        .and_then(|t| parse_json(&t).ok()).unwrap_or_else(|| obj(vec![]));
    ensure_server(&mut state, &opts.mtproto_domain);
    let server = state.get("server").cloned().unwrap_or(J::Null);
    let sget = |k: &str| server.get(k).map(|v| v.as_str().to_string()).unwrap_or_default();

    let active_users: Vec<&J> = users.iter().filter(|u| user_active(u, opts.now)).collect();
    let mut active: Vec<(&J, J)> = Vec::new();
    for u in &active_users {
        let name = u.get("name").map(|v| v.as_str()).unwrap_or("");
        if name.is_empty() || name.contains(':') {
            return Err(format!("user name {name:?} cannot be a protocol credential (empty or contains ':')"));
        }
        let cred = ensure_user(&mut state, name);
        active.push((u, cred));
    }
    write_secret_file(&state_path, &state.render())?;

    let on = |id: &str| opts.enable.iter().any(|e| e == id);
    let mut warnings: Vec<J> = Vec::new();
    let mut warnings_fa: Vec<J> = Vec::new();
    let mut inbounds: Vec<J> = Vec::new();
    let mut endpoints: Vec<J> = Vec::new();

    if on("vless") {
        let dest_host = opts.reality_dest.split(':').next().unwrap_or("www.microsoft.com");
        let dest_port: u16 = opts.reality_dest.rsplit(':').next()
            .and_then(|p| p.parse().ok()).unwrap_or(443);
        inbounds.push(inbound(opts, "vless", "vless", vec![
            ("users".into(), J::Arr(active.iter().map(|(u, _)| obj(vec![
                ("name", J::s(u.get("name").map(|v| v.as_str()).unwrap_or(""))),
                ("uuid", J::s(u.get("uuid").map(|v| v.as_str()).unwrap_or(""))),
                ("flow", J::s("xtls-rprx-vision")),
            ])).collect())),
            ("tls".into(), obj(vec![("enabled", J::Bool(true)),
                ("server_name", J::s(dest_host)),
                ("reality", obj(vec![("enabled", J::Bool(true)),
                    ("handshake", obj(vec![("server", J::s(dest_host)),
                        ("server_port", J::Num(dest_port as f64))])),
                    ("private_key", J::s(&sget("reality_private_key"))),
                    ("short_id", J::Arr(vec![J::s(&sget("reality_short_id"))]))]))])),
        ]));
    }
    if on("vmess") {
        let mut extra = vec![("users".into(), J::Arr(active.iter().map(|(u, _)| obj(vec![
            ("name", J::s(u.get("name").map(|v| v.as_str()).unwrap_or(""))),
            ("uuid", J::s(u.get("uuid").map(|v| v.as_str()).unwrap_or(""))),
            ("alterId", J::Num(0.0)),
        ])).collect()))];
        if !opts.cert.is_empty() && !opts.domain.is_empty() {
            extra.push(("tls".into(), tls_in(opts, &["h2", "http/1.1"])));
        } else {
            warnings.push(J::s("vmess: no TLS certificate given; VMess AEAD still encrypts, but the handshake is not camouflaged"));
            warnings_fa.push(J::s("vmess: گواهی TLS داده نشده؛ VMess AEAD باز هم رمزنگاری می‌کند، ولی دست‌دادن استتار ندارد"));
        }
        inbounds.push(inbound(opts, "vmess", "vmess", extra));
    }
    if on("trojan") {
        inbounds.push(inbound(opts, "trojan", "trojan", vec![
            ("users".into(), users_pw(&active)),
            ("tls".into(), tls_in(opts, &["h2", "http/1.1"])),
        ]));
    }
    let ss_users = |active: &[(&J, J)]| J::Arr(active.iter().map(|(u, c)| obj(vec![
        ("name", J::s(u.get("name").map(|v| v.as_str()).unwrap_or(""))),
        ("password", J::s(c.get("ss_key").map(|v| v.as_str()).unwrap_or(""))),
    ])).collect());
    if on("shadowsocks") {
        inbounds.push(inbound(opts, "shadowsocks", "shadowsocks", vec![
            ("method".into(), J::s("2022-blake3-aes-128-gcm")),
            ("password".into(), J::s(&sget("ss_server_key"))),
            ("users".into(), ss_users(&active)),
        ]));
    }
    if on("shadowtls") {
        let inner_port = opts.port_base.saturating_add(104);
        let dest_host = opts.reality_dest.split(':').next().unwrap_or("www.microsoft.com");
        inbounds.push(obj(vec![
            ("type", J::s("shadowsocks")), ("tag", J::s("shadowtls-ss-in")),
            ("listen", J::s("127.0.0.1")), ("listen_port", J::Num(inner_port as f64)),
            ("method", J::s("2022-blake3-aes-128-gcm")),
            ("password", J::s(&sget("ss_server_key"))),
            ("users", ss_users(&active)),
        ]));
        inbounds.push(inbound(opts, "shadowtls", "shadowtls", vec![
            ("version".into(), J::Num(3.0)),
            ("users".into(), users_pw(&active)),
            ("handshake".into(), obj(vec![("server", J::s(dest_host)),
                ("server_port", J::Num(443.0))])),
            ("strict_mode".into(), J::Bool(true)),
            ("detour".into(), J::s("shadowtls-ss-in")),
        ]));
    }
    if on("anytls") {
        inbounds.push(inbound(opts, "anytls", "anytls", vec![
            ("users".into(), users_pw(&active)),
            ("tls".into(), tls_in(opts, &["h2", "http/1.1"])),
        ]));
    }
    if on("naive") {
        inbounds.push(inbound(opts, "naive", "naive", vec![
            ("network".into(), J::s("tcp")),
            ("users".into(), users_auth(&active)),
            ("tls".into(), tls_in(opts, &["h2", "http/1.1"])),
        ]));
        warnings.push(J::s("naive: real NaiveProxy clients verify the certificate; a self-signed cert only works with sing-box clients set insecure"));
        warnings_fa.push(J::s("naive: کلاینت‌های واقعی NaiveProxy گواهی را بررسی می‌کنند؛ گواهی خودامضا فقط با کلاینت sing-box در حالت insecure کار می‌کند"));
    }
    if on("hysteria2") {
        inbounds.push(inbound(opts, "hysteria2", "hysteria2", vec![
            ("users".into(), users_pw(&active)),
            ("tls".into(), tls_in(opts, &["h3"])),
        ]));
    }
    if on("tuic") {
        inbounds.push(inbound(opts, "tuic", "tuic", vec![
            ("users".into(), J::Arr(active.iter().map(|(u, c)| obj(vec![
                ("name", J::s(u.get("name").map(|v| v.as_str()).unwrap_or(""))),
                ("uuid", J::s(u.get("uuid").map(|v| v.as_str()).unwrap_or(""))),
                ("password", J::s(c.get("password").map(|v| v.as_str()).unwrap_or(""))),
            ])).collect())),
            ("congestion_control".into(), J::s("bbr")),
            ("tls".into(), tls_in(opts, &["h3"])),
        ]));
    }
    if on("wireguard") {
        endpoints.push(obj(vec![
            ("type", J::s("wireguard")), ("tag", J::s("wireguard-ep")),
            ("listen_port", J::Num(port(opts, "wireguard") as f64)),
            ("address", J::Arr(vec![J::s("10.66.68.1/24")])),
            ("private_key", J::s(&sget("wg_private_key"))),
            ("mtu", J::Num(1420.0)),
            ("peers", J::Arr(active.iter().enumerate().map(|(i, (_, c))| obj(vec![
                ("public_key", J::s(c.get("wg_public_key").map(|v| v.as_str()).unwrap_or(""))),
                ("allowed_ips", J::Arr(vec![J::s(&format!("10.66.68.{}/32", i + 2))])),
            ])).collect())),
        ]));
    }
    // TUN lives in its own config file (below): if TUNSETIFF is not
    // permitted, it must not take every other inbound down with it.
    let tun_inbound = if on("tun") {
        warnings.push(J::s("tun: auto_route is OFF; the interface captures nothing until routing is configured deliberately"));
        warnings_fa.push(J::s("tun: ‏auto_route خاموش است؛ رابط تا وقتی مسیریابی آگاهانه تنظیم نشود چیزی نمی‌گیرد"));
        Some(obj(vec![
            ("type", J::s("tun")), ("tag", J::s("tun-in")),
            ("interface_name", J::s("gg-tun0")),
            ("address", J::Arr(vec![J::s("172.19.0.1/30")])),
            ("auto_route", J::Bool(false)), ("strict_route", J::Bool(false)),
            ("stack", J::s("system")),
        ]))
    } else { None };
    if on("http") {
        inbounds.push(inbound(opts, "http", "http", vec![
            ("users".into(), users_auth(&active)),
        ]));
    }
    if on("mixed") {
        inbounds.push(inbound(opts, "mixed", "mixed", vec![
            ("users".into(), users_auth(&active)),
        ]));
    }
    if on("socks") {
        inbounds.push(inbound(opts, "socks", "socks", vec![
            ("users".into(), users_auth(&active)),
        ]));
    }
    if on("tunnel") {
        let (th, tp) = opts.tunnel_target.rsplit_once(':')
            .and_then(|(h, p)| p.parse::<u16>().ok().map(|p| (h.to_string(), p)))
            .ok_or_else(|| "tunnel target must be host:port".to_string())?;
        inbounds.push(inbound(opts, "tunnel", "direct", vec![
            ("override_address".into(), J::s(&th)),
            ("override_port".into(), J::Num(tp as f64)),
        ]));
        warnings.push(J::s("tunnel: NO authentication — anyone who can reach this port is forwarded to the target; firewall it"));
        warnings_fa.push(J::s("tunnel: احراز هویت ندارد — هرکس به این پورت برسد به مقصد فوروارد می‌شود؛ فایروالش کن"));
    }

    let mut files: Vec<J> = Vec::new();
    if !inbounds.is_empty() || !endpoints.is_empty() {
        let mut cfg = vec![
            ("log".into(), obj(vec![("level", J::s("warn"))])),
            ("inbounds".into(), J::Arr(inbounds)),
        ];
        if !endpoints.is_empty() { cfg.push(("endpoints".into(), J::Arr(endpoints))); }
        cfg.push(("outbounds".into(), J::Arr(vec![
            obj(vec![("type", J::s("direct")), ("tag", J::s("direct"))]),
            obj(vec![("type", J::s("block")), ("tag", J::s("blocked"))]),
        ])));
        cfg.push(("route".into(), obj(vec![
            ("rules", J::Arr(vec![obj(vec![("ip_is_private", J::Bool(true)),
                ("outbound", J::s("blocked"))])])),
            ("final", J::s("direct")),
        ])));
        write_secret_file(&out_dir.join("sing-box.json"), &J::Obj(cfg).render())?;
        files.push(J::s("sing-box.json"));
    }
    if let Some(tun) = tun_inbound {
        let cfg = obj(vec![
            ("log", obj(vec![("level", J::s("warn"))])),
            ("inbounds", J::Arr(vec![tun])),
            ("outbounds", J::Arr(vec![
                obj(vec![("type", J::s("direct")), ("tag", J::s("direct"))]),
                obj(vec![("type", J::s("block")), ("tag", J::s("blocked"))]),
            ])),
            ("route", obj(vec![
                ("rules", J::Arr(vec![obj(vec![("ip_is_private", J::Bool(true)),
                    ("outbound", J::s("blocked"))])])),
                ("final", J::s("direct")),
            ])),
        ]);
        write_secret_file(&out_dir.join("sing-box-tun.json"), &cfg.render())?;
        files.push(J::s("sing-box-tun.json"));
    }
    if on("masque") {
        let api_port = opts.port_base.saturating_add(105);
        let cfg = obj(vec![
            ("log", obj(vec![("loglevel", J::s("warning"))])),
            ("api", obj(vec![("tag", J::s("api")),
                ("services", J::Arr(vec![J::s("StatsService"), J::s("HandlerService")]))])),
            ("stats", obj(vec![])),
            ("policy", obj(vec![
                ("levels", obj(vec![("0", obj(vec![
                    ("statsUserUplink", J::Bool(true)),
                    ("statsUserDownlink", J::Bool(true))]))])),
                ("system", obj(vec![
                    ("statsInboundUplink", J::Bool(true)),
                    ("statsInboundDownlink", J::Bool(true))]))])),
            ("inbounds", J::Arr(vec![
                obj(vec![("tag", J::s("api")), ("listen", J::s("127.0.0.1")),
                    ("port", J::Num(api_port as f64)), ("protocol", J::s("dokodemo-door")),
                    ("settings", obj(vec![("address", J::s("127.0.0.1"))]))]),
                obj(vec![("tag", J::s("masque-in")), ("listen", J::s(&opts.listen)),
                    ("port", J::Num(port(opts, "masque") as f64)),
                    ("protocol", J::s("masque")),
                    ("settings", obj(vec![
                        ("users", J::Arr(active.iter().map(|(u, c)| obj(vec![
                            ("email", J::s(u.get("name").map(|v| v.as_str()).unwrap_or(""))),
                            ("pass", J::s(c.get("password").map(|v| v.as_str()).unwrap_or(""))),
                            ("level", J::Num(0.0)),
                        ])).collect())),
                        ("address", J::Arr(vec![J::s("10.66.70.1/24")])),
                        ("mtu", J::Num(1280.0)),
                    ])),
                    ("streamSettings", obj(vec![
                        ("network", J::s("masque")), ("security", J::s("tls")),
                        ("masqueSettings", obj(vec![
                            ("path", J::s("/.well-known/masque/ip/*/*/"))])),
                        ("tlsSettings", obj(vec![
                            ("serverName", J::s(&opts.domain)),
                            ("alpn", arr_str(&["h3", "h2"])),
                            ("certificates", J::Arr(vec![obj(vec![
                                ("certificateFile", J::s(&opts.cert)),
                                ("keyFile", J::s(&opts.key)),
                            ])])),
                        ])),
                    ])),
                ]),
            ])),
            ("outbounds", J::Arr(vec![
                obj(vec![("tag", J::s("direct")), ("protocol", J::s("freedom"))]),
                obj(vec![("tag", J::s("blocked")), ("protocol", J::s("blackhole"))]),
            ])),
            ("routing", obj(vec![("rules", J::Arr(vec![
                obj(vec![("type", J::s("field")), ("inboundTag", arr_str(&["api"])),
                    ("outboundTag", J::s("api"))]),
                obj(vec![("type", J::s("field")), ("ip", arr_str(&["geoip:private"])),
                    ("outboundTag", J::s("blocked"))]),
            ]))])),
        ]);
        write_secret_file(&out_dir.join("xray-masque.json"), &cfg.render())?;
        files.push(J::s("xray-masque.json"));
    }
    if on("amneziawg") {
        let dir = out_dir.join("amneziawg");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let params = server.get("awg_params").cloned().unwrap_or(J::Null);
        let pget = |k: &str| params.get(k).map(|v| v.as_f64() as i64).unwrap_or(0);
        let mut conf = format!("[Interface]\nPrivateKey = {}\nAddress = 10.66.69.1/24\nListenPort = {}\nJc = {}\nJmin = {}\nJmax = {}\nS1 = {}\nS2 = {}\nH1 = {}\nH2 = {}\nH3 = {}\nH4 = {}\n",
            sget("awg_private_key"), port(opts, "amneziawg"),
            pget("jc"), pget("jmin"), pget("jmax"), pget("s1"), pget("s2"),
            pget("h1"), pget("h2"), pget("h3"), pget("h4"));
        for (i, (u, c)) in active.iter().enumerate() {
            conf.push_str(&format!("\n[Peer]\n# {}\nPublicKey = {}\nAllowedIPs = 10.66.69.{}/32\n",
                safe_name(u.get("name").map(|v| v.as_str()).unwrap_or("")),
                c.get("awg_public_key").map(|v| v.as_str()).unwrap_or(""), i + 2));
        }
        write_secret_file(&dir.join("awg0.conf"), &conf)?;
        files.push(J::s("amneziawg/awg0.conf"));
        warnings.push(J::s("amneziawg: no official release binary; run the kernel module (awg-quick) or amneziawg-go built from pinned source — download-on-demand only, see docs"));
        warnings_fa.push(J::s("amneziawg: باینری رسمی آماده ندارد؛ ماژول کرنل (awg-quick) یا amneziawg-go ساخته‌شده از سورس پین‌شده را اجرا کن — فقط دانلود هنگام نیاز، اسناد را ببین"));
    }
    if on("mtproto") {
        write_secret_file(&out_dir.join("mtproto.env"), &format!(
            "MTG_PORT={}\nMTG_SECRET={}\n", port(opts, "mtproto"), sget("mtproto_secret")))?;
        files.push(J::s("mtproto.env"));
        warnings.push(J::s("mtproto: one shared secret for everyone; no per-user cap or counting"));
        warnings_fa.push(J::s("mtproto: یک سکرت مشترک برای همه؛ سقف حجم و شمارش جدا برای هر کاربر ندارد"));
    }

    // ---- per-user exports ----
    for (i, (u, c)) in active.iter().enumerate() {
        export_user(opts, &server, u, c, i, out_dir)?;
    }
    if !active.is_empty() { files.push(J::s("users/<name>/ (links, sing-box, clash, .conf)")); }

    let summary = obj(vec![
        ("enabled", J::Arr(opts.enable.iter().map(|e| {
            let p = proto(e).unwrap();
            obj(vec![("id", J::s(p.id)), ("name", J::s(p.name)),
                ("engine", J::s(p.engine)),
                ("port", if p.id == "tun" { J::Null } else { J::Num(port(opts, p.id) as f64) }),
                ("transport", J::s(p.transport)),
                ("counting", J::s(p.counting)), ("counting_fa", J::s(p.counting_fa)),
                ("counting_ru", J::s(p.counting_ru)), ("exports", J::s(p.exports))])
        }).collect())),
        ("active_users", J::Arr(active.iter()
            .map(|(u, _)| J::s(u.get("name").map(|v| v.as_str()).unwrap_or(""))).collect())),
        ("excluded_users", J::Arr(users.iter()
            .filter(|u| !user_active(u, opts.now))
            .map(|u| J::s(u.get("name").map(|v| v.as_str()).unwrap_or(""))).collect())),
        ("files", J::Arr(files)),
        ("warnings", J::Arr(warnings)),
        ("warnings_fa", J::Arr(warnings_fa)),
        ("credentials", J::s("masked: per-user credentials live only in state.json (0600) and each user's export folder")),
    ]);
    write_secret_file(&out_dir.join("summary.json"), &summary.render())?;
    Ok(summary)
}

fn export_user(opts: &GenOpts, server: &J, u: &J, c: &J, idx: usize, out_dir: &Path)
    -> Result<(), String> {
    let name = u.get("name").map(|v| v.as_str()).unwrap_or("");
    let uuid = u.get("uuid").map(|v| v.as_str()).unwrap_or("");
    let pass = c.get("password").map(|v| v.as_str()).unwrap_or("");
    let dir = out_dir.join("users").join(safe_name(name));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    { use std::os::unix::fs::PermissionsExt;
      let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)); }
    let on = |id: &str| opts.enable.iter().any(|e| e == id);
    let host = &opts.host;
    let sni = if opts.domain.is_empty() { host.as_str() } else { opts.domain.as_str() };
    let sget = |k: &str| server.get(k).map(|v| v.as_str().to_string()).unwrap_or_default();
    let remark = format!("Grandgetta-{}", safe_name(name));
    let mut links: Vec<String> = Vec::new();
    let mut clash: Vec<String> = Vec::new();
    let mut outbounds: Vec<J> = Vec::new();
    let mut endpoints: Vec<J> = Vec::new();
    let tls_out = |alpn: &[&str]| obj(vec![("enabled", J::Bool(true)),
        ("server_name", J::s(sni)), ("alpn", arr_str(alpn))]);

    if on("vless") {
        let dest_host = opts.reality_dest.split(':').next().unwrap_or("www.microsoft.com");
        links.push(format!("vless://{uuid}@{host}:{}?encryption=none&security=reality&sni={dest_host}&fp=chrome&pbk={}&sid={}&type=tcp&flow=xtls-rprx-vision#{remark}-VLESS",
            port(opts, "vless"), sget("reality_public_key"), sget("reality_short_id")));
        outbounds.push(obj(vec![("type", J::s("vless")), ("tag", J::s("vless")),
            ("server", J::s(host)), ("server_port", J::Num(port(opts, "vless") as f64)),
            ("uuid", J::s(uuid)), ("flow", J::s("xtls-rprx-vision")),
            ("tls", obj(vec![("enabled", J::Bool(true)), ("server_name", J::s(dest_host)),
                ("utls", obj(vec![("enabled", J::Bool(true)), ("fingerprint", J::s("chrome"))])),
                ("reality", obj(vec![("enabled", J::Bool(true)),
                    ("public_key", J::s(&sget("reality_public_key"))),
                    ("short_id", J::s(&sget("reality_short_id")))]))]))]));
        clash.push(format!("  - {{name: \"{remark}-VLESS\", type: vless, server: {host}, port: {}, uuid: {uuid}, network: tcp, tls: true, udp: true, flow: xtls-rprx-vision, servername: {dest_host}, reality-opts: {{public-key: {}, short-id: {}}}, client-fingerprint: chrome}}",
            port(opts, "vless"), sget("reality_public_key"), sget("reality_short_id")));
    }
    if on("vmess") {
        let tls = !opts.cert.is_empty() && !opts.domain.is_empty();
        let vm = obj(vec![("v", J::s("2")), ("ps", J::s(&format!("{remark}-VMess"))),
            ("add", J::s(host)), ("port", J::s(&port(opts, "vmess").to_string())),
            ("id", J::s(uuid)), ("aid", J::s("0")), ("scy", J::s("auto")),
            ("net", J::s("tcp")), ("type", J::s("none")), ("host", J::s("")),
            ("path", J::s("")), ("tls", J::s(if tls { "tls" } else { "" })),
            ("sni", J::s(if tls { sni } else { "" }))]);
        links.push(format!("vmess://{}", crate::crypto::b64(vm.render().as_bytes())));
        let mut ob = vec![("type".into(), J::s("vmess")), ("tag".into(), J::s("vmess")),
            ("server".into(), J::s(host)), ("server_port".into(), J::Num(port(opts, "vmess") as f64)),
            ("uuid".into(), J::s(uuid)), ("security".into(), J::s("auto")),
            ("alter_id".into(), J::Num(0.0))];
        if tls { ob.push(("tls".into(), tls_out(&["h2", "http/1.1"]))); }
        outbounds.push(J::Obj(ob));
        clash.push(format!("  - {{name: \"{remark}-VMess\", type: vmess, server: {host}, port: {}, uuid: {uuid}, alterId: 0, cipher: auto, udp: true{}}}",
            port(opts, "vmess"), if tls { format!(", tls: true, servername: {sni}") } else { String::new() }));
    }
    if on("trojan") {
        links.push(format!("trojan://{}@{host}:{}?security=tls&sni={sni}&type=tcp#{remark}-Trojan",
            pct(pass), port(opts, "trojan")));
        outbounds.push(obj(vec![("type", J::s("trojan")), ("tag", J::s("trojan")),
            ("server", J::s(host)), ("server_port", J::Num(port(opts, "trojan") as f64)),
            ("password", J::s(pass)), ("tls", tls_out(&["h2", "http/1.1"]))]));
        clash.push(format!("  - {{name: \"{remark}-Trojan\", type: trojan, server: {host}, port: {}, password: \"{pass}\", udp: true, sni: {sni}}}",
            port(opts, "trojan")));
    }
    let ss_pass = format!("{}:{}", sget("ss_server_key"),
        c.get("ss_key").map(|v| v.as_str()).unwrap_or(""));
    if on("shadowsocks") {
        links.push(format!("ss://{}@{host}:{}#{remark}-SS2022",
            b64url(format!("2022-blake3-aes-128-gcm:{ss_pass}").as_bytes()),
            port(opts, "shadowsocks")));
        outbounds.push(obj(vec![("type", J::s("shadowsocks")), ("tag", J::s("shadowsocks")),
            ("server", J::s(host)), ("server_port", J::Num(port(opts, "shadowsocks") as f64)),
            ("method", J::s("2022-blake3-aes-128-gcm")), ("password", J::s(&ss_pass))]));
        clash.push(format!("  - {{name: \"{remark}-SS2022\", type: ss, server: {host}, port: {}, cipher: 2022-blake3-aes-128-gcm, password: \"{ss_pass}\", udp: true}}",
            port(opts, "shadowsocks")));
    }
    if on("shadowtls") {
        let dest_host = opts.reality_dest.split(':').next().unwrap_or("www.microsoft.com");
        outbounds.push(obj(vec![("type", J::s("shadowtls")), ("tag", J::s("shadowtls")),
            ("server", J::s(host)), ("server_port", J::Num(port(opts, "shadowtls") as f64)),
            ("version", J::Num(3.0)), ("password", J::s(pass)),
            ("tls", obj(vec![("enabled", J::Bool(true)), ("server_name", J::s(dest_host)),
                ("utls", obj(vec![("enabled", J::Bool(true)), ("fingerprint", J::s("chrome"))]))]))]));
        outbounds.push(obj(vec![("type", J::s("shadowsocks")), ("tag", J::s("shadowtls-ss")),
            ("server", J::s(host)), ("server_port", J::Num(port(opts, "shadowtls") as f64)),
            ("method", J::s("2022-blake3-aes-128-gcm")), ("password", J::s(&ss_pass)),
            ("detour", J::s("shadowtls"))]));
        clash.push(format!("  - {{name: \"{remark}-ShadowTLS\", type: ss, server: {host}, port: {}, cipher: 2022-blake3-aes-128-gcm, password: \"{ss_pass}\", plugin: shadow-tls, plugin-opts: {{host: {dest_host}, password: \"{pass}\", version: 3}}}}",
            port(opts, "shadowtls")));
    }
    if on("anytls") {
        links.push(format!("anytls://{}@{host}:{}?sni={sni}#{remark}-AnyTLS",
            pct(pass), port(opts, "anytls")));
        outbounds.push(obj(vec![("type", J::s("anytls")), ("tag", J::s("anytls")),
            ("server", J::s(host)), ("server_port", J::Num(port(opts, "anytls") as f64)),
            ("password", J::s(pass)), ("tls", tls_out(&["h2", "http/1.1"]))]));
        clash.push(format!("  - {{name: \"{remark}-AnyTLS\", type: anytls, server: {host}, port: {}, password: \"{pass}\", sni: {sni}, udp: true}}",
            port(opts, "anytls")));
    }
    if on("naive") {
        links.push(format!("naive+https://{}:{}@{host}:{}?padding=true#{remark}-Naive",
            pct(name), pct(pass), port(opts, "naive")));
        outbounds.push(obj(vec![("type", J::s("naive")), ("tag", J::s("naive")),
            ("server", J::s(host)), ("server_port", J::Num(port(opts, "naive") as f64)),
            ("username", J::s(name)), ("password", J::s(pass)),
            // Naive outbound rejects an explicit ALPN list.
            ("tls", obj(vec![("enabled", J::Bool(true)), ("server_name", J::s(sni))]))]));
    }
    if on("hysteria2") {
        links.push(format!("hysteria2://{}@{host}:{}?sni={sni}#{remark}-Hysteria2",
            pct(pass), port(opts, "hysteria2")));
        outbounds.push(obj(vec![("type", J::s("hysteria2")), ("tag", J::s("hysteria2")),
            ("server", J::s(host)), ("server_port", J::Num(port(opts, "hysteria2") as f64)),
            ("password", J::s(pass)), ("tls", tls_out(&["h3"]))]));
        clash.push(format!("  - {{name: \"{remark}-Hysteria2\", type: hysteria2, server: {host}, port: {}, password: \"{pass}\", sni: {sni}}}",
            port(opts, "hysteria2")));
    }
    if on("tuic") {
        links.push(format!("tuic://{uuid}:{}@{host}:{}?congestion_control=bbr&alpn=h3&sni={sni}#{remark}-TUIC",
            pct(pass), port(opts, "tuic")));
        outbounds.push(obj(vec![("type", J::s("tuic")), ("tag", J::s("tuic")),
            ("server", J::s(host)), ("server_port", J::Num(port(opts, "tuic") as f64)),
            ("uuid", J::s(uuid)), ("password", J::s(pass)),
            ("congestion_control", J::s("bbr")), ("tls", tls_out(&["h3"]))]));
        clash.push(format!("  - {{name: \"{remark}-TUIC\", type: tuic, server: {host}, port: {}, uuid: {uuid}, password: \"{pass}\", alpn: [h3], sni: {sni}, congestion-controller: bbr, udp-relay-mode: native}}",
            port(opts, "tuic")));
    }
    if on("wireguard") {
        let conf = format!("[Interface]\nPrivateKey = {}\nAddress = 10.66.68.{}/32\nDNS = 1.1.1.1\nMTU = 1420\n\n[Peer]\nPublicKey = {}\nEndpoint = {host}:{}\nAllowedIPs = 0.0.0.0/0\nPersistentKeepalive = 25\n",
            c.get("wg_private_key").map(|v| v.as_str()).unwrap_or(""), idx + 2,
            sget("wg_public_key"), port(opts, "wireguard"));
        write_secret_file(&dir.join("wireguard.conf"), &conf)?;
        endpoints.push(obj(vec![("type", J::s("wireguard")), ("tag", J::s("wireguard")),
            ("address", J::Arr(vec![J::s(&format!("10.66.68.{}/32", idx + 2))])),
            ("private_key", J::s(c.get("wg_private_key").map(|v| v.as_str()).unwrap_or(""))),
            ("mtu", J::Num(1420.0)),
            ("peers", J::Arr(vec![obj(vec![
                ("address", J::s(host)), ("port", J::Num(port(opts, "wireguard") as f64)),
                ("public_key", J::s(&sget("wg_public_key"))),
                ("allowed_ips", J::Arr(vec![J::s("0.0.0.0/0")])),
                ("persistent_keepalive_interval", J::Num(25.0)),
            ])]))]));
        clash.push(format!("  - {{name: \"{remark}-WireGuard\", type: wireguard, server: {host}, port: {}, ip: 10.66.68.{}, private-key: \"{}\", public-key: \"{}\", udp: true, mtu: 1420}}",
            port(opts, "wireguard"), idx + 2,
            c.get("wg_private_key").map(|v| v.as_str()).unwrap_or(""), sget("wg_public_key")));
    }
    if on("amneziawg") {
        let params = server.get("awg_params").cloned().unwrap_or(J::Null);
        let pget = |k: &str| params.get(k).map(|v| v.as_f64() as i64).unwrap_or(0);
        let conf = format!("[Interface]\nPrivateKey = {}\nAddress = 10.66.69.{}/32\nDNS = 1.1.1.1\nJc = {}\nJmin = {}\nJmax = {}\nS1 = {}\nS2 = {}\nH1 = {}\nH2 = {}\nH3 = {}\nH4 = {}\n\n[Peer]\nPublicKey = {}\nEndpoint = {host}:{}\nAllowedIPs = 0.0.0.0/0\nPersistentKeepalive = 25\n",
            c.get("awg_private_key").map(|v| v.as_str()).unwrap_or(""), idx + 2,
            pget("jc"), pget("jmin"), pget("jmax"), pget("s1"), pget("s2"),
            pget("h1"), pget("h2"), pget("h3"), pget("h4"),
            sget("awg_public_key"), port(opts, "amneziawg"));
        write_secret_file(&dir.join("amneziawg.conf"), &conf)?;
        clash.push(format!("  - {{name: \"{remark}-AmneziaWG\", type: wireguard, server: {host}, port: {}, ip: 10.66.69.{}, private-key: \"{}\", public-key: \"{}\", udp: true, amnezia-wg-option: {{jc: {}, jmin: {}, jmax: {}, s1: {}, s2: {}, h1: {}, h2: {}, h3: {}, h4: {}}}}}",
            port(opts, "amneziawg"), idx + 2,
            c.get("awg_private_key").map(|v| v.as_str()).unwrap_or(""), sget("awg_public_key"),
            pget("jc"), pget("jmin"), pget("jmax"), pget("s1"), pget("s2"),
            pget("h1"), pget("h2"), pget("h3"), pget("h4")));
    }
    if on("masque") {
        let client = obj(vec![
            ("log", obj(vec![("loglevel", J::s("warning"))])),
            ("inbounds", J::Arr(vec![obj(vec![("tag", J::s("socks")),
                ("listen", J::s("127.0.0.1")), ("port", J::Num(2080.0)),
                ("protocol", J::s("socks")), ("settings", obj(vec![("udp", J::Bool(true))]))])])),
            ("outbounds", J::Arr(vec![obj(vec![
                ("tag", J::s("masque")), ("protocol", J::s("masque")),
                ("settings", obj(vec![("address", J::s(host)),
                    ("port", J::Num(port(opts, "masque") as f64))])),
                ("streamSettings", obj(vec![
                    ("network", J::s("masque")), ("security", J::s("tls")),
                    ("masqueSettings", obj(vec![
                        ("path", J::s("/.well-known/masque/ip/*/*/")),
                        ("user", J::s(name)), ("pass", J::s(pass))])),
                    ("tlsSettings", obj(vec![("serverName", J::s(sni)),
                        ("alpn", arr_str(&["h3", "h2"]))])),
                ])),
            ])])),
        ]);
        write_secret_file(&dir.join("masque-client.json"), &client.render())?;
    }
    if on("http") || on("mixed") {
        let p = if on("http") { port(opts, "http") } else { port(opts, "mixed") };
        links.push(format!("http://{}:{}@{host}:{p}#{remark}-HTTP", pct(name), pct(pass)));
        clash.push(format!("  - {{name: \"{remark}-HTTP\", type: http, server: {host}, port: {p}, username: \"{name}\", password: \"{pass}\"}}"));
        outbounds.push(obj(vec![("type", J::s("http")), ("tag", J::s("http")),
            ("server", J::s(host)), ("server_port", J::Num(p as f64)),
            ("username", J::s(name)), ("password", J::s(pass))]));
    }
    if on("socks") || on("mixed") {
        let p = if on("socks") { port(opts, "socks") } else { port(opts, "mixed") };
        links.push(format!("socks5://{}:{}@{host}:{p}#{remark}-SOCKS5", pct(name), pct(pass)));
        clash.push(format!("  - {{name: \"{remark}-SOCKS5\", type: socks5, server: {host}, port: {p}, username: \"{name}\", password: \"{pass}\", udp: true}}"));
        outbounds.push(obj(vec![("type", J::s("socks")), ("tag", J::s("socks")),
            ("server", J::s(host)), ("server_port", J::Num(p as f64)),
            ("version", J::s("5")), ("username", J::s(name)), ("password", J::s(pass))]));
    }
    if on("mtproto") {
        links.push(format!("tg://proxy?server={host}&port={}&secret={}",
            port(opts, "mtproto"), sget("mtproto_secret")));
    }

    if !links.is_empty() {
        write_secret_file(&dir.join("links.txt"), &(links.join("\n") + "\n"))?;
    }
    if !clash.is_empty() {
        let names: Vec<String> = clash.iter()
            .filter_map(|l| l.split('"').nth(1).map(|s| s.to_string())).collect();
        let yaml = format!("mixed-port: 7890\nallow-lan: false\nmode: rule\nlog-level: warning\nproxies:\n{}\nproxy-groups:\n  - name: Grandgetta\n    type: select\n    proxies: [{}]\nrules:\n  - MATCH,Grandgetta\n",
            clash.join("\n"), names.join(", "));
        write_secret_file(&dir.join("clash.yaml"), &yaml)?;
    }
    if !outbounds.is_empty() || !endpoints.is_empty() {
        let tags: Vec<J> = outbounds.iter().chain(endpoints.iter())
            .filter_map(|o| o.get("tag").cloned()).collect();
        let mut cfg = vec![
            ("log".into(), obj(vec![("level", J::s("warn"))])),
            ("inbounds".into(), J::Arr(vec![obj(vec![("type", J::s("mixed")),
                ("tag", J::s("mixed-in")), ("listen", J::s("127.0.0.1")),
                ("listen_port", J::Num(2080.0))])])),
        ];
        if !endpoints.is_empty() { cfg.push(("endpoints".into(), J::Arr(endpoints))); }
        let mut all = vec![obj(vec![("type", J::s("selector")), ("tag", J::s("proxy")),
            ("outbounds", J::Arr(tags)), ("default", J::s(
                outbounds.first().and_then(|o| o.get("tag")).map(|t| t.as_str())
                    .unwrap_or("wireguard")) )])];
        all.extend(outbounds);
        all.push(obj(vec![("type", J::s("direct")), ("tag", J::s("direct"))]));
        cfg.push(("outbounds".into(), J::Arr(all)));
        cfg.push(("route".into(), obj(vec![("final", J::s("proxy"))])));
        write_secret_file(&dir.join("sing-box.json"), &J::Obj(cfg).render())?;
    }
    Ok(())
}

/// Links for the subscription body, if a gen export exists for the
/// user. Read-only; the file is 0600 inside a 0700 tree.
pub fn sub_links(root: &Path, user_name: &str) -> Vec<String> {
    let p: PathBuf = root.join("protocols").join("users")
        .join(safe_name(user_name)).join("links.txt");
    std::fs::read_to_string(p).map(|t| t.lines()
        .map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect())
        .unwrap_or_default()
}

pub fn run(args: &[String]) -> i32 {
    let sub = args.first().map(|s| s.as_str()).unwrap_or("");
    match sub {
        "gen" => gen_cli(&args[1..]),
        "" | "list" | "--json" => {
            let root = is_root();
            if args.iter().any(|a| a == "--json") || sub == "--json" {
                println!("{}", registry_json(root, &[]).render());
            } else {
                for p in PROTOCOLS {
                    println!("{:<14} {:<26} {:<38} {}{}", p.id, p.name, p.engine, p.transport,
                        if p.needs_root && !root { "  [needs root — disabled here]" } else { "" });
                }
                println!("root/CAP_NET_ADMIN: {root}");
            }
            0
        }
        other => {
            eprintln!("usage: grandgetta protocols [--json] | protocols gen --users-file F --out-dir D --host H [--domain D] [--cert F --key F] [--enable a,b,c] [--port-base N] [--listen IP] [--tunnel-target H:P] [--reality-dest H:P] [--no-root]");
            let _ = other;
            2
        }
    }
}

fn gen_cli(args: &[String]) -> i32 {
    let arg = |k: &str| crate::crypto::arg(args, k);
    let users_file = arg("--users-file").unwrap_or("users.json");
    let text = match std::fs::read_to_string(users_file) {
        Ok(t) => t,
        Err(e) => { eprintln!("protocols gen: read {users_file}: {e}"); return 1; }
    };
    let parsed = match parse_json(&text) {
        Ok(j) => j,
        Err(e) => { eprintln!("protocols gen: {users_file}: {e}"); return 1; }
    };
    let users: Vec<J> = parsed.get("users").map(|v| v.as_arr().to_vec())
        .unwrap_or_else(|| parsed.as_arr().to_vec());
    let enable: Vec<String> = arg("--enable").unwrap_or("")
        .split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    if enable.is_empty() {
        eprintln!("protocols gen: --enable is empty; nothing to generate (new protocols default off)");
        return 2;
    }
    let opts = GenOpts {
        host: arg("--host").unwrap_or("127.0.0.1").to_string(),
        domain: arg("--domain").unwrap_or("").to_string(),
        cert: arg("--cert").unwrap_or("").to_string(),
        key: arg("--key").unwrap_or("").to_string(),
        listen: arg("--listen").unwrap_or("0.0.0.0").to_string(),
        port_base: arg("--port-base").and_then(|v| v.parse().ok()).unwrap_or(31000),
        enable,
        root: !crate::crypto::has(args, "--no-root") && is_root(),
        tunnel_target: arg("--tunnel-target").unwrap_or("").to_string(),
        mtproto_domain: arg("--mtproto-domain").unwrap_or("www.microsoft.com").to_string(),
        reality_dest: arg("--reality-dest").unwrap_or("www.microsoft.com:443").to_string(),
        now: crate::crypto::now_s(),
    };
    let out_dir = PathBuf::from(arg("--out-dir").unwrap_or("protocols"));
    match generate(&users, &out_dir, &opts) {
        Ok(summary) => { println!("{}", summary.render()); 0 }
        Err(e) => { eprintln!("protocols gen: {e}"); 1 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(name: &str, cap: f64, used: f64, expiry: u64, disabled: bool) -> J {
        obj(vec![("name", J::s(name)),
            ("uuid", J::s("11111111-2222-4333-8444-555555555555")),
            ("volume_gb", J::Num(cap)), ("used_bytes", J::Num(used)),
            ("expiry_unix", J::Num(expiry as f64)), ("disabled", J::Bool(disabled))])
    }
    fn opts(enable: &[&str], root: bool) -> GenOpts {
        GenOpts { host: "203.0.113.9".into(), domain: "vpn.example.com".into(),
            cert: "/etc/ssl/fullchain.pem".into(), key: "/etc/ssl/privkey.pem".into(),
            listen: "0.0.0.0".into(), port_base: 31000,
            enable: enable.iter().map(|s| s.to_string()).collect(),
            root, tunnel_target: "127.0.0.1:8080".into(),
            mtproto_domain: "www.microsoft.com".into(),
            reality_dest: "www.microsoft.com:443".into(), now: 1_800_000_000 }
    }
    fn tmp() -> PathBuf {
        let d = std::env::temp_dir().join(format!("gg-proto-test-{}-{}",
            std::process::id(), crate::crypto::token_urlsafe(6)));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn registry_is_the_full_18() {
        assert_eq!(PROTOCOLS.len(), 18);
        for id in ["vless","vmess","trojan","shadowsocks","shadowtls","anytls","naive",
                   "hysteria2","tuic","masque","wireguard","amneziawg","tun","http",
                   "mixed","socks","tunnel","mtproto"] {
            assert!(proto(id).is_some(), "missing {id}");
        }
        // New/heavy protocols default off.
        for id in ["vmess","shadowtls","anytls","naive","masque","amneziawg","tun","mixed","tunnel","tuic"] {
            assert!(!proto(id).unwrap().default_on, "{id} must default off");
        }
    }

    #[test]
    fn gen_excludes_capped_expired_disabled_and_masks_summary() {
        let dir = tmp();
        let users = vec![
            user("ali", 1.0, 0.0, 0, false),
            user("capped", 1.0, 2_000_000_000.0, 0, false),
            user("expired", 0.0, 0.0, 10, false),
            user("off", 0.0, 0.0, 0, true),
        ];
        let s = generate(&users, &dir, &opts(&["vmess", "anytls", "tuic", "mixed"], false)).unwrap();
        let sb = std::fs::read_to_string(dir.join("sing-box.json")).unwrap();
        assert!(sb.contains("\"ali\""));
        for gone in ["capped", "expired", "\"off\""] {
            assert!(!sb.contains(gone), "{gone} leaked into engine config");
        }
        let summary = s.render();
        assert!(summary.contains("capped") && summary.contains("expired"));
        // No credential material in the masked summary.
        let state = std::fs::read_to_string(dir.join("state.json")).unwrap();
        let pw = parse_json(&state).unwrap().get("users").unwrap()
            .get("ali").unwrap().get("password").unwrap().as_str().to_string();
        assert!(!summary.contains(&pw), "password leaked into summary");
        #[cfg(unix)]
        { use std::os::unix::fs::PermissionsExt;
          let mode = std::fs::metadata(dir.join("state.json")).unwrap()
              .permissions().mode() & 0o777;
          assert_eq!(mode, 0o600); }
        // Exports exist and carry links.
        let links = std::fs::read_to_string(dir.join("users/ali/links.txt")).unwrap();
        assert!(links.contains("vmess://") && links.contains("anytls://")
            && links.contains("tuic://"));
        // Credentials are stable across regen.
        generate(&users, &dir, &opts(&["vmess"], false)).unwrap();
        let state2 = std::fs::read_to_string(dir.join("state.json")).unwrap();
        assert!(state2.contains(&pw));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn root_only_and_cert_gates_refuse() {
        let dir = tmp();
        let users = vec![user("ali", 0.0, 0.0, 0, false)];
        assert!(generate(&users, &dir, &opts(&["tun"], false)).is_err());
        assert!(generate(&users, &dir, &opts(&["amneziawg"], false)).is_err());
        let mut o = opts(&["naive"], false);
        o.cert = String::new(); o.key = String::new();
        assert!(generate(&users, &dir, &o).is_err());
        assert!(generate(&users, &dir, &opts(&["bogus"], false)).is_err());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn awg_params_valid() {
        let dir = tmp();
        let users = vec![user("ali", 0.0, 0.0, 0, false)];
        generate(&users, &dir, &opts(&["amneziawg", "wireguard", "masque", "mtproto"], true)).unwrap();
        let conf = std::fs::read_to_string(dir.join("amneziawg/awg0.conf")).unwrap();
        let get = |k: &str| conf.lines().find_map(|l| l.strip_prefix(k))
            .map(|v| v.trim().trim_start_matches('=').trim().parse::<i64>().unwrap()).unwrap();
        assert_ne!(get("S1") + 56, get("S2"));
        let hs = [get("H1"), get("H2"), get("H3"), get("H4")];
        for i in 0..4 { for j in i + 1..4 { assert_ne!(hs[i], hs[j]); } }
        assert!(dir.join("users/ali/amneziawg.conf").exists());
        assert!(dir.join("users/ali/wireguard.conf").exists());
        assert!(dir.join("users/ali/masque-client.json").exists());
        assert!(dir.join("xray-masque.json").exists());
        std::fs::remove_dir_all(&dir).ok();
    }
}
