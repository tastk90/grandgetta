use grandstore_experiment::{GrandStore, Op, User};
use std::io::Write;
fn main() {
    // Writes transactions forever, printing committed seq after each fsync.
    // Harness kill -9s this and verifies no committed seq is lost.
    let dir = std::env::args().nth(1).unwrap();
    let (gs, info) = GrandStore::open(std::path::Path::new(&dir)).unwrap();
    if std::env::args().nth(2).as_deref() == Some("verify") {
        let used = gs.get("user000001").map(|u| u.used_bytes).unwrap_or(0);
        println!("verify used={used} replayed={} discarded={}", info.frames_replayed, info.tail_bytes_discarded);
        return;
    }
    gs.transact(&[Op::Put(User::synthetic(1))]).unwrap();
    let mut i = 0u64;
    loop {
        let seq = gs.transact(&[Op::AddTraffic("user000001".into(), 1, 0)]).unwrap();
        i += 1;
        println!("committed {seq} {i}");
        std::io::stdout().flush().unwrap();
    }
}
