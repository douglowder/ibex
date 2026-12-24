//! Objects that meet in phis. When each of them is filled in where it's made and only read after that, whatever is
//! read is a phi of what was written. Once nothing reads the objects, they go like any other.

use super::value::NONE;
use crate::ir::*;
use rustc_hash::FxHashMap;
use smallvec::smallvec;

/// An object, or a phi that chooses one, and how far into it an address points.
type Spot = (V, i64);

struct Web {
    inside: FxHashMap<V, Spot>,
    /// What was written, and how, at each place in each object.
    held: FxHashMap<Spot, (Mt, V)>,
    /// The phis made so far, for each phi of objects and place in them.
    made: FxHashMap<Spot, V>,
}

/// Replaces what it can. Returns whether that was anything.
pub fn run(f: &mut Func, allocs: &[V], users: &[Vec<V>], block: &[B]) -> bool {
    let mut w = Web { inside: allocs.iter().map(|&p| (p, (p, 0))).collect(), held: Default::default(), made: Default::default() };
    let mut order = allocs.to_vec();
    let mut i = 0;
    while let Some(&q) = order.get(i) {
        i += 1;
        let (root, at) = w.inside[&q];
        for &u in users[q as usize].iter().filter(|&&u| u != NONE) {
            let to = match *f.op(u) {
                Op::PtrOf | Op::RefOf => (root, at),
                Op::AK(Alu::Add, k) => (root, at + k),
                Op::Phi => (u, at),
                _ => continue,
            };
            if let std::collections::hash_map::Entry::Vacant(e) = w.inside.entry(u) {
                e.insert(to);
                order.push(u);
            }
        }
    }
    if order.iter().all(|&q| f.op(q) != &Op::Phi) {
        return false;
    }
    // Objects and phis that go together: what holds for one must hold for all.
    let mut group: FxHashMap<V, V> = w.inside.values().map(|s| (s.0, s.0)).collect();
    for &q in order.iter().filter(|&&q| f.op(q) == &Op::Phi) {
        for x in f.args(q) {
            if let Some(s) = w.inside.get(x) {
                let (a, b) = (top(&group, s.0), top(&group, q));
                group.insert(a, b);
            }
        }
    }
    let mut bad: Vec<V> = vec![];
    let mut reads: Vec<(Spot, Mt, V)> = vec![];
    let mut writes: Vec<(Spot, Mt, V, V)> = vec![];
    let mut barriers: Vec<(V, V)> = vec![];
    for &q in &order {
        let (root, at) = w.inside[&q];
        let object = f.op(root) != &Op::Phi;
        if f.op(q) == &Op::Phi && f.args(q).iter().any(|x| w.inside.get(x).is_none_or(|s| s.1 != at)) {
            bad.push(root);
        }
        for &u in &users[q as usize] {
            if u == NONE {
                bad.push(root);
                continue;
            }
            let a = f.args(u);
            match *f.op(u) {
                Op::PtrOf | Op::RefOf | Op::AK(Alu::Add, _) | Op::Phi => {}
                Op::Barrier(_) => barriers.push((root, u)),
                Op::Ld(m, off, _) => reads.push(((root, at + off as i64), m, u)),
                Op::St(m, off, _) if a[0] == q && object && block[u as usize] == block[root as usize] => writes.push(((root, at + off as i64), m, a[1], u)),
                // Its own address, stored in itself.
                Op::St(..) if a[0] != q && object && w.inside.get(&a[0]).is_some_and(|s| s.0 == root) => {}
                _ => bad.push(root),
            }
        }
    }
    let clear = |(a, m): (i64, Mt), (b, n): (i64, Mt)| a + m.size() as i64 <= b || b + n.size() as i64 <= a;
    for (s, m, x, u) in &writes {
        w.held.insert(*s, (*m, *x));
        // Written once, and before anything there reads it.
        let place = |v: V| f.b(block[*u as usize]).insts.iter().position(|&i| i == v);
        if writes.iter().any(|o| o.3 != *u && o.0.0 == s.0 && !clear((s.1, *m), (o.0.1, o.1))) || reads.iter().any(|r| r.0.0 == s.0 && place(r.2).is_some_and(|i| i < place(*u).unwrap())) {
            bad.push(s.0);
        }
    }
    for ((root, at), m, v) in &reads {
        let home = top(&group, *root);
        for &p in allocs.iter().filter(|&&p| top(&group, p) == home) {
            let fits = matches!(w.held.get(&(p, *at)), Some((n, x)) if m.size() == n.size() && f.rep(*x) == f.rep(*v) && matches!(n, Mt::W | Mt::D | Mt::F64));
            if !fits {
                bad.push(p);
            }
        }
    }
    let bad: Vec<V> = bad.into_iter().map(|x| top(&group, x)).collect();
    let good = |x: V| !bad.contains(&top(&group, x));
    let mut map: FxHashMap<V, V> = Default::default();
    // Groups without phis are simpler, and are left to others.
    let joined: Vec<V> = order.iter().filter(|&&q| f.op(q) == &Op::Phi).map(|&q| top(&group, q)).collect();
    for ((root, at), _, v) in reads.into_iter().filter(|r| good(r.0.0) && joined.contains(&top(&group, r.0.0))) {
        let x = w.value(f, root, at, v);
        map.insert(v, x);
    }
    if map.is_empty() {
        return false;
    }
    barriers.retain(|b| good(b.0));
    f.blocks.iter_mut().for_each(|b| b.insts.retain(|v| !map.contains_key(v) && !barriers.iter().any(|x| x.1 == *v)));
    f.replace(&map);
    true
}

fn top(group: &FxHashMap<V, V>, mut x: V) -> V {
    while group[&x] != x {
        x = group[&x];
    }
    x
}

impl Web {
    /// What `read` gives when it looks at this place.
    fn value(&mut self, f: &mut Func, root: V, at: i64, read: V) -> V {
        if f.op(root) != &Op::Phi {
            return self.held[&(root, at)].1;
        }
        if let Some(&x) = self.made.get(&(root, at)) {
            return x;
        }
        let x = f.inst(Op::Phi, smallvec![], f.rep(read), f.insts[read as usize].pos);
        // What else is known about what was read may only hold where that happened.
        if let (Op::Ld(_, _, Alias::ArrLen(_)), Some(&r)) = (f.op(read), f.range.get(&read)) {
            f.range.insert(x, r);
        }
        self.made.insert((root, at), x);
        let roots: Vec<V> = f.args(root).iter().map(|a| self.inside[a].0).collect();
        let a: Args = roots.into_iter().map(|r| self.value(f, r, at, read)).collect();
        f.insts[x as usize].a = a;
        let b = (0..f.blocks.len()).find(|&b| f.blocks[b].insts.contains(&root)).unwrap();
        f.blocks[b].insts.insert(0, x);
        x
    }
}
