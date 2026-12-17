use grandstore_experiment::paged::{PagedConfig, PagedStore};
use grandstore_experiment::{Op, User};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

fn dir(name: &str) -> PathBuf {
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let uniq = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let d = std::env::temp_dir().join(format!("gs-phase3-{name}-{}-{uniq}-{nanos}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    d
}
fn cfg(cache_mb: usize, overlay: usize) -> PagedConfig {
    PagedConfig { cache_bytes: cache_mb * 1024 * 1024, page_size: 4096, overlay_cap: overlay, max_segments: 8 }
}
fn seed(store: &PagedStore, n: usize) {
    store.bulk_import_sorted((0..n).map(User::synthetic)).unwrap();
}

#[test]
fn bounded_cache_and_directory() {
    let d = dir("bounded");
    let (s, _) = PagedStore::open(&d, cfg(1, 128)).unwrap();
    seed(&s, 20_000);
    // Random-ish lookups must never exceed the 1 MiB page-cache cap.
    for i in 0..2000 {
        let u = User::synthetic(i * 997 % 20_000);
        assert!(s.get(&u.name).unwrap().is_some());
        assert!(s.get_by_token_hash(&u.token_sha256).unwrap().is_some());
    }
    let st = s.stats();
    assert!(st.cache_bytes_used <= 1024 * 1024, "cache {} > cap", st.cache_bytes_used);
    assert!(st.directory_bytes < 30_000, "directory {} too big", st.directory_bytes);
    assert_eq!(s.len(), 20_000);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn overlay_flush_checkpoint_and_reopen() {
    let d = dir("overlay");
    {
        let (s, _) = PagedStore::open(&d, cfg(1, 16)).unwrap();
        seed(&s, 500);
        for i in 0..200 {
            s.transact(&[Op::AddTraffic(format!("user{i:06}"), 10, 20)]).unwrap();
        }
        s.transact(&[Op::Delete("user000001".into())]).unwrap();
        let mut u = User::synthetic(999_999);
        u.name = "zz-new".into();
        s.transact(&[Op::Put(u)]).unwrap();
        assert_eq!(s.len(), 500);
        assert!(s.get("user000001").unwrap().is_none());
        assert_eq!(s.get("user000002").unwrap().unwrap().used_bytes, 30);
        assert!(s.stats().checkpoints >= 1, "overlay cap must checkpoint");
    }
    let (s, replayed) = PagedStore::open(&d, cfg(1, 16)).unwrap();
    assert_eq!(s.len(), 500);
    assert!(s.get("zz-new").unwrap().is_some());
    let _ = replayed;
    let mut n = 0;
    s.for_each(|_| { n += 1; true }).unwrap();
    assert_eq!(n, 500);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn token_rotation_and_delete() {
    let d = dir("token");
    let (s, _) = PagedStore::open(&d, cfg(1, 8)).unwrap();
    seed(&s, 300);
    let old = User::synthetic(5);
    let mut rotated = old.clone();
    rotated.token_sha256 = format!("{:064x}", 0xdeadbeefu128).into_boxed_str();
    s.transact(&[Op::Put(rotated.clone())]).unwrap();
    assert!(s.get_by_token_hash(&old.token_sha256).unwrap().is_none());
    assert_eq!(s.get_by_token_hash(&rotated.token_sha256).unwrap().unwrap().name, old.name);
    s.checkpoint().unwrap();
    assert!(s.get_by_token_hash(&old.token_sha256).unwrap().is_none());
    assert!(s.get_by_token_hash(&rotated.token_sha256).unwrap().is_some());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn corrupt_page_is_explicit_error() {
    let d = dir("corrupt-page");
    {
        let (s, _) = PagedStore::open(&d, cfg(1, 128)).unwrap();
        seed(&s, 2000);
    }
    // Flip a byte inside the first data page body.
    let mut gens: Vec<PathBuf> = fs::read_dir(&d).unwrap().filter_map(|e| e.ok())
        .map(|e| e.path()).filter(|p| p.file_name().unwrap().to_string_lossy().starts_with("data.")).collect();
    gens.sort();
    let data = gens.pop().unwrap(); // current generation (previous kept for readers)
    let mut bytes = fs::read(&data).unwrap();
    bytes[64 + 100] ^= 0xFF;
    fs::write(&data, &bytes).unwrap();
    let (s, _) = PagedStore::open(&d, cfg(1, 128)).unwrap();
    let r = s.get("user000000");
    assert!(r.is_err(), "corrupt page must error explicitly, got {r:?}");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn torn_wal_tail_discarded_mid_corruption_quarantined() {
    let d = dir("wal");
    {
        let (s, _) = PagedStore::open(&d, cfg(1, 1000)).unwrap();
        seed(&s, 100);
        s.transact(&[Op::AddTraffic("user000001".into(), 5, 5)]).unwrap();
    }
    // Torn tail: append garbage.
    {
        use std::io::Write;
        let mut f = fs::OpenOptions::new().append(true).open(d.join("wal.gs")).unwrap();
        f.write_all(&[0xAB; 13]).unwrap();
    }
    {
        let (s, _) = PagedStore::open(&d, cfg(1, 1000)).unwrap();
        assert_eq!(s.get("user000001").unwrap().unwrap().used_bytes, 10);
        s.transact(&[Op::AddTraffic("user000001".into(), 1, 1)]).unwrap();
        s.transact(&[Op::AddTraffic("user000002".into(), 2, 2)]).unwrap();
    }
    // Corrupt first WAL frame payload; a valid frame follows.
    let wal = d.join("wal.gs");
    let mut bytes = fs::read(&wal).unwrap();
    bytes[12] ^= 0xFF;
    fs::write(&wal, &bytes).unwrap();
    let before = fs::read(&wal).unwrap();
    let r = PagedStore::open(&d, cfg(1, 1000));
    assert!(r.is_err(), "mid-WAL corruption must error");
    assert_eq!(fs::read(&wal).unwrap(), before, "original WAL must be untouched");
    assert!(d.join("wal.corrupt-quarantine.gs").exists());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn interrupted_checkpoint_leftovers_ignored() {
    let d = dir("interrupted");
    {
        let (s, _) = PagedStore::open(&d, cfg(1, 1000)).unwrap();
        seed(&s, 200);
        s.transact(&[Op::AddTraffic("user000003".into(), 7, 8)]).unwrap();
    }
    // Simulate crash mid-checkpoint: partial next-generation files and
    // a stale manifest tmp; manifest still points at old generation.
    fs::write(d.join("data.99.tmp"), b"partial").unwrap();
    fs::write(d.join("token.99.unsorted"), b"partial").unwrap();
    fs::write(d.join("manifest.tmp"), b"partial").unwrap();
    let (s, replayed) = PagedStore::open(&d, cfg(1, 1000)).unwrap();
    assert_eq!(s.len(), 200);
    assert_eq!(s.get("user000003").unwrap().unwrap().used_bytes, 15);
    assert_eq!(replayed, 1);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn concurrent_readers_and_writer() {
    let d = dir("concurrent");
    let (s, _) = PagedStore::open(&d, cfg(2, 256)).unwrap();
    seed(&s, 5000);
    let s = Arc::new(s);
    let mut handles = Vec::new();
    for t in 0..4 {
        let s = s.clone();
        handles.push(std::thread::spawn(move || {
            for i in 0..500 {
                let u = User::synthetic((i * 31 + t * 7) % 5000);
                assert!(s.get(&u.name).unwrap().is_some());
            }
        }));
    }
    for i in 0..200 {
        s.transact(&[Op::AddTraffic(format!("user{:06}", i % 5000), 1, 1)]).unwrap();
    }
    for h in handles { h.join().unwrap(); }
    assert_eq!(s.len(), 5000);
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn disk_full_explicit_and_recoverable() {
    let d = dir("diskfull");
    fs::create_dir_all(&d).unwrap();
    let mounted = Command::new("mount").args(["-t", "tmpfs", "-o", "size=256k", "tmpfs"])
        .arg(&d).status().map(|s| s.success()).unwrap_or(false);
    if !mounted {
        eprintln!("SKIP disk-full: cannot mount tmpfs in this environment");
        return;
    }
    let result = std::panic::catch_unwind(|| {
        let (s, _) = PagedStore::open(&d, cfg(1, 64)).unwrap();
        let mut failed = false;
        for chunk in 0..50 {
            let ops: Vec<Op> = (0..100).map(|i| Op::Put(User::synthetic(chunk * 100 + i))).collect();
            if s.transact(&ops).is_err() { failed = true; break; }
        }
        assert!(failed, "256k tmpfs must fill");
        // Store remains readable for whatever committed.
        let _ = s.len();
    });
    let _ = Command::new("umount").arg(&d).status();
    result.unwrap();
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn readonly_open_and_backup_restore() {
    let d = dir("backup");
    let b = dir("backup-dest");
    {
        let (s, _) = PagedStore::open(&d, cfg(1, 128)).unwrap();
        seed(&s, 1000);
        s.transact(&[Op::AddTraffic("user000010".into(), 3, 4)]).unwrap();
        s.backup_to(&b).unwrap();
    }
    let (s, _) = PagedStore::open_readonly(&b, cfg(1, 128)).unwrap();
    assert_eq!(s.len(), 1000);
    assert_eq!(s.get("user000010").unwrap().unwrap().used_bytes, 7);
    assert!(s.transact(&[Op::Delete("user000010".into())]).is_err());
    let _ = fs::remove_dir_all(&d);
    let _ = fs::remove_dir_all(&b);
}

#[test]
fn bulk_import_rejects_unsorted() {
    let d = dir("unsorted");
    let (s, _) = PagedStore::open(&d, cfg(1, 128)).unwrap();
    seed(&s, 10);
    let bad = vec![User::synthetic(5), User::synthetic(3)];
    assert!(s.bulk_import_sorted(bad.into_iter()).is_err());
    assert_eq!(s.len(), 10, "failed import must not replace contents");
    assert!(Path::new(&d).exists());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn long_shared_prefix_names_found() {
    let d = dir("prefix");
    let (s, _) = PagedStore::open(&d, cfg(1, 128)).unwrap();
    // Names sharing >24-byte prefixes across many pages: sparse
    // directory prefix truncation must not lose records.
    let users: Vec<User> = (0..5000).map(|i| {
        let mut u = User::synthetic(i);
        u.name = format!("shared-prefix-0123456789-{i:06}").into_boxed_str();
        u
    }).collect();
    s.bulk_import_sorted(users.into_iter()).unwrap();
    for i in (0..5000).step_by(37) {
        let name = format!("shared-prefix-0123456789-{i:06}");
        assert!(s.get(&name).unwrap().is_some(), "missing {name}");
    }
    assert!(s.get("shared-prefix-0123456789-999999").unwrap().is_none());
    let _ = fs::remove_dir_all(&d);
}
