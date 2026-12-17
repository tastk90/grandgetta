//! Phase II: one engine per fresh process. Usage:
//! bench_one <engine> <users> <update_ops> <dir>
//! Engines: json, sqlite-wal, sqlite-tuned, sqlite-journal, redb,
//! grandstore, grandstore-group (group commit, batch=50).
//! Prints one CSV row: engine,users,seed_ms,update_p50_ms,update_p95_ms,
//! update_p99_ms,lookup_token_p50_us,throughput_ops_s,rss_kb,pss_kb,
//! peak_rss_kb,cpu_ms,disk_bytes,write_bytes_per_update,startup_ms
#[path = "../engines.rs"]
mod engines;
use engines::*;
use grandstore_experiment::paged::{PagedConfig, PagedStore};
use grandstore_experiment::{GrandStore, Op, User};
use std::fs;
use std::path::Path;
use std::time::Instant;

fn proc_kb(field: &str, file: &str) -> u64 {
    fs::read_to_string(file)
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with(field))
                .and_then(|l| l.split_whitespace().nth(1).and_then(|v| v.parse().ok()))
        })
        .unwrap_or(0)
}
fn cpu_ms() -> u64 {
    // utime+stime ticks (100/s) from /proc/self/stat fields 14,15.
    let s = fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let f: Vec<&str> = s.split_whitespace().collect();
    let t: u64 = f.get(13).and_then(|v| v.parse().ok()).unwrap_or(0)
        + f.get(14).and_then(|v| v.parse().ok()).unwrap_or(0);
    t * 10
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let engine = a[1].as_str();
    let n: usize = a[2].parse().unwrap();
    let ops: usize = a[3].parse().unwrap();
    let dir = Path::new(&a[4]);
    let _ = fs::remove_dir_all(dir);
    fs::create_dir_all(dir).unwrap();
    let paged = engine.starts_with("grandstore-paged");
    let users: Vec<User> = if paged { Vec::new() } else { (0..n).map(User::synthetic).collect() };

    let cpu0 = cpu_ms();
    let t = Instant::now();
    // Seed + updates, engine-specific where group commit / tuned pragmas apply.
    let mut lat: Vec<f64> = Vec::new();
    let wb0;
    let disk;
    if paged {
        let cache_mb: usize = std::env::var("GS_CACHE_MB").ok().and_then(|v| v.parse().ok()).unwrap_or(8);
        let cfg = PagedConfig { cache_bytes: cache_mb * 1024 * 1024,
            page_size: if engine.ends_with("8k") { 8192 } else { 4096 }, overlay_cap: 8192, max_segments: 8 };
        let (gs, _) = PagedStore::open(dir, cfg).unwrap();
        gs.bulk_import_sorted((0..n).map(User::synthetic)).unwrap();
        let seed_ms = t.elapsed().as_secs_f64() * 1e3;
        wb0 = write_bytes();
        let tu = Instant::now();
        if engine.contains("group") {
            let mut done = 0;
            while done < ops {
                let batch: Vec<Vec<Op>> = (0..50.min(ops - done))
                    .map(|i| vec![Op::AddTraffic(format!("user{:06}", (done + i) % n), 100, 200)]).collect();
                let tb = Instant::now();
                gs.transact_batch(&batch).unwrap();
                let per = tb.elapsed().as_secs_f64() * 1e3 / batch.len() as f64;
                for _ in &batch { lat.push(per); }
                done += batch.len();
            }
        } else {
            for i in 0..ops {
                let t1 = Instant::now();
                gs.transact(&[Op::AddTraffic(format!("user{:06}", i % n), 100, 200)]).unwrap();
                lat.push(t1.elapsed().as_secs_f64() * 1e3);
            }
        }
        let upd_s = tu.elapsed().as_secs_f64();
        // Warm token lookup, then process-cold lookup after reopen.
        let mut lk = Vec::new();
        for i in 0..1000.min(n) {
            let u = User::synthetic(i * 997 % n);
            let t1 = Instant::now();
            std::hint::black_box(gs.get_by_token_hash(&u.token_sha256).unwrap());
            lk.push(t1.elapsed().as_secs_f64() * 1e6);
        }
        lk.sort_by(|x, y| x.partial_cmp(y).unwrap());
        let warm_us = percentile(&lk, 0.5);
        disk = dir_bytes(dir);
        drop(gs);
        let t2 = Instant::now();
        let (gs, _) = PagedStore::open(dir, cfg).unwrap();
        let startup_ms = t2.elapsed().as_secs_f64() * 1e3;
        assert_eq!(gs.len(), n as u64);
        let mut cold = Vec::new();
        for i in 0..200.min(n) {
            let u = User::synthetic(i * 499979 % n);
            let t1 = Instant::now();
            std::hint::black_box(gs.get_by_token_hash(&u.token_sha256).unwrap());
            cold.push(t1.elapsed().as_secs_f64() * 1e6);
        }
        cold.sort_by(|x, y| x.partial_cmp(y).unwrap());
        eprintln!("paged_extra engine={engine} users={n} warm_lookup_us={warm_us:.1} cold_lookup_us={:.1} stats={:?}",
            percentile(&cold, 0.5), gs.stats());
        report(engine, n, seed_ms, &mut lat, warm_us, ops as f64 / upd_s, disk, wb0, ops, startup_ms, cpu0);
        return;
    }
    if engine == "grandstore" || engine == "grandstore-group" {
        let (gs, _) = GrandStore::open(dir).unwrap();
        for chunk in users.chunks(1000) {
            gs.transact(&chunk.iter().cloned().map(Op::Put).collect::<Vec<_>>()).unwrap();
        }
        gs.checkpoint().unwrap();
        let seed_ms = t.elapsed().as_secs_f64() * 1e3;
        wb0 = write_bytes();
        let tu = Instant::now();
        if engine == "grandstore-group" {
            let mut done = 0;
            while done < ops {
                let batch: Vec<Vec<Op>> = (0..50.min(ops - done))
                    .map(|i| vec![Op::AddTraffic(format!("user{:06}", (done + i) % n), 100, 200)])
                    .collect();
                let tb = Instant::now();
                gs.transact_batch(&batch).unwrap();
                let per = tb.elapsed().as_secs_f64() * 1e3 / batch.len() as f64;
                for _ in &batch { lat.push(per); }
                done += batch.len();
            }
        } else {
            for i in 0..ops {
                let t1 = Instant::now();
                gs.transact(&[Op::AddTraffic(format!("user{:06}", i % n), 100, 200)]).unwrap();
                lat.push(t1.elapsed().as_secs_f64() * 1e3);
            }
        }
        let upd_s = tu.elapsed().as_secs_f64();
        // Token lookup latency (indexed).
        let mut lk = Vec::new();
        for i in 0..1000.min(n) {
            let u = User::synthetic(i * 997 % n);
            let t1 = Instant::now();
            std::hint::black_box(gs.get_by_token_hash(&u.token_sha256));
            lk.push(t1.elapsed().as_secs_f64() * 1e6);
        }
        lk.sort_by(|x, y| x.partial_cmp(y).unwrap());
        disk = dir_bytes(dir);
        drop(gs);
        let t2 = Instant::now();
        let (gs, _) = GrandStore::open(dir).unwrap();
        let startup_ms = t2.elapsed().as_secs_f64() * 1e3;
        assert_eq!(gs.len(), n);
        report(engine, n, seed_ms, &mut lat, percentile(&lk, 0.5), ops as f64 / upd_s, disk, wb0, ops, startup_ms, cpu0);
        return;
    }
    let mut store: Box<dyn Store> = match engine {
        "sqlite-tuned" => {
            // Optimized SQLite: WAL + synchronous=FULL (equal durability),
            // small cache, no mmap, temp in memory.
            let s = SqliteStore::open_tuned(dir).unwrap();
            Box::new(s)
        }
        _ => open_engine(engine, dir).unwrap(),
    };
    store.seed(&users).unwrap();
    let seed_ms = t.elapsed().as_secs_f64() * 1e3;
    wb0 = write_bytes();
    let tu = Instant::now();
    for i in 0..ops {
        let t1 = Instant::now();
        store.add_traffic(&format!("user{:06}", i % n), 100, 200).unwrap();
        lat.push(t1.elapsed().as_secs_f64() * 1e3);
    }
    let upd_s = tu.elapsed().as_secs_f64();
    let mut lk = Vec::new();
    for i in 0..1000.min(n) {
        let t1 = Instant::now();
        std::hint::black_box(store.get(&format!("user{:06}", i * 997 % n)));
        lk.push(t1.elapsed().as_secs_f64() * 1e6);
    }
    lk.sort_by(|x, y| x.partial_cmp(y).unwrap());
    disk = store.disk_bytes();
    drop(store);
    let t2 = Instant::now();
    let store2 = open_engine(if engine == "sqlite-tuned" { "sqlite-wal" } else { engine }, dir).unwrap();
    let startup_ms = t2.elapsed().as_secs_f64() * 1e3;
    drop(store2);
    report(engine, n, seed_ms, &mut lat, percentile(&lk, 0.5), ops as f64 / upd_s, disk, wb0, ops, startup_ms, cpu0);
}

#[allow(clippy::too_many_arguments)]
fn report(engine: &str, n: usize, seed_ms: f64, lat: &mut [f64], lookup_us: f64, thr: f64,
          disk: u64, wb0: u64, ops: usize, startup_ms: f64, cpu0: u64) {
    lat.sort_by(|x, y| x.partial_cmp(y).unwrap());
    let wb = write_bytes().saturating_sub(wb0);
    println!("{engine},{n},{seed_ms:.1},{:.3},{:.3},{:.3},{lookup_us:.1},{thr:.1},{},{},{},{},{disk},{:.0},{startup_ms:.1}",
        percentile(lat, 0.5), percentile(lat, 0.95), percentile(lat, 0.99),
        proc_kb("VmRSS:", "/proc/self/status"),
        proc_kb("Pss:", "/proc/self/smaps_rollup"),
        proc_kb("VmHWM:", "/proc/self/status"),
        cpu_ms() - cpu0,
        wb as f64 / ops.max(1) as f64);
}
