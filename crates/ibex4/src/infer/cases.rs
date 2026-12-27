//! Some values are looked at one at a time. If a loop copies properties, `to[name] = from[name]` gives each name what was
//! under the same name, and `new x.constructor()` makes something like `x`. If all names or all objects were looked at
//! together, everything would seem to be written under each name and into every object. So the part of a function that
//! depends on such a value is looked at once for each thing that it can be: those are its cases. A constructor has one for
//! each class whose objects it helps to make.
//!
//! Compiled code is the same for all of them, and relies on what they give together. That's what `FnFacts` holds.
//!
//! @ref LLP 0038#7-the-compiler

use super::*;

/// Every case, or none in particular.
pub(super) const ALL: u32 = u32::MAX;
/// With more cases than this in one function, or more instructions in all of them, it's looked at as a whole.
const MOST: usize = 1024;
const WORK: usize = 60_000;
/// If a value can be more things than this, telling them apart has no use any more: they're looked at together.
const EACH: usize = 64;

/// What a value is in a case.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum One {
    Name(Atom),
    /// This object, or one that was made in a case for it.
    Object(Obj),
}

/// A value that part of a function is divided by.
pub(super) struct Key {
    value: V,
    /// The block right behind it, where that part starts.
    entry: B,
    /// The value's objects are told apart, not the names that it can be.
    objects: bool,
    /// Where that part ends if it's about objects: with the last of these instructions, or the last use of these values.
    last: Vec<V>,
    parts: Vec<V>,
    /// The object that a loop over names takes them from, and whether that's also those that the object inherits.
    pub over: Option<(V, bool)>,
}
impl Key {
    /// For as long as the value is known.
    fn whole(value: V, objects: bool) -> Key {
        Key { value, entry: NO_BLOCK, objects, last: vec![], parts: vec![], over: None }
    }
}

/// The part of a function that only runs once such a value has been made.
pub(super) struct Region {
    key: V,
    entry: B,
    objects: bool,
    /// The region that this one is part of.
    outer: u32,
    /// Where a case keeps what it knows about each value, with the key first. `ALL` for those made elsewhere.
    at: Vec<u32>,
    size: usize,
    /// How many instructions of each block give a value.
    counts: Vec<u32>,
    cases: Vec<u32>,
    over: Option<(V, bool)>,
    /// A name has no case, although an object is known to have a property that's called so.
    full: bool,
}

/// What's known about a region while its key is one thing, or, if it doesn't say which, anything else that it can be.
pub(super) struct Case {
    region: u32,
    /// The case that this one is part of.
    outer: u32,
    pub one: Option<One>,
    vals: Vec<Ty>,
    grown: Vec<u8>,
    live: Vec<bool>,
    edges: FxHashSet<(B, B)>,
    pending: Vec<u32>,
    /// What's left takes its place, since there were too many.
    over: bool,
}
/// Is this a constructor?
fn makes(k: FnKind) -> bool {
    matches!(k, FnKind::Ctor | FnKind::DerivedCtor)
}

/// The values that are another one under a different name. A phi counts as well if `merged`.
fn aliases(g: &Func, key: V, merged: bool) -> FxHashSet<V> {
    let mut all: FxHashSet<V> = [key].into_iter().collect();
    loop {
        let old = all.len();
        for v in g.blocks.iter().flat_map(|b| &b.insts).copied() {
            if matches!(g.op(v), Op::Refine(_) | Op::Copy | Op::CheckInit(_)) && all.contains(&g.args(v)[0]) || merged && g.op(v) == &Op::Phi && g.args(v).iter().any(|x| all.contains(x)) {
                all.insert(v);
            }
        }
        if all.len() == old {
            return all;
        }
    }
}
pub fn original(g: &Func, mut v: V) -> V {
    while matches!(g.op(v), Op::Refine(_) | Op::Copy | Op::CheckInit(_)) {
        v = g.args(v)[0];
    }
    v
}
/// What a loop over names takes them from, if it lists the properties of one object, and whether it lists inherited ones.
fn listed(g: &Func, key: V) -> Option<(V, bool)> {
    let it = *g.args(key).first()?;
    match (g.op(it), g.args(it)) {
        (Op::ForInKeys, &[x]) => Some((x, true)),
        (Op::IterInit, &[y]) => listing(g, y).map(|x| (x, false)),
        _ => listing(g, it).map(|x| (x, false)),
    }
}
/// The object whose properties a loop copies one by one, if this is what it stores and the name that it does that under.
pub(super) fn copies_from(g: &Func, index: V, val: V) -> Option<V> {
    let (key, x) = (original(g, index), original(g, val));
    let from = listed(g, key)?.0;
    (g.op(x) == &Op::GetElem && original(g, g.args(x)[1]) == key && original(g, g.args(x)[0]) == original(g, from)).then_some(from)
}
/// Is this the object that a loop goes over, and the name that it has come to?
pub(super) fn is_listed(g: &Func, mut base: V, index: V) -> bool {
    loop {
        match g.op(base) {
            Op::Refine(Rk::Lists) => return original(g, g.args(base)[1]) == original(g, index),
            Op::Refine(_) | Op::Copy | Op::CheckInit(_) => base = g.args(base)[0],
            _ => return false,
        }
    }
}
fn listing(g: &Func, y: V) -> Option<V> {
    match (g.op(y), g.args(y)) {
        (Op::Call, &[f, _, x]) if is_only_read(g, y) => match g.op(f) {
            Op::Builtin(b) if b.name() == "Object.keys" => Some(x),
            // That's how the program finds out whether to go over something in a way of its own.
            Op::Builtin(b) if b.name() == "%iterable" => listing(g, x),
            _ => None,
        },
        _ => None,
    }
}

/// Does nothing change this list, which a function has just made?
fn is_only_read(g: &Func, list: V) -> bool {
    let all = aliases(g, list, false);
    let reads = |v: V| {
        let (op, a) = (g.op(v), g.args(v));
        match op {
            Op::IterInit | Op::GetProp(_) | Op::Refine(_) | Op::Copy | Op::CheckInit(_) => true,
            Op::GetElem => !all.contains(&a[1]),
            Op::Call => matches!(g.op(a[0]), Op::Builtin(b) if b.name() == "%iterable"),
            _ => false,
        }
    };
    g.blocks.iter().flat_map(|b| &b.insts).all(|&v| !g.args(v).iter().any(|x| all.contains(x)) || reads(v))
}

/// The values that name properties, where what's read under a name matters because something else depends on it as well.
fn names(g: &Func, order: &[V]) -> Vec<Key> {
    let under = |names: &FxHashSet<V>, ops: &[Op]| order.iter().any(|&v| ops.contains(g.op(v)) && names.contains(&g.args(v)[1]));
    let worth = |key: V| {
        let all = aliases(g, key, true);
        under(&all, &[Op::GetElem]) && (g.op(key) == &Op::IterValue || under(&all, &[Op::SetElem, Op::DefElem]))
    };
    let keys = order.iter().copied().filter(|&v| matches!(g.op(v), Op::IterValue | Op::Param(_)) && worth(v));
    keys.map(|value| Key::whole(value, false)).collect()
}
/// Objects whose class something else is made with. Each is told apart from the others until the last instruction that
/// gives the new one a property, or uses both.
fn copied(g: &Func, order: &[V], constructor: Atom) -> Vec<Key> {
    let mut out: Vec<Key> = vec![];
    for &v in order.iter().filter(|&&v| g.op(v) == &Op::New) {
        let class = original(g, g.args(v)[0]);
        if g.op(class) != &Op::GetProp(constructor) {
            continue;
        }
        let value = original(g, g.args(class)[0]);
        let (old, new) = (aliases(g, value, false), aliases(g, v, false));
        let needs = |&&w: &&V| {
            let (op, a) = (g.op(w), g.args(w));
            let stores = matches!(op, Op::SetElem | Op::DefElem | Op::SetProp(_) | Op::DefProp(_) | Op::CopyProps) && new.contains(&a[0]);
            stores || op != &Op::Phi && a.iter().any(|x| new.contains(x)) && a.iter().any(|x| old.contains(x))
        };
        let last: Vec<V> = order.iter().filter(needs).copied().collect();
        match out.iter_mut().find(|k| k.value == value) {
            _ if last.is_empty() => {}
            Some(k) => k.last.extend(last),
            None => out.push(Key { last, ..Key::whole(value, true) }),
        }
    }
    out
}
/// Lists that several parts are taken from, one by one. What was put together stays together until their last use.
fn taken(g: &Func, order: &[V]) -> Vec<Key> {
    let mut all: Vec<(V, Vec<(u64, V)>)> = vec![];
    for &v in order {
        let (list, n) = match (g.op(v), g.args(v)) {
            (Op::IterTake, &[it, n]) if g.op(original(g, it)) == &Op::IterInit => (g.args(original(g, it))[0], n),
            (Op::GetElem, &[x, n]) => (x, n),
            _ => continue,
        };
        let (list, Op::Num(n)) = (original(g, list), g.op(n)) else { continue };
        let part = (n.get().to_bits(), v);
        match all.iter_mut().find(|x| x.0 == list) {
            Some(x) => x.1.push(part),
            None => all.push((list, vec![part])),
        }
    }
    all.retain(|(list, parts)| g.op(*list) != &Op::NewArr && parts.iter().any(|p| p.0 != parts[0].0));
    all.into_iter().map(|(value, parts)| Key { parts: parts.into_iter().map(|p| p.1).collect(), ..Key::whole(value, true) }).collect()
}

/// Finds the values that a function is divided by, outer ones first, and puts what comes after each in blocks of its own.
pub(super) fn find(g: &mut Func, constructor: Option<Atom>) -> Vec<Key> {
    // What a constructor is given depends on whose object it is, so that has to be known first.
    let this = if makes(g.kind) { g.b(0).insts.iter().position(|&v| g.op(v) == &Op::This) } else { None };
    if let Some(n) = this {
        g.bm(0).insts[..=n].rotate_right(1);
    }
    let order: Vec<V> = g.rpo().into_iter().flat_map(|b| g.b(b).insts.clone()).collect();
    let mut keys = names(g, &order);
    keys.extend(this.map(|_| Key::whole(g.b(0).insts[0], true)));
    let mut objects = constructor.map_or(vec![], |n| copied(g, &order, n));
    if !objects.is_empty() {
        objects.extend(taken(g, &order));
    }
    for k in objects {
        match keys.iter_mut().find(|x| x.value == k.value) {
            None => keys.push(k),
            Some(x) if x.objects && !(x.last.is_empty() && x.parts.is_empty()) => {
                x.last.extend(k.last);
                x.parts.extend(k.parts);
            }
            _ => {}
        }
    }
    let at: FxHashMap<V, usize> = order.iter().enumerate().map(|(i, &v)| (v, i)).collect();
    keys.sort_by_key(|k| at[&k.value]);
    for k in &mut keys {
        let key = k.value;
        let (b, n) = (0..g.blocks.len()).find_map(|b| Some((b as B, g.blocks[b].insts.iter().position(|&v| v == key)?))).unwrap();
        let phis = g.b(b).insts.iter().take_while(|&&v| g.op(v) == &Op::Phi).count();
        let next = g.cut(b, phis.max(n + 1));
        g.bm(b).term = Term::Jmp(next);
        g.add_edge(b, next);
        k.entry = next;
        k.over = listed(g, key).filter(|_| !k.objects);
        if let Some((from, _)) = k.over {
            // Only objects that list this name count from here on.
            let dom = Dom::new(g);
            let pos = g.insts[key as usize].pos;
            let one = g.inst(Op::Refine(Rk::Lists), smallvec![from, key], Rep::None, pos);
            for b in dom.order.iter().copied().filter(|&b| dom.dominates(next, b)) {
                for v in g.b(b).insts.clone() {
                    let preds = g.b(b).preds.clone();
                    let phi = g.op(v) == &Op::Phi;
                    for (i, x) in g.insts[v as usize].a.iter_mut().enumerate() {
                        if *x == from && (!phi || dom.dominates(next, preds[i])) {
                            *x = one;
                        }
                    }
                }
                g.bm(b).term.map_uses(|x| if x == from { one } else { x });
            }
            g.bm(next).insts.insert(0, one);
        }
    }
    keys
}

impl Key {
    /// The object that a loop over names goes over, if this value is the name.
    pub(super) fn goes_over(&self, v: V) -> Option<V> {
        self.over.filter(|_| v == self.value).map(|x| x.0)
    }
    /// Which blocks its part has.
    fn blocks(&self, g: &Func, dom: &Dom) -> Vec<bool> {
        let mut out = vec![false; g.blocks.len()];
        let known = dom.order.iter().copied().filter(|&b| dom.dominates(self.entry, b));
        if self.last.is_empty() && self.parts.is_empty() {
            known.for_each(|b| out[b as usize] = true);
            return out;
        }
        let parts: FxHashSet<V> = self.parts.iter().flat_map(|&v| aliases(g, v, false)).collect();
        let needs = |&b: &B| {
            let k = g.b(b);
            k.insts.iter().any(|v| self.last.contains(v) || g.args(*v).iter().any(|x| parts.contains(x))) || k.term.uses().iter().any(|x| parts.contains(x))
        };
        let mut work: Vec<B> = known.filter(needs).chain([self.entry]).collect();
        while let Some(b) = work.pop() {
            if !std::mem::replace(&mut out[b as usize], true) && b != self.entry {
                work.extend(g.b(b).preds.iter().filter(|&&p| dom.dominates(self.entry, p)));
            }
        }
        out
    }
}

impl FnFacts {
    /// Works out which blocks belong to the regions behind some values. Those that come first are the outer ones.
    pub(super) fn divide(&mut self, g: &Func, keys: &[Key]) {
        self.part_of = vec![ALL; g.blocks.len()];
        if keys.is_empty() {
            return;
        }
        let dom = Dom::new(g);
        let mut blocks: Vec<Vec<bool>> = keys.iter().map(|k| k.blocks(g, &dom)).collect();
        // One that starts inside another is part of it as a whole.
        for i in (0..keys.len()).rev() {
            let mut left: Vec<usize> = (i + 1..keys.len()).collect();
            while let Some(n) = left.iter().position(|&j| blocks[i][keys[j].entry as usize]) {
                let (a, b) = blocks.split_at_mut(left.swap_remove(n));
                a[i].iter_mut().zip(&b[0]).for_each(|(x, &y)| *x |= y);
            }
        }
        for (i, k) in keys.iter().enumerate() {
            let (mut at, mut size) = (vec![ALL; g.insts.len()], 1);
            at[k.value as usize] = 0;
            let mut counts = vec![0; g.blocks.len()];
            let outer = self.part_of[k.entry as usize];
            for b in dom.order.iter().copied().filter(|&b| blocks[i][b as usize]) {
                self.part_of[b as usize] = i as u32;
                for &v in &g.b(b).insts {
                    at[v as usize] = size as u32;
                    size += 1;
                    counts[b as usize] += g.op(v).gives() as u32;
                }
            }
            self.regions.push(Region { key: k.value, entry: k.entry, objects: k.objects, outer, at, size, counts, cases: vec![], over: k.over, full: false });
        }
    }
    pub(super) fn region_of(&self, c: u32) -> u32 {
        if c == ALL { ALL } else { self.cases[c as usize].region }
    }
    pub(super) fn outer(&self, c: u32) -> u32 {
        self.cases[c as usize].outer
    }
    /// Is a region this one, or part of it? If a value is given, it isn't if it's looked at one at a time in between.
    fn is_in(&self, mut r: u32, all: u32, key: Option<V>) -> bool {
        while r != all {
            if r == ALL || key == Some(self.regions[r as usize].key) {
                return false;
            }
            r = self.regions[r as usize].outer;
        }
        true
    }
    /// What a value can be in a case.
    pub(super) fn ty(&self, v: V, mut c: u32) -> &Ty {
        while c != ALL {
            let k = &self.cases[c as usize];
            let at = self.regions[k.region as usize].at[v as usize];
            if at != ALL {
                return &k.vals[at as usize];
            }
            c = k.outer;
        }
        &self.vals[v as usize]
    }
    pub(super) fn put(&mut self, v: V, c: u32, t: Ty) {
        if c == ALL {
            self.vals[v as usize] = t;
            return;
        }
        let k = &mut self.cases[c as usize];
        k.vals[self.regions[k.region as usize].at[v as usize] as usize] = t;
    }
    /// Counts how often a value has changed in a case.
    pub(super) fn grows(&mut self, v: V, c: u32) -> u8 {
        let n = if c == ALL { &mut self.grown[v as usize] } else {
            let k = &mut self.cases[c as usize];
            &mut k.grown[self.regions[k.region as usize].at[v as usize] as usize]
        };
        *n = n.saturating_add(1);
        *n
    }
    /// How many instructions of a block have yet to give a value.
    pub(super) fn pending(&mut self, b: B, c: u32) -> &mut u32 {
        if c == ALL { &mut self.pending[b as usize] } else { &mut self.cases[c as usize].pending[b as usize] }
    }
    pub(super) fn is_live(&self, b: B, c: u32) -> bool {
        if c == ALL { self.live[b as usize] } else { self.cases[c as usize].live[b as usize] }
    }
    pub(super) fn takes(&self, from: B, to: B, c: u32) -> bool {
        if c == ALL { self.edges.contains(&(from, to)) } else { self.cases[c as usize].edges.contains(&(from, to)) }
    }
    /// Is a case part of one that nobody needs any more?
    fn is_over(&self, mut c: u32) -> bool {
        while c != ALL {
            if self.cases[c as usize].over {
                return true;
            }
            c = self.outer(c);
        }
        false
    }
    /// The cases that a block is looked at in, of those that are part of one.
    pub(super) fn cases_for(&self, b: B, c: u32) -> SmallVec<[u32; 4]> {
        let r = self.part_of[b as usize];
        if self.is_over(c) {
            return smallvec![];
        }
        if r == ALL || r == self.region_of(c) {
            return smallvec![c];
        }
        let part = |mut k: u32| {
            while k != c && k != ALL {
                k = self.outer(k);
            }
            k == c
        };
        self.regions[r as usize].cases.iter().copied().filter(|&k| part(k) && !self.is_over(k)).collect()
    }
}

impl Infer {
    /// Is this value made in a region, so that its type is what several cases give together?
    pub(crate) fn in_cases(&self, f: FnId, v: V) -> bool {
        let x = &self.fns[f as usize];
        let b = x.block_of[v as usize];
        b != NO_BLOCK && x.part_of[b as usize] != ALL
    }
    /// Notes that a block can lead to another, in the case that's being looked at and so in those around it.
    pub(super) fn edge(&mut self, f: FnId, from: B, to: B) {
        let mut c = self.case.1;
        loop {
            let x = &mut self.fns[f as usize];
            let (edges, live) = if c == ALL { (&mut x.edges, &mut x.live) } else {
                let k = &mut x.cases[c as usize];
                (&mut k.edges, &mut k.live)
            };
            if !edges.insert((from, to)) {
                return;
            }
            let new = !std::mem::replace(&mut live[to as usize], true);
            let (here, there) = (x.region_of(c), x.part_of[to as usize]);
            if here == there {
                if new {
                    self.queue(Work::Block(f, to, c));
                } else {
                    self.again(f, to, c);
                }
            } else if there != ALL && x.regions[there as usize].outer == here && x.regions[there as usize].entry == to {
                for k in x.cases_for(to, c) {
                    self.enter(f, k);
                }
            }
            if c == ALL {
                return;
            }
            c = self.fns[f as usize].outer(c);
        }
    }
    /// Looks at a block's phis again.
    fn again(&mut self, f: FnId, b: B, c: u32) {
        for v in self.p.fns[f as usize].b(b).insts.clone() {
            if self.p.fns[f as usize].op(v) != &Op::Phi {
                break;
            }
            self.queue(Work::Inst(f, v, c));
        }
    }
    fn enter(&mut self, f: FnId, c: u32) {
        let x = &mut self.fns[f as usize];
        let k = &mut x.cases[c as usize];
        let to = x.regions[k.region as usize].entry;
        if !std::mem::replace(&mut k.live[to as usize], true) {
            self.queue(Work::Block(f, to, c));
        }
    }
    /// Makes the cases for a key that may have got another type, in the regions that are part of the one that a case is for.
    pub(super) fn new_cases(&mut self, f: FnId, v: V, c: u32, more: bool) {
        let x = &self.fns[f as usize];
        let mine = |r: &Region| r.key == v && r.outer == x.region_of(c) && (more || r.over.is_some() || x.crowded);
        let list: Vec<u32> = (0..x.regions.len() as u32).filter(|&r| mine(&x.regions[r as usize])).collect();
        let t = if list.is_empty() { return } else { x.ty(v, c).clone() };
        for r in list {
            let (mut rest, mut apart, mut full) = (t.clone(), vec![], false);
            let all: Vec<(One, Ty)> = if self.fns[f as usize].regions[r as usize].objects {
                if !t.objs.any() {
                    rest = t.drop(OBJ);
                }
                t.objs.list().iter().map(|&o| (One::Object(self.model(o)), Ty::obj(o))).collect()
            } else if t.strs.any() {
                self.known_names(f, r).into_iter().filter(|&n| t.strs.has(n)).map(|n| (One::Name(n), Ty::str(n))).collect()
            } else {
                rest = t.drop(STR);
                t.strs.list().iter().map(|&n| (One::Name(n), Ty::str(n))).collect()
            };
            let all = if self.fold(f, r, c, all.len()) {
                (rest, full) = (t.clone(), true);
                vec![]
            } else {
                all
            };
            for (one, x) in all {
                if self.case(f, r, c, Some(one), &x) {
                    apart.extend(if let One::Name(n) = one { Some(n) } else { None });
                } else if !(x.may(STR) && t.strs.any()) {
                    rest = rest.join(&x);
                } else {
                    full = true;
                }
            }
            // What's left can be any name but those.
            if rest.may(STR) {
                rest.strs = rest.strs.without(&apart);
            }
            if !rest.is_none() {
                self.case(f, r, c, None, &rest);
            }
            if full && !std::mem::replace(&mut self.fns[f as usize].regions[r as usize].full, true) {
                for c in self.fns[f as usize].regions[r as usize].cases.clone() {
                    self.tell_users(f, v, c, None);
                }
            }
        }
    }
    /// Gives up the cases of a region that are part of one if there would be too many now, or were before.
    fn fold(&mut self, f: FnId, region: u32, outer: u32, n: usize) -> bool {
        let x = &mut self.fns[f as usize];
        let mine: Vec<u32> = x.regions[region as usize].cases.iter().copied().filter(|&c| x.outer(c) == outer && x.cases[c as usize].one.is_some()).collect();
        let fold = x.crowded || n > EACH || mine.iter().any(|&c| x.cases[c as usize].over);
        if fold {
            mine.iter().for_each(|&c| x.cases[c as usize].over = true);
        }
        fold
    }
    /// The names that a loop is known to come to because the object that it goes over has such properties. There may be
    /// others.
    fn known_names(&mut self, f: FnId, region: u32) -> Vec<Atom> {
        let k = &self.fns[f as usize].regions[region as usize];
        let (Some((x, up)), r) = (k.over, (f, k.key, self.case.1)) else { return vec![] };
        let mut out: Vec<Atom> = vec![];
        let t = self.ty(f, x).clone();
        for &o in self.bare(&t, r).objs.list() {
            for p in if up { self.climb_all(o, r) } else { vec![o] } {
                for (n, _) in self.all_props(p, r) {
                    if self.obj(p).props[&n].listed() && !self.p.atoms.is_numeric(n) && !out.contains(&n) {
                        out.push(n);
                    }
                }
            }
        }
        out
    }
    /// Is a read looked at for a name that isn't known, while each that is known has a case of its own?
    pub(super) fn has_others(&self, (f, v, mut c): Reader) -> bool {
        let (g, x) = (&self.p.fns[f as usize], &self.fns[f as usize]);
        let key = original(g, g.args(v)[1]);
        while c != ALL {
            let k = &x.cases[c as usize];
            let r = &x.regions[k.region as usize];
            if r.key == key && !r.objects {
                return k.one.is_none() && !r.full;
            }
            c = k.outer;
        }
        false
    }
    /// What an object was made after, if that was in a case for one.
    fn model(&self, o: Obj) -> Obj {
        self.obj(o).model.unwrap_or(o)
    }
    /// Does an instruction make objects of its own in each case? That's so for a copy of what the case is for, for a list
    /// that both are put into, and for one of its properties.
    pub(super) fn splits(&self, f: FnId, v: V, kind: OKind) -> bool {
        match self.p.fns[f as usize].op(v) {
            Op::NewArr | Op::ForInKeys => true,
            Op::New => kind == OKind::Literal,
            Op::Call => self.calling.is_some_and(|b| matches!(b.name(), "Object.keys" | "Object.values" | "Object.entries")),
            _ => false,
        }
    }
    /// Which object the innermost case is for, if a function is divided by objects there.
    pub(super) fn case_of(&self, f: FnId) -> Option<Obj> {
        let mut c = if self.case.0 == f { self.case.1 } else { ALL };
        let x = &self.fns[f as usize];
        while c != ALL {
            let k = &x.cases[c as usize];
            if x.regions[k.region as usize].objects {
                return if let Some(One::Object(o)) = k.one { Some(o) } else { None };
            }
            c = k.outer;
        }
        None
    }
    /// The object that a constructor is looked at for.
    fn made_by(&self, f: FnId) -> Option<Obj> {
        let (g, x) = (&self.p.fns[f as usize], &self.fns[f as usize]);
        // A method that makes clones may be looked at for each object too, but nobody keeps what it's given for each.
        let mut c = if self.case.0 == f && makes(g.kind) { self.case.1 } else { ALL };
        while c != ALL {
            let k = &x.cases[c as usize];
            if g.op(x.regions[k.region as usize].key) == &Op::This {
                return if let Some(One::Object(o)) = k.one { Some(o) } else { None };
            }
            c = k.outer;
        }
        None
    }
    /// What a parameter can be, which for a constructor depends on whose object it is.
    pub(super) fn given_as(&mut self, f: FnId, i: usize, r: Reader) -> Ty {
        let o = self.made_by(f);
        let x = &mut self.fns[f as usize];
        let c = match o {
            Some(o) => {
                let all = x.given.entry(o).or_default();
                all.resize_with(all.len().max(i + 1), Cell::default);
                &mut all[i]
            }
            None => &mut x.params[i],
        };
        Self::note(c, r);
        c.ty.clone()
    }
    /// Gives a function an argument.
    pub(super) fn give(&mut self, g: FnId, i: usize, t: &Ty, this: &Ty) {
        let mut c = std::mem::take(&mut self.fns[g as usize].params[i]);
        self.grow(&mut c, t);
        self.fns[g as usize].params[i] = c;
        if !makes(self.p.fns[g as usize].kind) || !self.p.cases {
            return;
        }
        for &o in this.objs.list() {
            let all = self.fns[g as usize].given.entry(o).or_default();
            all.resize_with(all.len().max(i + 1), Cell::default);
            let mut c = std::mem::take(&mut all[i]);
            self.grow(&mut c, t);
            self.fns[g as usize].given.get_mut(&o).unwrap()[i] = c;
        }
    }
    /// Adds to what the key can be in one case of a region. That fails if there would be too many.
    fn case(&mut self, f: FnId, region: u32, outer: u32, one: Option<One>, t: &Ty) -> bool {
        let x = &mut self.fns[f as usize];
        let k = &x.regions[region as usize];
        if let Some(&c) = k.cases.iter().find(|&&c| x.cases[c as usize].one == one && x.outer(c) == outer) {
            // What's left gets less when more names have a case.
            let old = &mut x.cases[c as usize].vals[0];
            let new = if one.is_none() { t.clone() } else { old.join(t) };
            if new != *old {
                *old = new;
                let key = x.regions[region as usize].key;
                self.tell_users(f, key, c, None);
            }
            return true;
        }
        if one.is_some() && (x.cases.len() >= MOST || x.cases.iter().map(|k| k.vals.len()).sum::<usize>() + k.size > WORK) {
            if !std::mem::replace(&mut x.crowded, true) {
                let keys: Vec<V> = x.regions.iter().map(|r| r.key).collect();
                keys.into_iter().for_each(|v| self.queue(Work::Inst(f, v, ALL)));
            }
            return false;
        }
        let k = &mut x.regions[region as usize];
        let mut vals = vec![Ty::none(); k.size];
        vals[0] = t.clone();
        let n = x.cases.len() as u32;
        k.cases.push(n);
        x.cases.push(Case { region, outer, one, vals, grown: vec![0; k.size], live: vec![false; x.live.len()], edges: Default::default(), pending: k.counts.clone(), over: false });
        if x.is_live(x.regions[region as usize].entry, outer) {
            self.enter(f, n);
        }
        true
    }
    /// Has whatever uses a value looked at again that is known to be more in a case. If it was made in one that's part of
    /// this one, those in that region know already.
    pub(super) fn tell_users(&mut self, f: FnId, v: V, c: u32, known: Option<u32>) {
        let x = &self.fns[f as usize];
        let r = x.region_of(c);
        let users: Vec<Work> = x.users[v as usize]
            .iter()
            .filter(|w| {
                let b = match **w {
                    Work::Inst(_, w, _) => x.block_of[w as usize],
                    Work::Block(_, b, _) | Work::Term(_, b, _) => b,
                };
                let q = x.part_of[b as usize];
                q == r || x.is_in(q, r, Some(v)) && known.is_none_or(|p| !x.is_in(q, p, None))
            })
            .map(|w| w.in_case(c))
            .collect();
        users.into_iter().for_each(|w| self.queue(w));
    }
    /// A text that can only be one of a few is always that name itself. So it has to be looked up if the runtime puts it
    /// together, such as a pattern's flags, or something that's known in each case, but not when it runs.
    pub(super) fn makes_text(&self, f: FnId, v: V) -> bool {
        let g = &self.p.fns[f as usize];
        let kinds = |v: V, is: &dyn Fn(OKind) -> bool| {
            let t = self.ty(f, v);
            t.may(SYM) || t.objs.any() || t.objs.list().iter().any(|&o| is(self.obj(o).kind))
        };
        match g.op(v) {
            Op::Call | Op::CallSpread => self.in_cases(f, v) && kinds(g.args(v)[0], &|k| matches!(k, OKind::Builtin(_))),
            Op::GetProp(_) | Op::GetElem => kinds(g.args(v)[0], &|k| k == OKind::Regex),
            _ => false,
        }
    }
    /// Does this object list a property of one of these names in a loop, or something that it inherits from?
    pub(super) fn lists(&mut self, o: Obj, k: &Ty, r: Reader) -> bool {
        let mut any = false;
        if self.is_proxy(o) {
            return self.bare(&Ty::obj(o), r).objs.list().to_vec().into_iter().any(|x| self.lists(x, k, r));
        }
        for x in self.climb_all(o, r) {
            self.look(x, r);
            let q = self.obj(x);
            let open = q.table() || matches!(q.kind, OKind::Json | OKind::Array | OKind::Typed(_));
            let number = k.strs == Set::Numbers;
            any |= open || q.props.iter().any(|(&n, p)| p.exists && p.listed() && k.strs.has(n) && (!number || self.p.atoms.is_numeric(n)));
        }
        any
    }
}
