//! Seller core: sub-admins/resellers, user groups, per-user limits,
//! connection report and audit log. Fully free, no paid tier.
//!
//! The module is OFF by default: with no seller.json (or
//! `"enabled":false`) the panel keeps the exact legacy behaviour —
//! one owner token, no reseller login, no limit enforcement beyond
//! the pre-existing volume cap / expiry / manual disable. Turning
//! it on is one owner action in the panel (or `grandgetta seller
//! enable`); turning it off locks resellers out and stops seller
//! enforcement, without deleting any data.
//!
//! Enforcement honesty (also exposed via the API + UI badges):
//! - volume cap, expiry, disable, blocked, daily cap, allowed time
//!   window, allowed inbounds: the user is excluded from the
//!   generated Xray/sing-box configs and removed live from Xray
//!   (`xray api rmu`) by engine-sync. Existing connections are cut
//!   only when the operator configured GAK_ENGINE_RESTART_CMD (the
//!   pre-existing engine limitation, reported, never hidden).
//! - usage multiplier: billed usage = raw engine delta x multiplier
//!   (raw up/down counters stay untouched).
//! - torrent block / ad-block: real routing rules in the generated
//!   engine configs (Xray `protocol:["bittorrent"]` + per-user rule,
//!   sing-box sniff + `auth_user` rule). Xray ad-block uses
//!   `geosite:category-ads-all`, which needs geosite.dat next to the
//!   Xray binary; sing-box ad-block uses a small built-in domain
//!   list and is therefore partial. Both are labelled as such.
//! - concurrent IPs / devices (HWID): Xray/sing-box stats APIs do
//!   not report a user's source IPs, so these are enforced where
//!   the panel can actually see them: at subscription delivery
//!   (new IP/device beyond the cap gets 403, blocked IP/device gets
//!   403) and, when the operator points GAK_XRAY_ACCESS_LOG at the
//!   Xray access log, in engine-sync (distinct source IPs inside
//!   the trailing hour beyond the cap disable the user and cut
//!   pending connections). A copied config used from a new IP is
//!   only caught by the access-log path; that limit is stated in
//!   the UI and docs, never implied away.
//! - speed up/down: neither Xray nor sing-box has a per-user rate
//!   limit, so the values are stored and shown with an explicit
//!   "not enforced by the engine" badge. No fake toggle.
//!
//! Reseller passwords are stored salted + iterated SHA-256 (never
//! plaintext, never logged); seller.json is written 0600. Scoped
//! authorization is enforced server-side on every request: a
//! reseller only ever sees and touches users whose `owner_id` is
//! their name, caps are checked on create and on volume-raising
//! edits, and per-section permissions gate whole panel sections.
use crate::crypto;
use crate::helpers::{lock_file_for, obj, parse_json, write_secret_file, J};
use std::path::{Path, PathBuf};

pub const SECTIONS: [&str; 15] = [
    "users", "users_create", "users_edit", "users_delete", "users_sub_link",
    "groups", "groups_edit", "connections", "audit",
    "settings", "routes", "ads", "proxy", "vpngate", "bridge",
];
pub const DEFAULT_PERMS: [&str; 7] = [
    "users", "users_create", "users_edit", "users_delete", "users_sub_link",
    "groups", "connections",
];
const AUDIT_CAP: usize = 2000;
const CONN_CAP_PER_USER: usize = 64;
const IP_WINDOW_SECS: u64 = 3600;
const HASH_ROUNDS: u32 = 100_000;

#[derive(Clone, Debug)]
pub struct Actor {
    pub name: String, // "" = owner
    pub owner: bool,
    pub perms: Vec<String>,
}
impl Actor {
    pub fn owner() -> Actor {
        Actor { name: String::new(), owner: true,
                perms: SECTIONS.iter().map(|s| s.to_string()).collect() }
    }
    pub fn can(&self, perm: &str) -> bool {
        self.owner || self.perms.iter().any(|p| p == perm)
    }
    pub fn label(&self) -> &str { if self.owner { "owner" } else { &self.name } }
    pub fn to_json(&self) -> J {
        obj(vec![
            ("name", J::s(if self.owner { "owner" } else { &self.name })),
            ("owner", J::Bool(self.owner)),
            ("permissions", J::Arr(self.perms.iter().map(|p| J::s(p)).collect())),
        ])
    }
}

pub fn now_s() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs()).unwrap_or(0)
}

/// seller.json lives next to users.json (same private directory).
pub fn store_path(users_file: &Path) -> PathBuf {
    if let Ok(p) = std::env::var("GAK_SELLER_FILE") {
        if !p.trim().is_empty() { return PathBuf::from(p); }
    }
    users_file.with_file_name("seller.json")
}

fn default_store() -> J {
    obj(vec![
        ("enabled", J::Bool(false)),
        ("tz_offset_min", J::Num(210.0)), // Asia/Tehran default; owner-editable
        ("resellers", J::Arr(vec![])),
        ("groups", J::Arr(vec![])),
        ("audit", J::Arr(vec![])),
        ("connections", obj(vec![])),
    ])
}

pub fn load_store(users_file: &Path) -> J {
    let path = store_path(users_file);
    match std::fs::read_to_string(&path) {
        Ok(text) => match parse_json(&text) {
            Ok(j @ J::Obj(_)) => {
                let mut j = j;
                for (k, v) in match default_store() { J::Obj(m) => m, _ => vec![] } {
                    if j.get(&k).is_none() { j.set(&k, v); }
                }
                j
            }
            // A corrupt seller store must fail closed for resellers
            // (disabled) but never crash the owner panel.
            _ => default_store(),
        },
        Err(_) => default_store(),
    }
}

fn save_store(users_file: &Path, store: &J) -> Result<(), String> {
    let path = store_path(users_file);
    if let Some(dir) = path.parent() {
        if !dir.as_os_str().is_empty() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
    }
    write_secret_file(&path, &store.render())
}

/// Cheap gate used on hot paths: one small file read, and only when
/// the file exists at all (default installs never pay for it).
pub fn enabled(users_file: &Path) -> bool {
    let path = store_path(users_file);
    if !path.exists() { return false; }
    load_store(users_file).get("enabled").map(|v| v.as_bool()).unwrap_or(false)
}

pub fn tz_offset_min(store: &J) -> i64 {
    store.get("tz_offset_min").map(|v| v.as_f64() as i64).unwrap_or(210)
        .clamp(-720, 840)
}

/// Panel-timezone day number / minute-of-day for a unix timestamp.
pub fn day_number(now: u64, tz_offset_min: i64) -> i64 {
    (now as i64 + tz_offset_min * 60).div_euclid(86400)
}
pub fn minute_of_day(now: u64, tz_offset_min: i64) -> i64 {
    (now as i64 + tz_offset_min * 60).rem_euclid(86400) / 60
}

// ---------- passwords ----------
fn hash_password(salt: &str, password: &str) -> String {
    let mut h = crypto::sha256_hex(format!("{salt}:{password}").as_bytes());
    for _ in 1..HASH_ROUNDS {
        h = crypto::sha256_hex(format!("{salt}:{h}").as_bytes());
    }
    h
}
fn verify_password(salt: &str, password: &str, expected: &str) -> bool {
    crypto::ct_eq(hash_password(salt, password).as_bytes(), expected.as_bytes())
}

fn reseller_rec<'a>(store: &'a J, name: &str) -> Option<&'a J> {
    store.get("resellers").map(|v| v.as_arr()).unwrap_or(&[])
        .iter().find(|r| r.get("name").map(|v| v.as_str()) == Some(name))
}

/// Fresh actor for a reseller session: permissions and the disabled
/// flag are re-read on every request, so revoking access is instant.
pub fn actor_for(users_file: &Path, name: &str) -> Option<Actor> {
    let store = load_store(users_file);
    if !store.get("enabled").map(|v| v.as_bool()).unwrap_or(false) { return None; }
    let r = reseller_rec(&store, name)?;
    if r.get("disabled").map(|v| v.as_bool()).unwrap_or(false) { return None; }
    let perms = r.get("permissions").map(|v| v.as_arr()).unwrap_or(&[])
        .iter().map(|p| p.as_str().to_string())
        .filter(|p| SECTIONS.contains(&p.as_str())).collect();
    Some(Actor { name: name.to_string(), owner: false, perms })
}

pub fn authenticate(users_file: &Path, username: &str, password: &str)
    -> Option<Actor> {
    let store = load_store(users_file);
    if !store.get("enabled").map(|v| v.as_bool()).unwrap_or(false) { return None; }
    let r = reseller_rec(&store, username)?;
    if r.get("disabled").map(|v| v.as_bool()).unwrap_or(false) { return None; }
    let salt = r.get("salt").map(|v| v.as_str()).unwrap_or("");
    let hash = r.get("hash").map(|v| v.as_str()).unwrap_or("");
    if salt.is_empty() || hash.is_empty()
        || !verify_password(salt, password, hash) { return None; }
    actor_for(users_file, username)
}

// ---------- audit ----------
pub fn audit(users_file: &Path, actor: &Actor, action: &str,
             target: &str, detail: &str) {
    if !enabled(users_file) { return; }
    let _lock = lock_file_for(&store_path(users_file));
    let mut store = load_store(users_file);
    push_audit(&mut store, actor.label(), action, target, detail);
    let _ = save_store(users_file, &store);
}
fn push_audit(store: &mut J, actor: &str, action: &str, target: &str, detail: &str) {
    let mut entries = store.get("audit").map(|v| v.as_arr().to_vec()).unwrap_or_default();
    entries.push(obj(vec![
        ("ts", J::Num(now_s() as f64)),
        ("actor", J::s(actor)),
        ("action", J::s(action)),
        ("target", J::s(target)),
        ("detail", J::s(&detail.chars().take(200).collect::<String>())),
    ]));
    if entries.len() > AUDIT_CAP {
        entries.drain(..entries.len() - AUDIT_CAP);
    }
    store.set("audit", J::Arr(entries));
}

// ---------- limits ----------
/// Normalized per-user limits. 0 / empty / -1 means "no limit".
pub fn default_limits() -> J {
    obj(vec![
        ("max_ips", J::Num(0.0)),
        ("max_devices", J::Num(0.0)),
        ("speed_up_mbps", J::Num(0.0)),
        ("speed_down_mbps", J::Num(0.0)),
        ("daily_cap_gb", J::Num(0.0)),
        ("multiplier", J::Num(1.0)),
        ("torrent_block", J::Bool(false)),
        ("ad_block", J::Bool(false)),
        ("window_start_min", J::Num(-1.0)),
        ("window_end_min", J::Num(-1.0)),
        ("inbounds", J::Arr(vec![])),
    ])
}
pub fn limits_of(u: &J) -> J {
    let mut out = default_limits();
    if let Some(l @ J::Obj(_)) = u.get("limits") {
        for (k, v) in match l { J::Obj(m) => m.clone(), _ => vec![] } {
            out.set(&k, v);
        }
    }
    out
}
pub fn validate_limits(input: &J, tz_offset: i64) -> Result<J, String> {
    let mut out = default_limits();
    let num = |k: &str, max: f64| -> Result<Option<f64>, String> {
        match input.get(k) {
            None => Ok(None),
            Some(J::Num(n)) if n.is_finite() && *n >= 0.0 && *n <= max => Ok(Some(*n)),
            _ => Err(format!("limits.{k} must be a number between 0 and {max}")),
        }
    };
    for (k, max) in [("max_ips", 1000.0), ("max_devices", 1000.0),
                     ("speed_up_mbps", 100000.0), ("speed_down_mbps", 100000.0),
                     ("daily_cap_gb", 1e6)] {
        if let Some(n) = num(k, max)? { out.set(k, J::Num(n)); }
    }
    if let Some(m) = input.get("multiplier") {
        match m {
            J::Num(n) if n.is_finite() && *n > 0.0 && *n <= 100.0 =>
                out.set("multiplier", J::Num(*n)),
            _ => return Err("limits.multiplier must be > 0 and <= 100".into()),
        }
    }
    for k in ["torrent_block", "ad_block"] {
        match input.get(k) {
            None => {}
            Some(J::Bool(b)) => out.set(k, J::Bool(*b)),
            _ => return Err(format!("limits.{k} must be a boolean")),
        }
    }
    let win = |k: &str| -> Result<Option<f64>, String> {
        match input.get(k) {
            None => Ok(None),
            Some(J::Num(n)) if *n == -1.0
                || (n.fract() == 0.0 && (0.0..1440.0).contains(n)) => Ok(Some(*n)),
            _ => Err(format!("limits.{k} must be -1 or a minute of day 0-1439")),
        }
    };
    let start = win("window_start_min")?;
    let end = win("window_end_min")?;
    if let Some(s) = start { out.set("window_start_min", J::Num(s)); }
    if let Some(e) = end { out.set("window_end_min", J::Num(e)); }
    let s = out.get("window_start_min").map(|v| v.as_f64()).unwrap_or(-1.0);
    let e = out.get("window_end_min").map(|v| v.as_f64()).unwrap_or(-1.0);
    if (s < 0.0) != (e < 0.0) {
        return Err("limits window needs both window_start_min and window_end_min (or both -1)".into());
    }
    if s >= 0.0 && s == e {
        return Err("limits window start and end must differ".into());
    }
    if let Some(ib) = input.get("inbounds") {
        let arr = match ib { J::Arr(a) => a, _ =>
            return Err("limits.inbounds must be an array of inbound tags".into()) };
        if arr.len() > 32 { return Err("limits.inbounds: at most 32 tags".into()); }
        let mut tags = Vec::new();
        for t in arr {
            let t = t.as_str().trim();
            if t.is_empty() || t.len() > 64
                || !t.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c)) {
                return Err(format!("limits.inbounds: bad tag {t:?}"));
            }
            if !tags.iter().any(|x: &J| x.as_str() == t) { tags.push(J::s(t)); }
        }
        out.set("inbounds", J::Arr(tags));
    }
    // Panel timezone is stamped into the limits so engine-sync can
    // evaluate window/daily without opening the seller store.
    out.set("_tz_offset_min", J::Num(tz_offset as f64));
    Ok(out)
}

/// Is `now` inside the user's allowed window (panel timezone)?
/// Windows may wrap past midnight (22:00-06:00).
pub fn in_window(limits: &J, now: u64) -> bool {
    let s = limits.get("window_start_min").map(|v| v.as_f64() as i64).unwrap_or(-1);
    let e = limits.get("window_end_min").map(|v| v.as_f64() as i64).unwrap_or(-1);
    if s < 0 || e < 0 { return true; }
    let tz = limits.get("_tz_offset_min").map(|v| v.as_f64() as i64).unwrap_or(210);
    let m = minute_of_day(now, tz);
    if s < e { m >= s && m < e } else { m >= s || m < e }
}
pub fn daily_cap_reached(u: &J, limits: &J, now: u64) -> bool {
    let cap = limits.get("daily_cap_gb").map(|v| v.as_f64()).unwrap_or(0.0);
    if cap <= 0.0 { return false; }
    let tz = limits.get("_tz_offset_min").map(|v| v.as_f64() as i64).unwrap_or(210);
    let day = u.get("daily_day").map(|v| v.as_f64() as i64).unwrap_or(-1);
    if day != day_number(now, tz) { return false; } // new day: reset
    u.get("daily_used_bytes").map(|v| v.as_f64()).unwrap_or(0.0)
        >= cap * 1073741824.0
}
pub fn inbound_allowed(limits: &J, tag: &str) -> bool {
    let arr = limits.get("inbounds").map(|v| v.as_arr()).unwrap_or(&[]);
    arr.is_empty() || arr.iter().any(|t| t.as_str() == tag)
}

// ---------- ownership / caps ----------
pub fn owner_of(u: &J) -> &str {
    u.get("owner_id").map(|v| v.as_str()).unwrap_or("")
}
pub fn visible(actor: &Actor, u: &J) -> bool {
    actor.owner || owner_of(u) == actor.name
}
/// Reseller caps: max user count and max allocated volume (sum of
/// volume_gb over owned users). A capped reseller cannot create an
/// unlimited-volume user (that would bypass the volume cap).
pub fn check_caps(store: &J, actor: &Actor, users: &[J],
                  new_volume_gb: f64, is_new_user: bool,
                  exclude_name: &str) -> Result<(), String> {
    if actor.owner { return Ok(()); }
    let r = reseller_rec(store, &actor.name)
        .ok_or_else(|| "reseller account no longer exists".to_string())?;
    let max_users = r.get("max_users").map(|v| v.as_f64()).unwrap_or(0.0);
    let max_volume = r.get("max_volume_gb").map(|v| v.as_f64()).unwrap_or(0.0);
    let owned: Vec<&J> = users.iter()
        .filter(|u| owner_of(u) == actor.name
            && u.get("name").map(|v| v.as_str()) != Some(exclude_name))
        .collect();
    if is_new_user && max_users > 0.0 && owned.len() as f64 + 1.0 > max_users {
        return Err(format!(
            "reseller user cap reached ({max_users} users); ask the owner to raise it"));
    }
    if max_volume > 0.0 {
        if new_volume_gb <= 0.0 {
            return Err(
                "your volume cap requires a finite volume_gb per user".into());
        }
        let allocated: f64 = owned.iter()
            .map(|u| u.get("volume_gb").map(|v| v.as_f64()).unwrap_or(0.0)).sum();
        if allocated + new_volume_gb > max_volume + 1e-9 {
            return Err(format!(
                "reseller volume cap exceeded: {allocated} + {new_volume_gb} GB > {max_volume} GB allocated"));
        }
    }
    Ok(())
}

pub fn group_rec<'a>(store: &'a J, name: &str) -> Option<&'a J> {
    store.get("groups").map(|v| v.as_arr()).unwrap_or(&[])
        .iter().find(|g| g.get("name").map(|v| v.as_str()) == Some(name))
}
pub fn group_visible(actor: &Actor, g: &J) -> bool {
    actor.owner || {
        let o = g.get("owner_id").map(|v| v.as_str()).unwrap_or("");
        o.is_empty() || o == actor.name
    }
}

// ---------- connection report ----------
fn clean_field(v: &str, max: usize) -> String {
    v.trim().chars().filter(|c| !c.is_control()).take(max).collect()
}
fn conn_entries(store: &J, user: &str) -> Vec<J> {
    store.get("connections")
        .and_then(|c| c.get(user))
        .map(|v| v.as_arr().to_vec()).unwrap_or_default()
}
fn set_conn_entries(store: &mut J, user: &str, entries: Vec<J>) {
    let mut all = match store.get("connections") {
        Some(J::Obj(m)) => m.clone(),
        _ => Vec::new(),
    };
    if let Some(slot) = all.iter_mut().find(|(k, _)| k == user) {
        slot.1 = J::Arr(entries);
    } else {
        all.push((user.to_string(), J::Arr(entries)));
    }
    store.set("connections", J::Obj(all));
}

/// Record one observed connection (subscription fetch or access-log
/// line) and enforce blocked IP/device + device/IP caps against it.
/// Returns Err(reason) when this connection must be refused.
/// `via_sub` is true for subscription delivery (the only place a
/// device HWID is visible); access-log observations never refuse
/// retroactively, engine-sync disables on IP-cap breach instead.
pub fn record_connection(users_file: &Path, user: &J, ip: &str,
                         hwid: &str, device: &str) -> Result<(), String> {
    let name = user.get("name").map(|v| v.as_str()).unwrap_or("");
    if name.is_empty() { return Ok(()); }
    let limits = limits_of(user);
    let ip = clean_field(ip, 64);
    let hwid = clean_field(hwid, 128);
    let device = clean_field(device, 128);
    let now = now_s();
    let _lock = lock_file_for(&store_path(users_file));
    let mut store = load_store(users_file);
    if !store.get("enabled").map(|v| v.as_bool()).unwrap_or(false) {
        return Ok(());
    }
    let mut entries = conn_entries(&store, name);
    let blocked = entries.iter().any(|e|
        e.get("blocked").map(|v| v.as_bool()).unwrap_or(false)
        && ((!ip.is_empty() && e.get("ip").map(|v| v.as_str()) == Some(ip.as_str()))
            || (!hwid.is_empty()
                && e.get("hwid").map(|v| v.as_str()) == Some(hwid.as_str()))));
    if blocked {
        return Err("this device/IP is blocked for your subscription".into());
    }
    // Device cap: distinct HWIDs ever recorded (reset clears them).
    let max_devices = limits.get("max_devices").map(|v| v.as_f64()).unwrap_or(0.0);
    if max_devices > 0.0 && !hwid.is_empty() {
        let known: std::collections::BTreeSet<&str> = entries.iter()
            .map(|e| e.get("hwid").map(|v| v.as_str()).unwrap_or(""))
            .filter(|h| !h.is_empty()).collect();
        if !known.contains(hwid.as_str()) && known.len() as f64 >= max_devices {
            return Err(format!(
                "device limit reached ({max_devices} devices); ask your seller to reset devices"));
        }
    }
    // Concurrent-IP cap at delivery: distinct IPs in trailing hour.
    let max_ips = limits.get("max_ips").map(|v| v.as_f64()).unwrap_or(0.0);
    if max_ips > 0.0 && !ip.is_empty() {
        let recent: std::collections::BTreeSet<&str> = entries.iter()
            .filter(|e| now.saturating_sub(
                e.get("last").map(|v| v.as_f64() as u64).unwrap_or(0))
                <= IP_WINDOW_SECS)
            .map(|e| e.get("ip").map(|v| v.as_str()).unwrap_or(""))
            .filter(|i| !i.is_empty()).collect();
        if !recent.contains(ip.as_str()) && recent.len() as f64 >= max_ips {
            return Err(format!(
                "concurrent IP limit reached ({max_ips} IPs in the last hour)"));
        }
    }
    // Upsert the (ip,hwid) entry.
    if let Some(e) = entries.iter_mut().find(|e|
        e.get("ip").map(|v| v.as_str()) == Some(ip.as_str())
        && e.get("hwid").map(|v| v.as_str()) == Some(hwid.as_str())) {
        e.set("last", J::Num(now as f64));
        let hits = e.get("hits").map(|v| v.as_f64()).unwrap_or(0.0);
        e.set("hits", J::Num(hits + 1.0));
        if !device.is_empty() { e.set("device", J::s(&device)); }
    } else {
        entries.push(obj(vec![
            ("ip", J::s(&ip)), ("hwid", J::s(&hwid)),
            ("device", J::s(&device)),
            ("first", J::Num(now as f64)), ("last", J::Num(now as f64)),
            ("hits", J::Num(1.0)), ("blocked", J::Bool(false)),
        ]));
    }
    if entries.len() > CONN_CAP_PER_USER {
        entries.sort_by_key(|e| e.get("last").map(|v| v.as_f64() as u64).unwrap_or(0));
        entries.drain(..entries.len() - CONN_CAP_PER_USER);
    }
    set_conn_entries(&mut store, name, entries);
    save_store(users_file, &store).map_err(|e| e)?;
    Ok(())
}

/// Parse Xray access-log lines, keeping ONLY (user email, source IP).
/// Destinations are discarded on purpose: the report is about who
/// connected from where, never where they went.
/// Line shape: `2026/12/21 10:00:00 from tcp:1.2.3.4:5555 accepted
/// tcp:example.com:443 [grandgetta-vless >> direct] email: ali`
pub fn parse_access_log(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in text.lines() {
        let Some(email_at) = line.rfind("email:") else { continue };
        let user = line[email_at + 6..].trim()
            .split_whitespace().next().unwrap_or("").to_string();
        if user.is_empty() { continue; }
        let Some(from_at) = line.find("from ") else { continue };
        let src = line[from_at + 5..].split_whitespace().next().unwrap_or("");
        let src = src.strip_prefix("tcp:").or_else(|| src.strip_prefix("udp:"))
            .unwrap_or(src);
        // Strip the port: last ':' segment for IPv4, ']:' for IPv6.
        let ip = if let Some(end) = src.find(']') {
            src[..=end].trim_start_matches('[').trim_end_matches(']').to_string()
        } else {
            match src.rsplit_once(':') {
                Some((host, port)) if port.chars().all(|c| c.is_ascii_digit()) =>
                    host.to_string(),
                _ => src.to_string(),
            }
        };
        if !ip.is_empty() { out.push((user, ip)); }
    }
    out
}

/// Engine-sync access-log enforcement: record observed IPs, and
/// disable (reason `ip_limit`, cut pending) any user whose distinct
/// source IPs inside the trailing hour exceed max_ips. Returns the
/// names newly disabled. Only IPs are stored, never destinations.
pub fn apply_access_log(users_file: &Path, users: &mut [J],
                        text: &str, now: u64) -> Vec<String> {
    let observed = parse_access_log(text);
    if observed.is_empty() { return Vec::new(); }
    let _lock = lock_file_for(&store_path(users_file));
    let mut store = load_store(users_file);
    if !store.get("enabled").map(|v| v.as_bool()).unwrap_or(false) {
        return Vec::new();
    }
    let mut touched: Vec<String> = Vec::new();
    for (name, ip) in &observed {
        let mut entries = conn_entries(&store, name);
        if let Some(e) = entries.iter_mut().find(|e|
            e.get("ip").map(|v| v.as_str()) == Some(ip.as_str())
            && e.get("hwid").map(|v| v.as_str()).unwrap_or("").is_empty()) {
            e.set("last", J::Num(now as f64));
            let hits = e.get("hits").map(|v| v.as_f64()).unwrap_or(0.0);
            e.set("hits", J::Num(hits + 1.0));
        } else if !entries.iter().any(|e|
            e.get("ip").map(|v| v.as_str()) == Some(ip.as_str())) {
            entries.push(obj(vec![
                ("ip", J::s(ip)), ("hwid", J::s("")), ("device", J::s("")),
                ("first", J::Num(now as f64)), ("last", J::Num(now as f64)),
                ("hits", J::Num(1.0)), ("blocked", J::Bool(false)),
            ]));
        }
        if entries.len() > CONN_CAP_PER_USER {
            entries.sort_by_key(|e| e.get("last").map(|v| v.as_f64() as u64).unwrap_or(0));
            entries.drain(..entries.len() - CONN_CAP_PER_USER);
        }
        set_conn_entries(&mut store, name, entries);
        if !touched.contains(name) { touched.push(name.clone()); }
    }
    let _ = save_store(users_file, &store);
    let mut disabled = Vec::new();
    for u in users.iter_mut() {
        let name = u.get("name").map(|v| v.as_str()).unwrap_or("").to_string();
        if !touched.contains(&name) { continue; }
        let max_ips = limits_of(u).get("max_ips")
            .map(|v| v.as_f64()).unwrap_or(0.0);
        if max_ips <= 0.0 { continue; }
        if u.get("disabled").map(|v| v.as_bool()).unwrap_or(false) { continue; }
        let entries = conn_entries(&store, &name);
        let recent: std::collections::BTreeSet<&str> = entries.iter()
            .filter(|e| now.saturating_sub(
                e.get("last").map(|v| v.as_f64() as u64).unwrap_or(0))
                <= IP_WINDOW_SECS)
            .map(|e| e.get("ip").map(|v| v.as_str()).unwrap_or(""))
            .filter(|i| !i.is_empty()).collect();
        if recent.len() as f64 > max_ips {
            u.set("disabled", J::Bool(true));
            u.set("disabled_reason", J::s("ip_limit"));
            u.set("engine_cut_pending", J::Bool(true));
            disabled.push(name);
        }
    }
    disabled
}

pub fn enforcement_matrix() -> J {
    let row = |limit: &str, how: &str, enforced: bool| obj(vec![
        ("limit", J::s(limit)), ("how", J::s(how)),
        ("enforced", J::Bool(enforced))]);
    J::Arr(vec![
        row("volume_cap_expiry_disable_blocked",
            "excluded from Xray/sing-box config + live rmu removal", true),
        row("daily_cap", "engine counters folded by engine-sync; excluded at cap, resets next panel-timezone day", true),
        row("time_window", "excluded from engine config outside the window (panel timezone); engine-sync applies within its interval", true),
        row("inbounds", "user only present in allowed inbounds of the generated config", true),
        row("multiplier", "billed usage = raw engine delta x multiplier", true),
        row("torrent_block", "Xray protocol rule / sing-box sniff+auth_user rule to blocked outbound", true),
        row("ad_block", "Xray geosite:category-ads-all (needs geosite.dat) / sing-box built-in domain list (partial)", true),
        row("max_devices_hwid", "enforced at subscription delivery (403 for a new device beyond the cap)", true),
        row("max_ips", "enforced at subscription delivery; with GAK_XRAY_ACCESS_LOG set, engine-sync also disables on breach", true),
        row("speed_up_down_mbps", "stored only: Xray/sing-box have no per-user rate limit", false),
    ])
}

// ---------- API ----------
fn err(code: u16, msg: impl Into<String>) -> (u16, String) { (code, msg.into()) }
fn valid_name(name: &str) -> bool {
    !name.is_empty() && name.chars().count() <= 64
        && !name.contains(">>>")
        && !name.chars().any(|c| c.is_control() || "<>\"'`".contains(c))
}
fn reseller_public(store: &J, users: &[J], r: &J) -> J {
    let name = r.get("name").map(|v| v.as_str()).unwrap_or("");
    let owned: Vec<&J> = users.iter().filter(|u| owner_of(u) == name).collect();
    let allocated: f64 = owned.iter()
        .map(|u| u.get("volume_gb").map(|v| v.as_f64()).unwrap_or(0.0)).sum();
    let used: f64 = owned.iter()
        .map(|u| u.get("used_bytes").map(|v| v.as_f64()).unwrap_or(0.0)).sum();
    let _ = store;
    obj(vec![
        ("name", J::s(name)),
        ("disabled", r.get("disabled").cloned().unwrap_or(J::Bool(false))),
        ("max_users", r.get("max_users").cloned().unwrap_or(J::Num(0.0))),
        ("max_volume_gb", r.get("max_volume_gb").cloned().unwrap_or(J::Num(0.0))),
        ("permissions", r.get("permissions").cloned().unwrap_or(J::Arr(vec![]))),
        ("users_count", J::Num(owned.len() as f64)),
        ("allocated_gb", J::Num(allocated)),
        ("used_bytes", J::Num(used)),
        ("created_unix", r.get("created_unix").cloned().unwrap_or(J::Num(0.0))),
    ])
}
fn group_public(g: &J) -> J {
    obj(vec![
        ("name", g.get("name").cloned().unwrap_or(J::s(""))),
        ("owner_id", g.get("owner_id").cloned().unwrap_or(J::s(""))),
        ("defaults", g.get("defaults").cloned().unwrap_or(obj(vec![]))),
    ])
}
fn parse_perms(j: &J) -> Result<Vec<String>, (u16, String)> {
    match j.get("permissions") {
        None => Ok(DEFAULT_PERMS.iter().map(|s| s.to_string()).collect()),
        Some(J::Arr(a)) => {
            let mut out = Vec::new();
            for p in a {
                let p = p.as_str();
                if !SECTIONS.contains(&p) {
                    return Err(err(400, format!("unknown permission section: {p}")));
                }
                if !out.iter().any(|x: &String| x == p) { out.push(p.to_string()); }
            }
            Ok(out)
        }
        _ => Err(err(400, "permissions must be an array of section names")),
    }
}
fn cap_num(j: &J, k: &str) -> Result<f64, (u16, String)> {
    match j.get(k) {
        None => Ok(0.0),
        Some(J::Num(n)) if n.is_finite() && *n >= 0.0 && *n <= 1e7 => Ok(*n),
        _ => Err(err(400, format!("{k} must be a number >= 0 (0 = no cap)"))),
    }
}
fn validate_group_defaults(store: &J, j: &J) -> Result<J, (u16, String)> {
    let d = j.get("defaults").cloned().unwrap_or(obj(vec![]));
    if !matches!(d, J::Obj(_)) {
        return Err(err(400, "defaults must be an object"));
    }
    let mut out = obj(vec![]);
    for k in ["volume_gb", "days"] {
        match d.get(k) {
            None => {}
            Some(J::Num(n)) if n.is_finite() && *n >= 0.0 && *n <= 1e6 =>
                out.set(k, J::Num(*n)),
            _ => return Err(err(400, format!("defaults.{k} must be a number >= 0"))),
        }
    }
    if let Some(l) = d.get("limits") {
        let limits = validate_limits(l, tz_offset_min(store))
            .map_err(|e| err(400, e))?;
        out.set("limits", limits);
    }
    Ok(out)
}

/// /api/seller/* — actor already authenticated by the panel gate.
/// `users` is the full user list (for caps/report scoping).
pub fn api(users_file: &Path, actor: &Actor, method: &str, path: &str,
           body: &str, users: &[J]) -> Result<String, (u16, String)> {
    let _lock = lock_file_for(&store_path(users_file))
        .map_err(|e| err(503, e))?;
    let mut store = load_store(users_file);
    let is_enabled = store.get("enabled").map(|v| v.as_bool()).unwrap_or(false);
    // GET connections carries the raw query string in `body`.
    let body_j = if method != "POST" || body.trim().is_empty() {
        obj(vec![])
    } else { parse_json(body).map_err(|e| err(400, e))? };

    // State is readable by any actor (the UI needs to know whether
    // to show the enable card); everything else needs the module on.
    if method == "GET" && path == "/api/seller" {
        let resellers: Vec<J> = if actor.owner {
            store.get("resellers").map(|v| v.as_arr()).unwrap_or(&[])
                .iter().map(|r| reseller_public(&store, users, r)).collect()
        } else { Vec::new() };
        let groups: Vec<J> = store.get("groups").map(|v| v.as_arr()).unwrap_or(&[])
            .iter().filter(|g| group_visible(actor, g)).map(group_public).collect();
        let own = if actor.owner { None } else {
            reseller_rec(&store, &actor.name)
                .map(|r| reseller_public(&store, users, r))
        };
        return Ok(obj(vec![
            ("ok", J::Bool(true)),
            ("enabled", J::Bool(is_enabled)),
            ("tz_offset_min", J::Num(tz_offset_min(&store) as f64)),
            ("actor", actor.to_json()),
            ("sections", J::Arr(SECTIONS.iter().map(|s| J::s(s)).collect())),
            ("resellers", J::Arr(resellers)),
            ("own", own.unwrap_or(J::Null)),
            ("groups", J::Arr(groups)),
            ("enforcement", enforcement_matrix()),
        ]).render());
    }
    if method == "POST" && path == "/api/seller/enable" {
        if !actor.owner {
            return Err(err(403, "only the owner can switch the seller module"));
        }
        let on = match body_j.get("enabled") {
            Some(J::Bool(b)) => *b,
            _ => return Err(err(400, "enabled must be a boolean")),
        };
        store.set("enabled", J::Bool(on));
        push_audit(&mut store, actor.label(),
                   if on { "seller.enable" } else { "seller.disable" }, "", "");
        save_store(users_file, &store).map_err(|e| err(500, e))?;
        return Ok(obj(vec![("ok", J::Bool(true)), ("enabled", J::Bool(on))]).render());
    }
    if !is_enabled {
        return Err(err(403, "seller module is off; the owner can enable it in the Seller section"));
    }
    match (method, path) {
        ("POST", "/api/seller/timezone") => {
            if !actor.owner {
                return Err(err(403, "only the owner can set the panel timezone"));
            }
            let off = match body_j.get("tz_offset_min") {
                Some(J::Num(n)) if n.fract() == 0.0 && (-720.0..=840.0).contains(n) =>
                    *n as i64,
                _ => return Err(err(400, "tz_offset_min must be minutes east of UTC, -720..840")),
            };
            store.set("tz_offset_min", J::Num(off as f64));
            push_audit(&mut store, actor.label(), "seller.timezone", "",
                       &format!("tz_offset_min={off}"));
            save_store(users_file, &store).map_err(|e| err(500, e))?;
            Ok(obj(vec![("ok", J::Bool(true)),
                        ("tz_offset_min", J::Num(off as f64))]).render())
        }
        ("POST", "/api/seller/resellers") => {
            if !actor.owner {
                return Err(err(403, "only the owner can create resellers"));
            }
            let name = body_j.get("name").map(|v| v.as_str().trim().to_string())
                .unwrap_or_default();
            if !valid_name(&name) || name == "owner" {
                return Err(err(400, "reseller name required (max 64 chars)"));
            }
            if reseller_rec(&store, &name).is_some() {
                return Err(err(400, "reseller already exists"));
            }
            let password = body_j.get("password").map(|v| v.as_str()).unwrap_or("");
            if password.chars().count() < 8 {
                return Err(err(400, "reseller password must be at least 8 characters"));
            }
            let salt = crypto::token_urlsafe(16);
            let rec = obj(vec![
                ("name", J::s(&name)),
                ("salt", J::s(&salt)),
                ("hash", J::s(&hash_password(&salt, password))),
                ("disabled", J::Bool(false)),
                ("max_users", J::Num(cap_num(&body_j, "max_users")?)),
                ("max_volume_gb", J::Num(cap_num(&body_j, "max_volume_gb")?)),
                ("permissions", J::Arr(parse_perms(&body_j)?
                    .iter().map(|p| J::s(p)).collect())),
                ("created_unix", J::Num(now_s() as f64)),
            ]);
            let mut all = store.get("resellers").map(|v| v.as_arr().to_vec())
                .unwrap_or_default();
            all.push(rec);
            store.set("resellers", J::Arr(all));
            push_audit(&mut store, actor.label(), "reseller.create", &name, "");
            save_store(users_file, &store).map_err(|e| err(500, e))?;
            Ok(obj(vec![("ok", J::Bool(true)), ("name", J::s(&name))]).render())
        }
        ("POST", "/api/seller/resellers/update")
        | ("POST", "/api/seller/resellers/delete") => {
            if !actor.owner {
                return Err(err(403, "only the owner can manage resellers"));
            }
            let name = body_j.get("name").map(|v| v.as_str().to_string())
                .unwrap_or_default();
            let mut all = store.get("resellers").map(|v| v.as_arr().to_vec())
                .unwrap_or_default();
            let idx = all.iter().position(|r|
                r.get("name").map(|v| v.as_str()) == Some(name.as_str()))
                .ok_or_else(|| err(404, "no such reseller"))?;
            if path.ends_with("/delete") {
                // Owned users stay, owned by nobody: the owner takes
                // them over (owner_id is cleared by the caller path
                // in main via users rewrite is NOT done here; the
                // users keep the old owner_id and only the owner can
                // see them, which is the safe failure mode).
                all.remove(idx);
                store.set("resellers", J::Arr(all));
                push_audit(&mut store, actor.label(), "reseller.delete", &name, "");
                save_store(users_file, &store).map_err(|e| err(500, e))?;
                return Ok("{\"ok\":true,\"deleted\":true}".into());
            }
            if body_j.get("max_users").is_some() {
                all[idx].set("max_users", J::Num(cap_num(&body_j, "max_users")?));
            }
            if body_j.get("max_volume_gb").is_some() {
                all[idx].set("max_volume_gb",
                             J::Num(cap_num(&body_j, "max_volume_gb")?));
            }
            if body_j.get("permissions").is_some() {
                all[idx].set("permissions", J::Arr(parse_perms(&body_j)?
                    .iter().map(|p| J::s(p)).collect()));
            }
            if let Some(d) = body_j.get("disabled") {
                match d {
                    J::Bool(b) => all[idx].set("disabled", J::Bool(*b)),
                    _ => return Err(err(400, "disabled must be a boolean")),
                }
            }
            if let Some(pw) = body_j.get("password") {
                let pw = pw.as_str();
                if pw.chars().count() < 8 {
                    return Err(err(400, "reseller password must be at least 8 characters"));
                }
                let salt = crypto::token_urlsafe(16);
                all[idx].set("salt", J::s(&salt));
                all[idx].set("hash", J::s(&hash_password(&salt, pw)));
            }
            store.set("resellers", J::Arr(all));
            push_audit(&mut store, actor.label(), "reseller.update", &name, "");
            save_store(users_file, &store).map_err(|e| err(500, e))?;
            Ok("{\"ok\":true}".into())
        }
        ("POST", "/api/seller/groups")
        | ("POST", "/api/seller/groups/update")
        | ("POST", "/api/seller/groups/delete") => {
            if !actor.can("groups_edit") {
                return Err(err(403, "missing permission: groups_edit"));
            }
            let name = body_j.get("name").map(|v| v.as_str().trim().to_string())
                .unwrap_or_default();
            if !valid_name(&name) {
                return Err(err(400, "group name required (max 64 chars)"));
            }
            let mut all = store.get("groups").map(|v| v.as_arr().to_vec())
                .unwrap_or_default();
            let existing = all.iter().position(|g|
                g.get("name").map(|v| v.as_str()) == Some(name.as_str()));
            if path == "/api/seller/groups" {
                if existing.is_some() {
                    return Err(err(400, "group already exists"));
                }
                let defaults = validate_group_defaults(&store, &body_j)?;
                all.push(obj(vec![
                    ("name", J::s(&name)),
                    ("owner_id", J::s(&actor.name)),
                    ("defaults", defaults),
                ]));
                store.set("groups", J::Arr(all));
                push_audit(&mut store, actor.label(), "group.create", &name, "");
                save_store(users_file, &store).map_err(|e| err(500, e))?;
                return Ok(obj(vec![("ok", J::Bool(true)),
                                   ("name", J::s(&name))]).render());
            }
            let idx = existing.ok_or_else(|| err(404, "no such group"))?;
            if !actor.owner
                && all[idx].get("owner_id").map(|v| v.as_str()).unwrap_or("")
                    != actor.name {
                return Err(err(404, "no such group"));
            }
            if path.ends_with("/delete") {
                all.remove(idx);
                store.set("groups", J::Arr(all));
                push_audit(&mut store, actor.label(), "group.delete", &name, "");
                save_store(users_file, &store).map_err(|e| err(500, e))?;
                return Ok("{\"ok\":true,\"deleted\":true}".into());
            }
            let defaults = validate_group_defaults(&store, &body_j)?;
            all[idx].set("defaults", defaults);
            store.set("groups", J::Arr(all));
            push_audit(&mut store, actor.label(), "group.update", &name, "");
            save_store(users_file, &store).map_err(|e| err(500, e))?;
            Ok("{\"ok\":true}".into())
        }
        ("GET", "/api/seller/audit") => {
            if !actor.owner && !actor.can("audit") {
                return Err(err(403, "missing permission: audit"));
            }
            let entries: Vec<J> = store.get("audit")
                .map(|v| v.as_arr()).unwrap_or(&[]).iter().rev()
                .filter(|e| actor.owner
                    || e.get("actor").map(|v| v.as_str()) == Some(actor.name.as_str()))
                .take(500).cloned().collect();
            Ok(obj(vec![("ok", J::Bool(true)),
                        ("audit", J::Arr(entries))]).render())
        }
        ("GET", "/api/seller/connections") => {
            if !actor.can("connections") {
                return Err(err(403, "missing permission: connections"));
            }
            // ?name= one user (scoped); without it, every visible user.
            let query_name = path_name_query(body); // body carries query for GET
            let mut report = Vec::new();
            for u in users {
                if !visible(actor, u) { continue; }
                let name = u.get("name").map(|v| v.as_str()).unwrap_or("");
                if let Some(q) = &query_name {
                    if name != q { continue; }
                }
                let entries = conn_entries(&store, name);
                if entries.is_empty() && query_name.is_none() { continue; }
                report.push(obj(vec![
                    ("name", J::s(name)),
                    ("owner_id", J::s(owner_of(u))),
                    ("connections", J::Arr(entries)),
                ]));
            }
            if let Some(q) = &query_name {
                if report.is_empty() {
                    return Err(err(404, format!("no such user: {q}")));
                }
            }
            Ok(obj(vec![("ok", J::Bool(true)),
                        ("report", J::Arr(report))]).render())
        }
        ("POST", "/api/seller/connections/block")
        | ("POST", "/api/seller/connections/reset") => {
            if !actor.can("connections") {
                return Err(err(403, "missing permission: connections"));
            }
            let name = body_j.get("name").map(|v| v.as_str().to_string())
                .unwrap_or_default();
            let target = users.iter().find(|u|
                u.get("name").map(|v| v.as_str()) == Some(name.as_str())
                && visible(actor, u))
                .ok_or_else(|| err(404, "no such user"))?;
            let _ = target;
            if path.ends_with("/reset") {
                set_conn_entries(&mut store, &name, Vec::new());
                push_audit(&mut store, actor.label(),
                           "connections.reset", &name, "");
                save_store(users_file, &store).map_err(|e| err(500, e))?;
                return Ok("{\"ok\":true,\"reset\":true}".into());
            }
            let ip = clean_field(body_j.get("ip").map(|v| v.as_str()).unwrap_or(""), 64);
            let hwid = clean_field(
                body_j.get("hwid").map(|v| v.as_str()).unwrap_or(""), 128);
            if ip.is_empty() && hwid.is_empty() {
                return Err(err(400, "ip or hwid required"));
            }
            let blocked = match body_j.get("blocked") {
                None => true,
                Some(J::Bool(b)) => *b,
                _ => return Err(err(400, "blocked must be a boolean")),
            };
            let mut entries = conn_entries(&store, &name);
            let mut found = false;
            for e in entries.iter_mut() {
                let ip_match = !ip.is_empty()
                    && e.get("ip").map(|v| v.as_str()) == Some(ip.as_str());
                let hwid_match = !hwid.is_empty()
                    && e.get("hwid").map(|v| v.as_str()) == Some(hwid.as_str());
                if ip_match || hwid_match {
                    e.set("blocked", J::Bool(blocked));
                    found = true;
                }
            }
            if !found {
                // Pre-block an IP/device that has not connected yet.
                entries.push(obj(vec![
                    ("ip", J::s(&ip)), ("hwid", J::s(&hwid)),
                    ("device", J::s("")), ("first", J::Num(now_s() as f64)),
                    ("last", J::Num(0.0)), ("hits", J::Num(0.0)),
                    ("blocked", J::Bool(blocked)),
                ]));
            }
            set_conn_entries(&mut store, &name, entries);
            push_audit(&mut store, actor.label(),
                       if blocked { "connections.block" }
                       else { "connections.unblock" },
                       &name, &format!("ip={ip} hwid={hwid}"));
            save_store(users_file, &store).map_err(|e| err(500, e))?;
            Ok(obj(vec![("ok", J::Bool(true)),
                        ("blocked", J::Bool(blocked))]).render())
        }
        _ => Err(err(404, "unknown seller endpoint")),
    }
}
fn path_name_query(body: &str) -> Option<String> {
    // GET connections passes the raw query string as `body`.
    body.split('&').find_map(|kv| kv.split_once('='))
        .filter(|(k, _)| *k == "name")
        .map(|(_, v)| crate::crypto::url_decode(v))
        .filter(|v| !v.is_empty())
}

/// CLI: grandgetta seller status|enable|disable [--users-file F]
pub fn run(args: &[String]) -> i32 {
    let users_file = args.windows(2)
        .find(|w| w[0] == "--users-file").map(|w| PathBuf::from(&w[1]))
        .or_else(|| std::env::var("GAK_USERS_FILE").ok().map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("users.json"));
    match args.get(1).map(|s| s.as_str()) {
        Some("status") => {
            let store = load_store(&users_file);
            println!("{}", obj(vec![
                ("enabled", store.get("enabled").cloned().unwrap_or(J::Bool(false))),
                ("tz_offset_min", J::Num(tz_offset_min(&store) as f64)),
                ("resellers", J::Num(store.get("resellers")
                    .map(|v| v.as_arr().len()).unwrap_or(0) as f64)),
                ("groups", J::Num(store.get("groups")
                    .map(|v| v.as_arr().len()).unwrap_or(0) as f64)),
                ("audit_entries", J::Num(store.get("audit")
                    .map(|v| v.as_arr().len()).unwrap_or(0) as f64)),
                ("store", J::s(&store_path(&users_file).display().to_string())),
            ]).render());
            0
        }
        Some(cmd @ ("enable" | "disable")) => {
            let actor = Actor::owner();
            let on = cmd == "enable";
            match api(&users_file, &actor, "POST", "/api/seller/enable",
                      &format!("{{\"enabled\":{on}}}"), &[]) {
                Ok(out) => { println!("{out}"); 0 }
                Err((_, e)) => { eprintln!("seller: {e}"); 1 }
            }
        }
        _ => {
            eprintln!("usage: grandgetta seller status|enable|disable [--users-file F]");
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir()
            .join(format!("gg-seller-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d.join("users.json")
    }
    fn user(name: &str, owner: &str, volume_gb: f64) -> J {
        obj(vec![("name", J::s(name)), ("owner_id", J::s(owner)),
                 ("volume_gb", J::Num(volume_gb)),
                 ("used_bytes", J::Num(0.0)),
                 ("uuid", J::s("11111111-2222-4333-8444-555555555555"))])
    }
    fn setup(tag: &str) -> PathBuf {
        let f = tmp(tag);
        let owner = Actor::owner();
        api(&f, &owner, "POST", "/api/seller/enable",
            "{\"enabled\":true}", &[]).unwrap();
        api(&f, &owner, "POST", "/api/seller/resellers",
            "{\"name\":\"ali-shop\",\"password\":\"correct horse battery\",\
              \"max_users\":2,\"max_volume_gb\":100}", &[]).unwrap();
        f
    }
    #[test] fn disabled_by_default_and_reseller_cannot_login() {
        let f = tmp("off");
        assert!(!enabled(&f));
        let owner = Actor::owner();
        // Creating a reseller while off is refused (enable first).
        assert!(api(&f, &owner, "POST", "/api/seller/resellers",
            "{\"name\":\"x\",\"password\":\"longenough\"}", &[]).is_err());
        let f = setup("off2");
        assert!(enabled(&f));
        assert!(authenticate(&f, "ali-shop", "correct horse battery").is_some());
        assert!(authenticate(&f, "ali-shop", "wrong password").is_none());
        assert!(authenticate(&f, "nobody", "correct horse battery").is_none());
        // Password is never stored in plaintext.
        let raw = std::fs::read_to_string(store_path(&f)).unwrap();
        assert!(!raw.contains("correct horse"), "plaintext password stored");
        // Switching off locks the reseller out instantly.
        api(&f, &owner, "POST", "/api/seller/enable",
            "{\"enabled\":false}", &[]).unwrap();
        assert!(authenticate(&f, "ali-shop", "correct horse battery").is_none());
        assert!(actor_for(&f, "ali-shop").is_none());
    }
    #[test] fn reseller_caps_and_scoping() {
        let f = setup("caps");
        let actor = authenticate(&f, "ali-shop", "correct horse battery").unwrap();
        let store = load_store(&f);
        let users = vec![user("a1", "ali-shop", 60.0), user("boss", "", 10.0)];
        // One more user fits count (2) but 60+50 > 100 GB allocated.
        assert!(check_caps(&store, &actor, &users, 50.0, true, "").is_err());
        assert!(check_caps(&store, &actor, &users, 40.0, true, "").is_ok());
        // Unlimited volume would bypass the cap: refused.
        assert!(check_caps(&store, &actor, &users, 0.0, true, "").is_err());
        let users2 = vec![user("a1", "ali-shop", 10.0),
                          user("a2", "ali-shop", 10.0)];
        // Count cap: third user refused even with tiny volume.
        assert!(check_caps(&store, &actor, &users2, 1.0, true, "").is_err());
        // Edit excluding self: raising a1 to 90 fits (10+90=100).
        assert!(check_caps(&store, &actor, &users2, 90.0, false, "a1").is_ok());
        assert!(check_caps(&store, &actor, &users2, 91.0, false, "a1").is_err());
        // Scoping: owner users invisible, own visible.
        assert!(!visible(&actor, &users[1]));
        assert!(visible(&actor, &users[0]));
        assert!(visible(&Actor::owner(), &users[1]));
    }
    #[test] fn permissions_gate_sections_and_owner_only_ops() {
        let f = setup("perms");
        let actor = authenticate(&f, "ali-shop", "correct horse battery").unwrap();
        assert!(actor.can("users_create"));
        assert!(!actor.can("settings"));
        assert!(!actor.can("audit")); // not in default perms
        // Reseller cannot create resellers, toggle module, set tz.
        for (path, body) in [
            ("/api/seller/resellers", "{\"name\":\"y\",\"password\":\"longenough\"}"),
            ("/api/seller/enable", "{\"enabled\":false}"),
            ("/api/seller/timezone", "{\"tz_offset_min\":0}"),
            ("/api/seller/resellers/delete", "{\"name\":\"ali-shop\"}"),
        ] {
            let r = api(&f, &actor, "POST", path, body, &[]);
            assert_eq!(r.unwrap_err().0, 403, "{path}");
        }
        // Audit view denied without the audit permission.
        assert_eq!(api(&f, &actor, "GET", "/api/seller/audit", "", &[])
            .unwrap_err().0, 403);
        // Unknown permission section rejected at create time.
        let owner = Actor::owner();
        assert!(api(&f, &owner, "POST", "/api/seller/resellers",
            "{\"name\":\"z\",\"password\":\"longenough\",\
              \"permissions\":[\"users\",\"root\"]}", &[]).is_err());
    }
    #[test] fn groups_defaults_and_visibility() {
        let f = setup("groups");
        let owner = Actor::owner();
        api(&f, &owner, "POST", "/api/seller/groups",
            "{\"name\":\"gold\",\"defaults\":{\"volume_gb\":50,\"days\":30,\
              \"limits\":{\"max_devices\":2,\"ad_block\":true,\
              \"torrent_block\":true,\"multiplier\":2}}}", &[]).unwrap();
        let store = load_store(&f);
        let g = group_rec(&store, "gold").unwrap();
        let actor = authenticate(&f, "ali-shop", "correct horse battery").unwrap();
        assert!(group_visible(&actor, g), "owner group is global");
        // Reseller without groups_edit cannot create groups.
        assert_eq!(api(&f, &actor, "POST", "/api/seller/groups",
            "{\"name\":\"mine\",\"defaults\":{}}", &[]).unwrap_err().0, 403);
        // Defaults validated: bad multiplier refused.
        assert!(api(&f, &owner, "POST", "/api/seller/groups",
            "{\"name\":\"bad\",\"defaults\":{\"limits\":{\"multiplier\":0}}}", &[])
            .is_err());
    }
    #[test] fn limits_validation_window_and_daily() {
        let l = validate_limits(&parse_json(
            "{\"max_ips\":2,\"window_start_min\":1320,\"window_end_min\":360,\
              \"multiplier\":1.5}").unwrap(), 210).unwrap();
        // 22:00-06:00 Tehran (UTC+3:30): 20:00 UTC = 23:30 Tehran, inside.
        let t = |h: u64| h * 3600 + 86400 * 20000;
        assert!(in_window(&l, t(20)));
        assert!(in_window(&l, t(1))); // 04:30 Tehran
        assert!(!in_window(&l, t(10))); // 13:30 Tehran
        // Half a window is an error, not a silent ignore.
        assert!(validate_limits(&parse_json(
            "{\"window_start_min\":60}").unwrap(), 210).is_err());
        assert!(validate_limits(&parse_json(
            "{\"inbounds\":[\"bad tag!\"]}").unwrap(), 210).is_err());
        let l2 = validate_limits(&parse_json(
            "{\"daily_cap_gb\":1}").unwrap(), 210).unwrap();
        let now = t(10);
        let mut u = user("a", "", 0.0);
        u.set("daily_day", J::Num(day_number(now, 210) as f64));
        u.set("daily_used_bytes", J::Num(2.0 * 1073741824.0));
        assert!(daily_cap_reached(&u, &l2, now));
        // Next panel day: cap resets without any manual action.
        assert!(!daily_cap_reached(&u, &l2, now + 86400));
    }
    #[test] fn connection_caps_block_and_report() {
        let f = setup("conn");
        let mut u = user("a1", "ali-shop", 10.0);
        u.set("limits", validate_limits(&parse_json(
            "{\"max_devices\":1,\"max_ips\":1}").unwrap(), 210).unwrap());
        record_connection(&f, &u, "1.2.3.4", "hwid-1", "phone").unwrap();
        // Same device again: fine. Second device: refused.
        record_connection(&f, &u, "1.2.3.4", "hwid-1", "phone").unwrap();
        assert!(record_connection(&f, &u, "1.2.3.4", "hwid-2", "tablet")
            .unwrap_err().contains("device limit"));
        // Second IP within the hour: refused.
        assert!(record_connection(&f, &u, "5.6.7.8", "hwid-1", "phone")
            .unwrap_err().contains("IP limit"));
        // Owner blocks the device: even the known device is refused.
        let owner = Actor::owner();
        let users = vec![u.clone()];
        api(&f, &owner, "POST", "/api/seller/connections/block",
            "{\"name\":\"a1\",\"hwid\":\"hwid-1\",\"blocked\":true}", &users)
            .unwrap();
        assert!(record_connection(&f, &u, "1.2.3.4", "hwid-1", "phone")
            .unwrap_err().contains("blocked"));
        // Unblock + reset clears devices.
        api(&f, &owner, "POST", "/api/seller/connections/block",
            "{\"name\":\"a1\",\"hwid\":\"hwid-1\",\"blocked\":false}", &users)
            .unwrap();
        api(&f, &owner, "POST", "/api/seller/connections/reset",
            "{\"name\":\"a1\"}", &users).unwrap();
        record_connection(&f, &u, "9.9.9.9", "hwid-2", "tablet").unwrap();
        // Report is scoped: another reseller sees nothing of a1.
        api(&f, &owner, "POST", "/api/seller/resellers",
            "{\"name\":\"other\",\"password\":\"longenough\"}", &[]).unwrap();
        let other = authenticate(&f, "other", "longenough").unwrap();
        assert_eq!(api(&f, &other, "GET", "/api/seller/connections",
            "name=a1", &users).unwrap_err().0, 404);
        let report = api(&f, &owner, "GET", "/api/seller/connections",
            "name=a1", &users).unwrap();
        assert!(report.contains("9.9.9.9") && report.contains("hwid-2"));
    }
    #[test] fn access_log_ip_limit_disables() {
        let f = setup("accesslog");
        let mut u = user("a1", "ali-shop", 10.0);
        u.set("limits", validate_limits(&parse_json(
            "{\"max_ips\":1}").unwrap(), 210).unwrap());
        let mut users = vec![u];
        let log = "\
2026/12/21 10:00:00 from tcp:1.2.3.4:5555 accepted tcp:example.com:443 [grandgetta-vless >> direct] email: a1\n\
2026/12/21 10:01:00 from tcp:5.6.7.8:5556 accepted tcp:secret.example:443 [grandgetta-vless >> direct] email: a1\n\
garbage line without email\n";
        let parsed = parse_access_log(log);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0], ("a1".into(), "1.2.3.4".into()));
        let disabled = apply_access_log(&f, &mut users, log, now_s());
        assert_eq!(disabled, vec!["a1".to_string()]);
        assert!(users[0].get("disabled").unwrap().as_bool());
        assert_eq!(users[0].get("disabled_reason").unwrap().as_str(), "ip_limit");
        assert!(users[0].get("engine_cut_pending").unwrap().as_bool());
        // Destinations are never stored.
        let raw = std::fs::read_to_string(store_path(&f)).unwrap();
        assert!(!raw.contains("secret.example") && !raw.contains("example.com"));
    }
    #[test] fn audit_records_actions() {
        let f = setup("audit");
        let owner = Actor::owner();
        let actor = authenticate(&f, "ali-shop", "correct horse battery").unwrap();
        audit(&f, &actor, "user.create", "a1", "volume_gb=10");
        let out = api(&f, &owner, "GET", "/api/seller/audit", "", &[]).unwrap();
        assert!(out.contains("reseller.create"), "{out}");
        assert!(out.contains("user.create") && out.contains("ali-shop"), "{out}");
        // No password material in the audit log.
        assert!(!out.contains("correct horse"));
    }
}
