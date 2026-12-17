fn main() {
    let dir = std::env::args().nth(1).unwrap();
    let ks = fjall::Config::new(format!("{dir}/fjall")).open().unwrap();
    let p = ks.open_partition("t", fjall::PartitionCreateOptions::default()).unwrap();
    p.insert("k", "v").unwrap();
    println!("ok");
}
