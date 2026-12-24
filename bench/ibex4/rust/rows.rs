mod ibex4;
use ibex4::*;
use std::hint::black_box;
use std::time::Instant;
fn med(mut f: impl FnMut() -> f64, n: usize) -> (f64, f64) {
    let mut t = vec![];
    let mut c = 0.0;
    for _ in 0..41 {
        let a = Instant::now();
        c = f();
        t.push(a.elapsed().as_nanos() as f64 / n as f64)
    }
    t.sort_by(f64::total_cmp);
    (t[20], c)
}
fn main() {
    let n = 10_000usize;
    let mut mem = vec![0u64; 1 << 20];
    let base = mem.as_mut_ptr().cast::<u8>();
    let mut r = Realm {
        base,
        alloc: 1024,
        limit: 8 << 20,
        epochs: [1; 64],
        moves: 0,
    };
    let cap = HostCap {
        slot: black_box(3),
        epoch: 1,
    };
    let (t, _) = med(
        || {
            r.alloc = 1024 + 16 + 4 * n as u32 + 8;
            let a = 1024u32;
            let ids: Vec<u32> = (0..n)
                .map(|i| r.alloc_row(i as f64 * 0.5, i as f64, i as i32))
                .collect();
            unsafe {
                base.add(a as usize)
                    .cast::<Header>()
                    .write(Header { shape: 1, meta: 0 });
                base.add(a as usize + 8).cast::<u32>().write(n as u32);
                std::ptr::copy_nonoverlapping(ids.as_ptr(), base.add(a as usize + 16).cast(), n)
            }
            ids[n - 1] as f64
        },
        n,
    );
    println!(
        "Rust builds {n} JS rows        {:7.2} ns/row  {:7.1} us",
        t,
        t * n as f64 / 1e3
    );
    let a = || 1024u32;
    let (t, c1) = med(|| sum_called(black_box(&r), &cap, r.typed(a())).unwrap(), n);
    println!(
        "call a Rust host fn per row     {:7.2} ns/call {:7.1} us",
        t,
        t * n as f64 / 1e3
    );
    let (t, c2) = med(|| sum_inlined(black_box(&r), &cap, r.typed(a())).unwrap(), n);
    println!(
        "same, inlined, cap still tested {:7.2} ns/call {:7.1} us",
        t,
        t * n as f64 / 1e3
    );
    assert_eq!(c1, c2);
    r.epochs[3] = 2;
    println!(
        "after revocation: {:?} {:?}",
        sum_called(&r, &cap, r.typed(a())),
        sum_inlined(&r, &cap, r.typed(a()))
    );
}
