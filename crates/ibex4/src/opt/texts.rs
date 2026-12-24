//! Writes text that grows in a loop where it will stay. Between `let s = ''` and `return s`, a loop with `s += …`
//! makes a string on every turn, and nothing ever looks at any but the last. Here such a text is three values: the
//! object it's in, where its next character goes, and where its room ends. A piece that fits is written right there.
//! The runtime makes room for one that doesn't, and a string of the text once something else needs it.
//!
//! @ref LLP 0038#7-the-compiler — text is built in place

use super::effect::Facts;
use super::joins::leave;
use crate::ir::*;
use crate::rtsig::Rt;
use ibex4_abi as abi;
use rustc_hash::{FxHashMap, FxHashSet};
use smallvec::smallvec;

#[derive(Clone, Copy)]
struct State {
    object: V,
    to: V,
    end: V,
}
/// Where a value is used: by an instruction or the end of a block, or by a phi on the way from one block to another.
#[derive(Clone, Copy, PartialEq)]
enum At {
    In(B, usize),
    Edge(B, B),
}
#[derive(Clone, Copy)]
struct Use {
    at: At,
    /// Which argument of which instruction, unless it's the end of the block.
    by: Option<(V, usize)>,
    /// The text goes on from here. Every other use needs a string.
    grows: bool,
}
/// The end of a block comes after all its instructions.
const END: usize = usize::MAX - 1;
/// Pieces up to this length are written with a few instructions.
const SHORT: usize = 64;

pub fn run(f: &mut Func, facts: &Facts) -> bool {
    let mut seen: FxHashSet<V> = Default::default();
    let mut room = f.room() as i64;
    let mut any = false;
    while let Some(web) = next(f, &mut seen) {
        let Some(plan) = plan(f, &web) else { continue };
        any = true;
        write(f, facts, &web, plan, &mut room);
        f.cleanup();
        f.trivial_phis();
    }
    any
}

fn is_join(f: &Func, v: V) -> bool {
    f.op(v) == &Op::Join && f.args(v).len() > 1 && f.rep(f.args(v)[0]) == Rep::Ref
}
/// The values that a text could come from.
fn before(f: &Func, v: V) -> &[V] {
    match f.op(v) {
        Op::Join if is_join(f, v) => &f.args(v)[..1],
        Op::Phi if f.rep(v) == Rep::Ref => f.args(v),
        _ => &[],
    }
}
/// The next group of joins and phis that lead to each other around a loop, with the joins that go on from them.
fn next(f: &Func, seen: &mut FxHashSet<V>) -> Option<Vec<V>> {
    let order = f.rpo();
    let joins: Vec<V> = order.iter().filter(|&&b| !f.b(b).cold).flat_map(|&b| f.b(b).insts.iter().copied()).filter(|&v| is_join(f, v)).collect();
    for &j in joins.iter() {
        if seen.contains(&j) {
            continue;
        }
        let (mut from, mut work) = (vec![j], vec![j]);
        while let Some(v) = work.pop() {
            for &x in before(f, v) {
                if matches!(f.op(x), Op::Join | Op::Phi) && !before(f, x).is_empty() && !from.contains(&x) {
                    from.push(x);
                    work.push(x);
                }
            }
        }
        // Of these, the ones that the join leads back to.
        let mut web = vec![j];
        loop {
            let n = web.len();
            for &v in &from {
                if !web.contains(&v) && before(f, v).iter().any(|x| web.contains(x)) {
                    web.push(v);
                }
            }
            if web.len() == n {
                break;
            }
        }
        seen.extend(web.iter().copied().filter(|&v| is_join(f, v)));
        if !before(f, j).iter().any(|x| web.contains(x)) {
            continue;
        }
        let mut whole = web.clone();
        for &k in &joins {
            if !whole.contains(&k) && whole.contains(&f.args(k)[0]) {
                whole.push(k);
            }
        }
        // What comes after the loop only takes part if the text really ends there.
        if whole.len() > web.len() && plan(f, &whole).is_some() {
            seen.extend(whole.iter().copied());
            return Some(whole);
        }
        return Some(web);
    }
    None
}

fn uses_of(f: &Func, web: &[V]) -> FxHashMap<V, Vec<Use>> {
    let mut out: FxHashMap<V, Vec<Use>> = web.iter().map(|&v| (v, vec![])).collect();
    for b in f.rpo() {
        let k = f.b(b);
        for (i, &v) in k.insts.iter().enumerate() {
            for (n, x) in f.args(v).iter().enumerate() {
                let Some(list) = out.get_mut(x) else { continue };
                let phi = f.op(v) == &Op::Phi;
                let at = if phi { At::Edge(k.preds[n], b) } else { At::In(b, i) };
                list.push(Use { at, by: Some((v, n)), grows: (phi || n == 0) && web.contains(&v) });
            }
        }
        for x in k.term.uses() {
            if let Some(list) = out.get_mut(&x) {
                list.push(Use { at: At::In(b, END), by: None, grows: false });
            }
        }
    }
    out
}
/// Can one of these uses come after some point without the value being made again?
fn follows(f: &Func, home: B, from: At, uses: &[Use]) -> bool {
    let mut seen: FxHashSet<B> = Default::default();
    let mut work: Vec<(B, usize)> = match from {
        At::In(b, i) => vec![(b, i + 1)],
        At::Edge(_, s) => vec![(s, 0)],
    };
    if let At::Edge(_, s) = from {
        if s == home {
            return false;
        }
    }
    while let Some((b, i)) = work.pop() {
        if i == 0 && !seen.insert(b) {
            continue;
        }
        if uses.iter().any(|u| matches!(u.at, At::In(c, j) if c == b && j >= i)) {
            return true;
        }
        for s in f.b(b).term.succs() {
            if uses.iter().any(|u| u.at == At::Edge(b, s)) {
                return true;
            }
            work.extend((s != home).then_some((s, 0)));
        }
        work.extend(f.b(b).handler.filter(|&h| h != home).map(|h| (h, 0)));
    }
    false
}

/// Where a text becomes a string, and the uses that are for.
struct Finish {
    text: V,
    at: At,
    uses: Vec<Use>,
}
/// Finds where strings are needed. No answer if some text would go on in two ways, or after it became a string, or if
/// a handler needs it: exceptions go there from anywhere, so there's no place on the way.
fn plan(f: &Func, web: &[V]) -> Option<Vec<Finish>> {
    let d = Dom::new(f);
    let mut home: FxHashMap<V, B> = Default::default();
    for &b in &d.order {
        home.extend(f.b(b).insts.iter().filter(|v| web.contains(v)).map(|&v| (v, b)));
    }
    if web.iter().any(|v| f.op(*v) == &Op::Phi && f.catches(home[v])) {
        return None;
    }
    let caught = |x: &Finish| matches!(x.at, At::Edge(_, s) if f.catches(s));
    let mut out = vec![];
    for (&w, all) in &uses_of(f, web) {
        let h = home[&w];
        let (grow, need): (Vec<Use>, Vec<Use>) = all.iter().partition(|u| u.grows);
        for (i, u) in all.iter().enumerate() {
            let after = if u.grows { all } else { &grow };
            if follows(f, h, u.at, after) || all[i + 1..].iter().any(|o| o.at == u.at && (o.grows || u.grows)) {
                return None;
            }
        }
        if need.is_empty() {
            continue;
        }
        // One string for all, made where every way to a use passes, unless the text could go on from there.
        let block = |u: &Use| match u.at {
            At::In(b, _) | At::Edge(b, _) => b,
        };
        let mut b = block(&need[0]);
        for u in &need {
            while !d.dominates(b, block(u)) {
                b = d.idom[b as usize];
            }
        }
        let mut i = need.iter().filter_map(|u| if let At::In(c, i) = u.at { (c == b).then_some(i) } else { None }).min().unwrap_or(END);
        // Once for each text, so not in a loop that only passes it on.
        let again = |at: At| follows(f, h, at, &[Use { at, by: None, grows: false }]);
        while again(At::In(b, i)) {
            (b, i) = (d.idom[b as usize], END);
        }
        let here = grow.iter().any(|u| matches!(u.at, At::In(c, j) if c == b && j >= i));
        if !here && !follows(f, h, At::In(b, i), &grow) {
            out.push(Finish { text: w, at: At::In(b, i), uses: need });
            continue;
        }
        let mut each: Vec<Finish> = vec![];
        for u in need {
            match each.iter_mut().find(|x| x.at == u.at) {
                Some(x) => x.uses.push(u),
                None => each.push(Finish { text: w, at: u.at, uses: vec![u] }),
            }
        }
        for (i, x) in each.iter().enumerate() {
            if again(x.at) || each.iter().enumerate().any(|(j, y)| i != j && follows(f, h, x.at, &y.uses)) {
                return None;
            }
        }
        out.extend(each);
    }
    // In the order of the program, so that the same program always gives the same code.
    out.sort_by_key(|x| (x.text, if let At::In(b, i) = x.at { (b, i, 0) } else if let At::Edge(p, b) = x.at { (p, END, b) } else { (0, 0, 0) }));
    (!out.iter().any(caught)).then_some(out)
}

fn write(f: &mut Func, facts: &Facts, web: &[V], plan: Vec<Finish>, room: &mut i64) {
    // The strings come first: the places for them move along with the code around them.
    let mut done: Vec<(V, V)> = vec![];
    let places: Vec<(Finish, Option<V>)> = plan
        .into_iter()
        .map(|x| {
            let v = if let At::In(b, i) = x.at { f.b(b).insts.get(i).copied() } else { None };
            (x, v)
        })
        .collect();
    for (x, before) in places {
        let v = f.inst(Op::CallRt(Rt::text_done), smallvec![x.text, x.text], Rep::Ref, 0);
        let b = match x.at {
            At::In(b, _) => b,
            At::Edge(p, _) if f.b(p).term.succs().len() == 1 => p,
            At::Edge(p, s) => {
                let k = f.b(p).term.succs().iter().position(|&t| t == s).unwrap();
                f.split_edge(p, k)
            }
        };
        let i = before.and_then(|v| f.b(b).insts.iter().position(|&x| x == v)).unwrap_or(f.b(b).insts.len());
        f.bm(b).insts.insert(i, v);
        for u in &x.uses {
            match u.by {
                Some((by, k)) => f.insts[by as usize].a[k] = v,
                None => {
                    let At::In(b, _) = u.at else { unreachable!() };
                    f.bm(b).term.map_uses(|y| if y == x.text { v } else { y });
                }
            }
        }
        done.push((v, x.text));
    }
    let none = f.inst(Op::I(0), smallvec![], Rep::Ptr, 0);
    let first = f.b(0).insts.iter().position(|&v| !matches!(f.op(v), Op::Param(_))).unwrap_or(f.b(0).insts.len());
    f.bm(0).insts.insert(first, none);
    let mut states: FxHashMap<V, State> = Default::default();
    let order = f.rpo();
    let list = order.iter().flat_map(|&b| f.b(b).insts.iter().copied()).filter(|v| web.contains(v));
    let (phis, joins): (Vec<V>, Vec<V>) = list.partition(|&v| f.op(v) == &Op::Phi);
    for &p in &phis {
        let b = *order.iter().find(|&&b| f.b(b).insts.contains(&p)).unwrap();
        let a: Args = f.args(p).iter().map(|_| none).collect();
        let [to, end] = [0; 2].map(|_| f.inst(Op::Phi, a.clone(), Rep::Ptr, 0));
        f.bm(b).insts.splice(0..0, [to, end]);
        states.insert(p, State { object: p, to, end });
    }
    // A join comes after the one whose text it adds to.
    for j in joins {
        let s = states[&f.args(j)[0]];
        let n = append(f, facts, j, s, room);
        states.insert(j, n);
    }
    for p in phis {
        for k in 0..f.args(p).len() {
            if let Some(&x) = states.get(&f.args(p)[k]) {
                let s = states[&p];
                f.insts[p as usize].a[k] = x.object;
                f.insts[s.to as usize].a[k] = x.to;
                f.insts[s.end as usize].a[k] = x.end;
            }
        }
    }
    for (v, w) in done {
        let s = states[&w];
        f.insts[v as usize].a = smallvec![s.object, s.to];
    }
}

/// A part of what is added.
enum Part {
    /// Characters that are known now, and the string they are in if there is one with just these.
    Text(Vec<u8>, Option<V>),
    /// A string that has one byte for each character for sure, and how many at most.
    Narrow(V, usize),
    /// Any string.
    Any(V),
    /// Part of a string.
    Cut(Cut),
    /// A character, by its number. It may not fit in one byte, unless that's known.
    Code(V, bool),
    Int(V),
    Num(V),
}
/// The most characters that a string can have, if it's sure to have one byte for each and to be written out.
pub fn narrow(f: &Func, facts: &Facts, v: V, depth: u32) -> Option<usize> {
    match f.op(v) {
        Op::I(at) => facts.im.narrow(*at).map(|b| b.len()),
        Op::Char => super::narrow(f, f.args(v)[0]).then_some(1),
        Op::Short(two) => Some(if *two { 15 } else { 7 }),
        Op::Phi if depth > 0 => f.args(v).iter().map(|&x| narrow(f, facts, x, depth - 1)).try_fold(0, |a, b| Some(a.max(b?))),
        Op::Sel if depth > 0 => f.args(v)[1..].iter().map(|&x| narrow(f, facts, x, depth - 1)).try_fold(0, |a, b| Some(a.max(b?))),
        _ => None,
    }
}

/// A part of a string, which a call of the runtime gives.
#[derive(Clone, Copy)]
pub struct Cut {
    r: V,
    from: V,
    /// Unless it goes to the string's end.
    to: Option<V>,
    /// Whether it starts so many characters before the end.
    last: bool,
    /// How many characters it has, if that's known.
    pub size: Option<i64>,
}
impl Cut {
    pub fn of(f: &Func, v: V) -> Option<Cut> {
        let &[r, from, to] = f.args(v) else { return None };
        let to = (f.int(to) != Some(i32::MAX as i64)).then_some(to);
        let start = f.int(from);
        let last = start.filter(|n| to.is_none() && *n < 0);
        let size = match (to, start) {
            (Some(x), _) if matches!(f.op(x), Op::AK(Alu::Add, _)) && f.args(x)[0] == from => if let Op::AK(_, n) = *f.op(x) { Some(n) } else { None },
            (Some(x), Some(n)) if n >= 0 => f.int(x).map(|k| k - n),
            _ => last.map(|n| -n),
        };
        (f.op(v) == &Op::CallRt(Rt::str_slice)).then_some(Cut { r, from, to, last: last.is_some(), size: size.filter(|&n| n >= 0) })
    }
    /// Whether the string has one byte per character and has these positions, where the part is, and how many characters
    /// it has. Unless that's known, it may still be less than none.
    pub fn find(self, e: &mut dyn FnMut(Op, &[V], Rep) -> V) -> (V, V, V) {
        let p = e(Op::PtrOf, &[self.r], Rep::Ptr);
        let mut ld = |off: u32, rep: Rep| e(Op::Ld(Mt::W, off as i32, Alias::Frozen), &[p], rep);
        let (shape, len, first) = (ld(abi::H_SHAPE, Rep::I32), ld(abi::STR_LEN, Rep::I32), ld(abi::STR_FROM, Rep::Ref));
        let from = if self.last { e(Op::A(Alu::Add), &[len, self.from], Rep::I32) } else { self.from };
        let to = self.to.unwrap_or(len);
        // An end below zero is as good as one that's too far.
        let tests = [(Op::CmpK(Cc::Eq, Rep::I32, abi::shape::STR1 as i64), smallvec![shape]), (Op::CmpK(Cc::Ge, Rep::I32, 0), smallvec![from]), (Op::Cmp(Cc::Ls, Rep::I32), smallvec![to, len])];
        let ok = tests.map(|(op, a): (Op, Args)| e(op, &a, Rep::Bool)).into_iter().reduce(|x, y| e(Op::A(Alu::And), &[x, y], Rep::Bool)).unwrap();
        let (d, i) = (e(Op::PtrOf, &[first], Rep::Ptr), e(Op::Conv(Conv::Zext), &[from], Rep::I64));
        let n = match self.size {
            Some(n) => e(Op::I(n), &[], Rep::I32),
            None => e(Op::A(Alu::Sub), &[to, from], Rep::I32),
        };
        (ok, e(Op::A(Alu::Add), &[d, i], Rep::Ptr), n)
    }
}

struct Writer<'a> {
    f: &'a mut Func,
    b: B,
    pos: u32,
    handler: Option<B>,
    slow: B,
    /// Where the next character goes: so many bytes after a place.
    at: (V, usize),
}
impl Writer<'_> {
    fn e(&mut self, op: Op, a: &[V], rep: Rep) -> V {
        self.f.push(self.b, op, a, rep, self.pos)
    }
    fn block(&mut self, cold: bool) -> B {
        let b = self.f.block();
        let k = self.f.bm(b);
        (k.cold, k.handler) = (cold, self.handler);
        b
    }
    fn branch(&mut self, c: V, yes: B, no: B) {
        self.f.bm(self.b).term = Term::Br(c, yes, no);
        self.f.add_edge(self.b, yes);
        self.f.add_edge(self.b, no);
    }
    /// Goes on only if this holds.
    fn check(&mut self, c: V) {
        let next = self.block(false);
        self.branch(c, next, self.slow);
        self.b = next;
    }
    fn ld(&mut self, m: Mt, p: V, off: u32, rep: Rep) -> V {
        self.e(Op::Ld(m, off as i32, Alias::Frozen), &[p], rep)
    }
    /// The place that the next character goes to, if there have to be small offsets for so many bytes.
    fn near(&mut self, n: usize) -> (V, i32) {
        if self.at.1 + n > 240 {
            self.at = (self.here(), 0);
        }
        (self.at.0, self.at.1 as i32)
    }
    fn here(&mut self) -> V {
        if self.at.1 == 0 { self.at.0 } else { self.e(Op::AK(Alu::Add, self.at.1 as i64), &[self.at.0], Rep::Ptr) }
    }
    fn length(&mut self, p: V) -> V {
        let n = self.ld(Mt::W, p, abi::STR_LEN, Rep::I32);
        self.f.range.insert(n, (0, abi::MAX_LEN as i64));
        self.e(Op::Conv(Conv::Zext), &[n], Rep::I64)
    }
    /// Where a string's characters are. Only long ones share those of others.
    fn chars(&mut self, p: V, long: bool) -> V {
        if !long {
            return self.e(Op::AK(Alu::Add, abi::STR_DATA as i64), &[p], Rep::Ptr);
        }
        let r = self.ld(Mt::W, p, abi::STR_FROM, Rep::Ref);
        self.e(Op::PtrOf, &[r], Rep::Ptr)
    }
    /// Copies a string's characters, sixteen at a time.
    fn copy(&mut self, p: V, n: V, long: bool) {
        let (to, off) = self.near(16);
        let q = self.ld(Mt::Q, p, 0, Rep::Vec);
        self.e(Op::St(Mt::Q, off, Alias::Frozen), &[to, q], Rep::None);
        let to = self.here();
        if long {
            let (turn, next) = (self.block(false), self.block(false));
            let k = self.e(Op::I(16), &[], Rep::I64);
            let more = self.e(Op::CmpK(Cc::Gt, Rep::I64, 16), &[n], Rep::Bool);
            self.branch(more, turn, next);
            self.b = turn;
            let i = self.e(Op::Phi, &[k], Rep::I64);
            let [from, out] = [p, to].map(|x| self.e(Op::A(Alu::Add), &[x, i], Rep::Ptr));
            let q = self.ld(Mt::Q, from, 0, Rep::Vec);
            self.e(Op::St(Mt::Q, 0, Alias::Frozen), &[out, q], Rep::None);
            let i2 = self.e(Op::AK(Alu::Add, 16), &[i], Rep::I64);
            self.f.insts[i as usize].a.push(i2);
            let more = self.e(Op::Cmp(Cc::Lt, Rep::I64), &[i2, n], Rep::Bool);
            self.branch(more, turn, next);
            self.b = next;
        }
        let end = self.e(Op::A(Alu::Add), &[to, n], Rep::Ptr);
        self.at = (end, 0);
    }
    fn text(&mut self, t: &[u8], from: Option<V>) {
        if let (Some(s), true) = (from, t.len() > SHORT) {
            let (p, n) = (self.e(Op::PtrOf, &[s], Rep::Ptr), self.e(Op::I(t.len() as i64), &[], Rep::I64));
            // It's in the image, with its characters.
            let p = self.chars(p, false);
            return self.copy(p, n, true);
        }
        let mut k = 0;
        while k < t.len() {
            let left = t.len() - k;
            let (to, off) = self.near(16);
            if let (Some(s), true) = (from, left > 8) {
                let p = self.e(Op::PtrOf, &[s], Rep::Ptr);
                let q = self.ld(Mt::Q, p, abi::STR_DATA + k as u32, Rep::Vec);
                self.e(Op::St(Mt::Q, off, Alias::Frozen), &[to, q], Rep::None);
                self.at.1 += left.min(16);
                k += 16;
                continue;
            }
            let mut w = [0; 8];
            w[..left.min(8)].copy_from_slice(&t[k..k + left.min(8)]);
            let x = i64::from_le_bytes(w);
            let (m, x) = if left > 4 { (Mt::D, self.e(Op::I(x), &[], Rep::I64)) } else { (Mt::W, self.e(Op::I(x as i32 as i64), &[], Rep::I32)) };
            self.e(Op::St(m, off, Alias::Frozen), &[to, x], Rep::None);
            self.at.1 += left.min(8);
            k += 8;
        }
    }
}

/// Adds the other parts of a join to the text that is its first.
fn append(f: &mut Func, facts: &Facts, j: V, s: State, room: &mut i64) -> State {
    let b = f.rpo().into_iter().find(|&b| f.b(b).insts.contains(&j)).unwrap();
    let i = f.b(b).insts.iter().position(|&v| v == j).unwrap();
    let next = f.cut(b, i);
    f.bm(next).insts.remove(0);
    let (cold, handler, pos) = (f.b(b).cold, f.b(b).handler, f.insts[j as usize].pos);
    let mut w = Writer { f, b, pos, handler, slow: 0, at: (s.to, 0) };
    w.slow = w.block(true);
    let mut args = w.f.args(j)[1..].to_vec();
    let mut parts: Vec<Part> = vec![];
    for x in &mut args {
        if w.f.rep(*x) == Rep::Loose {
            // Whatever has no representation of its own is made a string first.
            *x = w.e(Op::Join, &[*x], Rep::Ref);
        }
        let known = if let &Op::I(at) = w.f.op(*x) { facts.im.narrow(at).filter(|_| w.f.rep(*x) == Rep::Ref) } else { None };
        if let (Some(t), Some(Part::Text(old, from))) = (known, parts.last_mut()) {
            old.extend(t);
            *from = None;
            continue;
        }
        parts.push(match (w.f.rep(*x), known) {
            (_, Some(t)) => Part::Text(t.to_vec(), Some(*x)),
            (Rep::I32, _) => Part::Int(*x),
            (Rep::F64, _) => Part::Num(*x),
            _ if w.f.op(*x) == &Op::Char => {
                let c = w.f.args(*x)[0];
                Part::Code(c, super::narrow(w.f, c))
            }
            _ => match (Cut::of(w.f, *x), narrow(w.f, facts, *x, 4)) {
                (Some(c), _) => Part::Cut(c),
                (_, Some(n)) if n <= SHORT => Part::Narrow(*x, n),
                _ => Part::Any(*x),
            },
        });
    }
    // The runtime gets characters by their numbers too, so that nobody makes strings of them.
    let whole: Vec<Option<V>> = args.iter().map(|&x| (w.f.rep(x) == Rep::Ref && w.f.op(x) == &Op::Char).then(|| w.f.args(x)[0])).collect();
    let mut ways: Vec<State> = vec![];
    // Code that is long, or that rarely runs, leaves everything to the runtime.
    *room -= 12 + 6 * parts.len() as i64;
    if cold || *room < 0 {
        w.f.bm(w.b).term = Term::Jmp(w.slow);
        w.f.add_edge(w.b, w.slow);
    } else {
        // One more than all of it, so that nothing fits where there's no room at all.
        let (mut most, mut t) = (1, s.to);
        let mut long: FxHashMap<V, (V, V)> = Default::default();
        let mut cuts = vec![];
        for p in &parts {
            match p {
                Part::Cut(c) => {
                    let (ok, d, n) = c.find(&mut |op, a, rep| w.e(op, a, rep));
                    let fine = w.e(Op::CmpK(Cc::Ge, Rep::I32, 0), &[n], Rep::Bool);
                    let ok = w.e(Op::A(Alu::And), &[ok, fine], Rep::Bool);
                    w.check(ok);
                    let n = w.e(Op::Conv(Conv::Zext), &[n], Rep::I64);
                    cuts.push((d, n));
                    t = w.e(Op::A(Alu::Add), &[t, n], Rep::Ptr);
                }
                Part::Text(t, _) => most += t.len(),
                Part::Narrow(_, n) => most += n,
                Part::Int(_) => most += 11,
                Part::Num(_) => most += 40,
                Part::Code(c, sure) => {
                    most += 1;
                    if !sure {
                        let ok = w.e(Op::CmpK(Cc::Lo, Rep::I32, 256), &[*c], Rep::Bool);
                        w.check(ok);
                    }
                }
                Part::Any(x) => {
                    if !long.contains_key(x) {
                        let p = w.e(Op::PtrOf, &[*x], Rep::Ptr);
                        let shape = w.ld(Mt::W, p, abi::H_SHAPE, Rep::I32);
                        let ok = w.e(Op::CmpK(Cc::Eq, Rep::I32, abi::shape::STR1 as i64), &[shape], Rep::Bool);
                        w.check(ok);
                        let (n, d) = (w.length(p), w.chars(p, true));
                        long.insert(*x, (d, n));
                    }
                    t = w.e(Op::A(Alu::Add), &[t, long[x].1], Rep::Ptr);
                }
            }
        }
        let t = w.e(Op::AK(Alu::Add, most as i64), &[t], Rep::Ptr);
        let fits = w.e(Op::Cmp(Cc::Lo, Rep::I64), &[t, s.end], Rep::Bool);
        w.check(fits);
        let mut cuts = cuts.into_iter();
        for p in &parts {
            match p {
                Part::Cut(..) => {
                    let (d, n) = cuts.next().unwrap();
                    w.copy(d, n, true);
                }
                Part::Text(t, from) => w.text(t, *from),
                Part::Narrow(x, n) => {
                    let p = w.e(Op::PtrOf, &[*x], Rep::Ptr);
                    let k = w.length(p);
                    let p = w.chars(p, false);
                    w.copy(p, k, *n > 16);
                }
                Part::Any(x) => w.copy(long[x].0, long[x].1, true),
                Part::Code(c, _) => {
                    let (to, off) = w.near(1);
                    w.e(Op::St(Mt::U8, off, Alias::Frozen), &[to, *c], Rep::None);
                    w.at.1 += 1;
                }
                Part::Int(x) | Part::Num(x) => {
                    let rt = if matches!(p, Part::Int(_)) { Rt::put_int } else { Rt::put_num };
                    let to = w.here();
                    w.at = (w.e(Op::CallRt(rt), &[to, *x], Rep::Ptr), 0);
                }
            }
        }
        let to = w.here();
        w.f.bm(w.b).term = Term::Jmp(next);
        w.f.add_edge(w.b, next);
        ways.push(State { to, ..s });
    }
    w.b = w.slow;
    for (x, p) in args.iter_mut().zip(&whole) {
        if let &Some(c) = p {
            let c = w.e(Op::Conv(Conv::Zext), &[c], Rep::I64);
            *x = w.e(Op::AK(Alu::Or, abi::TAG_CODE as i64), &[c], Rep::Loose);
        } else if w.f.op(*x) == &Op::CallRt(Rt::str_slice) {
            // Usually nothing else needs it, and then it's only made here.
            let a = w.f.args(*x).to_vec();
            *x = w.e(Op::CallRt(Rt::str_slice), &a, Rep::Ref);
        }
    }
    leave(w.f, w.b, &args, pos);
    let n = w.e(Op::I(args.len() as i64), &[], Rep::I32);
    let object = w.e(Op::CallRt(Rt::text_add), &[s.object, s.to, n], Rep::Ref);
    let vm = w.e(Op::VmPtr(0), &[], Rep::Ptr);
    let [to, end] = [0, 8].map(|k| w.e(Op::Ld(Mt::D, (abi::vm::TEXT + k) as i32, Alias::Vm), &[vm], Rep::Ptr));
    w.f.bm(w.b).term = Term::Jmp(next);
    w.f.add_edge(w.b, next);
    ways.push(State { object, to, end });
    let mut phi = |rep: Rep, get: fn(&State) -> V| {
        let v = w.f.inst(Op::Phi, ways.iter().map(get).collect(), rep, 0);
        w.f.bm(next).insts.insert(0, v);
        v
    };
    State { object: phi(Rep::Ref, |s| s.object), to: phi(Rep::Ptr, |s| s.to), end: phi(Rep::Ptr, |s| s.end) }
}
