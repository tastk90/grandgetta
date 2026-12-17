fn main() {
    let dir = std::env::args().nth(1).unwrap();
    let db = redb::Database::create(format!("{dir}/x.redb")).unwrap();
    let t: redb::TableDefinition<&str, &[u8]> = redb::TableDefinition::new("t");
    let txn = db.begin_write().unwrap();
    txn.open_table(t).unwrap();
    txn.commit().unwrap();
    println!("ok");
}
