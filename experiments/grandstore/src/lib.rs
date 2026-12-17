//! GrandStore prototype: minimal pure-Rust embedded storage for Grandgetta
//! user management + traffic accounting. Safe Rust only, zero dependencies.
//!
//! Design: versioned binary snapshot + append-only WAL of transaction
//! frames. Commit = append frame + fsync. Recovery replays frames with
//! seq > snapshot seq and truncates a torn/corrupt tail (uncommitted);
//! corruption followed by a valid frame is an explicit error, never a
//! silent discard of committed data. Single writer (Mutex), concurrent
//! readers (RwLock over the in-memory index).

pub mod paged;

use std::collections::{BTreeMap, HashMap, VecDeque};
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
    pub name: Box<str>,
    pub token_sha256: Box<str>,
    pub volume_gb: f64,
    pub used_bytes: u64,
    pub up_bytes: u64,
    pub down_bytes: u64,
    pub expiry_unix: u64,
    pub disabled: bool,
    pub uuid: Box<str>,
    pub engine_cut_pending: bool,
}

impl User {
    pub fn synthetic(i: usize) -> Self {
        User {
            name: format!("user{i:06}").into_boxed_str(),
            token_sha256: format!("{:064x}", (i as u128).wrapping_mul(0x9e3779b97f4a7c15)).into_boxed_str(),
            volume_gb: 100.0,
            used_bytes: 0,
            up_bytes: 0,
            down_bytes: 0,
            expiry_unix: 0,
            disabled: false,
            uuid: format!("00000000-0000-4000-8000-{i:012}").into_boxed_str(),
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
            name: self.string()?.into_boxed_str(),
            token_sha256: self.string()?.into_boxed_str(),
            volume_gb: self.f64()?,
            used_bytes: self.u64()?,
            up_bytes: self.u64()?,
            down_bytes: self.u64()?,
            expiry_unix: self.u64()?,
            disabled: self.u8()? != 0,
            uuid: self.string()?.into_boxed_str(),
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

fn put_varint(out: &mut Vec<u8>, mut v: u64) {
    loop {
        let b = (v & 0x7f) as u8;
        v >>= 7;
        if v == 0 { out.push(b); break; }
        out.push(b | 0x80);
    }
}
fn get_varint(r: &mut Reader) -> Result<u64, String> {
    let mut v: u64 = 0; let mut shift = 0;
    loop {
        let b = r.u8()?;
        v |= ((b & 0x7f) as u64) << shift;
        if b & 0x80 == 0 { return Ok(v); }
        shift += 7;
        if shift > 63 { return Err("varint too long".into()); }
    }
}

/// Frame format v2 (Phase II): payload starts with 0xFF marker, then
/// varint seq + varint op-count; AddTraffic deltas are varints and the
/// name is length-prefixed with a varint. This cuts a typical accounting
/// frame from ~45B to ~25B (measured in Phase II benchmarks). The parser
/// still accepts v1 frames, so existing WALs replay unchanged.
fn encode_frame(seq: u64, ops: &[Op]) -> Vec<u8> {
    let mut payload = Vec::new();
    payload.push(0xFF);
    put_varint(&mut payload, seq);
    put_varint(&mut payload, ops.len() as u64);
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
                put_varint(&mut payload, n.len() as u64);
                payload.extend_from_slice(n.as_bytes());
                put_varint(&mut payload, *up);
                put_varint(&mut payload, *down);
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
    if payload.first() == Some(&0xFF) {
        r.pos = 1;
        let seq = get_varint(&mut r)?;
        let n = get_varint(&mut r)?;
        if n > 1_000_000 { return Err("too many ops".into()); }
        let mut ops = Vec::new();
        for _ in 0..n {
            match r.u8()? {
                1 => ops.push(Op::Put(r.user()?)),
                2 => ops.push(Op::Delete(r.string()?)),
                3 => {
                    let nl = get_varint(&mut r)? as usize;
                    if nl > MAX_RECORD { return Err("name too large".into()); }
                    let name = String::from_utf8(r.take(nl)?.to_vec()).map_err(|_| "invalid utf8".to_string())?;
                    let up = get_varint(&mut r)?;
                    let down = get_varint(&mut r)?;
                    ops.push(Op::AddTraffic(name, up, down));
                }
                t => return Err(format!("unknown op {t}")),
            }
        }
        if r.pos != payload.len() { return Err("trailing bytes in frame".into()); }
        return Ok((seq, ops));
    }
    let seq = r.u64()?;
    let n = r.u32()? as u64;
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

/// In-memory state: primary map by name + secondary token index.
/// Token lookup is O(1); the index is rebuilt from snapshot+WAL on open
/// and maintained transactionally with every applied op.
#[derive(Default)]
pub struct State {
    pub map: BTreeMap<String, User>,
    pub token_index: HashMap<[u8; 32], Box<str>>, // decoded token hash -> name
}
impl State {
    fn rebuild_index(&mut self) {
        self.token_index = self.map.values()
            .filter_map(|u| hex32(&u.token_sha256).map(|k| (k, u.name.clone())))
            .collect();
    }
}

fn apply(state: &mut State, ops: &[Op]) {
    for op in ops {
        match op {
            Op::Put(u) => {
                if let Some(old) = state.map.insert(u.name.to_string(), u.clone()) {
                    if old.token_sha256 != u.token_sha256 {
                        if let Some(k) = hex32(&old.token_sha256) { state.token_index.remove(&k); }
                    }
                }
                if let Some(k) = hex32(&u.token_sha256) {
                    state.token_index.insert(k, u.name.clone());
                }
            }
            Op::Delete(n) => {
                if let Some(old) = state.map.remove(n) {
                    if let Some(k) = hex32(&old.token_sha256) { state.token_index.remove(&k); }
                }
            }
            Op::AddTraffic(n, up, down) => {
                if let Some(u) = state.map.get_mut(n) {
                    u.up_bytes = u.up_bytes.saturating_add(*up);
                    u.down_bytes = u.down_bytes.saturating_add(*down);
                    u.used_bytes = u.up_bytes.saturating_add(u.down_bytes);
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

/// Acquire the inter-process store lock with a bounded retry.
/// Root cause of the reported concurrent-test lock collision: when a
/// parallel test spawns a child process, fork() momentarily inherits
/// every open fd, including another store's lock file; if that store
/// is dropped during the fork/exec window, flock stays held by the
/// child until exec closes it. A short retry absorbs that transient
/// (and a holder that is exiting) while a genuinely live holder
/// still produces an explicit error after the bound.
pub(crate) fn try_lock_retry(f: &std::fs::File) -> Result<(), String> {
    let start = std::time::Instant::now();
    loop {
        match f.try_lock() {
            Ok(()) => return Ok(()),
            Err(_) if start.elapsed() < std::time::Duration::from_secs(2) => {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            Err(_) => return Err("store is locked by another process".to_string()),
        }
    }
}

pub struct GrandStore {
    dir: PathBuf,
    state: RwLock<State>,
    writer: Mutex<WriterState>,
    /// Advisory inter-process lock (flock via std File::try_lock), held
    /// for the store's lifetime. The OS releases it on process death,
    /// so there is no stale-lock file to clean up: a crashed holder
    /// never blocks reopening, and a live holder makes open() fail
    /// explicitly instead of corrupting the WAL.
    _lock: File,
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
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700));
        }
        for f in ["snapshot.gs", "wal.gs", "lock.gs"] {
            if let Ok(md) = fs::symlink_metadata(dir.join(f)) {
                if md.file_type().is_symlink() {
                    return Err(format!("{f} is a symlink; refusing to follow"));
                }
            }
        }
        let lock_path = dir.join("lock.gs");
        let lock = OpenOptions::new().write(true).create(true).open(&lock_path).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::{MetadataExt, PermissionsExt};
            let _ = lock.set_permissions(fs::Permissions::from_mode(0o600));
            try_lock_retry(&lock)?;
            // Lock-file identity: if the path was unlinked/recreated
            // between open and lock, two holders could exist. Verify
            // the locked inode is still the one at the path.
            let held = lock.metadata().map_err(|e| e.to_string())?;
            let at_path = fs::metadata(&lock_path).map_err(|e| e.to_string())?;
            if held.dev() != at_path.dev() || held.ino() != at_path.ino() {
                return Err("lock file identity changed during open; retry".into());
            }
        }
        #[cfg(not(unix))]
        try_lock_retry(&lock)?;
        fsync_dir(dir)?;
        let snap_path = dir.join("snapshot.gs");
        let wal_path = dir.join("wal.gs");
        let mut info = RecoveryInfo::default();
        let mut state = State::default();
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
                state.map.insert(u.name.to_string(), u);
            }
        }
        // Replay WAL.
        let mut seq = snap_seq;
        let mut valid_len = 0u64;
        if wal_path.exists() {
            let md = fs::metadata(&wal_path).map_err(|e| e.to_string())?;
            if !md.is_file() {
                return Err("wal.gs is not a regular file".into());
            }
            if md.len() > 4 * 1024 * 1024 * 1024 {
                return Err("wal.gs implausibly large".into());
            }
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
                            apply(&mut state, &ops);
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
                            // Quarantine a copy for forensics; the
                            // original WAL is left byte-identical and
                            // no committed frame is discarded.
                            let q = dir.join("wal.corrupt-quarantine.gs");
                            let _ = write_atomic(&q, &data);
                            return Err(format!(
                                "mid-WAL corruption: valid frame after corrupt frame; WAL quarantined to {} and left untouched",
                                q.display()
                            ));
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
        fsync_dir(dir)?;
        state.rebuild_index();
        Ok((
            GrandStore {
                dir: dir.to_path_buf(),
                state: RwLock::new(state),
                writer: Mutex::new(WriterState { seq, wal, wal_bytes: valid_len }),
                _lock: lock,
            },
            info,
        ))
    }

    /// Atomic transaction: WAL append + fsync, then apply in memory.
    pub fn transact(&self, ops: &[Op]) -> Result<u64, String> {
        validate_ops(ops)?;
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
        let mut state = self.state.write().unwrap();
        apply(&mut state, ops);
        Ok(seq)
    }

    /// Group commit: many transactions, ONE fsync. Frames are appended
    /// in order, fsync'd once, and only then applied and acknowledged
    /// (seqs returned). A crash before the fsync completes acknowledges
    /// nothing; recovery replays whole frames only, so a torn group
    /// tail is discarded as uncommitted and no caller was told success.
    pub fn transact_batch(&self, batch: &[Vec<Op>]) -> Result<Vec<u64>, String> {
        if batch.len() > 100_000 { return Err("batch too large".into()); }
        for ops in batch { validate_ops(ops)?; }
        let mut w = self.writer.lock().unwrap();
        let mut buf = Vec::new();
        let mut seqs = Vec::with_capacity(batch.len());
        for ops in batch {
            let seq = w.seq + 1 + seqs.len() as u64;
            let frame = encode_frame(seq, ops);
            if frame.len() > MAX_FRAME { return Err("frame too large".into()); }
            buf.extend_from_slice(&frame);
            seqs.push(seq);
        }
        if buf.len() > 64 * 1024 * 1024 { return Err("batch frame bytes too large".into()); }
        if buf.is_empty() { return Ok(seqs); }
        w.wal.write_all(&buf).map_err(|e| e.to_string())?;
        w.wal.sync_all().map_err(|e| e.to_string())?;
        // Acknowledge only after fsync succeeded.
        w.seq = *seqs.last().unwrap();
        w.wal_bytes += buf.len() as u64;
        let mut state = self.state.write().unwrap();
        for ops in batch { apply(&mut state, ops); }
        Ok(seqs)
    }

    pub fn wal_bytes(&self) -> u64 { self.writer.lock().unwrap().wal_bytes }
    pub fn seq(&self) -> u64 { self.writer.lock().unwrap().seq }

    pub fn get(&self, name: &str) -> Option<User> {
        self.state.read().unwrap().map.get(name).cloned()
    }
    /// O(1) indexed token lookup (Phase II; was a full scan).
    pub fn get_by_token_hash(&self, hash: &str) -> Option<User> {
        let state = self.state.read().unwrap();
        let name = state.token_index.get(&hex32(hash)?)?;
        let user = state.map.get(&**name)?;
        // Verify full hash (index key is the full 32 bytes, so this is
        // belt-and-braces against malformed stored tokens).
        if &*user.token_sha256 == hash { Some(user.clone()) } else { None }
    }
    pub fn len(&self) -> usize {
        self.state.read().unwrap().map.len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn all(&self) -> Vec<User> {
        self.state.read().unwrap().map.values().cloned().collect()
    }

    /// Checkpoint/compaction: atomic snapshot replace, then WAL truncate.
    pub fn checkpoint(&self) -> Result<(), String> {
        let mut w = self.writer.lock().unwrap();
        let data = {
            let state = self.state.read().unwrap();
            encode_snapshot(w.seq, &state.map)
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
    // Bounded scan (one max frame + header): an unbounded O(n^2) scan
    // over a crafted multi-GB WAL is a recovery-time DoS. A valid frame
    // after corruption must start within one max-frame window to be
    // reachable by any single torn write.
    let window = data.len().min(MAX_FRAME + 8);
    for off in 0..window.saturating_sub(8) {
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
            name: rr.string()?.into_boxed_str(),
            token_sha256: rr.string()?.into_boxed_str(),
            volume_gb: rr.f64()?,
            used_bytes: rr.u64()?,
            up_bytes: rr.u64()?,
            down_bytes: rr.u64()?,
            expiry_unix: rr.u64()?,
            disabled: rr.u8()? != 0,
            uuid: rr.string()?.into_boxed_str(),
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
            name: s("name")?.into_boxed_str(),
            token_sha256: s("token_sha256")?.into_boxed_str(),
            volume_gb: n("volume_gb")?,
            used_bytes: n("used_bytes")? as u64,
            up_bytes: n("up_bytes").unwrap_or(0.0) as u64,
            down_bytes: n("down_bytes").unwrap_or(0.0) as u64,
            expiry_unix: n("expiry_unix")? as u64,
            disabled: b("disabled"),
            uuid: s("uuid").unwrap_or_default().into_boxed_str(),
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

/// Disk-backed token index prototype (Phase II investigation).
/// Sorted fixed-size entries [token_hash_32B][name_len u8][name 63B pad]
/// = 96B/entry on disk; lookup is binary search with pread-style seeks,
/// so RAM use is O(cache_cap), not O(users). A bounded FIFO cache holds
/// at most `cache_cap` resolved names. Measured bound: cache_cap *
/// (64 + avg name) bytes + one 96B probe buffer.
pub struct DiskTokenIndex {
    file: File,
    entries: u64,
    cache_cap: usize,
    cache: VecDeque<(String, String)>,
    pub cache_hits: u64,
    pub disk_probes: u64,
}
const IDX_ENTRY: u64 = 96;
impl DiskTokenIndex {
    pub fn build(path: &Path, users: &[User], cache_cap: usize) -> Result<Self, String> {
        let mut rows: Vec<(&str, &str)> = users.iter().map(|u| (&*u.token_sha256, &*u.name)).collect();
        rows.sort();
        let mut buf = Vec::with_capacity(rows.len() * IDX_ENTRY as usize);
        for (tok, name) in &rows {
            let raw = hex32(tok).ok_or("token hash not 64 hex chars")?;
            buf.extend_from_slice(&raw);
            let nb = name.as_bytes();
            if nb.len() > 63 { return Err("name too long for disk index".into()); }
            buf.push(nb.len() as u8);
            buf.extend_from_slice(nb);
            buf.resize(buf.len() + (63 - nb.len()), 0);
        }
        write_atomic(path, &buf)?;
        Self::open(path, cache_cap)
    }
    pub fn open(path: &Path, cache_cap: usize) -> Result<Self, String> {
        let file = File::open(path).map_err(|e| e.to_string())?;
        let len = file.metadata().map_err(|e| e.to_string())?.len();
        if len % IDX_ENTRY != 0 { return Err("disk index size not multiple of entry".into()); }
        Ok(DiskTokenIndex { file, entries: len / IDX_ENTRY, cache_cap, cache: VecDeque::new(), cache_hits: 0, disk_probes: 0 })
    }
    pub fn lookup(&mut self, token_sha256: &str) -> Result<Option<String>, String> {
        if let Some((_, n)) = self.cache.iter().find(|(t, _)| t == token_sha256) {
            self.cache_hits += 1;
            return Ok(Some(n.clone()));
        }
        let target = hex32(token_sha256).ok_or("token hash not 64 hex chars")?;
        let (mut lo, mut hi) = (0u64, self.entries);
        let mut f = &self.file;
        while lo < hi {
            let mid = (lo + hi) / 2;
            let mut entry = [0u8; IDX_ENTRY as usize];
            f.seek(SeekFrom::Start(mid * IDX_ENTRY)).map_err(|e| e.to_string())?;
            f.read_exact(&mut entry).map_err(|e| e.to_string())?;
            self.disk_probes += 1;
            match entry[..32].cmp(&target[..]) {
                std::cmp::Ordering::Equal => {
                    let nl = entry[32] as usize;
                    let name = String::from_utf8(entry[33..33 + nl].to_vec()).map_err(|_| "bad name in index".to_string())?;
                    if self.cache_cap > 0 {
                        if self.cache.len() >= self.cache_cap { self.cache.pop_front(); }
                        self.cache.push_back((token_sha256.to_string(), name.clone()));
                    }
                    return Ok(Some(name));
                }
                std::cmp::Ordering::Less => lo = mid + 1,
                std::cmp::Ordering::Greater => hi = mid,
            }
        }
        Ok(None)
    }
    pub fn cache_len(&self) -> usize { self.cache.len() }
    pub fn entries(&self) -> u64 { self.entries }
}
fn hex32(s: &str) -> Option<[u8; 32]> {
    if s.len() != 64 { return None; }
    let mut out = [0u8; 32];
    for i in 0..32 {
        out[i] = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}


fn validate_ops(ops: &[Op]) -> Result<(), String> {
    if ops.len() > 100_000 { return Err("too many ops in transaction".into()); }
    for op in ops {
        match op {
            Op::Put(u) => {
                if u.name.is_empty() || u.name.len() > 256 { return Err("invalid user name length".into()); }
                if hex32(&u.token_sha256).is_none() { return Err("token_sha256 must be 64 hex chars".into()); }
                if u.uuid.len() > 128 { return Err("uuid too long".into()); }
                if !u.volume_gb.is_finite() || u.volume_gb < 0.0 { return Err("invalid volume_gb".into()); }
            }
            Op::Delete(n) | Op::AddTraffic(n, _, _) => {
                if n.is_empty() || n.len() > 256 { return Err("invalid user name length".into()); }
            }
        }
    }
    Ok(())
}
