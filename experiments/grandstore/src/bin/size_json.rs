use grandstore_experiment::User;
fn main() {
    let u = User::synthetic(1);
    println!("{}", u.to_json().len());
}
