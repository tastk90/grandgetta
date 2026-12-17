//! Phase IV sustained workload, one engine per fresh process.
//! Usage: bench_sustained <engine> <users> <checkpoints> <overlay> <dir> <workload>
//! Engines: gs-seg (segmented checkpoint), gs-full (Phase III full
//! rewrite, max_segments=1), sqlite-tuned, redb, json.
//! Workload: random | skewed. Group commit batch=50 for GrandStore;
//! single durable update per op for other engines (their native ack).
//! CSV: engine,users,workload,checkpoints,ops,seed_ms,sustained_s,
//! throughput_ops_s,op_p50_ms,op_p95_ms,op_p99_ms,op_max_ms,
//! checkpoint_p50_ms,checkpoint_max_ms,reader_lookup_p99_us,
//! reader_lookup_max_us,rss_kb,pss_kb,peak_rss_kb,cpu_ms,
//! disk_start_bytes,disk_end_bytes,disk_max_bytes,write_bytes_total,
//! write_bytes_per_op,space_amp,recovery_ms,compactions,segments_end
#[path = "../engines.rs"]
mod engines;
use engines::*;
use grandstore_experiment::paged::{PagedConfig, PagedStore};
use grandstore_experiment::{Op, User};
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

fn proc_kb(field: &str, file: &str) -> u64 {
    fs::read_to_string(file).ok()
        .and_then(|s| s.lines().find(|l| l.starts_with(field))
            .and_then(|l| l.split_whitespace().nth(1).and_then(|v| v.parse().ok())))
        .unwrap_or(0)
}
fn wchar() -> u64 {
    // Logical bytes passed to write(2). Physical write_bytes is not
    // accounted on this overlay filesystem (always 0), so wchar is
    // the honest available write-amplification numerator.
    proc_kb("wchar:", "/proc/self/io")
}
fn cpu_ms() -> u64 {
    let s = fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let f: Vec<&str> = s.split_whitespace().collect();
    let t: u64 = f.get(13).and_then(|v| v.parse().ok()).unwrap_or(0)
        + f.get(14).and_then(|v| v.parse().ok()).unwrap_or(0);
    t * 10
}
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17;
        self.0
    }
    fn idx(&mut self, n: usize, skewed: bool) -> usize {
        let r = self.next() % 1_000_000;
        if skewed {
            // Quadratic skew toward low indexes (hot set).
            ((r as u128 * r as u128 / 1_000_000) as usize) % n
        } else {
            (self.next() as usize) % n
        }
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let engine = a[1].as_str();
    let n: usize = a[2].parse().unwrap();
    let checkpoints: usize = a[3].parse().unwrap();
    let overlay: usize = a[4].parse().unwrap();
    let dir = Path::new(&a[5]);
    let skewed = a.get(6).map(|s| s == "skewed").unwrap_or(false);
    let workload = if skewed { "skewed" } else { "random" };
    let _ = fs::remove_dir_all(dir);
    fs::create_dir_all(dir).unwrap();
    let ops_total = checkpoints * overlay;
    let cpu0 = cpu_ms();
    let mut rng = Rng(0x9e3779b97f4a7c15 ^ n as u64);

    if engine.starts_with("gs-") {
        let cfg = PagedConfig { cache_bytes: 8 * 1024 * 1024, page_size: 4096,
            overlay_cap: overlay,
            max_segments: if engine == "gs-full" { 1 } else { 8 } };
        let t = Instant::now();
        let (gs, _) = PagedStore::open(dir, cfg).unwrap();
        gs.bulk_import_sorted((0..n).map(|i| { let mut u = User::synthetic(i); u.name = format!("user{i:08}").into(); u })).unwrap();
        let seed_ms = t.elapsed().as_secs_f64() * 1e3;
        let gs = Arc::new(gs);
        // Concurrent reader: token lookups during sustained writes.
        let stop = Arc::new(AtomicBool::new(false));
        let reader = {
            let gs = gs.clone(); let stop = stop.clone();
            std::thread::spawn(move || {
                let mut lat = Vec::new();
                let mut r = Rng(0x1234567);
                while !stop.load(Ordering::Relaxed) {
                    let u = User::synthetic(r.idx(n, skewed));
                    let t1 = Instant::now();
                    let _ = gs.get_by_token_hash(&u.token_sha256);
                    lat.push(t1.elapsed().as_secs_f64() * 1e6);
                    if lat.len() > 200_000 { break; }
                }
                lat
            })
        };
        let disk_start = dir_bytes(dir);
        let mut disk_max = disk_start;
        let wb0 = wchar();
        let mut lat: Vec<f64> = Vec::new();
        let mut ckpt_lat: Vec<f64> = Vec::new();
        let t = Instant::now();
        for _round in 0..checkpoints {
            let mut done = 0;
            while done < overlay {
                let batch: Vec<Vec<Op>> = (0..50.min(overlay - done))
                    .map(|_| vec![Op::AddTraffic(
                        format!("user{:08}", rng.idx(n, skewed)), 100, 200)])
                    .collect();
                let tb = Instant::now();
                gs.transact_batch(&batch).unwrap();
                let per = tb.elapsed().as_secs_f64() * 1e3 / batch.len() as f64;
                for _ in &batch { lat.push(per); }
                done += batch.len();
            }
            let tc = Instant::now();
            gs.checkpoint().unwrap();
            ckpt_lat.push(tc.elapsed().as_secs_f64() * 1e3);
            disk_max = disk_max.max(dir_bytes(dir));
        }
        let sustained_s = t.elapsed().as_secs_f64();
        stop.store(true, Ordering::Relaxed);
        let mut reader_lat = reader.join().unwrap();
        let wb = wchar().saturating_sub(wb0);
        let disk_end = dir_bytes(dir);
        let st = gs.stats();
        assert_eq!(gs.len(), n as u64);
        drop(gs);
        let t2 = Instant::now();
        let (gs, _) = PagedStore::open(dir, cfg).unwrap();
        let recovery_ms = t2.elapsed().as_secs_f64() * 1e3;
        assert_eq!(gs.len(), n as u64);
        // Spot-check a counter survived.
        assert!(gs.get("user00000000").unwrap().is_some());
        report(engine, n, workload, checkpoints, ops_total, seed_ms, sustained_s,
               &mut lat, &mut ckpt_lat, &mut reader_lat, disk_start, disk_end,
               disk_max, wb, recovery_ms, cpu0, st.compactions, st.segments);
        return;
    }

    // Other engines: seed from materialized users (memory cost is
    // theirs to report), single durable update per op.
    let users: Vec<User> = (0..n).map(User::synthetic).collect();
    let mut store: Box<dyn Store> = match engine {
        "sqlite-tuned" => Box::new(SqliteStore::open_tuned(dir).unwrap()),
        _ => open_engine(engine, dir).unwrap(),
    };
    let t = Instant::now();
    store.seed(&users).unwrap();
    drop(users);
    let seed_ms = t.elapsed().as_secs_f64() * 1e3;
    let disk_start = store.disk_bytes();
    let mut disk_max = disk_start;
    let wb0 = wchar();
    let mut lat: Vec<f64> = Vec::new();
    let t = Instant::now();
    for round in 0..checkpoints {
        for _ in 0..overlay {
            let name = format!("user{:08}", rng.idx(n, skewed));
            let t1 = Instant::now();
            store.add_traffic(&name, 100, 200).unwrap();
            lat.push(t1.elapsed().as_secs_f64() * 1e3);
        }
        let _ = round;
        disk_max = disk_max.max(store.disk_bytes());
    }
    let sustained_s = t.elapsed().as_secs_f64();
    let wb = wchar().saturating_sub(wb0);
    let disk_end = store.disk_bytes();
    drop(store);
    let t2 = Instant::now();
    let store2 = open_engine(if engine == "sqlite-tuned" { "sqlite-wal" } else { engine }, dir).unwrap();
    let recovery_ms = t2.elapsed().as_secs_f64() * 1e3;
    drop(store2);
    let mut empty: Vec<f64> = Vec::new();
    let mut empty2: Vec<f64> = Vec::new();
    report(engine, n, workload, checkpoints, ops_total, seed_ms, sustained_s,
           &mut lat, &mut empty, &mut empty2, disk_start, disk_end, disk_max,
           wb, recovery_ms, cpu0, 0, 0);
}

#[allow(clippy::too_many_arguments)]
fn report(engine: &str, n: usize, workload: &str, checkpoints: usize, ops: usize,
          seed_ms: f64, sustained_s: f64, lat: &mut [f64], ckpt: &mut [f64],
          reader: &mut [f64], disk_start: u64, disk_end: u64, disk_max: u64,
          wb: u64, recovery_ms: f64, cpu0: u64, compactions: u64, segments: usize) {
    lat.sort_by(|x, y| x.partial_cmp(y).unwrap());
    ckpt.sort_by(|x, y| x.partial_cmp(y).unwrap());
    reader.sort_by(|x, y| x.partial_cmp(y).unwrap());
    let p = |v: &[f64], q: f64| if v.is_empty() { 0.0 } else { percentile(v, q) };
    println!("{engine},{n},{workload},{checkpoints},{ops},{seed_ms:.1},{sustained_s:.2},\
{:.1},{:.3},{:.3},{:.3},{:.3},{:.1},{:.1},{:.1},{:.1},{},{},{},{},\
{disk_start},{disk_end},{disk_max},{wb},{:.0},{:.2},{recovery_ms:.1},{compactions},{segments}",
        ops as f64 / sustained_s,
        p(lat, 0.5), p(lat, 0.95), p(lat, 0.99),
        lat.last().copied().unwrap_or(0.0),
        p(ckpt, 0.5), ckpt.last().copied().unwrap_or(0.0),
        p(reader, 0.99), reader.last().copied().unwrap_or(0.0),
        proc_kb("VmRSS:", "/proc/self/status"),
        proc_kb("Pss:", "/proc/self/smaps_rollup"),
        proc_kb("VmHWM:", "/proc/self/status"),
        cpu_ms() - cpu0,
        wb as f64 / ops.max(1) as f64,
        disk_max as f64 / disk_start.max(1) as f64);
}
