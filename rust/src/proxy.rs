//! Proxy outbound (SOCKS5 / HTTP) managed from the panel.
//! Admin pastes one proxy (paid residential/static, own home
//! proxy, or any SOCKS/HTTP gate); Grandgetta stores it
//! privately (0600, password never returned by the API),
//! tests real traffic through it with curl and only labels
//! the exit "residential" when ip-api says hosting=false
//! (and the country matches, when the admin set one).
//! Random free-proxy lists are NOT auto-fetched: strangers'
//! free proxies can sniff traffic, so the admin must paste
//! a proxy they chose. A failed test auto-disables the
//! outbound (kill-switch): selected configs stay blocked,
//! they never fall back to a direct exit.
//!
//! Routing (paid residential): engine-sync writes a dedicated
//! residential VLESS inbound (same panel users) whose routing
//! rule sends traffic ONLY to this proxy outbound; when the
//! proxy is disabled/failed/removed-after-configure, that
//! inbound routes to blackhole/block — never to the direct
//! server exit. Grandgetta itself stays fully free; "paid"
//! is only the admin's own proxy account.
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// Serializes enable/test/disable/remove (audit: races).
static OP_LOCK: Mutex<()> = Mutex::new(());

use crate::helpers::{obj, parse_json, J};

#[derive(Clone, Debug, PartialEq)]
pub struct Proxy {
    pub protocol: String, // "socks5" | "http"
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: String,
}

fn pct_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let hex = std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("");
            if let Ok(v) = u8::from_str_radix(hex, 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn valid_host(h: &str) -> bool {
    !h.is_empty() && h.len() <= 253
        && h.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ':'))
        && !h.starts_with(['.', '-'])
}

/// Parse `socks5://[user[:pass]@]host:port`, `http://...`,
/// `user:pass@host:port`, `host:port`, or
/// `host:port:user:pass` (default socks5) — the paste formats
/// paid residential providers hand out. Session/country
/// markers inside the username are kept verbatim.
pub fn parse_proxy(input: &str) -> Result<Proxy, String> {
    let s = input.trim();
    if s.is_empty() || s.chars().any(|c| c.is_control() || c == ' ') {
        return Err("proxy is empty or contains spaces".into());
    }
    let (protocol, rest) = if let Some(r) = s.strip_prefix("socks5h://") {
        ("socks5", r)
    } else if let Some(r) = s.strip_prefix("socks5://") {
        ("socks5", r)
    } else if let Some(r) = s.strip_prefix("http://") {
        ("http", r)
    } else if s.contains("://") {
        return Err("only socks5:// and http:// proxies are supported".into());
    } else {
        ("socks5", s)
    };
    let rest = rest.trim_end_matches('/');
    let (mut username, mut password, hostport) = match rest.rsplit_once('@') {
        Some((auth, hp)) => match auth.split_once(':') {
            Some((u, p)) => (pct_decode(u), pct_decode(p), hp),
            None => (pct_decode(auth), String::new(), hp),
        },
        None => (String::new(), String::new(), rest),
    };
    // host:port:user:pass form (no @ present).
    let parts: Vec<&str> = hostport.split(':').collect();
    let (host, port_s) = if username.is_empty() && parts.len() == 4 {
        username = parts[2].into();
        password = parts[3].into();
        (parts[0], parts[1])
    } else if parts.len() >= 2 {
        // IPv6 host without brackets: last field is the port.
        let (h, p) = hostport.rsplit_once(':').unwrap();
        (h.trim_matches(['[', ']']), p)
    } else {
        return Err("proxy must look like socks5://user:pass@host:port".into());
    };
    let port: u16 = port_s.parse().map_err(|_| "proxy port is not a number".to_string())?;
    if port == 0 { return Err("proxy port must be 1-65535".into()); }
    if !valid_host(host) { return Err("proxy host is invalid".into()); }
    if username.chars().any(|c| c.is_control())
        || password.chars().any(|c| c.is_control()) {
        return Err("proxy username/password contain control characters".into());
    }
    Ok(Proxy { protocol: protocol.into(), host: host.into(), port, username, password })
}

/// Residential only when verified: hosting=false and, when
/// the admin expected a country, the exit country matches.
pub fn is_residential(hosting: bool, exit_country: &str, expected: &str) -> bool {
    !hosting && (expected.is_empty() || exit_country.eq_ignore_ascii_case(expected))
}

/// Ad label shown next to ads in config names / subscription /
/// panel. The admin chooses: «تبلیغ» or «اسپانسر» (or none).
pub fn valid_ad_label(s: &str) -> bool {
    matches!(s, "" | "تبلیغ" | "اسپانسر")
}

fn which(name: &str) -> Option<PathBuf> {
    std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths).map(|d| d.join(name)).find(|p| p.exists())
    })
}

fn dir(root: &Path) -> PathBuf { root.join("proxy") }

fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    // Permissions BEFORE any secret byte is written.
    use std::io::Write;
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    { use std::os::unix::fs::OpenOptionsExt; opts.mode(0o600); }
    let mut f = opts.open(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        f.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    }
    f.write_all(bytes)
}

fn save_state(root: &Path, state: &J) {
    let d = dir(root);
    let _ = std::fs::create_dir_all(&d);
    let _ = write_private(&d.join("state.json"), state.render().as_bytes());
}

fn load_state(root: &Path) -> J {
    std::fs::read_to_string(dir(root).join("state.json"))
        .ok().and_then(|s| parse_json(&s).ok())
        .unwrap_or_else(|| obj(vec![("enabled", J::Bool(false))]))
}

fn proxy_from_state(state: &J) -> Option<Proxy> {
    let host = state.get("host")?.as_str().to_string();
    if host.is_empty() { return None; }
    Some(Proxy {
        protocol: state.get("protocol").map(|v| v.as_str().to_string())
            .unwrap_or_else(|| "socks5".into()),
        host,
        port: state.get("port").map(|v| v.as_f64() as u16).unwrap_or(0),
        username: state.get("username").map(|v| v.as_str().to_string()).unwrap_or_default(),
        password: state.get("password").map(|v| v.as_str().to_string()).unwrap_or_default(),
    })
}

fn curl_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Real traffic test through the proxy. Credentials go in a
/// private curl config file, never on the command line.
fn test_exit(root: &Path, p: &Proxy) -> Result<J, String> {
    let curl = which("curl").ok_or("needs_curl: curl is not installed")?;
    let d = dir(root);
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    // socks5h = DNS resolved at the proxy (no DNS leak).
    let scheme = if p.protocol == "socks5" { "socks5h" } else { "http" };
    let mut cfg = format!("proxy = \"{}://{}:{}\"\n", scheme, p.host, p.port);
    if !p.username.is_empty() {
        cfg.push_str(&format!("proxy-user = \"{}:{}\"\n",
            curl_escape(&p.username), curl_escape(&p.password)));
    }
    let cfg_path = d.join("curl.cfg");
    write_private(&cfg_path, cfg.as_bytes()).map_err(|e| e.to_string())?;
    let exit_url = exit_check_url()?;
    let started = Instant::now();
    let out = Command::new(&curl)
        .args(["-fsS", "--max-time", "20", "--noproxy", "", "-K",
               cfg_path.to_str().unwrap_or(""),
               &exit_url])
        .output().map_err(|e| format!("curl failed: {e}"))?;
    let latency_ms = started.elapsed().as_millis() as f64;
    if !out.status.success() {
        return Err(format!("proxy test failed (curl exit {:?}): proxy unreachable, wrong credentials, or blocked",
            out.status.code()));
    }
    // HTTPS only: plain HTTP let the proxy forge the exit answer.
    let (exit_ip, isp, hosting, exit_country) =
        crate::vpngate::parse_exit(&String::from_utf8_lossy(&out.stdout))
            .ok_or("exit check returned invalid data")?;
    Ok(obj(vec![
        ("exit_ip", J::s(&exit_ip)),
        ("exit_country", J::s(&exit_country)),
        ("isp", J::s(&isp)),
        ("hosting", J::Bool(hosting)),
        ("detected_proxy", J::Bool(false)),
        ("latency_ms", J::Num(latency_ms)),
    ]))
}

/// Exit-check endpoint. Default is HTTPS ipapi.is; the env
/// override exists for tests with a local mock and is only
/// honored for https:// or loopback http:// (a plain-http
/// remote endpoint would let the proxy forge the answer).
fn exit_check_url() -> Result<String, String> {
    match std::env::var("GAK_PROXY_EXIT_URL") {
        Ok(u) if !u.is_empty() => {
            let ok = u.starts_with("https://")
                || u.starts_with("http://127.0.0.1")
                || u.starts_with("http://localhost");
            if ok { Ok(u) } else {
                Err("GAK_PROXY_EXIT_URL must be https or loopback".into())
            }
        }
        _ => Ok("https://api.ipapi.is/".into()),
    }
}

fn now_secs() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as f64).unwrap_or(0.0)
}

/// True when a proxy was ever configured (state file exists):
/// engine-sync then keeps the residential inbound present but
/// blocked while disabled, instead of dropping it to direct.
pub fn configured(root: &Path) -> bool {
    dir(root).join("state.json").exists()
}

/// The proxy engine-sync may route through: only when enabled
/// (enabled is set only after a real traffic test passed).
pub fn routed_proxy(root: &Path) -> Option<Proxy> {
    let state = load_state(root);
    if !state.get("enabled").map(|v| v.as_bool()).unwrap_or(false) {
        return None;
    }
    proxy_from_state(&state)
}

pub fn xray_outbound(p: &Proxy, masked: bool) -> J {
    let user = if p.username.is_empty() { Vec::new() } else {
        vec![obj(vec![("user", J::s(&p.username)),
            ("pass", J::s(if masked { "***" } else { &p.password }))])]
    };
    obj(vec![
        ("tag", J::s("proxy-out")),
        // Xray names it "socks", sing-box "socks5".
        ("protocol", J::s(if p.protocol.starts_with("socks") { "socks" } else { "http" })),
        ("settings", obj(vec![("servers", J::Arr(vec![obj(vec![
            ("address", J::s(&p.host)),
            ("port", J::Num(p.port as f64)),
            ("users", J::Arr(user)),
        ])]))])),
    ])
}

pub fn singbox_outbound(p: &Proxy) -> J {
    let mut fields = vec![
        // sing-box outbound type is "socks" (version defaults 5).
        ("type", J::s(if p.protocol.starts_with("socks") { "socks" } else { "http" })),
        ("tag", J::s("proxy-out")),
        ("server", J::s(&p.host)),
        ("server_port", J::Num(p.port as f64)),
    ];
    if !p.username.is_empty() {
        fields.push(("username", J::s(&p.username)));
        fields.push(("password", J::s(&p.password)));
    }
    obj(fields)
}

/// Public status: password is never included.
pub fn status_json(root: &Path) -> String {
    let state = load_state(root);
    let mut out = state.clone();
    out.set("has_password", J::Bool(
        state.get("password").map(|v| !v.as_str().is_empty()).unwrap_or(false)));
    out.set("password", J::s(""));
    out.set("curl_installed", J::Bool(which("curl").is_some()));
    if let Some(p) = proxy_from_state(&state) {
        // Password masked; the real one stays in state.json.
        out.set("outbound_xray", xray_outbound(&p, true));
    }
    let enabled = state.get("enabled").map(|v| v.as_bool()).unwrap_or(false);
    out.set("routing", J::s(if enabled {
        "residential_inbound_to_proxy_out"
    } else if configured(root) {
        "residential_inbound_blocked_fail_closed"
    } else {
        "not_configured"
    }));
    obj(vec![("ok", J::Bool(true)), ("proxy", out)]).render()
}

fn enable(root: &Path, body: &str) -> Result<String, (u16, String)> {
    let j = parse_json(body).map_err(|e| (400u16, e))?;
    let input = j.get("proxy").map(|v| v.as_str()).unwrap_or("");
    let p = parse_proxy(input).map_err(|e| (400u16, e))?;
    let country = j.get("country").map(|v| v.as_str().trim()
        .to_ascii_uppercase()).unwrap_or_default();
    if !country.is_empty()
        && (country.len() != 2 || !country.chars().all(|c| c.is_ascii_alphabetic())) {
        return Err((400, "country must be empty or a 2-letter code, e.g. JP".into()));
    }
    let ad_label = j.get("ad_label").map(|v| v.as_str().trim()).unwrap_or("");
    if !valid_ad_label(ad_label) {
        return Err((400, "ad_label must be «تبلیغ», «اسپانسر» or empty".into()));
    }
    let mut state = obj(vec![
        ("enabled", J::Bool(false)),
        // Xray names it "socks", sing-box "socks5".
        ("protocol", J::s(&p.protocol)),
        ("host", J::s(&p.host)),
        ("port", J::Num(p.port as f64)),
        ("username", J::s(&p.username)),
        ("password", J::s(&p.password)),
        ("expected_country", J::s(&country)),
        ("ad_label", J::s(ad_label)),
        // engine-sync routes the residential inbound only to
        // proxy-out; disabled/failed => blackhole, never direct.
        // Applied on next engine-sync / panel regen; the running
        // engine still needs its normal reload to pick it up.
        ("kill_switch", J::Bool(true)),
        ("scope", J::s("paid_residential_proxy")),
        ("routing", J::s("residential_inbound_blocked_fail_closed")),
        ("dns", J::s("socks5h_remote_dns_in_test")),
        ("residential", J::Bool(false)),
    ]);
    match test_exit(root, &p) {
        Ok(exit) => {
            let hosting = exit.get("hosting").map(|v| v.as_bool()).unwrap_or(true);
            let exit_country = exit.get("exit_country")
                .map(|v| v.as_str().to_string()).unwrap_or_default();
            let residential = is_residential(hosting, &exit_country, &country);
            state.set("enabled", J::Bool(true));
            state.set("routing", J::s("residential_inbound_to_proxy_out"));
            state.set("residential", J::Bool(residential));
            state.set("verified_at", J::Num(now_secs()));
            for k in ["exit_ip", "exit_country", "isp", "hosting",
                      "detected_proxy", "latency_ms"] {
                if let Some(v) = exit.get(k) { state.set(k, v.clone()); }
            }
            state.set("note", J::s(if residential {
                "verified residential exit (hosting=false)"
            } else {
                "proxy works but NOT verified residential; do not label residential"
            }));
        }
        Err(e) => {
            // Kill-switch: a proxy that fails its test is not
            // enabled; selected configs stay blocked, never direct.
            state.set("auto_disabled", J::Bool(true));
            state.set("last_error", J::s(&e));
        }
    }
    save_state(root, &state);
    Ok(status_json(root))
}

pub fn api(root: &Path, method: &str, path: &str, body: &str)
    -> Result<String, (u16, String)> {
    let _guard = if method == "GET" { None } else { Some(OP_LOCK.lock().unwrap()) };
    match (method, path) {
        ("GET", "/api/proxy") => Ok(status_json(root)),
        ("POST", "/api/proxy/enable") => enable(root, body),
        ("POST", "/api/proxy/test") => {
            let state = load_state(root);
            let p = proxy_from_state(&state)
                .ok_or((400u16, "no proxy saved yet".to_string()))?;
            // Re-run enable with the saved proxy to refresh exit data.
            let scheme = if p.protocol == "socks5" { "socks5" } else { "http" };
            let auth = if p.username.is_empty() { String::new() }
                else { format!("{}:{}@", p.username, p.password) };
            let rebuilt = obj(vec![
                ("proxy", J::s(&format!("{scheme}://{auth}{}:{}", p.host, p.port))),
                ("country", J::s(state.get("expected_country")
                    .map(|v| v.as_str()).unwrap_or(""))),
                ("ad_label", J::s(state.get("ad_label")
                    .map(|v| v.as_str()).unwrap_or(""))),
            ]).render();
            enable(root, &rebuilt)
        }
        ("POST", "/api/proxy/disable") => {
            let mut state = load_state(root);
            state.set("enabled", J::Bool(false));
            state.set("residential", J::Bool(false));
            save_state(root, &state);
            Ok(status_json(root))
        }
        ("POST", "/api/proxy/remove") => {
            let _ = std::fs::remove_file(dir(root).join("state.json"));
            let _ = std::fs::remove_file(dir(root).join("curl.cfg"));
            Ok(status_json(root))
        }
        _ => Err((404, "unknown proxy endpoint".into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_forms() {
        let p = parse_proxy("socks5://user:pass@gate.example.com:1080").unwrap();
        assert_eq!((p.protocol.as_str(), p.host.as_str(), p.port,
                    p.username.as_str(), p.password.as_str()),
                   ("socks5", "gate.example.com", 1080, "user", "pass"));
        let p = parse_proxy("http://1.2.3.4:8080").unwrap();
        assert_eq!((p.protocol.as_str(), p.username.as_str()), ("http", ""));
        let p = parse_proxy("gate.example.com:1080:user:pass").unwrap();
        assert_eq!((p.protocol.as_str(), p.username.as_str()), ("socks5", "user"));
        let p = parse_proxy("socks5h://u%40x:p%3Aw@h.example:9").unwrap();
        assert_eq!((p.username.as_str(), p.password.as_str()), ("u@x", "p:w"));
        // Paid-provider paste formats.
        let p = parse_proxy("user-country-JP-session-abc:secret@gate.example.com:7777").unwrap();
        assert_eq!((p.protocol.as_str(), p.username.as_str(), p.port),
                   ("socks5", "user-country-JP-session-abc", 7777));
        let p = parse_proxy("http://user:pass@1.2.3.4:8080/").unwrap();
        assert_eq!(p.protocol, "http");
    }

    #[test]
    fn parse_rejects() {
        for bad in ["", "socks5://host", "socks5://host:0",
                    "socks5://host:99999", "ftp://host:21",
                    "socks5://ho st:1080", "socks5://-bad:1080",
                    "https://host:443", "socks5://host:1080/path"] {
            assert!(parse_proxy(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn residential_and_ad_label_rules() {
        assert!(is_residential(false, "JP", "JP"));
        assert!(is_residential(false, "JP", ""));
        assert!(!is_residential(true, "JP", "JP"));
        assert!(!is_residential(false, "KR", "JP"));
        assert!(valid_ad_label("تبلیغ"));
        assert!(valid_ad_label("اسپانسر"));
        assert!(valid_ad_label(""));
        assert!(!valid_ad_label("ad"));
    }
}

#[cfg(test)]
mod routing_tests {
    use super::*;
    #[test]
    fn masked_outbound_never_leaks_password() {
        let p = parse_proxy("socks5://u:TOPSECRET@gate.example.com:1080").unwrap();
        assert!(!xray_outbound(&p, true).render().contains("TOPSECRET"));
        assert!(xray_outbound(&p, false).render().contains("TOPSECRET"));
        assert_eq!(singbox_outbound(&p).get("type").unwrap().as_str(), "socks");
    }
    #[test]
    fn routed_only_when_enabled() {
        let root = std::env::temp_dir().join(format!("gg-proxy-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        assert!(!configured(&root));
        assert!(routed_proxy(&root).is_none());
        save_state(&root, &obj(vec![
            ("enabled", J::Bool(false)), ("protocol", J::s("socks5")),
            ("host", J::s("gate.example.com")), ("port", J::Num(1080.0)),
            ("username", J::s("u")), ("password", J::s("p"))]));
        assert!(configured(&root));
        assert!(routed_proxy(&root).is_none(), "disabled must fail closed");
        let mut st = load_state(&root);
        st.set("enabled", J::Bool(true));
        save_state(&root, &st);
        assert_eq!(routed_proxy(&root).unwrap().host, "gate.example.com");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir(&root).join("state.json"))
                .unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
        let _ = std::fs::remove_dir_all(&root);
    }
}
