//! GrandStore prototype: minimal pure-Rust embedded storage for Grandgetta
//! user management + traffic accounting. Safe Rust only, zero dependencies.
//!
//! Design: versioned binary snapshot + append-only WAL of transaction
//! frames. Commit = append frame + fsync. Recovery replays frames with
//! seq > snapshot seq and truncates a torn/corrupt tail (uncommitted);
//! corruption followed by a valid frame is an explicit error, never a
//! silent discard of committed data. Single writer (Mutex), concurrent
//! readers (RwLock over the in-memory index).

use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, RwLock};

pub const SCHEMA_VERSION: u32 = 2;
const SNAP_MAGIC: &[u8; 8] = b"GGSNAP01";
const MAX_RECORD: usize = 64 * 1024;
const MAX_FRAME: usize = 16 * 1024 * 1024;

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
    pub fn synthetic(i: usize) -> Self {
        User {
            name: format!("user{i:06}"),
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
    pub fn to_json(&self) -> String {
        format!(
            "{{\"name\":\"{}\",\"token_sha256\":\"{}\",\"volume_gb\":{},\"used_bytes\":{},\"up_bytes\":{},\"down_bytes\":{},\"expiry_unix\":{},\"disabled\":{},\"uuid\":\"{}\",\"engine_cut_pending\":{}}}",
            self.name, self.token_sha256, self.volume_gb, self.used_bytes, self.up_bytes,
            self.down_bytes, self.expiry_unix, self.disabled, self.uuid, self.engine_cut_pending
        )
    }
}

// CRC-32 (IEEE), table built at compile time.
const fn crc_table() -> [u32; 256] {
    let mut t = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 { 0xEDB88320 ^ (c >> 1) } else { c >> 1 };
            k += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
}
static CRC_TABLE: [u32; 256] = crc_table();
pub fn crc32(data: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &b in data {
        c = CRC_TABLE[((c ^ b as u32) & 0xFF) as usize] ^ (c >> 8);
    }
    c ^ 0xFFFF_FFFF
}

fn put_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u32).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}
fn encode_user(u: &User, out: &mut Vec<u8>) {
    put_str(out, &u.name);
    put_str(out, &u.token_sha256);
    out.extend_from_slice(&u.volume_gb.to_le_bytes());
    for v in [u.used_bytes, u.up_bytes, u.down_bytes, u.expiry_unix] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.push(u.disabled as u8);
    put_str(out, &u.uuid);
    out.push(u.engine_cut_pending as u8);
}

struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.pos + n > self.buf.len() {
            return Err("truncated record".into());
        }
        let s = &self.buf[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn f64(&mut self) -> Result<f64, String> {
        Ok(f64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn string(&mut self) -> Result<String, String> {
        let n = self.u32()? as usize;
        if n > MAX_RECORD {
            return Err("string too large".into());
        }
        String::from_utf8(self.take(n)?.to_vec()).map_err(|_| "invalid utf8".to_string())
    }
    fn user(&mut self) -> Result<User, String> {
        Ok(User {
            name: self.string()?,
            token_sha256: self.string()?,
            volume_gb: self.f64()?,
            used_bytes: self.u64()?,
            up_bytes: self.u64()?,
            down_bytes: self.u64()?,
            expiry_unix: self.u64()?,
            disabled: self.u8()? != 0,
            uuid: self.string()?,
            engine_cut_pending: self.u8()? != 0,
        })
    }
}

#[derive(Clone, Debug)]
pub enum Op {
    Put(User),
    Delete(String),
    /// Incremental accounting: name, up_delta, down_delta.
    AddTraffic(String, u64, u64),
}

fn encode_frame(seq: u64, ops: &[Op]) -> Vec<u8> {
    let mut payload = Vec::new();
    payload.extend_from_slice(&seq.to_le_bytes());
    payload.extend_from_slice(&(ops.len() as u32).to_le_bytes());
    for op in ops {
        match op {
            Op::Put(u) => {
                payload.push(1);
                encode_user(u, &mut payload);
            }
            Op::Delete(n) => {
                payload.push(2);
                put_str(&mut payload, n);
            }
            Op::AddTraffic(n, up, down) => {
                payload.push(3);
                put_str(&mut payload, n);
                payload.extend_from_slice(&up.to_le_bytes());
                payload.extend_from_slice(&down.to_le_bytes());
            }
        }
    }
    let mut frame = Vec::with_capacity(payload.len() + 8);
    frame.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    frame.extend_from_slice(&crc32(&payload).to_le_bytes());
    frame.extend_from_slice(&payload);
    frame
}

fn decode_payload(payload: &[u8]) -> Result<(u64, Vec<Op>), String> {
    let mut r = Reader { buf: payload, pos: 0 };
    let seq = r.u64()?;
    let n = r.u32()?;
    if n > 1_000_000 {
        return Err("too many ops".into());
    }
    let mut ops = Vec::new();
    for _ in 0..n {
        match r.u8()? {
            1 => ops.push(Op::Put(r.user()?)),
            2 => ops.push(Op::Delete(r.string()?)),
            3 => {
                let name = r.string()?;
                let up = r.u64()?;
                let down = r.u64()?;
                ops.push(Op::AddTraffic(name, up, down));
            }
            t => return Err(format!("unknown op {t}")),
        }
    }
    if r.pos != payload.len() {
        return Err("trailing bytes in frame".into());
    }
    Ok((seq, ops))
}

fn apply(map: &mut BTreeMap<String, User>, ops: &[Op]) {
    for op in ops {
        match op {
            Op::Put(u) => {
                map.insert(u.name.clone(), u.clone());
            }
            Op::Delete(n) => {
                map.remove(n);
            }
            Op::AddTraffic(n, up, down) => {
                if let Some(u) = map.get_mut(n) {
                    u.up_bytes += up;
                    u.down_bytes += down;
                    u.used_bytes = u.up_bytes + u.down_bytes;
                }
            }
        }
    }
}

fn fsync_dir(dir: &Path) -> Result<(), String> {
    File::open(dir)
        .and_then(|f| f.sync_all())
        .map_err(|e| format!("fsync dir: {e}"))
}

fn write_atomic(path: &Path, data: &[u8]) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    {
        let mut f = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&tmp)
            .map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = f.set_permissions(fs::Permissions::from_mode(0o600));
        }
        f.write_all(data).map_err(|e| e.to_string())?;
        f.sync_all().map_err(|e| e.to_string())?;
    }
    fs::rename(&tmp, path).map_err(|e| e.to_string())?;
    if let Some(dir) = path.parent() {
        fsync_dir(dir)?;
    }
    Ok(())
}

pub struct GrandStore {
    dir: PathBuf,
    state: RwLock<BTreeMap<String, User>>,
    writer: Mutex<WriterState>,
}
struct WriterState {
    seq: u64,
    wal: File,
    wal_bytes: u64,
}

#[derive(Debug, Default)]
pub struct RecoveryInfo {
    pub snapshot_seq: u64,
    pub frames_replayed: u64,
    pub tail_bytes_discarded: u64,
    pub migrated_from: Option<u32>,
}

impl GrandStore {
    pub fn open(dir: &Path) -> Result<(Self, RecoveryInfo), String> {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let snap_path = dir.join("snapshot.gs");
        let wal_path = dir.join("wal.gs");
        let mut info = RecoveryInfo::default();
        let mut map = BTreeMap::new();
        let mut snap_seq = 0u64;
        if snap_path.exists() {
            let data = fs::read(&snap_path).map_err(|e| e.to_string())?;
            let (seq, users, version) = decode_snapshot(&data)?;
            snap_seq = seq;
            info.snapshot_seq = seq;
            if version < SCHEMA_VERSION {
                info.migrated_from = Some(version);
            }
            for u in users {
                map.insert(u.name.clone(), u);
            }
        }
        // Replay WAL.
        let mut seq = snap_seq;
        let mut valid_len = 0u64;
        if wal_path.exists() {
            let data = fs::read(&wal_path).map_err(|e| e.to_string())?;
            let mut pos = 0usize;
            while pos < data.len() {
                match parse_frame(&data[pos..]) {
                    Ok((frame_seq, ops, consumed)) => {
                        if frame_seq > snap_seq {
                            if frame_seq != seq + 1 {
                                return Err(format!(
                                    "WAL sequence gap: expected {}, got {frame_seq}",
                                    seq + 1
                                ));
                            }
                            apply(&mut map, &ops);
                            seq = frame_seq;
                            info.frames_replayed += 1;
                        }
                        pos += consumed;
                        valid_len = pos as u64;
                    }
                    Err(_) => {
                        // Torn/corrupt tail: only acceptable if nothing
                        // valid follows (uncommitted tail). Scan ahead for
                        // any parseable frame; if found, this is real
                        // mid-WAL corruption -> explicit error.
                        if scan_for_valid_frame(&data[pos + 1..]) {
                            return Err("mid-WAL corruption: valid frame after corrupt frame".into());
                        }
                        info.tail_bytes_discarded = (data.len() - pos) as u64;
                        break;
                    }
                }
            }
        }
        let mut wal = OpenOptions::new()
            .write(true)
            .create(true)
            .open(&wal_path)
            .map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = wal.set_permissions(fs::Permissions::from_mode(0o600));
        }
        if info.tail_bytes_discarded > 0 {
            wal.set_len(valid_len).map_err(|e| e.to_string())?;
            wal.sync_all().map_err(|e| e.to_string())?;
        }
        wal.seek(SeekFrom::End(0)).map_err(|e| e.to_string())?;
        Ok((
            GrandStore {
                dir: dir.to_path_buf(),
                state: RwLock::new(map),
                writer: Mutex::new(WriterState { seq, wal, wal_bytes: valid_len }),
            },
            info,
        ))
    }

    /// Atomic transaction: WAL append + fsync, then apply in memory.
    pub fn transact(&self, ops: &[Op]) -> Result<u64, String> {
        let mut w = self.writer.lock().unwrap();
        let seq = w.seq + 1;
        let frame = encode_frame(seq, ops);
        if frame.len() > MAX_FRAME {
            return Err("frame too large".into());
        }
        w.wal.write_all(&frame).map_err(|e| e.to_string())?;
        w.wal.sync_all().map_err(|e| e.to_string())?;
        w.seq = seq;
        w.wal_bytes += frame.len() as u64;
        let mut map = self.state.write().unwrap();
        apply(&mut map, ops);
        Ok(seq)
    }

    pub fn get(&self, name: &str) -> Option<User> {
        self.state.read().unwrap().get(name).cloned()
    }
    pub fn get_by_token_hash(&self, hash: &str) -> Option<User> {
        // Index is by name; token lookup is a scan in the prototype
        // (documented limitation; production would add a token index).
        self.state.read().unwrap().values().find(|u| u.token_sha256 == hash).cloned()
    }
    pub fn len(&self) -> usize {
        self.state.read().unwrap().len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn all(&self) -> Vec<User> {
        self.state.read().unwrap().values().cloned().collect()
    }

    /// Checkpoint/compaction: atomic snapshot replace, then WAL truncate.
    pub fn checkpoint(&self) -> Result<(), String> {
        let mut w = self.writer.lock().unwrap();
        let data = {
            let map = self.state.read().unwrap();
            encode_snapshot(w.seq, &map)
        };
        write_atomic(&self.dir.join("snapshot.gs"), &data)?;
        w.wal.set_len(0).map_err(|e| e.to_string())?;
        w.wal.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
        w.wal.sync_all().map_err(|e| e.to_string())?;
        w.wal_bytes = 0;
        fsync_dir(&self.dir)
    }

    /// Consistent backup: checkpoint, then copy snapshot to dest.
    pub fn backup_to(&self, dest: &Path) -> Result<(), String> {
        self.checkpoint()?;
        let data = fs::read(self.dir.join("snapshot.gs")).map_err(|e| e.to_string())?;
        // Validate before writing the backup.
        decode_snapshot(&data)?;
        write_atomic(dest, &data)
    }

    pub fn export_json(&self) -> String {
        let users = self.all();
        let items: Vec<String> = users.iter().map(|u| u.to_json()).collect();
        format!("[{}]", items.join(","))
    }

    pub fn import_json(&self, json: &str) -> Result<usize, String> {
        let users = parse_users_json(json)?;
        let n = users.len();
        // Chunked transactions to bound frame size.
        for chunk in users.chunks(1000) {
            let ops: Vec<Op> = chunk.iter().cloned().map(Op::Put).collect();
            self.transact(&ops)?;
        }
        Ok(n)
    }
}

fn parse_frame(data: &[u8]) -> Result<(u64, Vec<Op>, usize), String> {
    if data.len() < 8 {
        return Err("short frame header".into());
    }
    let len = u32::from_le_bytes(data[0..4].try_into().unwrap()) as usize;
    let crc = u32::from_le_bytes(data[4..8].try_into().unwrap());
    if len > MAX_FRAME {
        return Err("frame too large".into());
    }
    if data.len() < 8 + len {
        return Err("truncated frame".into());
    }
    let payload = &data[8..8 + len];
    if crc32(payload) != crc {
        return Err("frame crc mismatch".into());
    }
    let (seq, ops) = decode_payload(payload)?;
    Ok((seq, ops, 8 + len))
}

fn scan_for_valid_frame(data: &[u8]) -> bool {
    // A valid frame must have sane length + CRC + decodable payload.
    for off in 0..data.len().saturating_sub(8) {
        if parse_frame(&data[off..]).is_ok() {
            return true;
        }
    }
    false
}

fn encode_snapshot(seq: u64, map: &BTreeMap<String, User>) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(SNAP_MAGIC);
    body.extend_from_slice(&SCHEMA_VERSION.to_le_bytes());
    body.extend_from_slice(&seq.to_le_bytes());
    body.extend_from_slice(&(map.len() as u64).to_le_bytes());
    for u in map.values() {
        let mut rec = Vec::new();
        encode_user(u, &mut rec);
        body.extend_from_slice(&(rec.len() as u32).to_le_bytes());
        body.extend_from_slice(&crc32(&rec).to_le_bytes());
        body.extend_from_slice(&rec);
    }
    let crc = crc32(&body);
    body.extend_from_slice(&crc.to_le_bytes());
    body
}

/// Returns (seq, users, schema_version). v1 snapshots lack
/// engine_cut_pending; migration fills it with false explicitly.
pub fn decode_snapshot(data: &[u8]) -> Result<(u64, Vec<User>, u32), String> {
    if data.len() < 8 + 4 + 8 + 8 + 4 {
        return Err("snapshot too short".into());
    }
    let (body, crc_bytes) = data.split_at(data.len() - 4);
    let stored = u32::from_le_bytes(crc_bytes.try_into().unwrap());
    if crc32(body) != stored {
        return Err("snapshot crc mismatch (corrupt)".into());
    }
    if &body[0..8] != SNAP_MAGIC {
        return Err("bad snapshot magic".into());
    }
    let mut r = Reader { buf: body, pos: 8 };
    let version = r.u32()?;
    if version == 0 || version > SCHEMA_VERSION {
        return Err(format!("unsupported schema version {version}"));
    }
    let seq = r.u64()?;
    let count = r.u64()?;
    if count > 10_000_000 {
        return Err("snapshot count implausible".into());
    }
    let mut users = Vec::new();
    for _ in 0..count {
        let len = r.u32()? as usize;
        let crc = r.u32()?;
        if len > MAX_RECORD {
            return Err("record too large".into());
        }
        let rec = r.take(len)?;
        if crc32(rec) != crc {
            return Err("record crc mismatch (corrupt)".into());
        }
        let mut rr = Reader { buf: rec, pos: 0 };
        let mut u = User {
            name: rr.string()?,
            token_sha256: rr.string()?,
            volume_gb: rr.f64()?,
            used_bytes: rr.u64()?,
            up_bytes: rr.u64()?,
            down_bytes: rr.u64()?,
            expiry_unix: rr.u64()?,
            disabled: rr.u8()? != 0,
            uuid: rr.string()?,
            engine_cut_pending: false,
        };
        if version >= 2 {
            u.engine_cut_pending = rr.u8()? != 0;
        }
        users.push(u);
    }
    if r.pos != body.len() {
        return Err("trailing bytes in snapshot".into());
    }
    Ok((seq, users, version))
}

/// Minimal parser for the flat users.json array shape (experiment only).
pub fn parse_users_json(json: &str) -> Result<Vec<User>, String> {
    let mut users = Vec::new();
    for obj in json.split('{').skip(1) {
        let obj = obj.split('}').next().unwrap_or("");
        let s = |k: &str| -> Result<String, String> {
            let pat = format!("\"{k}\":\"");
            let start = obj.find(&pat).ok_or(format!("missing {k}"))? + pat.len();
            let end = obj[start..].find('"').ok_or("unterminated string")? + start;
            Ok(obj[start..end].to_string())
        };
        let n = |k: &str| -> Result<f64, String> {
            let pat = format!("\"{k}\":");
            let start = obj.find(&pat).ok_or(format!("missing {k}"))? + pat.len();
            let rest: String = obj[start..]
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
                .collect();
            rest.parse().map_err(|_| format!("bad number {k}"))
        };
        let b = |k: &str| obj.contains(&format!("\"{k}\":true"));
        users.push(User {
            name: s("name")?,
            token_sha256: s("token_sha256")?,
            volume_gb: n("volume_gb")?,
            used_bytes: n("used_bytes")? as u64,
            up_bytes: n("up_bytes").unwrap_or(0.0) as u64,
            down_bytes: n("down_bytes").unwrap_or(0.0) as u64,
            expiry_unix: n("expiry_unix")? as u64,
            disabled: b("disabled"),
            uuid: s("uuid").unwrap_or_default(),
            engine_cut_pending: b("engine_cut_pending"),
        });
    }
    Ok(users)
}

pub fn read_file_string(p: &Path) -> Result<String, String> {
    let mut f = File::open(p).map_err(|e| e.to_string())?;
    let mut s = String::new();
    f.read_to_string(&mut s).map_err(|e| e.to_string())?;
    Ok(s)
}
