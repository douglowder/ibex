#[path = "../ibex4.rs"]
mod ibex4;
use ibex4::*;
fn main() {}
fn f(r: &Realm) {
    let row = r.get(r.typed::<Row>(64));
    std::thread::scope(|s| {
        s.spawn(move || row.x.get());
    });
}
