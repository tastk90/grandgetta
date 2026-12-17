//! GrandStore Phase III: bounded-memory paged store.
//!
//! LSM-lite single sorted run: 4/8 KiB CRC pages + sparse directory
//! (~0.7 B/record) + disk token index + bounded overlay + WAL.
//! RAM is bounded by overlay cap + page-cache cap + directory;
//! records and the token index are never fully loaded. Safe Rust,
//! zero dependencies. See docs/experiments/grandstore-phase3-architecture.md.

use crate::{crc32, Op, User};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fs::{self, File, OpenOptions};
use std::io::{BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, RwLock};

const DATA_MAGIC: &[u8; 8] = b"GGPAGE02";
const MAN_MAGIC: &[u8; 8] = b"GGMAN001";
const MAN2_MAGIC: &[u8; 8] = b"GGMAN002";
const HEADER: u64 = 64;
const DIR_ENTRY: usize = 64;
const TOK_ENTRY: usize = 96;
const MAX_FRAME: usize = 16 * 1024 * 1024;
const SORT_CHUNK: usize = 32_768; // token entries per external-sort run (~3 MiB)

#[derive(Clone, Copy, Debug)]
pub struct PagedConfig {
    pub cache_bytes: usize,   // page cache hard cap, 1..=64 MiB
    pub page_size: usize,     // 4096 or 8192, fixed at creation
    pub overlay_cap: usize,   // max overlay entries before checkpoint
    pub max_segments: usize,  // flush segments before full compaction (1 = Phase III full rewrite)
}
impl Default for PagedConfig {
    fn default() -> Self { PagedConfig { cache_bytes: 8 * 1024 * 1024, page_size: 4096, overlay_cap: 8192, max_segments: 8 } }
}

#[derive(Debug, Default, Clone)]
pub struct PagedStats {
    pub records: u64,
    pub pages: u64,
    pub generation: u64,
    pub seq: u64,
    pub overlay_len: usize,
    pub directory_bytes: usize,
    pub cache_bytes_used: usize,
    pub cache_cap_bytes: usize,
    pub cache_hits: u64,
    pub cache_misses: u64,
    pub checkpoints: u64,
    pub segments: usize,
    pub segment_records: u64,
    pub compactions: u64,
}

fn hex32(s: &str) -> Option<[u8; 32]> {
    if s.len() != 64 { return None; }
    let mut out = [0u8; 32];
    for i in 0..32 { out[i] = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?; }
    Some(out)
}
fn to_hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
fn uuid_bytes(s: &str) -> Option<[u8; 16]> {
    let h: String = s.chars().filter(|c| *c != '-').collect();
    if h.len() != 32 { return None; }
    let mut out = [0u8; 16];
    for i in 0..16 { out[i] = u8::from_str_radix(&h[i * 2..i * 2 + 2], 16).ok()?; }
    Some(out)
}
fn uuid_string(b: &[u8; 16]) -> String {
    let h = to_hex(b);
    format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32])
}
fn put_varint(out: &mut Vec<u8>, mut v: u64) {
    loop { let b = (v & 0x7f) as u8; v >>= 7; if v == 0 { out.push(b); break; } out.push(b | 0x80); }
}
struct Rd<'a> { buf: &'a [u8], pos: usize }
impl<'a> Rd<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.pos + n > self.buf.len() { return Err("truncated".into()); }
        let s = &self.buf[self.pos..self.pos + n]; self.pos += n; Ok(s)
    }
    fn u8(&mut self) -> Result<u8, String> { Ok(self.take(1)?[0]) }
    fn varint(&mut self) -> Result<u64, String> {
        let (mut v, mut shift) = (0u64, 0);
        loop { let b = self.u8()?; v |= ((b & 0x7f) as u64) << shift; if b & 0x80 == 0 { return Ok(v); } shift += 7; if shift > 63 { return Err("varint too long".into()); } }
    }
}

/// Compact record: name, raw token, volume, varint counters, flags, uuid.
fn encode_record(u: &User, out: &mut Vec<u8>) -> Result<(), String> {
    let tok = hex32(&u.token_sha256).ok_or("token_sha256 must be 64 hex chars")?;
    out.extend_from_slice(&(u.name.len() as u16).to_le_bytes());
    out.extend_from_slice(u.name.as_bytes());
    out.extend_from_slice(&tok);
    out.extend_from_slice(&u.volume_gb.to_le_bytes());
    for v in [u.used_bytes, u.up_bytes, u.down_bytes, u.expiry_unix] { put_varint(out, v); }
    out.push((u.disabled as u8) | ((u.engine_cut_pending as u8) << 1));
    match uuid_bytes(&u.uuid) {
        Some(b) => { out.push(1); out.extend_from_slice(&b); }
        None => { out.push(0); out.extend_from_slice(&(u.uuid.len() as u16).to_le_bytes()); out.extend_from_slice(u.uuid.as_bytes()); }
    }
    Ok(())
}
fn decode_record(buf: &[u8]) -> Result<User, String> {
    let mut r = Rd { buf, pos: 0 };
    let nl = u16::from_le_bytes(r.take(2)?.try_into().unwrap()) as usize;
    let name = String::from_utf8(r.take(nl)?.to_vec()).map_err(|_| "bad name utf8".to_string())?;
    let tok = r.take(32)?.to_vec();
    let volume_gb = f64::from_le_bytes(r.take(8)?.try_into().unwrap());
    let used_bytes = r.varint()?; let up_bytes = r.varint()?;
    let down_bytes = r.varint()?; let expiry_unix = r.varint()?;
    let flags = r.u8()?;
    let uuid = if r.u8()? == 1 {
        let b: [u8; 16] = r.take(16)?.try_into().unwrap(); uuid_string(&b)
    } else {
        let l = u16::from_le_bytes(r.take(2)?.try_into().unwrap()) as usize;
        String::from_utf8(r.take(l)?.to_vec()).map_err(|_| "bad uuid utf8".to_string())?
    };
    if r.pos != buf.len() { return Err("trailing bytes in record".into()); }
    Ok(User { name: name.into_boxed_str(), token_sha256: to_hex(&tok).into_boxed_str(),
        volume_gb, used_bytes, up_bytes, down_bytes, expiry_unix,
        disabled: flags & 1 != 0, uuid: uuid.into_boxed_str(), engine_cut_pending: flags & 2 != 0 })
}

fn fsync_dir(dir: &Path) -> Result<(), String> {
    File::open(dir).and_then(|f| f.sync_all()).map_err(|e| format!("fsync dir: {e}"))
}
fn set600(f: &File) {
    #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; let _ = f.set_permissions(fs::Permissions::from_mode(0o600)); }
}
fn create600(path: &Path) -> Result<File, String> {
    let f = OpenOptions::new().write(true).create(true).truncate(true).open(path).map_err(|e| e.to_string())?;
    set600(&f); Ok(f)
}

// ---------- WAL frames (same discipline as Phase II) ----------
fn encode_frame(seq: u64, ops: &[Op]) -> Result<Vec<u8>, String> {
    let mut p = Vec::new();
    put_varint(&mut p, seq); put_varint(&mut p, ops.len() as u64);
    for op in ops {
        match op {
            Op::Put(u) => { p.push(1); let mut rec = Vec::new(); encode_record(u, &mut rec)?;
                p.extend_from_slice(&(rec.len() as u32).to_le_bytes()); p.extend_from_slice(&rec); }
            Op::Delete(n) => { p.push(2); put_varint(&mut p, n.len() as u64); p.extend_from_slice(n.as_bytes()); }
            Op::AddTraffic(n, up, down) => { p.push(3); put_varint(&mut p, n.len() as u64);
                p.extend_from_slice(n.as_bytes()); put_varint(&mut p, *up); put_varint(&mut p, *down); }
        }
    }
    let mut frame = Vec::with_capacity(p.len() + 8);
    frame.extend_from_slice(&(p.len() as u32).to_le_bytes());
    frame.extend_from_slice(&crc32(&p).to_le_bytes());
    frame.extend_from_slice(&p);
    Ok(frame)
}
fn decode_frame(payload: &[u8]) -> Result<(u64, Vec<Op>), String> {
    let mut r = Rd { buf: payload, pos: 0 };
    let seq = r.varint()?; let n = r.varint()?;
    if n > 1_000_000 { return Err("too many ops".into()); }
    let mut ops = Vec::new();
    for _ in 0..n {
        match r.u8()? {
            1 => { let l = u32::from_le_bytes(r.take(4)?.try_into().unwrap()) as usize;
                   if l > 64 * 1024 { return Err("record too large".into()); }
                   ops.push(Op::Put(decode_record(r.take(l)?)?)); }
            2 => { let l = r.varint()? as usize; if l > 4096 { return Err("name too large".into()); }
                   ops.push(Op::Delete(String::from_utf8(r.take(l)?.to_vec()).map_err(|_| "bad utf8".to_string())?)); }
            3 => { let l = r.varint()? as usize; if l > 4096 { return Err("name too large".into()); }
                   let name = String::from_utf8(r.take(l)?.to_vec()).map_err(|_| "bad utf8".to_string())?;
                   ops.push(Op::AddTraffic(name, r.varint()?, r.varint()?)); }
            t => return Err(format!("unknown op {t}")),
        }
    }
    if r.pos != payload.len() { return Err("trailing bytes in frame".into()); }
    Ok((seq, ops))
}
fn validate(ops: &[Op]) -> Result<(), String> {
    if ops.len() > 100_000 { return Err("too many ops".into()); }
    for op in ops {
        match op {
            Op::Put(u) => {
                if u.name.is_empty() || u.name.len() > 63 { return Err("invalid name (max 63 bytes for token index)".into()); }
                if hex32(&u.token_sha256).is_none() { return Err("token must be 64 hex".into()); }
                if u.uuid.len() > 128 || !u.volume_gb.is_finite() || u.volume_gb < 0.0 { return Err("invalid user".into()); }
            }
            Op::Delete(n) | Op::AddTraffic(n, _, _) =>
                if n.is_empty() || n.len() > 63 { return Err("invalid name (max 63 bytes)".into()); }
        }
    }
    Ok(())
}

// ---------- page cache ----------
struct Cache {
    cap_pages: usize,
    map: HashMap<(u64, u8, u64), std::sync::Arc<Vec<u8>>>,
    order: VecDeque<(u64, u8, u64)>,
    hits: u64, misses: u64,
}
impl Cache {
    fn get(&mut self, k: (u64, u8, u64)) -> Option<std::sync::Arc<Vec<u8>>> {
        match self.map.get(&k) { Some(v) => { self.hits += 1; Some(v.clone()) } None => { self.misses += 1; None } }
    }
    fn put(&mut self, k: (u64, u8, u64), v: Vec<u8>) {
        if self.cap_pages == 0 { return; }
        if !self.map.contains_key(&k) {
            while self.map.len() >= self.cap_pages {
                match self.order.pop_front() { Some(old) => { self.map.remove(&old); } None => break }
            }
            self.order.push_back(k);
        }
        self.map.insert(k, std::sync::Arc::new(v));
    }
    fn clear(&mut self) { self.map.clear(); self.order.clear(); }
}

#[derive(Clone)]
enum OverlayEntry { Put(User, bool), Delete(bool) } // bool: existed in base

struct Segment {
    gen: u64, count: u64, pages: u64,
    directory: Vec<([u8; 24], [u8; 24], u64)>,
    tombstones: Vec<String>, // sorted, overlay-capped
}

struct Meta {
    gen: u64, seq: u64, base_count: u64, pages: u64, page_size: usize,
    directory: Vec<([u8; 24], [u8; 24], u64)>, // prefix, prefix_len, page_no
    segments: Vec<Segment>, // oldest -> newest
    overlay: BTreeMap<String, OverlayEntry>,
    delta: i64, checkpoints: u64, compactions: u64,
}
impl Meta {
    fn next_gen(&self) -> u64 {
        self.segments.iter().map(|s| s.gen).max().unwrap_or(self.gen).max(self.gen) + 1
    }
    fn segment_records(&self) -> u64 { self.segments.iter().map(|s| s.count).sum() }
    fn live_gens(&self) -> std::collections::HashSet<u64> {
        let mut v: std::collections::HashSet<u64> = self.segments.iter().map(|s| s.gen).collect();
        v.insert(self.gen); v
    }
}

pub struct PagedStore {
    dir: PathBuf,
    cfg: PagedConfig,
    meta: RwLock<Meta>,
    cache: Mutex<Cache>,
    files: Mutex<HashMap<u64, (File, File)>>,
    writer: Mutex<File>, // WAL handle; also serializes writers
    readonly: bool,
    _lock: Option<File>,
}

fn data_name(gen: u64) -> String { format!("data.{gen}.gs") }
fn token_name(gen: u64) -> String { format!("token.{gen}.gs") }

struct Manifest { gen: u64, seq: u64, base_count: u64, page_size: usize,
                  logical_count: u64, segments: Vec<(u64, u64)> }

fn write_manifest(dir: &Path, m: &Manifest) -> Result<(), String> {
    let mut b = Vec::with_capacity(64 + m.segments.len() * 16);
    b.extend_from_slice(MAN2_MAGIC);
    for v in [m.gen, m.seq, m.base_count, m.page_size as u64, m.logical_count,
              m.segments.len() as u64] { b.extend_from_slice(&v.to_le_bytes()); }
    for (g, c) in &m.segments {
        b.extend_from_slice(&g.to_le_bytes());
        b.extend_from_slice(&c.to_le_bytes());
    }
    let crc = crc32(&b); b.extend_from_slice(&crc.to_le_bytes());
    let tmp = dir.join("manifest.tmp");
    { let mut f = create600(&tmp)?; f.write_all(&b).map_err(|e| e.to_string())?; f.sync_all().map_err(|e| e.to_string())?; }
    fs::rename(&tmp, dir.join("manifest.gs")).map_err(|e| e.to_string())?;
    fsync_dir(dir)
}
fn read_manifest(dir: &Path) -> Result<Option<Manifest>, String> {
    let p = dir.join("manifest.gs");
    if !p.exists() { return Ok(None); }
    let b = fs::read(&p).map_err(|e| e.to_string())?;
    if b.len() < 44 { return Err("manifest corrupt (length)".into()); }
    let stored = u32::from_le_bytes(b[b.len() - 4..].try_into().unwrap());
    if crc32(&b[..b.len() - 4]) != stored { return Err("manifest crc mismatch (corrupt)".into()); }
    let g = |i: usize| u64::from_le_bytes(b[8 + i * 8..16 + i * 8].try_into().unwrap());
    if &b[0..8] == MAN_MAGIC {
        if b.len() != 44 { return Err("manifest v1 corrupt (length)".into()); }
        return Ok(Some(Manifest { gen: g(0), seq: g(1), base_count: g(2),
            page_size: g(3) as usize, logical_count: g(2), segments: Vec::new() }));
    }
    if &b[0..8] != MAN2_MAGIC { return Err("manifest corrupt (magic)".into()); }
    if b.len() < 60 { return Err("manifest v2 corrupt (length)".into()); }
    let seg_count = g(5) as usize;
    if seg_count > 4096 || b.len() != 60 + seg_count * 16 {
        return Err("manifest v2 corrupt (segment count/length)".into());
    }
    let mut segments = Vec::with_capacity(seg_count);
    for i in 0..seg_count {
        let off = 56 + i * 16;
        let sg = u64::from_le_bytes(b[off..off + 8].try_into().unwrap());
        let sc = u64::from_le_bytes(b[off + 8..off + 16].try_into().unwrap());
        segments.push((sg, sc));
    }
    Ok(Some(Manifest { gen: g(0), seq: g(1), base_count: g(2),
        page_size: g(3) as usize, logical_count: g(4), segments }))
}

fn tomb_name(gen: u64) -> String { format!("tomb.{gen}.gs") }
fn write_tombstones(dir: &Path, gen: u64, names: &[String]) -> Result<(), String> {
    let mut b = Vec::new();
    put_varint(&mut b, names.len() as u64);
    for n in names {
        b.extend_from_slice(&(n.len() as u16).to_le_bytes());
        b.extend_from_slice(n.as_bytes());
    }
    let crc = crc32(&b); b.extend_from_slice(&crc.to_le_bytes());
    let tmp = dir.join(format!("tomb.{gen}.tmp"));
    { let mut f = create600(&tmp)?; f.write_all(&b).map_err(|e| e.to_string())?; f.sync_all().map_err(|e| e.to_string())?; }
    fs::rename(&tmp, dir.join(tomb_name(gen))).map_err(|e| e.to_string())?;
    fsync_dir(dir)
}
fn read_tombstones(dir: &Path, gen: u64) -> Result<Vec<String>, String> {
    let p = dir.join(tomb_name(gen));
    if !p.exists() { return Ok(Vec::new()); }
    let b = fs::read(&p).map_err(|e| e.to_string())?;
    if b.len() < 5 { return Err("tombstone file corrupt (length)".into()); }
    let stored = u32::from_le_bytes(b[b.len() - 4..].try_into().unwrap());
    if crc32(&b[..b.len() - 4]) != stored { return Err("tombstone crc mismatch (corrupt)".into()); }
    let mut r = Rd { buf: &b[..b.len() - 4], pos: 0 };
    let n = r.varint()?;
    if n > 1_000_000 { return Err("tombstone count implausible".into()); }
    let mut out = Vec::with_capacity(n as usize);
    for _ in 0..n {
        let l = u16::from_le_bytes(r.take(2)?.try_into().unwrap()) as usize;
        out.push(String::from_utf8(r.take(l)?.to_vec()).map_err(|_| "tombstone bad utf8".to_string())?);
    }
    if r.pos != b.len() - 4 { return Err("tombstone trailing bytes (corrupt)".into()); }
    Ok(out)
}

/// Delete generation files not in `keep`. Only data/token/tomb files
/// with a numeric generation are touched.
fn cleanup_gens(dir: &Path, keep: &std::collections::HashSet<u64>) {
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            for prefix in ["data.", "token.", "tomb."] {
                if let Some(rest) = name.strip_prefix(prefix) {
                    if let Some(num) = rest.strip_suffix(".gs") {
                        if let Ok(g) = num.parse::<u64>() {
                            if !keep.contains(&g) { let _ = fs::remove_file(e.path()); }
                        }
                    }
                }
            }
        }
    }
}

impl PagedStore {
    pub fn open(dir: &Path, cfg: PagedConfig) -> Result<(Self, u64), String> { Self::open_mode(dir, cfg, false) }
    pub fn open_readonly(dir: &Path, cfg: PagedConfig) -> Result<(Self, u64), String> { Self::open_mode(dir, cfg, true) }

    fn open_mode(dir: &Path, mut cfg: PagedConfig, readonly: bool) -> Result<(Self, u64), String> {
        cfg.cache_bytes = cfg.cache_bytes.clamp(1024 * 1024, 64 * 1024 * 1024);
        if cfg.page_size != 4096 && cfg.page_size != 8192 { return Err("page_size must be 4096 or 8192".into()); }
        if cfg.overlay_cap == 0 { return Err("overlay_cap must be > 0".into()); }
        if cfg.max_segments == 0 || cfg.max_segments > 1024 { return Err("max_segments must be 1..=1024".into()); }
        if !readonly {
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700)); }
        }
        for f in ["manifest.gs", "wal.gs", "lock.gs"] {
            if let Ok(md) = fs::symlink_metadata(dir.join(f)) {
                if md.file_type().is_symlink() { return Err(format!("{f} is a symlink; refusing")); }
            }
        }
        let lock = if readonly { None } else {
            let lf = OpenOptions::new().write(true).create(true).open(dir.join("lock.gs")).map_err(|e| e.to_string())?;
            set600(&lf);
            crate::try_lock_retry(&lf)?;
            #[cfg(unix)] {
                use std::os::unix::fs::MetadataExt;
                let held = lf.metadata().map_err(|e| e.to_string())?;
                let at = fs::metadata(dir.join("lock.gs")).map_err(|e| e.to_string())?;
                if held.dev() != at.dev() || held.ino() != at.ino() { return Err("lock identity changed; retry".into()); }
            }
            Some(lf)
        };
        let man = match read_manifest(dir)? {
            Some(m) => m,
            None => {
                if readonly { return Err("no manifest (empty store)".into()); }
                Self::write_generation(dir, 0, cfg.page_size, std::iter::empty())?;
                let m = Manifest { gen: 0, seq: 0, base_count: 0,
                    page_size: cfg.page_size, logical_count: 0, segments: Vec::new() };
                write_manifest(dir, &m)?;
                m
            }
        };
        let (gen, man_seq, count, page_size) = (man.gen, man.seq, man.base_count, man.page_size);
        cfg.page_size = page_size;
        let (pages, directory) = Self::load_directory(dir, gen, page_size)?;
        let mut segments = Vec::with_capacity(man.segments.len());
        for (sg, sc) in &man.segments {
            let (sp, sd) = Self::load_directory(dir, *sg, page_size)?;
            segments.push(Segment { gen: *sg, count: *sc, pages: sp, directory: sd,
                tombstones: read_tombstones(dir, *sg)? });
        }
        if !readonly {
            // Orphan generations from a crash before manifest rename have
            // gen > every manifest gen; they were never acknowledged as
            // checkpointed (WAL still holds the data). Remove only those.
            let max_gen = segments.iter().map(|s| s.gen).max().unwrap_or(gen).max(gen);
            let mut keep: std::collections::HashSet<u64> = (0..=max_gen).collect();
            keep.insert(gen);
            cleanup_gens(dir, &keep);
        }
        let wal_path = dir.join("wal.gs");
        let wal = if readonly && !wal_path.exists() {
            File::open("/dev/null").map_err(|e| e.to_string())?
        } else {
            OpenOptions::new().write(!readonly).read(true).create(!readonly).open(&wal_path)
                .map_err(|e| e.to_string())?
        };
        if !readonly { set600(&wal); }
        let store = PagedStore {
            dir: dir.to_path_buf(), cfg,
            meta: RwLock::new(Meta { gen, seq: man_seq, base_count: count, pages, page_size,
                directory, segments, overlay: BTreeMap::new(),
                delta: man.logical_count as i64 - count as i64,
                checkpoints: 0, compactions: 0 }),
            cache: Mutex::new(Cache { cap_pages: cfg.cache_bytes / page_size, map: HashMap::new(), order: VecDeque::new(), hits: 0, misses: 0 }),
            files: Mutex::new(HashMap::new()),
            writer: Mutex::new(wal), readonly, _lock: lock,
        };
        let replayed = store.replay_wal(man_seq)?;
        if !readonly { fsync_dir(dir)?; }
        Ok((store, replayed))
    }

    fn load_directory(dir: &Path, gen: u64, page_size: usize) -> Result<(u64, Vec<([u8; 24], [u8; 24], u64)>), String> {
        let p = dir.join(data_name(gen));
        let mut f = File::open(&p).map_err(|e| format!("open {}: {e}", p.display()))?;
        let mut hdr = [0u8; 64];
        f.read_exact(&mut hdr).map_err(|e| format!("data header: {e}"))?;
        if &hdr[0..8] != DATA_MAGIC { return Err("data file magic mismatch (corrupt)".into()); }
        let stored = u32::from_le_bytes(hdr[60..64].try_into().unwrap());
        if crc32(&hdr[0..60]) != stored { return Err("data header crc mismatch (corrupt)".into()); }
        let g = |i: usize| u64::from_le_bytes(hdr[8 + i * 8..16 + i * 8].try_into().unwrap());
        let (ps, pages, _count, _seq, dir_off, dir_entries) = (g(0) as usize, g(1), g(2), g(3), g(4), g(5));
        if ps != page_size { return Err("page size mismatch".into()); }
        if dir_entries != pages { return Err("directory/page count mismatch (corrupt)".into()); }
        let mut raw = vec![0u8; dir_entries as usize * DIR_ENTRY];
        f.seek(SeekFrom::Start(dir_off)).map_err(|e| e.to_string())?;
        f.read_exact(&mut raw).map_err(|e| format!("directory read: {e}"))?;
        let mut directory = Vec::with_capacity(dir_entries as usize);
        for i in 0..dir_entries as usize {
            let e = &raw[i * DIR_ENTRY..(i + 1) * DIR_ENTRY];
            let mut first = [0u8; 24]; first.copy_from_slice(&e[0..24]);
            let mut last = [0u8; 24]; last.copy_from_slice(&e[24..48]);
            directory.push((first, last, u64::from_le_bytes(e[56..64].try_into().unwrap())));
        }
        Ok((pages, directory))
    }

    fn replay_wal(&self, man_seq: u64) -> Result<u64, String> {
        let wal_path = self.dir.join("wal.gs");
        if !wal_path.exists() { return Ok(0); }
        let md = fs::metadata(&wal_path).map_err(|e| e.to_string())?;
        if !md.is_file() || md.len() > 4 * 1024 * 1024 * 1024 { return Err("wal implausible".into()); }
        let mut f = File::open(&wal_path).map_err(|e| e.to_string())?;
        let mut pos = 0u64; let mut valid = 0u64; let mut replayed = 0u64;
        let mut expect = man_seq;
        loop {
            let mut hdr = [0u8; 8];
            match f.read_exact(&mut hdr) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
                Err(e) => return Err(e.to_string()),
            }
            let len = u32::from_le_bytes(hdr[0..4].try_into().unwrap()) as usize;
            let crc = u32::from_le_bytes(hdr[4..8].try_into().unwrap());
            let mut payload = vec![0u8; len.min(MAX_FRAME)];
            let ok = len <= MAX_FRAME && f.read_exact(&mut payload).is_ok() && crc32(&payload) == crc;
            let decoded = if ok { decode_frame(&payload).ok() } else { None };
            match decoded {
                Some((seq, ops)) => {
                    if seq > man_seq {
                        if seq != expect + 1 { return Err(format!("WAL seq gap: expected {}, got {seq}", expect + 1)); }
                        expect = seq;
                        self.apply_overlay(&ops)?;
                        replayed += 1;
                    }
                    pos += 8 + len as u64; valid = pos;
                }
                None => {
                    // Torn tail or mid corruption: scan bounded window ahead.
                    let rest_len = md.len().saturating_sub(pos + 1).min((MAX_FRAME + 8) as u64);
                    let mut rest = vec![0u8; rest_len as usize];
                    f.seek(SeekFrom::Start(pos + 1)).map_err(|e| e.to_string())?;
                    let _ = f.read_exact(&mut rest);
                    if scan_valid(&rest) {
                        if !self.readonly {
                            let data = fs::read(&wal_path).map_err(|e| e.to_string())?;
                            let q = self.dir.join("wal.corrupt-quarantine.gs");
                            if let Ok(mut qf) = create600(&q) { let _ = qf.write_all(&data); let _ = qf.sync_all(); }
                        }
                        return Err("mid-WAL corruption: valid frame after corrupt frame; quarantined, original untouched".into());
                    }
                    break; // uncommitted torn tail
                }
            }
        }
        self.meta.write().unwrap().seq = expect;
        if !self.readonly && valid < md.len() {
            let w = self.writer.lock().unwrap();
            w.set_len(valid).map_err(|e| e.to_string())?;
            w.sync_all().map_err(|e| e.to_string())?;
        }
        if self.meta.read().unwrap().overlay.len() > self.cfg.overlay_cap && !self.readonly {
            self.checkpoint()?;
        }
        Ok(replayed)
    }

    fn run_get(&self, gen: u64, pages: u64,
               directory: &[([u8; 24], [u8; 24], u64)],
               page_size: usize, name: &str) -> Result<Option<User>, String> {
        if pages == 0 { return Ok(None); }
        let nb = name.as_bytes();
        let mut np = [0u8; 24];
        let l = nb.len().min(24); np[..l].copy_from_slice(&nb[..l]);
        let start = directory.partition_point(|(_, last, _)| *last < np);
        for (first, _, p) in &directory[start..] {
            if *first > np { break; }
            if let Some(u) = self.page_find(gen, page_size, *p, pages, name)? {
                return Ok(Some(u));
            }
        }
        Ok(None)
    }

    fn candidates(directory: &[([u8; 24], [u8; 24], u64)], name: &str) -> Vec<u64> {
        let nb = name.as_bytes();
        let mut np = [0u8; 24];
        let l = nb.len().min(24); np[..l].copy_from_slice(&nb[..l]);
        let start = directory.partition_point(|(_, last, _)| *last < np);
        let mut out = Vec::new();
        for (first, _, p) in &directory[start..] {
            if *first > np { break; }
            out.push(*p);
        }
        out
    }

    fn base_get(&self, name: &str) -> Result<Option<User>, String> {
        // Resolve candidate pages under the read lock (no directory
        // clones on the hot path); page reads happen after release.
        // Runs are probed newest-first; a tombstone decides only
        // when reached, so a newer put resurrects a deleted user.
        enum Plan { Tomb, Pages(u64, u64, Vec<u64>) }
        let (page_size, plans) = {
            let m = self.meta.read().unwrap();
            let mut plans = Vec::new();
            for seg in m.segments.iter().rev() {
                if seg.tombstones.binary_search_by(|t| t.as_str().cmp(name)).is_ok() {
                    plans.push(Plan::Tomb);
                } else {
                    plans.push(Plan::Pages(seg.gen, seg.pages,
                        Self::candidates(&seg.directory, name)));
                }
            }
            plans.push(Plan::Pages(m.gen, m.pages, Self::candidates(&m.directory, name)));
            (m.page_size, plans)
        };
        for plan in plans {
            match plan {
                Plan::Tomb => return Ok(None),
                Plan::Pages(gen, pages, cands) => {
                    for cand in cands {
                        if let Some(u) = self.page_find(gen, page_size, cand, pages, name)? {
                            return Ok(Some(u));
                        }
                    }
                }
            }
        }
        Ok(None)
    }

    fn read_raw_page(&self, kind: u8, gen: u64, page_size: usize, page_no: u64) -> Result<Option<std::sync::Arc<Vec<u8>>>, String> {
        if let Some(p) = self.cache.lock().unwrap().get((gen, kind, page_no)) { return Ok(Some(p)); }
        let off = if kind == 0 { HEADER + page_no * page_size as u64 } else { page_no * page_size as u64 };
        let mut buf = vec![0u8; page_size];
        let mut filled = 0;
        {
            let mut guard = self.files.lock().unwrap();
            if !guard.contains_key(&gen) {
                if guard.len() > 64 { guard.clear(); }
                let df = File::open(self.dir.join(data_name(gen))).map_err(|e| e.to_string())?;
                let tf = File::open(self.dir.join(token_name(gen))).map_err(|e| e.to_string())?;
                guard.insert(gen, (df, tf));
            }
            let (df, tf) = guard.get_mut(&gen).unwrap();
            let f = if kind == 0 { df } else { tf };
            if off >= f.metadata().map_err(|e| e.to_string())?.len() { return Ok(None); }
            f.seek(SeekFrom::Start(off)).map_err(|e| e.to_string())?;
            while filled < page_size {
                match f.read(&mut buf[filled..]) { Ok(0) => break, Ok(n) => filled += n, Err(e) => return Err(e.to_string()) }
            }
        }
        buf.truncate(filled);
        let arc = std::sync::Arc::new(buf.clone());
        self.cache.lock().unwrap().put((gen, kind, page_no), buf);
        Ok(Some(arc))
    }


    fn page_find(&self, gen: u64, page_size: usize, page_no: u64, pages: u64, name: &str) -> Result<Option<User>, String> {
        if page_no >= pages { return Ok(None); }
        let page = self.read_raw_page(0, gen, page_size, page_no)?.ok_or("page beyond EOF (corrupt)")?;
        if page.len() < 8 { return Err("short page (corrupt)".into()); }
        let count = u16::from_le_bytes(page[0..2].try_into().unwrap()) as usize;
        let used = u16::from_le_bytes(page[2..4].try_into().unwrap()) as usize;
        let stored = u32::from_le_bytes(page[4..8].try_into().unwrap());
        if 8 + used > page.len() || crc32(&page[8..8 + used]) != stored {
            return Err(format!("page {page_no} crc mismatch (corrupt); committed data not discarded"));
        }
        let mut pos = 8usize;
        for _ in 0..count {
            if pos + 4 > 8 + used { return Err("page record overrun (corrupt)".into()); }
            let l = u16::from_le_bytes(page[pos..pos + 2].try_into().unwrap()) as usize;
            let nl = u16::from_le_bytes(page[pos + 2..pos + 4].try_into().unwrap()) as usize;
            if pos + 2 + l > 8 + used || 2 + nl > l { return Err("page record overrun (corrupt)".into()); }
            if &page[pos + 4..pos + 4 + nl] == name.as_bytes() {
                return Ok(Some(decode_record(&page[pos + 2..pos + 2 + l])?));
            }
            pos += 2 + l;
        }
        Ok(None)
    }

    fn read_page_users(&self, gen: u64, page_size: usize, page_no: u64, pages: u64) -> Result<Vec<User>, String> {
        if page_no >= pages { return Ok(Vec::new()); }
        let page = self.read_raw_page(0, gen, page_size, page_no)?.ok_or("page beyond EOF (corrupt)")?;
        if page.len() < 8 { return Err("short page (corrupt)".into()); }
        let count = u16::from_le_bytes(page[0..2].try_into().unwrap()) as usize;
        let used = u16::from_le_bytes(page[2..4].try_into().unwrap()) as usize;
        let stored = u32::from_le_bytes(page[4..8].try_into().unwrap());
        if 8 + used > page.len() || crc32(&page[8..8 + used]) != stored {
            return Err(format!("page {page_no} crc mismatch (corrupt); committed data not discarded"));
        }
        let mut users = Vec::with_capacity(count);
        let mut pos = 8usize;
        for _ in 0..count {
            if pos + 2 > 8 + used { return Err("page record overrun (corrupt)".into()); }
            let l = u16::from_le_bytes(page[pos..pos + 2].try_into().unwrap()) as usize; pos += 2;
            if pos + l > 8 + used { return Err("page record overrun (corrupt)".into()); }
            users.push(decode_record(&page[pos..pos + l])?); pos += l;
        }
        Ok(users)
    }

    fn apply_overlay(&self, ops: &[Op]) -> Result<(), String> {
        // Resolve AddTraffic/existence against current view first.
        let mut resolved: Vec<(String, OverlayEntry)> = Vec::new();
        for op in ops {
            match op {
                Op::Put(u) => {
                    let existed = self.exists(&u.name)?;
                    resolved.push((u.name.to_string(), OverlayEntry::Put(u.clone(), existed)));
                }
                Op::Delete(n) => { let e = self.exists(n)?; resolved.push((n.clone(), OverlayEntry::Delete(e))); }
                Op::AddTraffic(n, up, down) => {
                    if let Some(mut u) = self.get(n)? {
                        u.up_bytes = u.up_bytes.saturating_add(*up);
                        u.down_bytes = u.down_bytes.saturating_add(*down);
                        u.used_bytes = u.up_bytes.saturating_add(u.down_bytes);
                        let e = self.exists(n)?;
                        resolved.push((n.clone(), OverlayEntry::Put(u, e)));
                    }
                }
            }
        }
        let mut m = self.meta.write().unwrap();
        for (name, entry) in resolved {
            let old_delta = match m.overlay.get(&name) {
                Some(OverlayEntry::Put(_, false)) => 1,
                Some(OverlayEntry::Delete(true)) => -1,
                _ => 0,
            };
            let new_delta = match &entry {
                OverlayEntry::Put(_, false) => 1,
                OverlayEntry::Delete(true) => -1,
                _ => 0,
            };
            m.delta += new_delta - old_delta;
            m.overlay.insert(name, entry);
        }
        Ok(())
    }
    fn exists(&self, name: &str) -> Result<bool, String> {
        {
            let m = self.meta.read().unwrap();
            match m.overlay.get(name) {
                Some(OverlayEntry::Put(_, _)) => return Ok(true),
                Some(OverlayEntry::Delete(_)) => return Ok(false),
                None => {}
            }
        }
        Ok(self.base_get(name)?.is_some())
    }

    pub fn get(&self, name: &str) -> Result<Option<User>, String> {
        {
            let m = self.meta.read().unwrap();
            match m.overlay.get(name) {
                Some(OverlayEntry::Put(u, _)) => return Ok(Some(u.clone())),
                Some(OverlayEntry::Delete(_)) => return Ok(None),
                None => {}
            }
        }
        self.base_get(name)
    }
    pub fn get_by_token_hash(&self, hash: &str) -> Result<Option<User>, String> {
        let target = hex32(hash).ok_or("token must be 64 hex")?;
        {
            let m = self.meta.read().unwrap();
            for e in m.overlay.values() {
                if let OverlayEntry::Put(u, _) = e {
                    if &*u.token_sha256 == hash { return Ok(Some(u.clone())); }
                }
            }
        }
        // Binary search token indexes, newest run first. A hit is
        // verified against the current view, so rotations/deletes in
        // newer runs correctly shadow older index entries.
        let (page_size, runs) = {
            let m = self.meta.read().unwrap();
            let mut runs: Vec<(u64, u64)> =
                m.segments.iter().rev().map(|s| (s.gen, s.count)).collect();
            runs.push((m.gen, m.base_count));
            (m.page_size, runs)
        };
        for (gen, count) in runs {
            let (mut lo, mut hi) = (0u64, count);
            while lo < hi {
                let mid = (lo + hi) / 2;
                let entry = self.token_entry(gen, page_size, mid)?;
                match entry[..32].cmp(&target[..]) {
                    std::cmp::Ordering::Equal => {
                        let nl = entry[32] as usize;
                        if nl > 63 { return Err("token index name too long (corrupt)".into()); }
                        let name = String::from_utf8(entry[33..33 + nl].to_vec())
                            .map_err(|_| "token index bad name".to_string())?;
                        return match self.get(&name)? {
                            Some(u) if &*u.token_sha256 == hash => Ok(Some(u)),
                            _ => Ok(None),
                        };
                    }
                    std::cmp::Ordering::Less => lo = mid + 1,
                    std::cmp::Ordering::Greater => hi = mid,
                }
            }
        }
        Ok(None)
    }
    fn token_entry(&self, gen: u64, page_size: usize, idx: u64) -> Result<[u8; TOK_ENTRY], String> {
        let off = idx * TOK_ENTRY as u64;
        let page_no = off / page_size as u64;
        let within = (off % page_size as u64) as usize;
        let page = self.read_raw_page(1, gen, page_size, page_no)?.ok_or("token index beyond EOF (corrupt)")?;
        let mut out = [0u8; TOK_ENTRY];
        let first = (page_size - within).min(TOK_ENTRY);
        if within + first > page.len() { return Err("token index truncated (corrupt)".into()); }
        out[..first].copy_from_slice(&page[within..within + first]);
        if first < TOK_ENTRY {
            let next = self.read_raw_page(1, gen, page_size, page_no + 1)?.ok_or("token index truncated (corrupt)")?;
            if next.len() < TOK_ENTRY - first { return Err("token index truncated (corrupt)".into()); }
            out[first..].copy_from_slice(&next[..TOK_ENTRY - first]);
        }
        Ok(out)
    }
    pub fn len(&self) -> u64 {
        let m = self.meta.read().unwrap();
        (m.base_count as i64 + m.delta).max(0) as u64
    }
    pub fn is_empty(&self) -> bool { self.len() == 0 }
    pub fn seq(&self) -> u64 { self.meta.read().unwrap().seq }
    pub fn stats(&self) -> PagedStats {
        let m = self.meta.read().unwrap();
        let c = self.cache.lock().unwrap();
        PagedStats { records: (m.base_count as i64 + m.delta).max(0) as u64, pages: m.pages,
            generation: m.gen, seq: m.seq, overlay_len: m.overlay.len(),
            directory_bytes: (m.directory.len() + m.segments.iter().map(|s| s.directory.len()).sum::<usize>()) * DIR_ENTRY,
            cache_bytes_used: c.map.len() * m.page_size, cache_cap_bytes: self.cfg.cache_bytes,
            cache_hits: c.hits, cache_misses: c.misses, checkpoints: m.checkpoints,
            segments: m.segments.len(), segment_records: m.segment_records(),
            compactions: m.compactions }
    }

    pub fn transact(&self, ops: &[Op]) -> Result<u64, String> {
        self.transact_batch(&[ops.to_vec()]).map(|v| v[0])
    }
    pub fn transact_batch(&self, batch: &[Vec<Op>]) -> Result<Vec<u64>, String> {
        if self.readonly { return Err("read-only store".into()); }
        if batch.len() > 100_000 { return Err("batch too large".into()); }
        for ops in batch { validate(ops)?; }
        // Token uniqueness across overlay + segments + base, checked
        // before any WAL write so a rejected batch acks nothing.
        {
            let mut seen: HashMap<String, String> = HashMap::new();
            for ops in batch {
                for op in ops {
                    if let Op::Put(u) = op {
                        if let Some(other) = seen.get(u.token_sha256.as_ref()) {
                            if other != u.name.as_ref() {
                                return Err("token already assigned to another user".into());
                            }
                        }
                        seen.insert(u.token_sha256.to_string(), u.name.to_string());
                        if let Some(existing) = self.get_by_token_hash(&u.token_sha256)? {
                            if existing.name != u.name {
                                return Err("token already assigned to another user".into());
                            }
                        }
                    }
                }
            }
        }
        let seqs = {
            let mut w = self.writer.lock().unwrap();
            let base = self.meta.read().unwrap().seq;
            let mut buf = Vec::new(); let mut seqs = Vec::new();
            for ops in batch {
                let seq = base + 1 + seqs.len() as u64;
                let frame = encode_frame(seq, ops)?;
                if frame.len() > MAX_FRAME { return Err("frame too large".into()); }
                buf.extend_from_slice(&frame); seqs.push(seq);
            }
            if buf.len() > 64 * 1024 * 1024 { return Err("batch too large".into()); }
            if !buf.is_empty() {
                w.seek(SeekFrom::End(0)).map_err(|e| e.to_string())?;
                w.write_all(&buf).map_err(|e| format!("wal write: {e}"))?;
                w.sync_all().map_err(|e| format!("wal fsync: {e}"))?;
                // Ack only after fsync.
                self.meta.write().unwrap().seq = *seqs.last().unwrap();
            }
            seqs
        };
        for ops in batch { self.apply_overlay(ops)?; }
        if self.meta.read().unwrap().overlay.len() > self.cfg.overlay_cap {
            self.checkpoint()?;
        }
        Ok(seqs)
    }

    /// Checkpoint = flush overlay as an immutable segment
    /// (O(overlay) writes). Full compaction (O(dataset)) happens
    /// only when segment count reaches max_segments or segment
    /// records exceed half the base. max_segments=1 reproduces
    /// Phase III full-rewrite behavior for comparison.
    pub fn checkpoint(&self) -> Result<(), String> {
        if self.readonly { return Err("read-only store".into()); }
        let (overlay_len, seg_count, seg_records, base_count) = {
            let m = self.meta.read().unwrap();
            (m.overlay.len(), m.segments.len(), m.segment_records(), m.base_count)
        };
        if overlay_len == 0 { return Ok(()); }
        let compact = seg_count + 1 >= self.cfg.max_segments
            || (base_count > 0 && seg_records + overlay_len as u64 > base_count / 2);
        if compact { self.compact() } else { self.flush_segment() }
    }

    fn flush_segment(&self) -> Result<(), String> {
        let w = self.writer.lock().unwrap();
        let (seq, page_size, overlay, prev_gens, base_gen, base_count, logical, seg_meta) = {
            let m = self.meta.read().unwrap();
            (m.seq, m.page_size, m.overlay.clone(), m.live_gens(), m.gen,
             m.base_count, (m.base_count as i64 + m.delta).max(0) as u64,
             m.segments.iter().map(|s| (s.gen, s.count)).collect::<Vec<_>>())
        };
        let new_gen = prev_gens.iter().max().copied().unwrap_or(base_gen).max(base_gen) + 1;
        let mut puts: Vec<User> = Vec::new();
        let mut tombs: Vec<String> = Vec::new();
        for (name, e) in &overlay {
            match e {
                OverlayEntry::Put(u, _) => puts.push(u.clone()),
                OverlayEntry::Delete(_) => tombs.push(name.clone()),
            }
        }
        let count = Self::write_generation(&self.dir, new_gen, page_size,
            puts.into_iter().map(Ok))?;
        write_tombstones(&self.dir, new_gen, &tombs)?;
        let mut seg_meta = seg_meta;
        seg_meta.push((new_gen, count));
        write_manifest(&self.dir, &Manifest { gen: base_gen, seq, base_count,
            page_size, logical_count: logical, segments: seg_meta })?;
        w.set_len(0).map_err(|e| e.to_string())?;
        w.sync_all().map_err(|e| e.to_string())?;
        drop(w);
        let (pages, directory) = Self::load_directory(&self.dir, new_gen, page_size)?;
        {
            let mut m = self.meta.write().unwrap();
            m.segments.push(Segment { gen: new_gen, count, pages, directory,
                tombstones: tombs });
            m.overlay.clear();
            m.checkpoints += 1;
            // delta unchanged: segments now carry it.
        }
        let mut keep = prev_gens;
        keep.insert(new_gen);
        cleanup_gens(&self.dir, &keep);
        fsync_dir(&self.dir)
    }

    /// Full compaction: streaming k-way merge of base + segments
    /// (oldest to newest) + overlay into a new base generation.
    /// Newest entry per name wins; tombstones suppress older puts.
    pub fn compact(&self) -> Result<(), String> {
        if self.readonly { return Err("read-only store".into()); }
        let w = self.writer.lock().unwrap();
        let (seq, page_size, prev_gens, sources, overlay) = {
            let m = self.meta.read().unwrap();
            let mut sources = vec![(m.gen, m.pages)];
            sources.extend(m.segments.iter().map(|s| (s.gen, s.pages)));
            (m.seq, m.page_size, m.live_gens(), sources, m.overlay.clone())
        };
        let new_gen = prev_gens.iter().max().copied().unwrap_or(0) + 1;
        // Tombstones per segment source (index aligned with sources).
        let tombs: Vec<Vec<String>> = {
            let m = self.meta.read().unwrap();
            let mut t = vec![Vec::new()];
            t.extend(m.segments.iter().map(|s| s.tombstones.clone()));
            t
        };
        struct Src { gen: u64, pages: u64, page_no: u64, buf: VecDeque<User>,
                     tombs: Vec<String>, tomb_pos: usize }
        let mut srcs: Vec<Src> = sources.iter().zip(tombs)
            .map(|((g, p), t)| Src { gen: *g, pages: *p, page_no: 0,
                 buf: VecDeque::new(), tombs: t, tomb_pos: 0 }).collect();
        let mut overlay_iter = overlay.into_iter().peekable();
        let merged = std::iter::from_fn(|| -> Option<Result<User, String>> {
            loop {
                // Refill empty source buffers.
                for src in srcs.iter_mut() {
                    while src.buf.is_empty() && src.page_no < src.pages {
                        match self.read_page_users(src.gen, page_size, src.page_no, src.pages) {
                            Ok(users) => { src.buf = users.into(); src.page_no += 1; }
                            Err(e) => return Some(Err(e)),
                        }
                    }
                }
                // Candidate names: source heads, tombstone heads, overlay head.
                let mut min_name: Option<String> = None;
                for src in &srcs {
                    if let Some(u) = src.buf.front() {
                        if min_name.as_deref().map_or(true, |m| u.name.as_ref() < m) {
                            min_name = Some(u.name.to_string());
                        }
                    }
                    if let Some(t) = src.tombs.get(src.tomb_pos) {
                        if min_name.as_deref().map_or(true, |m| t.as_str() < m) {
                            min_name = Some(t.clone());
                        }
                    }
                }
                if let Some((n, _)) = overlay_iter.peek() {
                    if min_name.as_deref().map_or(true, |m| n.as_str() < m) {
                        min_name = Some(n.clone());
                    }
                }
                let name = min_name?;
                // Newest wins: overlay > newest segment > ... > base.
                let mut winner: Option<User> = None;
                let mut decided = false;
                if let Some((n, _)) = overlay_iter.peek() {
                    if *n == name {
                        let (_, e) = overlay_iter.next().unwrap();
                        if let OverlayEntry::Put(u, _) = e { winner = Some(u); }
                        decided = true;
                    }
                }
                for src in srcs.iter_mut().rev() {
                    let has_tomb = src.tombs.get(src.tomb_pos).map_or(false, |t| *t == name);
                    let has_put = src.buf.front().map_or(false, |u| u.name.as_ref() == name.as_str());
                    if has_tomb { src.tomb_pos += 1; }
                    let put = if has_put { src.buf.pop_front() } else { None };
                    if !decided && (has_tomb || has_put) {
                        winner = if has_tomb { None } else { put };
                        decided = true;
                    }
                }
                if let Some(u) = winner { return Some(Ok(u)); }
                // Deleted everywhere: continue to next name.
            }
        });
        let count = Self::write_generation(&self.dir, new_gen, page_size, merged)?;
        write_manifest(&self.dir, &Manifest { gen: new_gen, seq, base_count: count,
            page_size, logical_count: count, segments: Vec::new() })?;
        w.set_len(0).map_err(|e| e.to_string())?;
        w.sync_all().map_err(|e| e.to_string())?;
        drop(w);
        let (pages, directory) = Self::load_directory(&self.dir, new_gen, page_size)?;
        {
            let mut m = self.meta.write().unwrap();
            m.gen = new_gen; m.base_count = count; m.pages = pages;
            m.directory = directory; m.segments.clear();
            m.overlay.clear(); m.delta = 0;
            m.checkpoints += 1; m.compactions += 1;
        }
        self.cache.lock().unwrap().clear();
        self.files.lock().unwrap().retain(|g, _| prev_gens.contains(g) || *g == new_gen);
        let mut keep = prev_gens;
        keep.insert(new_gen);
        cleanup_gens(&self.dir, &keep);
        fsync_dir(&self.dir)
    }

    /// Replace contents by streaming name-sorted users. Bounded memory.
    pub fn bulk_import_sorted<I: Iterator<Item = User>>(&self, users: I) -> Result<u64, String> {
        if self.readonly { return Err("read-only store".into()); }
        let w = self.writer.lock().unwrap();
        let (seq, page_size, prev_gens) = {
            let m = self.meta.read().unwrap();
            (m.seq, m.page_size, m.live_gens())
        };
        let new_gen = prev_gens.iter().max().copied().unwrap_or(0) + 1;
        let mut prev = String::new(); let mut first = true;
        let checked = users.map(move |u| {
            if !first && u.name.as_ref() <= prev.as_str() {
                return Err("bulk import input not strictly name-sorted".to_string());
            }
            first = false; prev = u.name.to_string();
            validate(&[Op::Put(u.clone())])?;
            Ok(u)
        });
        let count = Self::write_generation(&self.dir, new_gen, page_size, checked)?;
        write_manifest(&self.dir, &Manifest { gen: new_gen, seq, base_count: count,
            page_size, logical_count: count, segments: Vec::new() })?;
        w.set_len(0).map_err(|e| e.to_string())?; w.sync_all().map_err(|e| e.to_string())?;
        drop(w);
        let (pages, directory) = Self::load_directory(&self.dir, new_gen, page_size)?;
        { let mut m = self.meta.write().unwrap();
          m.gen = new_gen; m.base_count = count; m.pages = pages; m.directory = directory;
          m.segments.clear(); m.overlay.clear(); m.delta = 0; m.checkpoints += 1; }
        self.cache.lock().unwrap().clear();
        let mut keep = prev_gens;
        keep.insert(new_gen);
        cleanup_gens(&self.dir, &keep);
        fsync_dir(&self.dir)?;
        Ok(count)
    }

    /// Write data.<gen>.gs + token.<gen>.gs from a name-sorted stream.
    /// Token index via chunked external merge sort. Files are written
    /// to .tmp names, fsynced, renamed; manifest swap is caller's job.
    fn write_generation<I: Iterator<Item = Result<User, String>>>(
        dir: &Path, gen: u64, page_size: usize, users: I) -> Result<u64, String> {
        let data_tmp = dir.join(format!("data.{gen}.tmp"));
        let tok_unsorted = dir.join(format!("token.{gen}.unsorted")); // legacy cleanup path
        let result = (|| -> Result<u64, String> {
            let mut df = BufWriter::new(create600(&data_tmp)?);
            df.write_all(&[0u8; 64]).map_err(|e| e.to_string())?; // header placeholder
            // Token entries buffered in bounded chunks, sorted in RAM,
            // written as runs: saves one full token-index write pass
            // versus unsorted-file + external sort (Phase IV WA fix).
            let mut tok_chunk: Vec<[u8; TOK_ENTRY]> = Vec::with_capacity(SORT_CHUNK);
            let mut tok_runs: Vec<PathBuf> = Vec::new();
            let mut page: Vec<u8> = Vec::with_capacity(page_size);
            let mut page_count = 0u16;
            let mut directory: Vec<([u8; 24], [u8; 24], u64)> = Vec::new();
            let mut count = 0u64;
            let flush = |df: &mut BufWriter<File>, page: &mut Vec<u8>, page_count: &mut u16| -> Result<(), String> {
                if *page_count == 0 { return Ok(()); }
                let mut hdr = Vec::with_capacity(8);
                hdr.extend_from_slice(&page_count.to_le_bytes());
                hdr.extend_from_slice(&(page.len() as u16).to_le_bytes());
                hdr.extend_from_slice(&crc32(page).to_le_bytes());
                df.write_all(&hdr).map_err(|e| e.to_string())?;
                df.write_all(page).map_err(|e| e.to_string())?;
                let pad = page_size - 8 - page.len();
                df.write_all(&vec![0u8; pad]).map_err(|e| e.to_string())?;
                page.clear(); *page_count = 0;
                Ok(())
            };
            for item in users {
                let u = item?;
                let mut rec = Vec::new(); encode_record(&u, &mut rec)?;
                if rec.len() + 10 > page_size { return Err("record larger than page".into()); }
                let prefix_of = |name: &str| -> [u8; 24] {
                    let mut p = [0u8; 24]; let nb = name.as_bytes();
                    let pl = nb.len().min(24); p[..pl].copy_from_slice(&nb[..pl]); p
                };
                if 8 + page.len() + 2 + rec.len() > page_size && page_count > 0 {
                    flush(&mut df, &mut page, &mut page_count)?;
                }
                if page_count == 0 {
                    let p = prefix_of(&u.name);
                    directory.push((p, p, directory.len() as u64));
                } else if let Some(last) = directory.last_mut() {
                    last.1 = prefix_of(&u.name);
                }
                page.extend_from_slice(&(rec.len() as u16).to_le_bytes());
                page.extend_from_slice(&rec);
                page_count += 1; count += 1;
                // Token entry (unsorted for now).
                let tok = hex32(&u.token_sha256).ok_or("bad token")?;
                if u.name.len() > 63 { return Err("name too long for token index".into()); }
                let mut e = [0u8; TOK_ENTRY];
                e[..32].copy_from_slice(&tok); e[32] = u.name.len() as u8;
                e[33..33 + u.name.len()].copy_from_slice(u.name.as_bytes());
                tok_chunk.push(e);
                if tok_chunk.len() >= SORT_CHUNK {
                    tok_chunk.sort();
                    let rp = dir.join(format!("token.{gen}.run{}", tok_runs.len()));
                    let mut f = BufWriter::new(create600(&rp)?);
                    for e in &tok_chunk { f.write_all(e).map_err(|e| e.to_string())?; }
                    f.flush().map_err(|e| e.to_string())?;
                    f.into_inner().map_err(|e| e.to_string())?
                        .sync_all().map_err(|e| e.to_string())?;
                    tok_runs.push(rp);
                    tok_chunk.clear();
                }
            }
            flush(&mut df, &mut page, &mut page_count)?;
            let pages = directory.len() as u64;
            let dir_off = HEADER + pages * page_size as u64;
            for (first, last, page_no) in &directory {
                let mut e = [0u8; DIR_ENTRY];
                e[..24].copy_from_slice(first); e[24..48].copy_from_slice(last);
                e[56..64].copy_from_slice(&page_no.to_le_bytes());
                df.write_all(&e).map_err(|e| e.to_string())?;
            }
            df.flush().map_err(|e| e.to_string())?;
            // Header last, then fsync both files.
            let mut hdr = [0u8; 64];
            hdr[0..8].copy_from_slice(DATA_MAGIC);
            for (i, v) in [page_size as u64, pages, count, 0, dir_off, pages].iter().enumerate() {
                hdr[8 + i * 8..16 + i * 8].copy_from_slice(&v.to_le_bytes());
            }
            let crc = crc32(&hdr[0..60]); hdr[60..64].copy_from_slice(&crc.to_le_bytes());
            let mut raw = df.into_inner().map_err(|e| e.to_string())?;
            raw.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
            raw.write_all(&hdr).map_err(|e| e.to_string())?;
            raw.sync_all().map_err(|e| e.to_string())?;
            drop(raw);
            // Merge token runs (+ final in-RAM chunk) into token.<gen>.tmp
            Self::merge_token_runs(dir, gen, tok_runs, tok_chunk)?;
            fs::rename(&data_tmp, dir.join(data_name(gen))).map_err(|e| e.to_string())?;
            fs::rename(dir.join(format!("token.{gen}.tmp")), dir.join(token_name(gen))).map_err(|e| e.to_string())?;
            let _ = fs::remove_file(&tok_unsorted);
            fsync_dir(dir)?;
            Ok(count)
        })();
        if result.is_err() {
            let _ = fs::remove_file(&data_tmp);
            let _ = fs::remove_file(&tok_unsorted);
            let _ = fs::remove_file(dir.join(format!("token.{gen}.tmp")));
        }
        result
    }

    fn merge_token_runs(dir: &Path, gen: u64, run_paths: Vec<PathBuf>,
                        mut last_chunk: Vec<[u8; TOK_ENTRY]>) -> Result<(), String> {
        let out_path = dir.join(format!("token.{gen}.tmp"));
        last_chunk.sort();
        if run_paths.is_empty() {
            for w in last_chunk.windows(2) {
                if w[0][..32] == w[1][..32] {
                    return Err("duplicate token in generation (token uniqueness violated)".into());
                }
            }
            let mut f = BufWriter::new(create600(&out_path)?);
            for e in &last_chunk { f.write_all(e).map_err(|e| e.to_string())?; }
            f.flush().map_err(|e| e.to_string())?;
            f.into_inner().map_err(|e| e.to_string())?.sync_all().map_err(|e| e.to_string())?;
            return Ok(());
        }
        let mut readers: Vec<BufReader<File>> = run_paths.iter()
            .map(|p| File::open(p).map(BufReader::new)).collect::<Result<_, _>>()
            .map_err(|e| e.to_string())?;
        let mut heads: Vec<Option<[u8; TOK_ENTRY]>> = readers.iter_mut().map(|r| {
            let mut e = [0u8; TOK_ENTRY];
            r.read_exact(&mut e).ok().map(|_| e)
        }).collect();
        let mut chunk_iter = last_chunk.into_iter().peekable();
        let mut out = BufWriter::new(create600(&out_path)?);
        let mut prev_entry: Option<[u8; TOK_ENTRY]> = None;
        loop {
            let mut best: Option<usize> = None;
            for (i, h) in heads.iter().enumerate() {
                if let Some(e) = h {
                    if best.map_or(true, |b| e < &heads[b].unwrap()) { best = Some(i); }
                }
            }
            let from_chunk = match (best, chunk_iter.peek()) {
                (None, None) => break,
                (None, Some(_)) => true,
                (Some(_), None) => false,
                (Some(b), Some(c)) => c < &heads[b].unwrap(),
            };
            let entry = if from_chunk {
                chunk_iter.next().unwrap()
            } else {
                let b = best.unwrap();
                let e = heads[b].unwrap();
                let mut ne = [0u8; TOK_ENTRY];
                heads[b] = readers[b].read_exact(&mut ne).ok().map(|_| ne);
                e
            };
            if let Some(prev) = &prev_entry {
                if prev[..32] == entry[..32] {
                    for p in &run_paths { let _ = fs::remove_file(p); }
                    return Err("duplicate token in generation (token uniqueness violated)".into());
                }
            }
            prev_entry = Some(entry);
            out.write_all(&entry).map_err(|e| e.to_string())?;
        }
        out.flush().map_err(|e| e.to_string())?;
        out.into_inner().map_err(|e| e.to_string())?.sync_all().map_err(|e| e.to_string())?;
        for p in run_paths { let _ = fs::remove_file(p); }
        Ok(())
    }

    /// Streaming iteration in name order across base + segments +
    /// overlay (newest wins); callback may stop early.
    pub fn for_each<F: FnMut(&User) -> bool>(&self, mut f: F) -> Result<u64, String> {
        // Reuse compaction merge logic via a snapshot of sources:
        // collect through get() would be O(n log n); instead merge
        // page streams directly, mirroring compact().
        let (page_size, sources, tombs, overlay) = {
            let m = self.meta.read().unwrap();
            let mut sources = vec![(m.gen, m.pages)];
            sources.extend(m.segments.iter().map(|s| (s.gen, s.pages)));
            let mut tombs = vec![Vec::new()];
            tombs.extend(m.segments.iter().map(|s| s.tombstones.clone()));
            (m.page_size, sources, tombs, m.overlay.clone())
        };
        struct Src { gen: u64, pages: u64, page_no: u64, buf: VecDeque<User>,
                     tombs: Vec<String>, tomb_pos: usize }
        let mut srcs: Vec<Src> = sources.iter().zip(tombs)
            .map(|((g, p), t)| Src { gen: *g, pages: *p, page_no: 0,
                 buf: VecDeque::new(), tombs: t, tomb_pos: 0 }).collect();
        let mut overlay_iter = overlay.into_iter().peekable();
        let mut seen = 0u64;
        loop {
            for src in srcs.iter_mut() {
                while src.buf.is_empty() && src.page_no < src.pages {
                    src.buf = self.read_page_users(src.gen, page_size, src.page_no, src.pages)?.into();
                    src.page_no += 1;
                }
            }
            let mut min_name: Option<String> = None;
            for src in &srcs {
                if let Some(u) = src.buf.front() {
                    if min_name.as_deref().map_or(true, |m| u.name.as_ref() < m) {
                        min_name = Some(u.name.to_string());
                    }
                }
                if let Some(t) = src.tombs.get(src.tomb_pos) {
                    if min_name.as_deref().map_or(true, |m| t.as_str() < m) {
                        min_name = Some(t.clone());
                    }
                }
            }
            if let Some((n, _)) = overlay_iter.peek() {
                if min_name.as_deref().map_or(true, |m| n.as_str() < m) {
                    min_name = Some(n.clone());
                }
            }
            let Some(name) = min_name else { break };
            let mut winner: Option<User> = None;
            let mut decided = false;
            if let Some((n, _)) = overlay_iter.peek() {
                if *n == name {
                    let (_, e) = overlay_iter.next().unwrap();
                    if let OverlayEntry::Put(u, _) = e { winner = Some(u); }
                    decided = true;
                }
            }
            for src in srcs.iter_mut().rev() {
                let has_tomb = src.tombs.get(src.tomb_pos).map_or(false, |t| *t == name);
                let has_put = src.buf.front().map_or(false, |u| u.name.as_ref() == name.as_str());
                if has_tomb { src.tomb_pos += 1; }
                let put = if has_put { src.buf.pop_front() } else { None };
                if !decided && (has_tomb || has_put) {
                    winner = if has_tomb { None } else { put };
                    decided = true;
                }
            }
            if let Some(u) = winner {
                seen += 1;
                if !f(&u) { break; }
            }
        }
        Ok(seen)
    }

    pub fn backup_to(&self, dest_dir: &Path) -> Result<(), String> {
        self.checkpoint()?;
        fs::create_dir_all(dest_dir).map_err(|e| e.to_string())?;
        let names: Vec<String> = {
            let m = self.meta.read().unwrap();
            let mut v = vec![data_name(m.gen), token_name(m.gen), "manifest.gs".to_string()];
            for s in &m.segments {
                v.push(data_name(s.gen));
                v.push(token_name(s.gen));
                v.push(tomb_name(s.gen));
            }
            v
        };
        for name in names {
            let src = self.dir.join(&name);
            if !src.exists() { continue; }
            let data = fs::read(&src).map_err(|e| e.to_string())?;
            let mut f = create600(&dest_dir.join(&name))?;
            f.write_all(&data).map_err(|e| e.to_string())?;
            f.sync_all().map_err(|e| e.to_string())?;
        }
        fsync_dir(dest_dir)
    }
}

fn scan_valid(data: &[u8]) -> bool {
    let window = data.len().min(MAX_FRAME + 8);
    for off in 0..window.saturating_sub(8) {
        let len = u32::from_le_bytes(data[off..off + 4].try_into().unwrap()) as usize;
        if len > MAX_FRAME || off + 8 + len > data.len() { continue; }
        let crc = u32::from_le_bytes(data[off + 4..off + 8].try_into().unwrap());
        if crc32(&data[off + 8..off + 8 + len]) == crc && decode_frame(&data[off + 8..off + 8 + len]).is_ok() {
            return true;
        }
    }
    false
}
