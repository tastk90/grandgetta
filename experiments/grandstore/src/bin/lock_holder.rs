// Holds a GrandStore open (and its inter-process lock) for N seconds.
use grandstore_experiment::GrandStore;
use std::path::Path;
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = &args[1];
    let secs: u64 = args[2].parse().unwrap();
    let (_store, _) = GrandStore::open(Path::new(dir)).expect("open");
    println!("LOCKED");
    use std::io::Write;
    std::io::stdout().flush().unwrap();
    std::thread::sleep(std::time::Duration::from_secs(secs));
}
