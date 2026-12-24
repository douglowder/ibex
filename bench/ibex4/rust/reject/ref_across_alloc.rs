#[path = "../ibex4.rs"]
mod ibex4;
use ibex4::*;
fn main() {}
fn f(r: &mut Realm) {
    let g = r.typed::<Row>(64);
    let row = r.get(g);
    r.alloc_row(1.0, 2.0, 3);
    println!("{}", row.x.get());
}
