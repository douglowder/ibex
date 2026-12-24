mod scope;
use scope::*;
fn main() {
    let mut mem = vec![0u64; 4096];
    let mut r = Realm::new(&mut mem);
    let v = r.scope(|s, r| {
        let a: &Row = s.root(r.row(1.5, 2.0));
        let b: &Row = s.root(r.row(10.0, 20.0));
        r.call_js(|r| {
            r.row(9.0, 9.0);
        });
        a.x.set(a.x.get() + b.y.get());
        r.call_js(|_| ());
        a.x.get()
    });
    println!("borrowed two rows across two JS calls: {v} (want 21.5)");
}
