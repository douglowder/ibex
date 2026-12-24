//! Follows a branch in advance along each way that leads to it: when arriving from one place settles the answer, that
//! place jumps straight to where the branch would go.

use super::branch::tidy;
use super::copy::mend;
use super::fold;
use super::simplify::bits_tag;
use crate::ir::*;
use rustc_hash::FxHashMap;
use smallvec::smallvec;

/// A value known in advance, or only the kind of thing that an untyped one holds.
#[derive(Clone, Copy, PartialEq, Debug)]
enum K {
    I(i64),
    F(f64),
    T(Tag),
}
impl K {
    fn tag(self) -> Option<Tag> {
        match self {
            K::I(k) => Some(bits_tag(k)),
            K::T(t) => Some(t),
            K::F(_) => None,
        }
    }
}
fn known(f: &Func, v: V) -> Option<K> {
    match *f.op(v) {
        Op::I(n) => Some(K::I(n)),
        Op::Num(x) => Some(K::F(x.get())),
        Op::Conv(Conv::F2Bits) => Some(K::T(Tag::Double)),
        // What a number or a reference looks like among untyped values.
        Op::AK(Alu::Or, k) if k as u32 == 0 && f.rep(v).untyped() && f.op(f.args(v)[0]) == &Op::Conv(Conv::Zext) => Some(K::T(bits_tag(k))),
        _ => None,
    }
}
/// The result of an instruction, given what is known of its arguments.
fn eval(f: &Func, v: V, a: &[Option<K>]) -> Option<K> {
    let bit = |b: bool| Some(K::I(b as i64));
    let rep = f.rep(v);
    let nan = |x: &Option<K>| matches!(x, Some(K::F(n)) if n.is_nan());
    match (f.op(v), a) {
        (_, []) => known(f, v),
        // Things of different kinds differ, whatever they are. Two numbers can be equal all the same.
        (Op::Cmp(c @ (Cc::Eq | Cc::Ne), r), [Some(x), Some(y)]) if r.untyped() && x.tag() != y.tag() && (x.tag() == Some(Tag::Ref) || y.tag() == Some(Tag::Ref)) => bit(*c == Cc::Ne),
        (Op::CmpK(c @ (Cc::Eq | Cc::Ne), r, k), [Some(K::T(t))]) if r.untyped() && bits_tag(*k) != *t => bit(*c == Cc::Ne),
        (Op::Tag(t), [Some(K::T(u))]) => bit(t == u),
        // One operand that isn't a number settles any comparison.
        (Op::Cmp(c, r), [x, y]) if r.float() && (nan(x) || nan(y)) => bit(fold::ftest(*c, f64::NAN, f64::NAN)),
        (Op::Cmp(c, _), [Some(K::F(x)), Some(K::F(y))]) => bit(fold::ftest(*c, *x, *y)),
        (Op::Cmp(c, r), [Some(K::I(x)), Some(K::I(y))]) => bit(fold::test(*c, *r, *x, *y)),
        (Op::CmpK(c, r, k), [Some(K::I(x))]) => bit(fold::test(*c, *r, *x, *k)),
        (Op::Not, [Some(K::I(x))]) => bit(*x == 0),
        (Op::Copy, [Some(K::I(n))]) => Some(K::I(fold::norm(rep, *n))),
        (Op::A(Alu::And), [Some(K::I(0)), _] | [_, Some(K::I(0))]) => Some(K::I(0)),
        (Op::A(Alu::Or), [Some(K::I(1)), _] | [_, Some(K::I(1))]) if rep == Rep::Bool => Some(K::I(1)),
        (Op::A(op), [Some(K::I(x)), Some(K::I(y))]) => fold::alu(*op, rep, *x, *y).map(K::I),
        (Op::AK(op, k), [Some(K::I(x))]) => fold::alu(*op, rep, *x, *k).map(K::I),
        (Op::FA(op), [Some(K::F(x)), Some(K::F(y))]) => Some(K::F(fold::fpu(*op, *x, *y))),
        (Op::F1(op), [Some(K::F(x))]) => Some(K::F(fold::fun(*op, *x))),
        (Op::Tag(t), [Some(K::I(k))]) => {
            let top = (*k as u64 >> 32) as u32;
            bit(match t {
                Tag::Ref => top == u32::MAX,
                Tag::Int => top == u32::MAX - 1,
                Tag::Double => top < u32::MAX - 1,
            })
        }
        (Op::Conv(c), [Some(K::I(n))]) => match c {
            Conv::I2F => Some(K::F(*n as i32 as f64)),
            Conv::Sext => Some(K::I(*n as i32 as i64)),
            Conv::Zext => Some(K::I(*n as u32 as i64)),
            Conv::Low => Some(K::I(fold::norm(rep, *n))),
            Conv::Bits2F => Some(K::F(f64::from_bits(*n as u64))),
            Conv::L2F => Some(K::F(*n as f64)),
            _ => None,
        },
        (Op::Conv(c), [Some(K::F(x))]) => match c {
            Conv::F2I => Some(K::I(*x as i32 as i64)),
            Conv::F2L => Some(K::I(*x as i64)),
            Conv::JsI32 => Some(K::I(fold::js_i32(*x) as i64)),
            Conv::F2Bits => Some(K::I(x.to_bits() as i64)),
            _ => None,
        },
        _ => None,
    }
}

pub fn run(f: &mut Func) -> bool {
    let mut any = false;
    // Each step removes one way into a block, or copies a small one, so a few times the size of the graph is plenty.
    for _ in 0..f.blocks.len() * 2 + 50 {
        tidy(f);
        let Some((b, k, t)) = find(f) else { break };
        shortcut(f, b, k, t);
        f.cleanup();
        f.trivial_phis();
        any = true;
    }
    any
}

/// A block, a way into it, and where its branch goes when it's entered that way.
fn find(f: &Func) -> Option<(B, usize, B)> {
    let d = Dom::new(f);
    let back = |p: B, b: B| d.pos[p as usize] >= d.pos[b as usize];
    for &b in &d.order {
        let k = f.b(b);
        if k.preds.len() < 2 || !matches!(k.term, Term::Br(..) | Term::Table(..)) {
            continue;
        }
        let outside = !k.insts.contains(&k.term.uses()[0]);
        if !outside && f.op(k.insts[0]) != &Op::Phi {
            continue;
        }
        if f.catches(b) {
            continue;
        }
        let price = |v: V| match f.op(v) {
            Op::Phi => 0,
            op if op.constant() => 0,
            Op::Poll => 2,
            op if op.calls() || matches!(op, Op::Alloc(_) | Op::Short(_)) => 100,
            _ => 1,
        };
        if k.insts.iter().map(|&v| price(v)).sum::<usize>() > 12 {
            continue;
        }
        let answer = |i: usize| {
            let mut here: FxHashMap<V, Option<K>> = Default::default();
            for &v in &k.insts {
                let x = if f.op(v) == &Op::Phi {
                    known(f, f.args(v)[i])
                } else {
                    let a: Vec<Option<K>> = f.args(v).iter().map(|x| here.get(x).copied().unwrap_or_else(|| known(f, *x))).collect();
                    eval(f, v, &a).or_else(|| known(f, v))
                };
                here.insert(v, x);
            }
            let u = k.term.uses()[0];
            let n = match here.get(&u) {
                Some(&Some(K::I(n))) => n,
                None => settled(f, k.preds[i], b, u)? as i64,
                _ => return None,
            };
            match &k.term {
                Term::Br(_, x, y) => Some(if n != 0 { *x } else { *y }),
                Term::Table(_, base, to, default) => usize::try_from(n - base).ok().and_then(|i| to.get(i).copied()).or(*default),
                _ => unreachable!(),
            }
        };
        // The top of a loop has to stay in one piece, unless every way into the loop goes past it. That's for loops
        // that keep track of where they are: with a counter, it would only take the first turn out of the loop.
        let ways: Vec<usize> = if k.preds.iter().any(|&p| back(p, b)) {
            let out: Vec<usize> = (0..k.preds.len()).filter(|&i| !back(k.preds[i], b)).collect();
            if state(f, k.term.uses()[0]) && out.iter().all(|&i| answer(i).is_some()) { out } else { continue }
        } else {
            (0..k.preds.len()).collect()
        };
        if let Some((i, to)) = ways.into_iter().find_map(|i| Some((i, answer(i)?))) {
            return Some((b, i, to));
        }
    }
    None
}

/// What a condition was on the way from `p` to `b`, if the way there depended on it.
fn settled(f: &Func, mut p: B, mut b: B, c: V) -> Option<bool> {
    for _ in 0..8 {
        if let Term::Br(d, x, y) = f.b(p).term {
            if c == d && x != y {
                return Some(x == b);
            }
        }
        let [q] = f.b(p).preds[..] else { return None };
        (p, b) = (q, p);
    }
    None
}

/// Does a value depend on nothing but which constants were chosen on the way?
fn state(f: &Func, v: V) -> bool {
    let (mut work, mut seen) = (vec![v], vec![]);
    while let Some(v) = work.pop() {
        if seen.contains(&v) || f.op(v).constant() {
            continue;
        }
        if seen.len() > 40 || !matches!(f.op(v), Op::Phi | Op::Copy | Op::Cmp(..) | Op::CmpK(..) | Op::Not | Op::A(Alu::And | Alu::Or)) {
            return false;
        }
        seen.push(v);
        work.extend_from_slice(f.args(v));
    }
    true
}

/// Sends the `k`th way into `b` through a copy of the block, and on to `to`.
fn shortcut(f: &mut Func, b: B, k: usize, to: B) {
    let p = f.b(b).preds[k];
    let n = f.block();
    let (cold, handler) = (f.b(p).cold || f.b(b).cold, f.b(b).handler);
    // Which of the edges between the same two blocks this is.
    let nth = f.b(b).preds[..k].iter().filter(|&&q| q == p).count();
    let mut i = 0;
    f.bm(p).term.map_succs(|s| {
        if s == b {
            i += 1;
            if i - 1 == nth {
                return n;
            }
        }
        s
    });
    let mut map: FxHashMap<V, V> = Default::default();
    let mut copy = vec![];
    let old = f.b(b).insts.clone();
    for &v in &old {
        if f.op(v) == &Op::Phi {
            map.insert(v, f.args(v)[k]);
            f.insts[v as usize].a.remove(k);
            continue;
        }
        let mut i = f.insts[v as usize].clone();
        i.a.iter_mut().for_each(|x| *x = map.get(x).copied().unwrap_or(*x));
        let w = f.inst(i.op, i.a, i.rep, i.pos);
        if let Some(&r) = f.range.get(&v) {
            f.range.insert(w, r);
        }
        copy.push(w);
        map.insert(v, w);
    }
    f.bm(b).preds.remove(k);
    // The target gets the values it would have had from `b`.
    let from = f.b(to).preds.iter().position(|&q| q == b).unwrap();
    for v in f.b(to).insts.clone() {
        if f.op(v) != &Op::Phi {
            break;
        }
        let x = f.args(v)[from];
        let x = map.get(&x).copied().unwrap_or(x);
        f.insts[v as usize].a.push(x);
    }
    f.bm(to).preds.push(n);
    let m = f.bm(n);
    (m.insts, m.preds, m.term, m.cold, m.handler) = (copy, smallvec![p], Term::Jmp(to), cold, handler);

    // Values made in the block now come from two places.
    let mut fix: FxHashMap<V, Repair> = Default::default();
    for &v in old.iter().filter(|&&v| f.rep(v) != Rep::None) {
        let mut r = Repair::new(f.rep(v));
        r.ends.insert(b, v);
        r.ends.insert(n, map[&v]);
        fix.insert(v, r);
    }
    mend(f, fix, |u| u == b || u == n);
}
