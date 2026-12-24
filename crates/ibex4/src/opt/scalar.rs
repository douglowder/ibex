//! Replaces objects that nothing else can see with the values they hold.

use super::meet;
use super::value::NONE;
use crate::ir::*;
use rustc_hash::FxHashMap;
use smallvec::smallvec;

pub fn run(f: &mut Func) -> bool {
    let mut any = false;
    loop {
        let mut users: Vec<Vec<V>> = vec![vec![]; f.insts.len()];
        let mut block = vec![NO_BLOCK; f.insts.len()];
        let mut allocs = vec![];
        for b in f.rpo() {
            for &v in &f.b(b).insts {
                block[v as usize] = b;
                f.args(v).iter().for_each(|&x| users[x as usize].push(v));
                if matches!(f.op(v), Op::Alloc(_)) {
                    allocs.push(v);
                }
            }
            // The end of a block lets a value out.
            f.b(b).term.uses().iter().for_each(|&x| users[x as usize].push(NONE));
        }
        match allocs.iter().find_map(|&p| Some((p, private(f, p, &users, &block)?))) {
            Some((p, uses)) => dissolve(f, p, uses, &block),
            None if meet::run(f, &allocs, &users, &block) => {}
            None => return any,
        }
        any = true;
        sweep(f);
        f.trivial_phis();
    }
}

/// A read or a write of the object, at an offset.
struct Use {
    v: V,
    at: i64,
    write: Option<V>,
    m: Mt,
}
/// Every use of an object, if they are all reads and writes at known places.
fn private(f: &Func, p: V, users: &[Vec<V>], block: &[B]) -> Option<Vec<Use>> {
    let mut out = vec![];
    // Values that point into the object, and how far in.
    let mut work = vec![(p, 0i64)];
    let mut inside = vec![(p, 0i64)];
    while let Some((q, at)) = work.pop() {
        for &u in &users[q as usize] {
            if u == NONE {
                return None;
            }
            let a = f.args(u);
            match *f.op(u) {
                Op::PtrOf | Op::RefOf => {
                    inside.push((u, at));
                    work.push((u, at));
                }
                Op::AK(Alu::Add, k) => {
                    inside.push((u, at + k));
                    work.push((u, at + k));
                }
                Op::Ld(m, off, _) => out.push(Use { v: u, at: at + off as i64, write: None, m }),
                Op::St(m, off, _) if a[0] == q => out.push(Use { v: u, at: at + off as i64, write: Some(a[1]), m }),
                // Its own address, stored in itself.
                Op::St(..) if inside.iter().any(|x| x.0 == a[0]) => {}
                Op::Barrier(_) => out.push(Use { v: u, at: i64::MIN, write: None, m: Mt::W }),
                _ => return None,
            }
        }
    }
    let home = block[p as usize];
    // A handler can't tell which writes happened, so nothing may be read after it until there is a new object.
    let mut unsure: Vec<B> = out.iter().filter(|u| u.write.is_some() && block[u.v as usize] != home).filter_map(|u| f.b(block[u.v as usize]).handler).collect();
    let mut seen = vec![home];
    while let Some(b) = unsure.pop() {
        if !seen.contains(&b) {
            if out.iter().any(|u| u.write.is_none() && u.at != i64::MIN && block[u.v as usize] == b) {
                return None;
            }
            seen.push(b);
            unsure.extend(f.b(b).term.succs());
            unsure.extend(f.b(b).handler);
        }
    }
    for u in &out {
        let Some(x) = u.write else { continue };
        // Reading back its own address would make more uses to follow.
        if inside.iter().any(|i| i.0 == x) && out.iter().any(|r| r.write.is_none() && r.at == u.at) {
            return None;
        }
        for r in out.iter().filter(|r| r.write.is_none() && r.at != i64::MIN) {
            let same = r.at == u.at && r.m.size() == u.m.size();
            let clear = r.at + r.m.size() as i64 <= u.at || u.at + u.m.size() as i64 <= r.at;
            if !(clear || same && f.rep(r.v) == f.rep(x) && matches!(u.m, Mt::W | Mt::D | Mt::F64)) {
                return None;
            }
        }
    }
    Some(out)
}

fn dissolve(f: &mut Func, p: V, uses: Vec<Use>, block: &[B]) {
    let mut map: FxHashMap<V, V> = Default::default();
    let mut slots: Vec<(i64, Rep)> = uses.iter().filter(|u| u.write.is_none() && u.at != i64::MIN).map(|u| (u.at, f.rep(u.v))).collect();
    slots.sort_by_key(|s| s.0);
    slots.dedup();
    let by: FxHashMap<V, &Use> = uses.iter().map(|u| (u.v, u)).collect();
    let home = block[p as usize];
    for (at, rep) in slots {
        // What a place holds before anything is written there is never used.
        let none = f.inst(if rep.float() { Op::Num(F(0)) } else { Op::I(0) }, smallvec![], rep, 0);
        let first = f.b(0).insts.iter().position(|&v| !matches!(f.op(v), Op::Param(_))).unwrap_or(f.b(0).insts.len());
        f.bm(0).insts.insert(first, none);
        let mut r = Repair::new(rep);
        r.ends.insert(home, none);
        let mut blocks: Vec<B> = uses.iter().filter(|u| u.at == at).map(|u| block[u.v as usize]).collect();
        blocks.sort();
        blocks.dedup();
        let touches = |f: &Func, b: B| -> Vec<(V, Option<V>)> { f.b(b).insts.iter().filter_map(|v| by.get(v).filter(|u| u.at == at).map(|u| (*v, u.write))).collect() };
        for &b in &blocks {
            if let Some(x) = touches(f, b).iter().rev().find_map(|t| t.1) {
                r.ends.insert(b, x);
            }
        }
        for &b in &blocks {
            let mut cur = (b == home).then_some(none);
            for (v, w) in touches(f, b) {
                match w {
                    Some(x) => cur = Some(x),
                    None => {
                        let x = match cur {
                            Some(x) => x,
                            None => r.at_start(f, b),
                        };
                        cur = Some(x);
                        map.insert(v, x);
                        // A phi made for this knows what the read knew, unless it's further up.
                        if let (&Op::Phi, None, Some(&k)) = (f.op(x), f.range.get(&x), f.range.get(&v)) {
                            if f.b(b).insts.contains(&x) {
                                f.range.insert(x, k);
                            }
                        }
                    }
                }
            }
        }
    }
    let gone: Vec<V> = uses.iter().filter(|u| !map.contains_key(&u.v)).map(|u| u.v).collect();
    for b in &mut f.blocks {
        b.insts.retain(|v| !gone.contains(v));
    }
    f.replace(&map);
    // The addresses go too, now that nothing uses them.
    let mut dead = vec![p];
    loop {
        let n = dead.len();
        for b in &f.blocks {
            for &v in &b.insts {
                if matches!(f.op(v), Op::PtrOf | Op::RefOf | Op::AK(Alu::Add, _)) && dead.contains(&f.args(v)[0]) && !dead.contains(&v) {
                    dead.push(v);
                }
            }
        }
        if dead.len() == n {
            break;
        }
    }
    for b in &mut f.blocks {
        b.insts.retain(|v| !dead.contains(v));
    }
}
