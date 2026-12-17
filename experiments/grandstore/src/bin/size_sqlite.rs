fn main() {
    let dir = std::env::args().nth(1).unwrap();
    let c = rusqlite::Connection::open(format!("{dir}/x.db")).unwrap();
    c.execute_batch("CREATE TABLE t(a TEXT)").unwrap();
    println!("ok");
}
