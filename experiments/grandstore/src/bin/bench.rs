#[path = "../engines.rs"]
mod engines;

use engines::*;
use grandstore_experiment::User;
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    // bench <engine> <users> <repeats> <out_csv>
    let engine = args[1].clone();
    let n: usize = args[2].parse().unwrap();
    let repeats: usize = args[3].parse().unwrap();
    let out = args[4].clone();
    let users: Vec<User> = (0..n).map(User::synthetic).collect();
    let samples = if n >= 10_000 { 50 } else { 200 };
    let mut rows: Vec<(String, f64)> = Vec::new();
    let mut collect = |name: &str, vals: &mut Vec<f64>, rows: &mut Vec<(String, f64)>| {
        vals.sort_by(|a, b| a.partial_cmp(b).unwrap());
        rows.push((format!("{name}_median"), percentile(vals, 0.5)));
        rows.push((format!("{name}_min"), vals[0]));
        rows.push((format!("{name}_max"), *vals.last().unwrap()));
    };
    let (mut seed_ms, mut upd_p50, mut upd_p95, mut upd_p99, mut look_p50, mut look_p95, mut look_p99) =
        (vec![], vec![], vec![], vec![], vec![], vec![], vec![]);
    let (mut conc, mut disk, mut startup, mut backup, mut wamp, mut rss) =
        (vec![], vec![], vec![], vec![], vec![], vec![]);
    for rep in 0..repeats {
        let base = std::env::var("GS_BENCH_DIR").unwrap_or_else(|_| "/tmp".into());
        let dir = PathBuf::from(format!("{base}/gs-bench-{}-{n}-{rep}", engine.replace('-', "_")));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let mut store = open_engine(&engine, &dir).unwrap();
        let t = Instant::now();
        store.seed(&users).unwrap();
        seed_ms.push(t.elapsed().as_secs_f64() * 1e3);
        // lookup latency
        let mut lat = Vec::new();
        for i in 0..samples {
            let name = &users[(i * 37) % n.max(1)].name;
            let t = Instant::now();
            let u = store.get(name);
            lat.push(t.elapsed().as_secs_f64() * 1e6);
            assert!(u.is_some());
        }
        lat.sort_by(|a, b| a.partial_cmp(b).unwrap());
        look_p50.push(percentile(&lat, 0.5));
        look_p95.push(percentile(&lat, 0.95));
        look_p99.push(percentile(&lat, 0.99));
        // update latency + write amplification
        let wb0 = write_bytes();
        let mut lat = Vec::new();
        for i in 0..samples {
            let name = users[(i * 53) % n.max(1)].name.clone();
            let t = Instant::now();
            store.add_traffic(&name, 100, 200).unwrap();
            lat.push(t.elapsed().as_secs_f64() * 1e6);
        }
        let wb1 = write_bytes();
        wamp.push((wb1 - wb0) as f64 / samples as f64);
        lat.sort_by(|a, b| a.partial_cmp(b).unwrap());
        upd_p50.push(percentile(&lat, 0.5));
        upd_p95.push(percentile(&lat, 0.95));
        upd_p99.push(percentile(&lat, 0.99));
        disk.push(store.disk_bytes() as f64);
        // backup
        let dest = dir.join("backup.out");
        let t = Instant::now();
        store.backup(&dest).unwrap();
        backup.push(t.elapsed().as_secs_f64() * 1e3);
        drop(store);
        // startup / recovery reopen
        let t = Instant::now();
        let mut store = open_engine(&engine, &dir).unwrap();
        let first = store.get(&users[0].name);
        startup.push(t.elapsed().as_secs_f64() * 1e3);
        assert!(first.is_some());
        drop(store);
        // concurrent: 10 threads, separate handles where engine allows,
        // shared mutex otherwise (json model). 20 updates each.
        let t = Instant::now();
        if engine == "json" || engine == "grandstore" {
            // Single-writer model (JSON mutex/flock; GrandStore one handle):
            // 10 client threads serialized through the writer.
            let shared = std::sync::Arc::new(std::sync::Mutex::new(open_engine(&engine, &dir).unwrap()));
            let mut hs = Vec::new();
            for c in 0..10 {
                let sh = shared.clone();
                let names: Vec<String> = (0..20).map(|i| users[(c * 20 + i) % n.max(1)].name.to_string()).collect();
                hs.push(std::thread::spawn(move || {
                    for name in &names {
                        sh.lock().unwrap().add_traffic(name, 1, 1).unwrap();
                    }
                }));
            }
            for h in hs { h.join().unwrap(); }
            conc.push(200.0 / t.elapsed().as_secs_f64());
            rss.push(rss_kb() as f64);
            let _ = fs::remove_dir_all(&dir);
            continue;
        }
        let mut handles = Vec::new();
        for c in 0..10 {
            let engine2 = engine.clone();
            let dir2 = dir.clone();
            let names: Vec<String> = (0..20).map(|i| users[(c * 20 + i) % n.max(1)].name.to_string()).collect();
            handles.push(std::thread::spawn(move || {
                // sqlite/redb/fjall/grandstore support multi-handle; json
                // reopening would race, so json threads still open separate
                // handles but this measures its unsafe model -> instead
                // serialize json via file lock absence note. For fairness
                // json concurrent is measured with a process-wide mutex in
                // the parent report as single-writer model.
                let mut s = open_engine(&engine2, &dir2).unwrap();
                for name in &names {
                    let _ = s.add_traffic(name, 1, 1);
                }
            }));
        }
        for h in handles {
            let _ = h.join();
        }
        let secs = t.elapsed().as_secs_f64();
        conc.push(200.0 / secs);
        rss.push(rss_kb() as f64);
        let _ = fs::remove_dir_all(&dir);
    }
    collect("seed_ms", &mut seed_ms, &mut rows);
    collect("update_p50_us", &mut upd_p50, &mut rows);
    collect("update_p95_us", &mut upd_p95, &mut rows);
    collect("update_p99_us", &mut upd_p99, &mut rows);
    collect("lookup_p50_us", &mut look_p50, &mut rows);
    collect("lookup_p95_us", &mut look_p95, &mut rows);
    collect("lookup_p99_us", &mut look_p99, &mut rows);
    collect("concurrent10_updates_per_s", &mut conc, &mut rows);
    collect("disk_bytes", &mut disk, &mut rows);
    collect("startup_ms", &mut startup, &mut rows);
    collect("backup_ms", &mut backup, &mut rows);
    collect("write_bytes_per_update", &mut wamp, &mut rows);
    collect("rss_peak_kb", &mut rss, &mut rows);
    let mut csv = String::new();
    for (metric, value) in &rows {
        csv.push_str(&format!("{engine},{n},{metric},{value:.3}\n"));
        println!("{engine} users={n} {metric}={value:.3}");
    }
    use std::io::Write;
    let mut f = fs::OpenOptions::new().create(true).append(true).open(&out).unwrap();
    f.write_all(csv.as_bytes()).unwrap();
}
