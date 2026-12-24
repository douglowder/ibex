#[path = "../ibex4.rs"]
mod ibex4;
use ibex4::*;
fn main() {}
fn f(r: &mut Realm) {
    let x = r.get(r.typed::<Row>(64)).x.get();
    let o = r.alloc_row(x, 2.0, 3);
    println!("{}", r.get(r.typed::<Row>(o)).x.get());
}
