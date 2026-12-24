#[path = "../scope.rs"]
mod scope;
use scope::*;
fn main() {}
fn f(r: &mut Realm) {
    let k: &Row = r.scope(|s, r| s.root(r.row(1.0, 2.0)));
    println!("{}", k.x.get());
}
