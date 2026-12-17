use grandstore_experiment::paged::{PagedConfig, PagedStore};
use grandstore_experiment::{Op, User};
fn main() {
    let dir = std::env::args().nth(1).unwrap();
    let (gs, _) = PagedStore::open(std::path::Path::new(&dir), PagedConfig::default()).unwrap();
    gs.transact(&[Op::Put(User::synthetic(1))]).unwrap();
    println!("{}", gs.len());
}
