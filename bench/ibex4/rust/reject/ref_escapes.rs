#[path = "../ibex4.rs"]
mod ibex4;
use ibex4::*;
fn main() {}
static mut K: Option<&'static Row> = None;
fn f(r: &Realm) {
    let row = r.get(r.typed::<Row>(64));
    unsafe { K = Some(row) }
}
