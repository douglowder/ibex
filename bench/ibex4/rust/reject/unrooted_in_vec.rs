#[path = "../scope.rs"]
mod scope;
use scope::*;
fn main() {}
fn f(r: &mut Realm) {
    let mut v = Vec::new();
    v.push(r.row(1.0, 2.0));
    r.call_js(|_| ());
    let _ = v.len();
}
