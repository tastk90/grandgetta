use grandstore_experiment::{GrandStore, Op, User};
fn main() {
    let dir = std::env::args().nth(1).unwrap();
    let (gs, _) = GrandStore::open(std::path::Path::new(&dir)).unwrap();
    gs.transact(&[Op::Put(User::synthetic(1))]).unwrap();
    println!("{}", gs.len());
}
