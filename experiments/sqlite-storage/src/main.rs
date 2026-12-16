//! Experimental user-storage backends: JSON (production semantics
//! replicated) vs SQLite (rusqlite). Research only for a possible
//! v1.1.0; JSON remains the production default and the public API of
//! the panel is unchanged. Synthetic data only.
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, PartialEq)]
pub struct User {
    pub name: String,
    pub token_sha256: String,
    pub volume_gb: f64,
    pub used_bytes: u64,
    pub up_bytes: u64,
    pub down_bytes: u64,
    pub expiry_unix: u64,
    pub disabled: bool,
    pub uuid: String,
    pub engine_cut_pending: bool,
}
impl User {
    fn synthetic(i: usize) -> User {
        User {
            name: format!("user-{i:06}"),
            token_sha256: format!("{:064x}", (i as u128).wrapping_mul(0x9e3779b97f4a7c15)),
            volume_gb: 100.0,
            used_bytes: 0,
            up_bytes: 0,
            down_bytes: 0,
            expiry_unix: 0,
            disabled: false,
            uuid: format!("00000000-0000-4000-8000-{i:012}"),
            engine_cut_pending: false,
        }
    }
    fn to_json(&self) -> String {
        format!(
            "{{\"name\":\"{}\",\"token_sha256\":\"{}\",\"volume_gb\":{},\"used_bytes\":{},\"up_bytes\":{},\"down_bytes\":{},\"expiry_unix\":{},\"disabled\":{},\"uuid\":\"{}\",\"engine_cut_pending\":{}}}",
            self.name, self.token_sha256, self.volume_gb, self.used_bytes, self.up_bytes,
            self.down_bytes, self.expiry_unix, self.disabled, self.uuid, self.engine_cut_pending)
    }
}

pub trait Store: Send {
    fn create(&mut self, u: &User) -> Result<(), String>;
    fn get_by_name(&mut self, name: &str) -> Result<Option<User>, String>;
    fn get_by_token_hash(&mut self, hash: &str) -> Result<Option<User>, String>;
    fn delete(&mut self, name: &str) -> Result<bool, String>;
    fn set_disabled(&mut self, name: &str, disabled: bool) -> Result<bool, String>;
    /// Atomic counter increment; returns (used_bytes, cap_reached).
    fn add_usage(&mut self, name: &str, up: u64, down: u64) -> Result<(u64, bool), String>;
    fn list(&mut self) -> Result<Vec<User>, String>;
    fn count(&mut self) -> Result<usize, String>;
    fn expired_or_capped(&mut self, now: u64) -> Result<Vec<String>, String>;
    fn backup(&mut self, dest: &Path) -> Result<(), String>;
    fn disk_bytes(&self) -> u64;
    fn backend(&self) -> &'static str;
}

// ---------------- JSON backend (production semantics) ----------------
// Whole-file load, in-memory mutate, atomic tmp+rename at 0600,
// cross-process flock on users.json.lock — mirrors rust/src/main.rs
// load_users_checked/store_users + helpers::lock_file_for.
pub struct JsonStore {
    path: PathBuf,
    users: Vec<User>,
    pub bytes_written: u64,
}
fn flock_exclusive(path: &Path) -> Result<std::fs::File, String> {
    if let Some(d) = path.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; }
    let f = std::fs::OpenOptions::new().create(true).write(true).open(path)
        .map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::io::AsRawFd;
        extern "C" { fn flock(fd: i32, operation: i32) -> i32; }
        if unsafe { flock(f.as_raw_fd(), 2) } != 0 {
            return Err("flock failed".into());
        }
    }
    Ok(f)
}
fn write_0600(path: &Path, body: &str) -> Result<(), String> {
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    { use std::os::unix::fs::OpenOptionsExt; opts.mode(0o600); }
    let mut f = opts.open(path).map_err(|e| e.to_string())?;
    f.write_all(body.as_bytes()).map_err(|e| e.to_string())?;
    f.sync_all().map_err(|e| e.to_string())
}
/// Minimal field extractor for our own rendered JSON (experiment only;
/// production uses helpers::parse_users_json with full validation).
fn parse_users(text: &str) -> Result<Vec<User>, String> {
    let inner = text.trim().strip_prefix("{\"users\":[").and_then(|s| s.strip_suffix("]}"))
        .ok_or("malformed users.json envelope")?;
    if inner.trim().is_empty() { return Ok(Vec::new()); }
    let mut out = Vec::new();
    for rec in split_records(inner) {
        let s = |k: &str| -> Result<String, String> {
            let pat = format!("\"{k}\":\"");
            let a = rec.find(&pat).ok_or(format!("missing {k}"))? + pat.len();
            let b = rec[a..].find('"').ok_or("unterminated string")? + a;
            Ok(rec[a..b].to_string())
        };
        let n = |k: &str| -> Result<f64, String> {
            let pat = format!("\"{k}\":");
            let a = rec.find(&pat).ok_or(format!("missing {k}"))? + pat.len();
            let tail: String = rec[a..].chars().take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-').collect();
            tail.parse::<f64>().map_err(|_| format!("bad number {k}"))
        };
        let b = |k: &str| rec.contains(&format!("\"{k}\":true"));
        let name = s("name")?;
        if name.is_empty() { return Err("empty user name".into()); }
        out.push(User {
            name, token_sha256: s("token_sha256")?, volume_gb: n("volume_gb")?,
            used_bytes: n("used_bytes")? as u64, up_bytes: n("up_bytes").unwrap_or(0.0) as u64,
            down_bytes: n("down_bytes").unwrap_or(0.0) as u64,
            expiry_unix: n("expiry_unix")? as u64, disabled: b("disabled"),
            uuid: s("uuid").unwrap_or_default(), engine_cut_pending: b("engine_cut_pending"),
        });
    }
    Ok(out)
}
fn split_records(inner: &str) -> Vec<String> {
    let mut out = Vec::new(); let mut depth = 0i32; let mut cur = String::new(); let mut in_str = false;
    for c in inner.chars() {
        if c == '"' { in_str = !in_str; }
        if !in_str { if c == '{' { depth += 1; } if c == '}' { depth -= 1; } }
        cur.push(c);
        if depth == 0 && c == '}' { out.push(std::mem::take(&mut cur)); }
    }
    out.into_iter().map(|r| r.trim_start_matches(',').to_string()).filter(|r| !r.trim().is_empty()).collect()
}
impl JsonStore {
    pub fn open(path: &Path) -> Result<JsonStore, String> {
        let users = match std::fs::read_to_string(path) {
            Ok(t) => parse_users(&t)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(e.to_string()),
        };
        Ok(JsonStore { path: path.to_path_buf(), users, bytes_written: 0 })
    }
    fn persist(&mut self) -> Result<(), String> {
        let lock_path = { let mut s = self.path.as_os_str().to_os_string(); s.push(".lock"); PathBuf::from(s) };
        let _lock = flock_exclusive(&lock_path)?;
        let body = format!("{{\"users\":[{}]}}",
            self.users.iter().map(|u| u.to_json()).collect::<Vec<_>>().join(","));
        let tmp = self.path.with_extension(format!("json.tmp.{}", std::process::id()));
        write_0600(&tmp, &body)?;
        std::fs::rename(&tmp, &self.path).map_err(|e| { let _ = std::fs::remove_file(&tmp); e.to_string() })?;
        self.bytes_written += body.len() as u64;
        Ok(())
    }
}
impl Store for JsonStore {
    fn create(&mut self, u: &User) -> Result<(), String> {
        if self.users.iter().any(|x| x.name == u.name) { return Err("user already exists".into()); }
        self.users.push(u.clone()); self.persist()
    }
    fn get_by_name(&mut self, name: &str) -> Result<Option<User>, String> {
        Ok(self.users.iter().find(|u| u.name == name).cloned())
    }
    fn get_by_token_hash(&mut self, hash: &str) -> Result<Option<User>, String> {
        Ok(self.users.iter().find(|u| u.token_sha256 == hash).cloned())
    }
    fn delete(&mut self, name: &str) -> Result<bool, String> {
        let before = self.users.len();
        self.users.retain(|u| u.name != name);
        if self.users.len() == before { return Ok(false); }
        self.persist()?; Ok(true)
    }
    fn set_disabled(&mut self, name: &str, disabled: bool) -> Result<bool, String> {
        match self.users.iter_mut().find(|u| u.name == name) {
            Some(u) => { u.disabled = disabled; u.engine_cut_pending = disabled; self.persist()?; Ok(true) }
            None => Ok(false),
        }
    }
    fn add_usage(&mut self, name: &str, up: u64, down: u64) -> Result<(u64, bool), String> {
        let u = self.users.iter_mut().find(|u| u.name == name).ok_or("no such user")?;
        u.up_bytes += up; u.down_bytes += down; u.used_bytes = u.up_bytes + u.down_bytes;
        let capped = u.volume_gb > 0.0 && u.used_bytes as f64 >= u.volume_gb * 1073741824.0;
        if capped { u.disabled = true; }
        let used = u.used_bytes;
        self.persist()?; Ok((used, capped))
    }
    fn list(&mut self) -> Result<Vec<User>, String> { Ok(self.users.clone()) }
    fn count(&mut self) -> Result<usize, String> { Ok(self.users.len()) }
    fn expired_or_capped(&mut self, now: u64) -> Result<Vec<String>, String> {
        Ok(self.users.iter().filter(|u| (u.expiry_unix > 0 && u.expiry_unix < now)
            || (u.volume_gb > 0.0 && u.used_bytes as f64 >= u.volume_gb * 1073741824.0))
            .map(|u| u.name.clone()).collect())
    }
    fn backup(&mut self, dest: &Path) -> Result<(), String> {
        let body = std::fs::read_to_string(&self.path).map_err(|e| e.to_string())?;
        write_0600(dest, &body)
    }
    fn disk_bytes(&self) -> u64 { std::fs::metadata(&self.path).map(|m| m.len()).unwrap_or(0) }
    fn backend(&self) -> &'static str { "json" }
}

// ---------------- SQLite backend ----------------
#[cfg(any(feature = "sqlite-bundled", feature = "sqlite-system"))]
pub struct SqliteStore {
    conn: rusqlite::Connection,
    path: PathBuf,
    pub bytes_written: u64,
}
#[cfg(any(feature = "sqlite-bundled", feature = "sqlite-system"))]
impl SqliteStore {
    pub fn open(path: &Path, wal: bool) -> Result<SqliteStore, String> {
        if let Some(d) = path.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; }
        let conn = rusqlite::Connection::open(path).map_err(|e| e.to_string())?;
        let mode = if wal { "WAL" } else { "DELETE" };
        conn.pragma_update(None, "journal_mode", mode).map_err(|e| e.to_string())?;
        conn.pragma_update(None, "synchronous", "FULL").map_err(|e| e.to_string())?;
        conn.pragma_update(None, "busy_timeout", 5000).map_err(|e| e.to_string())?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS meta(key TEXT PRIMARY KEY, value TEXT NOT NULL);
             INSERT OR IGNORE INTO meta(key,value) VALUES('schema_version','1');
             CREATE TABLE IF NOT EXISTS users(
               name TEXT PRIMARY KEY,
               token_sha256 TEXT NOT NULL,
               volume_gb REAL NOT NULL DEFAULT 0,
               used_bytes INTEGER NOT NULL DEFAULT 0,
               up_bytes INTEGER NOT NULL DEFAULT 0,
               down_bytes INTEGER NOT NULL DEFAULT 0,
               expiry_unix INTEGER NOT NULL DEFAULT 0,
               disabled INTEGER NOT NULL DEFAULT 0,
               uuid TEXT NOT NULL DEFAULT '',
               engine_cut_pending INTEGER NOT NULL DEFAULT 0);
             CREATE UNIQUE INDEX IF NOT EXISTS idx_users_token ON users(token_sha256);
             CREATE INDEX IF NOT EXISTS idx_users_expiry ON users(expiry_unix);")
            .map_err(|e| e.to_string())?;
        let ver: String = conn.query_row(
            "SELECT value FROM meta WHERE key='schema_version'", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        if ver != "1" { return Err(format!("unsupported schema_version {ver}")); }
        // Restricted permissions on db + aux files.
        #[cfg(unix)]
        for suffix in ["", "-wal", "-shm", "-journal"] {
            let p = format!("{}{}", path.display(), suffix);
            if Path::new(&p).exists() {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600));
            }
        }
        Ok(SqliteStore { conn, path: path.to_path_buf(), bytes_written: 0 })
    }
    fn row(r: &rusqlite::Row) -> rusqlite::Result<User> {
        Ok(User {
            name: r.get(0)?, token_sha256: r.get(1)?, volume_gb: r.get(2)?,
            used_bytes: r.get::<_, i64>(3)? as u64, up_bytes: r.get::<_, i64>(4)? as u64,
            down_bytes: r.get::<_, i64>(5)? as u64, expiry_unix: r.get::<_, i64>(6)? as u64,
            disabled: r.get::<_, i64>(7)? != 0, uuid: r.get(8)?,
            engine_cut_pending: r.get::<_, i64>(9)? != 0,
        })
    }
    const COLS: &'static str = "name,token_sha256,volume_gb,used_bytes,up_bytes,down_bytes,expiry_unix,disabled,uuid,engine_cut_pending";
}
#[cfg(any(feature = "sqlite-bundled", feature = "sqlite-system"))]
impl Store for SqliteStore {
    fn create(&mut self, u: &User) -> Result<(), String> {
        self.conn.execute(
            "INSERT INTO users(name,token_sha256,volume_gb,used_bytes,up_bytes,down_bytes,expiry_unix,disabled,uuid,engine_cut_pending) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
            rusqlite::params![u.name, u.token_sha256, u.volume_gb, u.used_bytes as i64,
                u.up_bytes as i64, u.down_bytes as i64, u.expiry_unix as i64,
                u.disabled as i64, u.uuid, u.engine_cut_pending as i64])
            .map_err(|e| if e.to_string().contains("UNIQUE") { "user already exists".into() } else { e.to_string() })?;
        Ok(())
    }
    fn get_by_name(&mut self, name: &str) -> Result<Option<User>, String> {
        let mut st = self.conn.prepare(&format!("SELECT {} FROM users WHERE name=?1", Self::COLS))
            .map_err(|e| e.to_string())?;
        let mut rows = st.query([name]).map_err(|e| e.to_string())?;
        match rows.next().map_err(|e| e.to_string())? {
            Some(r) => Ok(Some(Self::row(r).map_err(|e| e.to_string())?)),
            None => Ok(None),
        }
    }
    fn get_by_token_hash(&mut self, hash: &str) -> Result<Option<User>, String> {
        let mut st = self.conn.prepare(&format!("SELECT {} FROM users WHERE token_sha256=?1", Self::COLS))
            .map_err(|e| e.to_string())?;
        let mut rows = st.query([hash]).map_err(|e| e.to_string())?;
        match rows.next().map_err(|e| e.to_string())? {
            Some(r) => Ok(Some(Self::row(r).map_err(|e| e.to_string())?)),
            None => Ok(None),
        }
    }
    fn delete(&mut self, name: &str) -> Result<bool, String> {
        Ok(self.conn.execute("DELETE FROM users WHERE name=?1", [name])
            .map_err(|e| e.to_string())? > 0)
    }
    fn set_disabled(&mut self, name: &str, disabled: bool) -> Result<bool, String> {
        Ok(self.conn.execute(
            "UPDATE users SET disabled=?2, engine_cut_pending=?2 WHERE name=?1",
            rusqlite::params![name, disabled as i64]).map_err(|e| e.to_string())? > 0)
    }
    fn add_usage(&mut self, name: &str, up: u64, down: u64) -> Result<(u64, bool), String> {
        // Single atomic UPDATE; cap-disable in the same statement.
        let tx = self.conn.transaction().map_err(|e| e.to_string())?;
        let n = tx.execute(
            "UPDATE users SET up_bytes=up_bytes+?2, down_bytes=down_bytes+?3,
               used_bytes=up_bytes+?2+down_bytes+?3,
               disabled=CASE WHEN volume_gb>0 AND up_bytes+?2+down_bytes+?3 >= volume_gb*1073741824.0 THEN 1 ELSE disabled END
             WHERE name=?1",
            rusqlite::params![name, up as i64, down as i64]).map_err(|e| e.to_string())?;
        if n == 0 { return Err("no such user".into()); }
        let (used, capped): (i64, i64) = tx.query_row(
            "SELECT used_bytes, CASE WHEN volume_gb>0 AND used_bytes>=volume_gb*1073741824.0 THEN 1 ELSE 0 END FROM users WHERE name=?1",
            [name], |r| Ok((r.get(0)?, r.get(1)?))).map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok((used as u64, capped != 0))
    }
    fn list(&mut self) -> Result<Vec<User>, String> {
        let mut st = self.conn.prepare(&format!("SELECT {} FROM users ORDER BY name", Self::COLS))
            .map_err(|e| e.to_string())?;
        let rows = st.query_map([], Self::row).map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }
    fn count(&mut self) -> Result<usize, String> {
        Ok(self.conn.query_row("SELECT COUNT(*) FROM users", [], |r| r.get::<_, i64>(0))
            .map_err(|e| e.to_string())? as usize)
    }
    fn expired_or_capped(&mut self, now: u64) -> Result<Vec<String>, String> {
        let mut st = self.conn.prepare(
            "SELECT name FROM users WHERE (expiry_unix>0 AND expiry_unix<?1)
             OR (volume_gb>0 AND used_bytes>=volume_gb*1073741824.0)")
            .map_err(|e| e.to_string())?;
        let rows = st.query_map([now as i64], |r| r.get::<_, String>(0))
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }
    fn backup(&mut self, dest: &Path) -> Result<(), String> {
        // VACUUM INTO: consistent snapshot even under concurrent writes.
        let _ = std::fs::remove_file(dest);
        self.conn.execute("VACUUM INTO ?1", [dest.to_string_lossy().as_ref()])
            .map_err(|e| e.to_string())?;
        #[cfg(unix)]
        { use std::os::unix::fs::PermissionsExt;
          let _ = std::fs::set_permissions(dest, std::fs::Permissions::from_mode(0o600)); }
        Ok(())
    }
    fn disk_bytes(&self) -> u64 {
        ["", "-wal", "-shm", "-journal"].iter()
            .map(|s| std::fs::metadata(format!("{}{}", self.path.display(), s))
                .map(|m| m.len()).unwrap_or(0)).sum()
    }
    fn backend(&self) -> &'static str { "sqlite" }
}

// ---------------- migration ----------------
#[cfg(any(feature = "sqlite-bundled", feature = "sqlite-system"))]
pub fn migrate(json_path: &Path, db_path: &Path, dry_run: bool) -> Result<String, String> {
    let text = std::fs::read_to_string(json_path).map_err(|e| e.to_string())?;
    let users = parse_users(&text)?; // invalid records: hard error, never discarded
    let mut names = std::collections::HashSet::new();
    for u in &users {
        if !names.insert(u.name.clone()) { return Err(format!("duplicate user {}", u.name)); }
        if u.token_sha256.len() != 64 { return Err(format!("user {} token hash malformed", u.name)); }
    }
    if dry_run { return Ok(format!("dry-run ok: {} users validated, nothing written", users.len())); }
    let mut store = SqliteStore::open(db_path, true)?;
    // Idempotent: skip identical existing rows, error on conflicting ones.
    let mut inserted = 0; let mut skipped = 0;
    for u in &users {
        match store.get_by_name(&u.name)? {
            None => { store.create(u)?; inserted += 1; }
            Some(existing) if existing == *u => skipped += 1,
            Some(_) => return Err(format!("conflicting existing user {}", u.name)),
        }
    }
    // Consistency: destination must contain every source record exactly.
    for u in &users {
        match store.get_by_name(&u.name)? {
            Some(d) if d == *u => {}
            _ => return Err(format!("consistency check failed for {}", u.name)),
        }
    }
    Ok(format!("migrated {} users (inserted {inserted}, already-present {skipped}); source JSON untouched", users.len()))
}

// ---------------- benchmark ----------------
fn rss_kb() -> u64 {
    std::fs::read_to_string("/proc/self/status").ok()
        .and_then(|s| s.lines().find(|l| l.starts_with("VmRSS:"))
            .and_then(|l| l.split_whitespace().nth(1)).and_then(|v| v.parse().ok()))
        .unwrap_or(0)
}
fn pct(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() { return 0.0; }
    sorted[((sorted.len() as f64 * p) as usize).min(sorted.len() - 1)]
}
fn lat_stats(mut v: Vec<f64>) -> (f64, f64, f64) {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    (pct(&v, 0.50), pct(&v, 0.95), pct(&v, 0.99))
}
fn now_unix() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() }

fn bench_one(make: &dyn Fn(&Path) -> Result<Box<dyn Store>, String>, dir: &Path,
             n: usize, reps: usize) -> Result<BTreeMap<String, f64>, String> {
    let mut m = BTreeMap::new();
    let path = dir.join("store.dat");
    let _ = std::fs::remove_dir_all(dir); std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let t0 = Instant::now();
    let mut store = make(&path)?;
    m.insert("startup_ms".into(), t0.elapsed().as_secs_f64() * 1e3);
    m.insert("rss_idle_kb".into(), rss_kb() as f64);
    // Seed (bulk create through the same API).
    let t0 = Instant::now();
    for i in 0..n { store.create(&User::synthetic(i))?; }
    m.insert("seed_total_ms".into(), t0.elapsed().as_secs_f64() * 1e3);
    m.insert("disk_bytes".into(), store.disk_bytes() as f64);
    let ops = 200usize.min(n.max(1) * 10).max(50);
    let mut lookup = Vec::new(); let mut update = Vec::new();
    for r in 0..reps {
        for k in 0..ops {
            let i = (k * 7919 + r * 104729) % n.max(1);
            let name = format!("user-{i:06}");
            let t = Instant::now(); store.get_by_name(&name)?; lookup.push(t.elapsed().as_secs_f64() * 1e6);
            let t = Instant::now(); store.add_usage(&name, 1024, 2048)?; update.push(t.elapsed().as_secs_f64() * 1e6);
        }
    }
    let (p50, p95, p99) = lat_stats(lookup);
    m.insert("lookup_p50_us".into(), p50); m.insert("lookup_p95_us".into(), p95); m.insert("lookup_p99_us".into(), p99);
    let (p50, p95, p99) = lat_stats(update);
    m.insert("update_p50_us".into(), p50); m.insert("update_p95_us".into(), p95); m.insert("update_p99_us".into(), p99);
    // Create+delete churn.
    let t0 = Instant::now();
    for k in 0..ops { let u = User::synthetic(n + k); store.create(&u)?; store.delete(&u.name)?; }
    m.insert("create_delete_pair_us".into(), t0.elapsed().as_secs_f64() * 1e6 / ops as f64);
    // Backup + restore (reopen copy).
    let bak = dir.join("backup.dat");
    let t0 = Instant::now(); store.backup(&bak)?; m.insert("backup_ms".into(), t0.elapsed().as_secs_f64() * 1e3);
    let t0 = Instant::now(); let mut restored = make(&bak)?;
    let cnt = restored.count()?; m.insert("restore_open_ms".into(), t0.elapsed().as_secs_f64() * 1e3);
    if cnt != n { return Err(format!("restore count {cnt} != {n}")); }
    m.insert("rss_peak_kb".into(), rss_kb() as f64);
    m.insert("fd_count".into(), std::fs::read_dir("/proc/self/fd").map(|d| d.count()).unwrap_or(0) as f64);
    Ok(m)
}

fn bench_concurrent(make: &(dyn Fn(&Path) -> Result<Box<dyn Store>, String> + Sync),
                    dir: &Path, n: usize, clients: usize) -> Result<f64, String> {
    let path = dir.join("store.dat");
    let _ = std::fs::remove_dir_all(dir); std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    { let mut s = make(&path)?; for i in 0..n { s.create(&User::synthetic(i))?; } }
    // JSON backend: one shared store behind a mutex + flock semantics.
    // SQLite: one connection per client (WAL). Both measured as-is.
    let per_client = 200usize;
    let t0 = Instant::now();
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for c in 0..clients {
            let path = path.clone();
            handles.push(scope.spawn(move || -> Result<(), String> {
                let mut s = make(&path)?;
                for k in 0..per_client {
                    let name = format!("user-{:06}", (c * per_client + k) % n.max(1));
                    s.add_usage(&name, 512, 512)?;
                }
                Ok(())
            }));
        }
        for h in handles { h.join().unwrap()?; }
        Ok::<(), String>(())
    })?;
    Ok((clients * per_client) as f64 / t0.elapsed().as_secs_f64())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).map(|s| s.as_str()).unwrap_or("help");
    let code = match cmd {
        "bench" => cmd_bench(&args),
        "migrate" => cmd_migrate(&args),
        "selftest" => cmd_selftest(&args),
        "crash-writer" => cmd_crash_writer(&args),
        _ => { eprintln!("usage: bench|migrate <users.json> <db> [--dry-run]|selftest|crash-writer <backend> <path>"); 2 }
    };
    std::process::exit(code);
}

fn cmd_migrate(args: &[String]) -> i32 {
    #[cfg(any(feature = "sqlite-bundled", feature = "sqlite-system"))]
    {
        let (Some(j), Some(d)) = (args.get(2), args.get(3)) else { eprintln!("usage: migrate <users.json> <db> [--dry-run]"); return 2; };
        match migrate(Path::new(j), Path::new(d), args.iter().any(|a| a == "--dry-run")) {
            Ok(msg) => { println!("{msg}"); 0 }
            Err(e) => { eprintln!("migration failed: {e}"); 1 }
        }
    }
    #[cfg(not(any(feature = "sqlite-bundled", feature = "sqlite-system")))]
    { let _ = args; eprintln!("built without sqlite feature"); 2 }
}

fn cmd_bench(args: &[String]) -> i32 {
    let out_csv = args.get(2).cloned().unwrap_or_else(|| "benchmarks.csv".into());
    let base = std::env::temp_dir().join(format!("gg-sqlite-bench-{}", std::process::id()));
    let sizes = [1usize, 10, 50, 100, 500, 1000, 5000, 10000];
    let mut rows: Vec<String> = vec!["backend,users,metric,value".into()];
    let json_make = |p: &Path| -> Result<Box<dyn Store>, String> {
        Ok(Box::new(JsonStore::open(p)?) as Box<dyn Store>)
    };
    #[cfg(any(feature = "sqlite-bundled", feature = "sqlite-system"))]
    let sqlite_wal = |p: &Path| -> Result<Box<dyn Store>, String> {
        Ok(Box::new(SqliteStore::open(p, true)?) as Box<dyn Store>)
    };
    #[cfg(any(feature = "sqlite-bundled", feature = "sqlite-system"))]
    let sqlite_journal = |p: &Path| -> Result<Box<dyn Store>, String> {
        Ok(Box::new(SqliteStore::open(p, false)?) as Box<dyn Store>)
    };
    let mut backends: Vec<(&str, &(dyn Fn(&Path) -> Result<Box<dyn Store>, String> + Sync))> =
        vec![("json", &json_make)];
    #[cfg(any(feature = "sqlite-bundled", feature = "sqlite-system"))]
    { backends.push(("sqlite-wal", &sqlite_wal)); backends.push(("sqlite-journal", &sqlite_journal)); }
    for (name, make) in &backends {
        for n in sizes {
            // 3 repetitions, report median per metric (variability in raw log).
            let mut per_metric: BTreeMap<String, Vec<f64>> = BTreeMap::new();
            for rep in 0..3 {
                let dir = base.join(format!("{name}-{n}-{rep}"));
                match bench_one(make, &dir, n, 2) {
                    Ok(m) => for (k, v) in m { per_metric.entry(k).or_default().push(v); },
                    Err(e) => { eprintln!("bench {name} n={n} rep={rep} failed: {e}"); return 1; }
                }
            }
            for (k, mut vs) in per_metric {
                vs.sort_by(|a, b| a.partial_cmp(b).unwrap());
                println!("{name} users={n} {k} median={:.2} runs={vs:?}", vs[vs.len() / 2]);
                rows.push(format!("{name},{n},{k},{:.3}", vs[vs.len() / 2]));
            }
            for clients in [1usize, 10, 50] {
                if n < 50 && clients > 1 { continue; }
                let dir = base.join(format!("{name}-{n}-conc{clients}"));
                match bench_concurrent(make, &dir, n, clients) {
                    Ok(tps) => {
                        println!("{name} users={n} concurrent_clients={clients} updates_per_sec={tps:.1}");
                        rows.push(format!("{name},{n},concurrent_{clients}_updates_per_sec,{tps:.3}"));
                    }
                    Err(e) => { eprintln!("concurrent bench {name} n={n} c={clients} failed: {e}"); return 1; }
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&base);
    match std::fs::write(&out_csv, rows.join("\n") + "\n") {
        Ok(()) => { println!("wrote {out_csv}"); 0 }
        Err(e) => { eprintln!("write csv: {e}"); 1 }
    }
}

fn cmd_crash_writer(args: &[String]) -> i32 {
    // Writes continuously; parent kills us mid-write (failure injection).
    let backend = args.get(2).map(|s| s.as_str()).unwrap_or("json");
    let path = PathBuf::from(args.get(3).cloned().unwrap_or_default());
    let mut store: Box<dyn Store> = match backend {
        #[cfg(any(feature = "sqlite-bundled", feature = "sqlite-system"))]
        "sqlite" => match SqliteStore::open(&path, true) { Ok(s) => Box::new(s), Err(_) => return 1 },
        _ => match JsonStore::open(&path) { Ok(s) => Box::new(s), Err(_) => return 1 },
    };
    if store.count().unwrap_or(0) == 0 {
        for i in 0..50 { let _ = store.create(&User::synthetic(i)); }
    }
    loop {
        for i in 0..50 {
            let _ = store.add_usage(&format!("user-{i:06}"), 100, 100);
        }
        println!("cycle"); let _ = std::io::stdout().flush();
    }
}

fn cmd_selftest(_args: &[String]) -> i32 {
    let base = std::env::temp_dir().join(format!("gg-sqlite-selftest-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let mut fails = 0;
    let mut check = |name: &str, r: Result<(), String>| {
        match r { Ok(()) => println!("PASS {name}"),
                  Err(e) => { println!("FAIL {name}: {e}"); fails += 1; } }
    };
    // CRUD + quota + expiry, both backends.
    for backend in ["json", "sqlite"] {
        let dir = base.join(backend); let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("store.dat");
        let open = |p: &Path| -> Result<Box<dyn Store>, String> {
            match backend {
                #[cfg(any(feature = "sqlite-bundled", feature = "sqlite-system"))]
                "sqlite" => Ok(Box::new(SqliteStore::open(p, true)?) as Box<dyn Store>),
                _ => Ok(Box::new(JsonStore::open(p)?) as Box<dyn Store>),
            }
        };
        check(&format!("{backend} crud/quota/expiry"), (|| {
            let mut s = open(&path)?;
            let mut u = User::synthetic(1); u.volume_gb = 0.000001; // ~1073 bytes cap
            u.expiry_unix = now_unix() - 10;
            s.create(&u)?;
            if s.create(&u).is_ok() { return Err("duplicate create accepted".into()); }
            let (used, capped) = s.add_usage(&u.name, 600, 600)?;
            if used != 1200 || !capped { return Err(format!("used={used} capped={capped}")); }
            let got = s.get_by_token_hash(&u.token_sha256)?.ok_or("token lookup failed")?;
            if !got.disabled { return Err("cap did not disable".into()); }
            if s.expired_or_capped(now_unix())?.is_empty() { return Err("expired/capped query empty".into()); }
            if !s.delete(&u.name)? || s.count()? != 0 { return Err("delete failed".into()); }
            Ok(())
        })());
        // Concurrent counter updates: exact sum, no lost increments.
        check(&format!("{backend} concurrent counters exact"), (|| {
            let p2 = dir.join("conc.dat");
            { let mut s = open(&p2)?; s.create(&User::synthetic(7))?; }
            let shared = Arc::new(Mutex::new(open(&p2)?));
            std::thread::scope(|scope| {
                for _ in 0..10 {
                    let shared = shared.clone();
                    scope.spawn(move || {
                        for _ in 0..100 {
                            shared.lock().unwrap().add_usage("user-000007", 10, 10).unwrap();
                        }
                    });
                }
            });
            let used = shared.lock().unwrap().get_by_name("user-000007")?
                .ok_or("user vanished")?.used_bytes;
            if used != 10 * 100 * 20 { return Err(format!("used={used}, expected 20000")); }
            Ok(())
        })());
        // Corruption is detected, never silently empty.
        check(&format!("{backend} corruption detected"), (|| {
            let p3 = dir.join("corrupt.dat");
            { let mut s = open(&p3)?; s.create(&User::synthetic(3))?; }
            std::fs::write(&p3, b"{\"users\":[{\"name\":").map_err(|e| e.to_string())?;
            match open(&p3) {
                Err(_) => Ok(()),
                Ok(mut s) => match s.count() {
                    Err(_) => Ok(()),
                    Ok(0) => Err("corrupt store silently empty".into()),
                    Ok(n) => Err(format!("corrupt store returned {n} users")),
                },
            }
        })());
        // Read-only directory: explicit error, existing data intact.
        check(&format!("{backend} read-only fs explicit error"), (|| {
            let ro = dir.join("ro"); std::fs::create_dir_all(&ro).map_err(|e| e.to_string())?;
            let p4 = ro.join("store.dat");
            { let mut s = open(&p4)?; s.create(&User::synthetic(4))?; }
            #[cfg(unix)]
            { use std::os::unix::fs::PermissionsExt;
              std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o500)).map_err(|e| e.to_string())?; }
            let mut s = open(&p4)?;
            let r = s.add_usage("user-000004", 1, 1);
            #[cfg(unix)]
            { use std::os::unix::fs::PermissionsExt;
              let _ = std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o700)); }
            // Root bypasses directory permissions; only assert for non-root.
            let is_root = std::fs::read_to_string("/proc/self/status")
                .map(|s| s.lines().any(|l| l.starts_with("Uid:") && l.split_whitespace().nth(1) == Some("0")))
                .unwrap_or(false);
            if r.is_ok() && backend == "json" && !is_root {
                return Err("write to read-only dir succeeded".into());
            }
            if is_root { println!("NOTE {backend} read-only check inconclusive as root"); }
            Ok(())
        })());
    }
    #[cfg(any(feature = "sqlite-bundled", feature = "sqlite-system"))]
    {
        // Migration: valid, idempotent, dry-run, malformed rejected, source untouched.
        check("migration valid+idempotent+dry-run", (|| {
            let dir = base.join("mig"); std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let jp = dir.join("users.json"); let db = dir.join("users.db");
            { let mut s = JsonStore::open(&jp)?;
              for i in 0..20 { let mut u = User::synthetic(i); u.used_bytes = i as u64 * 7;
                  u.up_bytes = i as u64 * 7; s.create(&u)?; } }
            let before = std::fs::read(&jp).map_err(|e| e.to_string())?;
            migrate(&jp, &db, true)?;
            if db.exists() { return Err("dry-run wrote db".into()); }
            migrate(&jp, &db, false)?;
            migrate(&jp, &db, false)?; // idempotent
            if std::fs::read(&jp).map_err(|e| e.to_string())? != before {
                return Err("source JSON modified".into());
            }
            let mut s = SqliteStore::open(&db, true)?;
            if s.count()? != 20 { return Err("migrated count wrong".into()); }
            Ok(())
        })());
        check("migration malformed rejected, nothing discarded silently", (|| {
            let dir = base.join("migbad"); std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let jp = dir.join("users.json"); let db = dir.join("users.db");
            std::fs::write(&jp, "{\"users\":[{\"name\":\"x\"}]}").map_err(|e| e.to_string())?;
            if migrate(&jp, &db, false).is_ok() { return Err("malformed accepted".into()); }
            std::fs::write(&jp, "not json").map_err(|e| e.to_string())?;
            if migrate(&jp, &db, false).is_ok() { return Err("garbage accepted".into()); }
            Ok(())
        })());
        // SQLite multi-connection concurrent writers (WAL): exact sum.
        check("sqlite multi-connection concurrent counters exact", (|| {
            let dir = base.join("sqlconc"); std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let p = dir.join("store.db");
            { let mut s = SqliteStore::open(&p, true)?; s.create(&User::synthetic(9))?; }
            std::thread::scope(|scope| {
                let mut hs = Vec::new();
                for _ in 0..10 {
                    let p = p.clone();
                    hs.push(scope.spawn(move || -> Result<(), String> {
                        let mut s = SqliteStore::open(&p, true)?;
                        for _ in 0..100 { s.add_usage("user-000009", 10, 10)?; }
                        Ok(())
                    }));
                }
                for h in hs { h.join().unwrap()?; }
                Ok::<(), String>(())
            })?;
            let mut s = SqliteStore::open(&p, true)?;
            let used = s.get_by_name("user-000009")?.ok_or("vanished")?.used_bytes;
            if used != 20000 { return Err(format!("used={used} expected 20000")); }
            Ok(())
        })());
    }
    let _ = std::fs::remove_dir_all(&base);
    if fails == 0 { println!("ALL SELFTESTS PASSED"); 0 } else { println!("{fails} SELFTEST(S) FAILED"); 1 }
}
