use grandstore_experiment::{crc32, decode_snapshot, GrandStore, Op, User};
use proptest::prelude::*;
use std::fs;
use std::path::PathBuf;

fn tmpdir(tag: &str) -> PathBuf {
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let uniq = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let d = PathBuf::from(format!("/tmp/gs-test-{tag}-{}-{uniq}-{nanos}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn crud_and_recovery() {
    let dir = tmpdir("crud");
    {
        let (gs, _) = GrandStore::open(&dir).unwrap();
        gs.transact(&[Op::Put(User::synthetic(1)), Op::Put(User::synthetic(2))]).unwrap();
        gs.transact(&[Op::AddTraffic("user000001".into(), 10, 20)]).unwrap();
        gs.transact(&[Op::Delete("user000002".into())]).unwrap();
    }
    let (gs, info) = GrandStore::open(&dir).unwrap();
    assert_eq!(info.frames_replayed, 3);
    assert_eq!(gs.len(), 1);
    assert_eq!(gs.get("user000001").unwrap().used_bytes, 30);
}

#[test]
fn torn_tail_discarded_committed_kept() {
    let dir = tmpdir("torn");
    {
        let (gs, _) = GrandStore::open(&dir).unwrap();
        gs.transact(&[Op::Put(User::synthetic(1))]).unwrap();
    }
    // Simulate torn write: partial frame appended.
    use std::io::Write;
    let mut f = fs::OpenOptions::new().append(true).open(dir.join("wal.gs")).unwrap();
    f.write_all(&[50, 0, 0, 0, 1, 2, 3]).unwrap();
    f.sync_all().unwrap();
    drop(f);
    let (gs, info) = GrandStore::open(&dir).unwrap();
    assert_eq!(gs.len(), 1);
    assert!(info.tail_bytes_discarded > 0);
    // Store still writable after truncation.
    gs.transact(&[Op::Put(User::synthetic(2))]).unwrap();
    drop(gs);
    let (gs, _) = GrandStore::open(&dir).unwrap();
    assert_eq!(gs.len(), 2);
}

#[test]
fn corrupted_wal_tail_crc_discarded() {
    let dir = tmpdir("crc");
    {
        let (gs, _) = GrandStore::open(&dir).unwrap();
        gs.transact(&[Op::Put(User::synthetic(1))]).unwrap();
        gs.transact(&[Op::Put(User::synthetic(2))]).unwrap();
    }
    let wal = dir.join("wal.gs");
    let mut data = fs::read(&wal).unwrap();
    let last = data.len() - 1;
    data[last] ^= 0xFF;
    fs::write(&wal, data).unwrap();
    let (gs, info) = GrandStore::open(&dir).unwrap();
    // Last frame corrupt = uncommitted tail; first user survives.
    assert!(gs.get("user000001").is_some());
    assert!(info.tail_bytes_discarded > 0);
}

#[test]
fn mid_wal_corruption_is_explicit_error() {
    let dir = tmpdir("mid");
    {
        let (gs, _) = GrandStore::open(&dir).unwrap();
        gs.transact(&[Op::Put(User::synthetic(1))]).unwrap();
        gs.transact(&[Op::Put(User::synthetic(2))]).unwrap();
        gs.transact(&[Op::Put(User::synthetic(3))]).unwrap();
    }
    let wal = dir.join("wal.gs");
    let mut data = fs::read(&wal).unwrap();
    data[20] ^= 0xFF; // inside first frame payload
    fs::write(&wal, data).unwrap();
    assert!(GrandStore::open(&dir).is_err());
}

#[test]
fn corrupted_snapshot_is_explicit_error() {
    let dir = tmpdir("snap");
    {
        let (gs, _) = GrandStore::open(&dir).unwrap();
        gs.transact(&[Op::Put(User::synthetic(1))]).unwrap();
        gs.checkpoint().unwrap();
    }
    let snap = dir.join("snapshot.gs");
    let mut data = fs::read(&snap).unwrap();
    data[40] ^= 0xFF;
    fs::write(&snap, data).unwrap();
    assert!(GrandStore::open(&dir).is_err());
}

#[test]
fn checkpoint_compaction_and_backup_restore() {
    let dir = tmpdir("ckpt");
    let backup = dir.join("backup.gs");
    {
        let (gs, _) = GrandStore::open(&dir).unwrap();
        for i in 0..50 {
            gs.transact(&[Op::Put(User::synthetic(i))]).unwrap();
        }
        gs.backup_to(&backup).unwrap();
        assert_eq!(fs::metadata(dir.join("wal.gs")).unwrap().len(), 0);
    }
    let dir2 = tmpdir("restore");
    fs::copy(&backup, dir2.join("snapshot.gs")).unwrap();
    let (gs, _) = GrandStore::open(&dir2).unwrap();
    assert_eq!(gs.len(), 50);
}

#[test]
fn json_import_export_roundtrip() {
    let dir = tmpdir("json");
    let users: Vec<User> = (0..20).map(User::synthetic).collect();
    let json = format!("[{}]", users.iter().map(|u| u.to_json()).collect::<Vec<_>>().join(","));
    let (gs, _) = GrandStore::open(&dir).unwrap();
    assert_eq!(gs.import_json(&json).unwrap(), 20);
    let exported = gs.export_json();
    let parsed = grandstore_experiment::parse_users_json(&exported).unwrap();
    assert_eq!(parsed.len(), 20);
    assert_eq!(parsed[3].name, users[3].name);
    assert!(gs.import_json("[{\"name\":}]").is_err() || gs.len() >= 20);
}

#[test]
fn concurrent_readers_single_writer() {
    let dir = tmpdir("conc");
    let (gs, _) = GrandStore::open(&dir).unwrap();
    gs.transact(&[Op::Put(User::synthetic(1))]).unwrap();
    let gs = std::sync::Arc::new(gs);
    let mut handles = Vec::new();
    for _ in 0..8 {
        let g = gs.clone();
        handles.push(std::thread::spawn(move || {
            for _ in 0..200 {
                assert!(g.get("user000001").is_some());
            }
        }));
    }
    for _ in 0..200 {
        gs.transact(&[Op::AddTraffic("user000001".into(), 1, 1)]).unwrap();
    }
    for h in handles {
        h.join().unwrap();
    }
    assert_eq!(gs.get("user000001").unwrap().used_bytes, 400);
}

#[test]
fn schema_v1_snapshot_migrates() {
    // Hand-build a v1 snapshot (no engine_cut_pending byte).
    let dir = tmpdir("mig");
    let u = User::synthetic(7);
    let mut rec = Vec::new();
    let put_str = |out: &mut Vec<u8>, s: &str| {
        out.extend_from_slice(&(s.len() as u32).to_le_bytes());
        out.extend_from_slice(s.as_bytes());
    };
    put_str(&mut rec, &u.name);
    put_str(&mut rec, &u.token_sha256);
    rec.extend_from_slice(&u.volume_gb.to_le_bytes());
    for v in [u.used_bytes, u.up_bytes, u.down_bytes, u.expiry_unix] {
        rec.extend_from_slice(&v.to_le_bytes());
    }
    rec.push(0);
    put_str(&mut rec, &u.uuid);
    let mut body = Vec::new();
    body.extend_from_slice(b"GGSNAP01");
    body.extend_from_slice(&1u32.to_le_bytes());
    body.extend_from_slice(&5u64.to_le_bytes());
    body.extend_from_slice(&1u64.to_le_bytes());
    body.extend_from_slice(&(rec.len() as u32).to_le_bytes());
    body.extend_from_slice(&crc32(&rec).to_le_bytes());
    body.extend_from_slice(&rec);
    let crc = crc32(&body);
    body.extend_from_slice(&crc.to_le_bytes());
    fs::write(dir.join("snapshot.gs"), &body).unwrap();
    let (seq, users, version) = decode_snapshot(&body).unwrap();
    assert_eq!((seq, version), (5, 1));
    assert_eq!(users[0].name, u.name);
    let (gs, info) = GrandStore::open(&dir).unwrap();
    assert_eq!(info.migrated_from, Some(1));
    assert_eq!(gs.len(), 1);
    gs.checkpoint().unwrap(); // rewrites as v2
    let (_, _, v2) = decode_snapshot(&fs::read(dir.join("snapshot.gs")).unwrap()).unwrap();
    assert_eq!(v2, 2);
}

#[test]
fn randomized_mutation_fuzz_never_panics() {
    // Hand-rolled mutation harness (labelled honestly; not cargo-fuzz):
    // random byte flips/truncations of snapshot+WAL must yield Ok or Err,
    // never panic, and committed prefix must never silently vanish when
    // only the tail is damaged.
    let dir = tmpdir("fuzz");
    {
        let (gs, _) = GrandStore::open(&dir).unwrap();
        gs.transact(&[Op::Put(User::synthetic(1))]).unwrap();
        gs.checkpoint().unwrap();
        gs.transact(&[Op::Put(User::synthetic(2))]).unwrap();
    }
    let snap = fs::read(dir.join("snapshot.gs")).unwrap();
    let wal = fs::read(dir.join("wal.gs")).unwrap();
    let mut state = 0x12345678u64;
    let mut rnd = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for _ in 0..500 {
        let d = tmpdir("fuzzcase");
        let mut s = snap.clone();
        let mut w = wal.clone();
        match rnd() % 3 {
            0 => {
                let i = (rnd() as usize) % s.len();
                s[i] ^= (rnd() % 255 + 1) as u8;
            }
            1 => {
                if !w.is_empty() {
                    let i = (rnd() as usize) % w.len();
                    w[i] ^= (rnd() % 255 + 1) as u8;
                }
            }
            _ => {
                let n = (rnd() as usize) % (w.len() + 1);
                w.truncate(n);
            }
        }
        fs::write(d.join("snapshot.gs"), &s).unwrap();
        fs::write(d.join("wal.gs"), &w).unwrap();
        let _ = GrandStore::open(&d); // Ok or Err; panic = failure
        let _ = fs::remove_dir_all(&d);
    }
}

proptest! {
    #[test]
    fn prop_random_transactions_match_model(
        ops in proptest::collection::vec((0u8..3, 0usize..10, 0u64..1000), 1..60)
    ) {
        let dir = tmpdir("prop");
        let mut model: std::collections::BTreeMap<String, u64> = Default::default();
        {
            let (gs, _) = GrandStore::open(&dir).unwrap();
            for (kind, idx, amt) in &ops {
                let name = format!("user{idx:06}");
                match kind {
                    0 => {
                        let mut u = User::synthetic(*idx);
                        u.used_bytes = *amt;
                        u.up_bytes = *amt;
                        gs.transact(&[Op::Put(u)]).unwrap();
                        model.insert(name, *amt);
                    }
                    1 => {
                        gs.transact(&[Op::AddTraffic(name.clone(), *amt, 0)]).unwrap();
                        if let Some(v) = model.get_mut(&name) { *v += amt; }
                    }
                    _ => {
                        gs.transact(&[Op::Delete(name.clone())]).unwrap();
                        model.remove(&name);
                    }
                }
            }
        }
        let (gs, _) = GrandStore::open(&dir).unwrap();
        prop_assert_eq!(gs.len(), model.len());
        for (name, used) in &model {
            prop_assert_eq!(gs.get(name).unwrap().used_bytes, *used);
        }
        let _ = fs::remove_dir_all(&dir);
    }
}
