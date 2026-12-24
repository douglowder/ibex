#[path = "../scope.rs"]
mod scope;
use scope::*;
fn main() {}
fn f(r: &mut Realm) {
    r.scope(|_s, r| {
        let g = r.row(1.0, 2.0);
        r.call_js(|_| ());
        let _ = g;
    })
}
