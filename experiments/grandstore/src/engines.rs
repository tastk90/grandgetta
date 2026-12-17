//! Uniform bench adapters. Durability: fsync-per-commit on every engine
//! (JSON tmp+fsync+rename+dir-fsync; SQLite synchronous=FULL; redb default
//! immediate durability; fjall PersistMode::SyncAll; GrandStore WAL fsync).

use grandstore_experiment::{GrandStore, Op, User};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub trait Store: Send {
    fn seed(&mut self, users: &[User]) -> Result<(), String>;
    fn get(&mut self, name: &str) -> Option<User>;
    fn add_traffic(&mut self, name: &str, up: u64, down: u64) -> Result<(), String>;
    fn backup(&mut self, dest: &Path) -> Result<(), String>;
    fn disk_bytes(&self) -> u64;
}

pub fn dir_bytes(p: &Path) -> u64 {
    let mut total = 0;
    if let Ok(rd) = fs::read_dir(p) {
        for e in rd.flatten() {
            let path = e.path();
            if path.is_dir() {
                total += dir_bytes(&path);
            } else if let Ok(m) = e.metadata() {
                total += m.len();
            }
        }
    } else if let Ok(m) = fs::metadata(p) {
        total = m.len();
    }
    total
}

// ---------- JSON (production semantics) ----------
pub struct JsonStore {
    path: PathBuf,
    users: Vec<User>,
}
impl JsonStore {
    pub fn open(dir: &Path) -> Result<Self, String> {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let path = dir.join("users.json");
        let users = if path.exists() {
            grandstore_experiment::parse_users_json(&fs::read_to_string(&path).map_err(|e| e.to_string())?)?
        } else {
            Vec::new()
        };
        Ok(JsonStore { path, users })
    }
    fn persist(&self) -> Result<(), String> {
        let items: Vec<String> = self.users.iter().map(|u| u.to_json()).collect();
        let data = format!("[{}]", items.join(","));
        let tmp = self.path.with_extension("tmp");
        {
            use std::io::Write;
            let mut f = fs::File::create(&tmp).map_err(|e| e.to_string())?;
            f.write_all(data.as_bytes()).map_err(|e| e.to_string())?;
            f.sync_all().map_err(|e| e.to_string())?;
        }
        fs::rename(&tmp, &self.path).map_err(|e| e.to_string())?;
        if let Some(d) = self.path.parent() {
            fs::File::open(d).and_then(|f| f.sync_all()).map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}
impl Store for JsonStore {
    fn seed(&mut self, users: &[User]) -> Result<(), String> {
        self.users = users.to_vec();
        self.persist()
    }
    fn get(&mut self, name: &str) -> Option<User> {
        self.users.iter().find(|u| &*u.name == name).cloned()
    }
    fn add_traffic(&mut self, name: &str, up: u64, down: u64) -> Result<(), String> {
        let u = self.users.iter_mut().find(|u| &*u.name == name).ok_or("no user")?;
        u.up_bytes += up;
        u.down_bytes += down;
        u.used_bytes = u.up_bytes + u.down_bytes;
        self.persist()
    }
    fn backup(&mut self, dest: &Path) -> Result<(), String> {
        fs::copy(&self.path, dest).map(|_| ()).map_err(|e| e.to_string())
    }
    fn disk_bytes(&self) -> u64 {
        dir_bytes(self.path.parent().unwrap())
    }
}

// ---------- SQLite ----------
pub struct SqliteStore {
    conn: rusqlite::Connection,
    dir: PathBuf,
}
impl SqliteStore {
    pub fn open_tuned(dir: &Path) -> Result<Self, String> {
        let s = Self::open(dir, true)?;
        s.conn.execute_batch(
            "PRAGMA cache_size=-64; PRAGMA mmap_size=0; PRAGMA temp_store=MEMORY;
             PRAGMA wal_autocheckpoint=100; PRAGMA synchronous=FULL;",
        ).map_err(|e| e.to_string())?;
        Ok(s)
    }
    pub fn open(dir: &Path, wal: bool) -> Result<Self, String> {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let conn = rusqlite::Connection::open(dir.join("users.db")).map_err(|e| e.to_string())?;
        conn.execute_batch(&format!(
            "PRAGMA journal_mode={}; PRAGMA synchronous=FULL;
             CREATE TABLE IF NOT EXISTS users(name TEXT PRIMARY KEY, token_sha256 TEXT NOT NULL,
             volume_gb REAL NOT NULL DEFAULT 0, used_bytes INTEGER NOT NULL DEFAULT 0,
             up_bytes INTEGER NOT NULL DEFAULT 0, down_bytes INTEGER NOT NULL DEFAULT 0,
             expiry_unix INTEGER NOT NULL DEFAULT 0, disabled INTEGER NOT NULL DEFAULT 0,
             uuid TEXT NOT NULL DEFAULT '', engine_cut_pending INTEGER NOT NULL DEFAULT 0);
             CREATE UNIQUE INDEX IF NOT EXISTS idx_users_token ON users(token_sha256);",
            if wal { "WAL" } else { "DELETE" }
        ))
        .map_err(|e| e.to_string())?;
        Ok(SqliteStore { conn, dir: dir.to_path_buf() })
    }
}
impl Store for SqliteStore {
    fn seed(&mut self, users: &[User]) -> Result<(), String> {
        let tx = self.conn.transaction().map_err(|e| e.to_string())?;
        {
            let mut st = tx
                .prepare("INSERT OR REPLACE INTO users VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)")
                .map_err(|e| e.to_string())?;
            for u in users {
                st.execute(rusqlite::params![
                    u.name, u.token_sha256, u.volume_gb, u.used_bytes as i64, u.up_bytes as i64,
                    u.down_bytes as i64, u.expiry_unix as i64, u.disabled as i64, u.uuid,
                    u.engine_cut_pending as i64
                ])
                .map_err(|e| e.to_string())?;
            }
        }
        tx.commit().map_err(|e| e.to_string())
    }
    fn get(&mut self, name: &str) -> Option<User> {
        self.conn
            .query_row("SELECT * FROM users WHERE name=?1", [name], |r| {
                Ok(User {
                    name: r.get(0)?,
                    token_sha256: r.get(1)?,
                    volume_gb: r.get(2)?,
                    used_bytes: r.get::<_, i64>(3)? as u64,
                    up_bytes: r.get::<_, i64>(4)? as u64,
                    down_bytes: r.get::<_, i64>(5)? as u64,
                    expiry_unix: r.get::<_, i64>(6)? as u64,
                    disabled: r.get::<_, i64>(7)? != 0,
                    uuid: r.get(8)?,
                    engine_cut_pending: r.get::<_, i64>(9)? != 0,
                })
            })
            .ok()
    }
    fn add_traffic(&mut self, name: &str, up: u64, down: u64) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE users SET up_bytes=up_bytes+?2, down_bytes=down_bytes+?3, used_bytes=up_bytes+down_bytes+?2+?3 WHERE name=?1",
                rusqlite::params![name, up as i64, down as i64],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    fn backup(&mut self, dest: &Path) -> Result<(), String> {
        let _ = fs::remove_file(dest);
        self.conn
            .execute("VACUUM INTO ?1", [dest.to_str().unwrap()])
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    fn disk_bytes(&self) -> u64 {
        dir_bytes(&self.dir)
    }
}

// ---------- redb ----------
const TABLE: redb::TableDefinition<&str, &[u8]> = redb::TableDefinition::new("users");
pub struct RedbStore {
    db: Arc<redb::Database>,
    dir: PathBuf,
}
fn user_to_bytes(u: &User) -> Vec<u8> {
    u.to_json().into_bytes()
}
fn user_from_bytes(b: &[u8]) -> Option<User> {
    grandstore_experiment::parse_users_json(&format!("[{}]", String::from_utf8_lossy(b)))
        .ok()?
        .into_iter()
        .next()
}
impl RedbStore {
    pub fn open(dir: &Path) -> Result<Self, String> {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let db = redb::Database::create(dir.join("users.redb")).map_err(|e| e.to_string())?;
        let txn = db.begin_write().map_err(|e| e.to_string())?;
        txn.open_table(TABLE).map_err(|e| e.to_string())?;
        txn.commit().map_err(|e| e.to_string())?;
        Ok(RedbStore { db: Arc::new(db), dir: dir.to_path_buf() })
    }
}
impl Store for RedbStore {
    fn seed(&mut self, users: &[User]) -> Result<(), String> {
        let txn = self.db.begin_write().map_err(|e| e.to_string())?;
        {
            let mut t = txn.open_table(TABLE).map_err(|e| e.to_string())?;
            for u in users {
                t.insert(&*u.name, user_to_bytes(u).as_slice()).map_err(|e| e.to_string())?;
            }
        }
        txn.commit().map_err(|e| e.to_string())
    }
    fn get(&mut self, name: &str) -> Option<User> {
        let txn = self.db.begin_read().ok()?;
        let t = txn.open_table(TABLE).ok()?;
        let v = t.get(name).ok()??;
        user_from_bytes(v.value())
    }
    fn add_traffic(&mut self, name: &str, up: u64, down: u64) -> Result<(), String> {
        let mut u = self.get(name).ok_or("no user")?;
        u.up_bytes += up;
        u.down_bytes += down;
        u.used_bytes = u.up_bytes + u.down_bytes;
        let txn = self.db.begin_write().map_err(|e| e.to_string())?;
        {
            let mut t = txn.open_table(TABLE).map_err(|e| e.to_string())?;
            t.insert(&*u.name, user_to_bytes(&u).as_slice()).map_err(|e| e.to_string())?;
        }
        txn.commit().map_err(|e| e.to_string())
    }
    fn backup(&mut self, dest: &Path) -> Result<(), String> {
        fs::copy(self.dir.join("users.redb"), dest).map(|_| ()).map_err(|e| e.to_string())
    }
    fn disk_bytes(&self) -> u64 {
        dir_bytes(&self.dir)
    }
}

// ---------- fjall ----------
pub struct FjallStore {
    ks: fjall::Keyspace,
    part: fjall::PartitionHandle,
    dir: PathBuf,
}
impl FjallStore {
    pub fn open(dir: &Path) -> Result<Self, String> {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let ks = fjall::Config::new(dir.join("fjall")).open().map_err(|e| e.to_string())?;
        let part = ks
            .open_partition("users", fjall::PartitionCreateOptions::default())
            .map_err(|e| e.to_string())?;
        Ok(FjallStore { ks, part, dir: dir.to_path_buf() })
    }
}
impl Store for FjallStore {
    fn seed(&mut self, users: &[User]) -> Result<(), String> {
        let mut batch = self.ks.batch();
        for u in users {
            batch.insert(&self.part, u.name.as_bytes(), user_to_bytes(u));
        }
        batch.commit().map_err(|e| e.to_string())?;
        self.ks.persist(fjall::PersistMode::SyncAll).map_err(|e| e.to_string())
    }
    fn get(&mut self, name: &str) -> Option<User> {
        let v = self.part.get(name.as_bytes()).ok()??;
        user_from_bytes(&v)
    }
    fn add_traffic(&mut self, name: &str, up: u64, down: u64) -> Result<(), String> {
        let mut u = self.get(name).ok_or("no user")?;
        u.up_bytes += up;
        u.down_bytes += down;
        u.used_bytes = u.up_bytes + u.down_bytes;
        self.part.insert(u.name.as_bytes(), user_to_bytes(&u)).map_err(|e| e.to_string())?;
        self.ks.persist(fjall::PersistMode::SyncAll).map_err(|e| e.to_string())
    }
    fn backup(&mut self, dest: &Path) -> Result<(), String> {
        // fjall has no single-file backup API in this version; export JSON.
        let mut users = Vec::new();
        for kv in self.part.iter() {
            let (_, v) = kv.map_err(|e| e.to_string())?;
            if let Some(u) = user_from_bytes(&v) {
                users.push(u);
            }
        }
        let items: Vec<String> = users.iter().map(|u| u.to_json()).collect();
        fs::write(dest, format!("[{}]", items.join(","))).map_err(|e| e.to_string())
    }
    fn disk_bytes(&self) -> u64 {
        dir_bytes(&self.dir)
    }
}

// ---------- GrandStore ----------
pub struct GrandStoreAdapter {
    gs: Arc<GrandStore>,
    dir: PathBuf,
}
impl GrandStoreAdapter {
    pub fn open(dir: &Path) -> Result<Self, String> {
        let (gs, _) = GrandStore::open(dir)?;
        Ok(GrandStoreAdapter { gs: Arc::new(gs), dir: dir.to_path_buf() })
    }
}
impl Store for GrandStoreAdapter {
    fn seed(&mut self, users: &[User]) -> Result<(), String> {
        for chunk in users.chunks(1000) {
            let ops: Vec<Op> = chunk.iter().cloned().map(Op::Put).collect();
            self.gs.transact(&ops)?;
        }
        self.gs.checkpoint()
    }
    fn get(&mut self, name: &str) -> Option<User> {
        self.gs.get(name)
    }
    fn add_traffic(&mut self, name: &str, up: u64, down: u64) -> Result<(), String> {
        self.gs.transact(&[Op::AddTraffic(name.to_string(), up, down)])?;
        Ok(())
    }
    fn backup(&mut self, dest: &Path) -> Result<(), String> {
        self.gs.backup_to(dest)
    }
    fn disk_bytes(&self) -> u64 {
        dir_bytes(&self.dir)
    }
}

pub type SharedStore = Arc<Mutex<Box<dyn Store>>>;
pub fn open_engine(engine: &str, dir: &Path) -> Result<Box<dyn Store>, String> {
    Ok(match engine {
        "json" => Box::new(JsonStore::open(dir)?),
        "sqlite-wal" => Box::new(SqliteStore::open(dir, true)?),
        "sqlite-journal" => Box::new(SqliteStore::open(dir, false)?),
        "redb" => Box::new(RedbStore::open(dir)?),
        "fjall" => Box::new(FjallStore::open(dir)?),
        "grandstore" => Box::new(GrandStoreAdapter::open(dir)?),
        _ => return Err(format!("unknown engine {engine}")),
    })
}

pub fn rss_kb() -> u64 {
    fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("VmHWM:"))
                .and_then(|l| l.split_whitespace().nth(1).map(|v| v.parse().ok()))
                .flatten()
        })
        .unwrap_or(0)
}
pub fn write_bytes() -> u64 {
    fs::read_to_string("/proc/self/io")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("write_bytes:"))
                .and_then(|l| l.split_whitespace().nth(1).map(|v| v.parse().ok()))
                .flatten()
        })
        .unwrap_or(0)
}

pub fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() as f64 * p).ceil() as usize).saturating_sub(1).min(sorted.len() - 1);
    sorted[idx]
}

pub type Metrics = BTreeMap<String, f64>;
