//! Variables that are kept in a more general form than they need. A double that always holds integers is kept as an
//! integer, and an untyped value that is always a number, or always a reference, as just that. This is done where
//! something wants the simpler form back; the general one is then made only where that is what's wanted.

use super::simplify::bits_tag;
use crate::ir::*;
use ibex4_abi as abi;
use rustc_hash::FxHashMap;
use smallvec::smallvec;

/// What a phi gets from one side: a value in a simpler form, a constant (a whole number, or all the bits of an untyped
/// value), or what another phi holds.
#[derive(Clone, Copy)]
pub enum From {
    Value(V),
    Const(i64),
    Phi(V),
}

/// Returns whether anything changed.
pub fn run(f: &mut Func) -> bool {
    let order = f.rpo();
    change(f, &order, true) | change(f, &order, false) | looked_at(f, Conv::Low, Rep::I32) | looked_at(f, Conv::Low, Rep::Ref)
}

/// Untyped variables that are only ever looked at as doubles are kept as doubles.
pub fn doubles(f: &mut Func) -> bool {
    looked_at(f, Conv::Bits2F, Rep::F64)
}

/// Untyped variables that are only ever looked at in one way are kept as what that gives.
fn looked_at(f: &mut Func, how: Conv, rep: Rep) -> bool {
    let order = f.rpo();
    let mut group: FxHashMap<V, V> = Default::default();
    for &b in &order {
        let fits = |r: Rep| if rep == Rep::F64 { r == Rep::Any } else { general(r, true) };
        group.extend(f.b(b).insts.iter().filter(|&&v| f.op(v) == &Op::Phi && fits(f.rep(v))).map(|&v| (v, v)));
    }
    if group.is_empty() {
        return false;
    }
    let mut looked: Vec<V> = vec![];
    let mut lost: Vec<V> = order.iter().flat_map(|&b| f.b(b).term.uses()).collect();
    for &v in order.iter().flat_map(|&b| &f.b(b).insts) {
        match f.op(v) {
            Op::Conv(c) if *c == how && f.rep(v) == rep => looked.extend(f.args(v)),
            Op::Phi if group.contains_key(&v) => {}
            _ => lost.extend(f.args(v)),
        }
    }
    // Whatever something else needs as it is stays that way, and so does what goes into it.
    while let Some(v) = lost.pop() {
        if group.remove(&v).is_some() {
            lost.extend(f.args(v));
        }
    }
    if !looked.iter().any(|v| group.contains_key(v)) {
        return false;
    }
    let phis: Vec<(B, V)> = order.iter().flat_map(|&b| f.b(b).insts.iter().map(move |&v| (b, v))).filter(|x| group.contains_key(&x.1)).collect();
    for &(_, v) in &phis {
        group.insert(v, f.inst(Op::Phi, smallvec![], rep, f.insts[v as usize].pos));
    }
    for &(b, v) in &phis {
        let (preds, args) = (f.b(b).preds.clone(), f.args(v).to_vec());
        let a = args.into_iter().zip(preds).map(|(x, p)| match (group.get(&x), f.op(x)) {
            (Some(&y), _) => y,
            // Anything but a number is as good as NaN here.
            (_, &Op::I(k)) if rep == Rep::F64 => f.push(p, Op::Num(F::new(Some(f64::from_bits(k as u64)).filter(|n| !n.is_nan()).unwrap_or(f64::NAN))), &[], rep, 0),
            (_, &Op::I(k)) => f.push(p, Op::I(if rep == Rep::I32 { k as i32 as i64 } else { k as u32 as i64 }), &[], rep, 0),
            _ => f.push(p, Op::Conv(how), &[x], rep, 0),
        });
        let a = a.collect();
        f.insts[group[&v] as usize].a = a;
    }
    let mut to: FxHashMap<V, V> = Default::default();
    for &b in &order {
        for v in f.b(b).insts.clone() {
            if let (Op::Conv(c), Some(&y)) = (f.op(v), f.args(v).first().and_then(|x| group.get(x))) {
                if *c == how {
                    to.insert(v, y);
                }
            }
        }
        f.bm(b).insts.iter_mut().for_each(|v| *v = group.get(v).copied().unwrap_or(*v));
    }
    f.replace(&to);
    true
}

fn general(r: Rep, untyped: bool) -> bool {
    if untyped { matches!(r, Rep::Any | Rep::AnyI | Rep::Loose) } else { r == Rep::F64 }
}
/// The simpler form that a value was made from, if it was.
pub fn from(f: &Func, x: V, untyped: bool) -> Option<From> {
    let a = f.args(x);
    Some(match *f.op(x) {
        Op::Phi if general(f.rep(x), untyped) => From::Phi(x),
        Op::Conv(Conv::L2F | Conv::I2F) if !untyped => From::Value(a[0]),
        // Integers have no negative zero.
        Op::Num(n) if !untyped && n.get().fract() == 0.0 && n.get().abs() < 9e15 && n.0 != 1 << 63 => From::Const(n.get() as i64),
        Op::I(k) if untyped => From::Const(k),
        Op::Copy if untyped && general(f.rep(a[0]), true) => from(f, a[0], true)?,
        Op::Conv(Conv::F2Bits) if untyped => From::Value(a[0]),
        Op::AK(Alu::Or, k) if untyped && f.op(a[0]) == &Op::Conv(Conv::Zext) => {
            let y = f.args(a[0])[0];
            match (k as u64, f.rep(y)) {
                (abi::TAG_INT, Rep::I32) | (abi::TAG_REF, Rep::Ref) => From::Value(y),
                _ => return None,
            }
        }
        _ => return None,
    })
}
/// The simplest form that holds all of these.
fn both(a: Option<Rep>, b: Option<Rep>) -> Option<Rep> {
    match (a?, b?) {
        (a, b) if a == b => Some(a),
        (Rep::I32, Rep::I64) | (Rep::I64, Rep::I32) => Some(Rep::I64),
        (Rep::I32, Rep::F64) | (Rep::F64, Rep::I32) => Some(Rep::F64),
        _ => None,
    }
}

fn change(f: &mut Func, order: &[B], untyped: bool) -> bool {
    let mut phis: Vec<(B, V)> = vec![];
    for &b in order {
        phis.extend(f.b(b).insts.iter().filter(|&&v| f.op(v) == &Op::Phi && general(f.rep(v), untyped)).map(|&v| (b, v)));
    }
    // Phis that can be simpler, for now with those that depend on others that turn out not to be.
    let mut group: FxHashMap<V, V> = phis.iter().map(|p| (p.1, p.1)).collect();
    loop {
        let lost = |x: V| from(f, x, untyped).is_none_or(|x| matches!(x, From::Phi(p) if !group.contains_key(&p)));
        let bad: Vec<V> = group.keys().copied().filter(|&v| f.args(v).iter().any(|&x| lost(x))).collect();
        if bad.is_empty() {
            break;
        }
        bad.iter().for_each(|v| { group.remove(v); });
    }
    phis.retain(|p| group.contains_key(&p.1));
    // Those that feed each other change together, to the same form.
    for (_, v) in &phis {
        for &x in f.args(*v) {
            if let Some(From::Phi(x)) = from(f, x, untyped) {
                let (a, b) = (top(&group, *v), top(&group, x));
                group.insert(a, b);
            }
        }
    }
    let mut form: FxHashMap<V, Option<Rep>> = Default::default();
    for (_, v) in &phis {
        for &x in f.args(*v) {
            let r = match from(f, x, untyped).unwrap() {
                From::Phi(_) => continue,
                From::Value(y) => f.rep(y),
                From::Const(k) if !untyped => if k as i32 as i64 == k { Rep::I32 } else { Rep::I64 },
                From::Const(k) => match bits_tag(k) {
                    Tag::Int => Rep::I32,
                    Tag::Double => Rep::F64,
                    Tag::Ref => Rep::Ref,
                },
            };
            form.entry(top(&group, *v)).and_modify(|e| *e = both(*e, Some(r))).or_insert(Some(r));
        }
    }
    let mut wanted: Vec<V> = vec![];
    for &v in order.iter().flat_map(|&b| &f.b(b).insts) {
        let wants = match f.op(v) {
            Op::Conv(Conv::F2L | Conv::F2I | Conv::JsI32) => !untyped,
            Op::Conv(Conv::Low | Conv::Bits2F) | Op::Tag(_) | Op::CmpK(..) => untyped,
            _ => false,
        };
        if let Some(From::Phi(p)) = f.args(v).first().filter(|_| wants).and_then(|&x| from(f, x, untyped)) {
            if group.contains_key(&p) {
                wanted.push(top(&group, p));
            }
        }
    }
    let form = |v: V| form.get(&top(&group, v)).copied().flatten().filter(|_| wanted.contains(&top(&group, v)));
    phis.retain(|p| form(p.1).is_some());
    let new: FxHashMap<V, V> = phis.iter().map(|&(_, v)| (v, f.inst(Op::Phi, smallvec![], form(v).unwrap(), f.insts[v as usize].pos))).collect();
    let mut then: FxHashMap<V, V> = Default::default();
    for &(b, v) in &phis {
        let (preds, args, rep) = (f.b(b).preds.clone(), f.args(v).to_vec(), f.rep(new[&v]));
        let mut a = smallvec![];
        for (x, p) in args.into_iter().zip(preds) {
            a.push(match from(f, x, untyped).unwrap() {
                From::Phi(x) => new[&x],
                From::Value(x) if f.rep(x) == rep => x,
                From::Value(x) => f.push(p, Op::Conv(if rep == Rep::I64 { Conv::Sext } else { Conv::I2F }), &[x], rep, 0),
                From::Const(k) if rep == Rep::F64 => {
                    let n = if bits_tag(k) == Tag::Int { k as i32 as f64 } else { f64::from_bits(k as u64) };
                    f.push(p, Op::Num(F::new(n)), &[], rep, 0)
                }
                From::Const(k) if rep == Rep::Ref => f.push(p, Op::I(k as u32 as i64), &[], rep, 0),
                From::Const(k) => f.push(p, Op::I(if rep == Rep::I32 { k as i32 as i64 } else { k }), &[], rep, 0),
            });
        }
        f.insts[new[&v] as usize].a = a;
        // The old phi now makes the general form from the new one.
        let (op, x) = match rep {
            Rep::F64 => (Op::Conv(Conv::F2Bits), new[&v]),
            Rep::I32 if !untyped => (Op::Conv(Conv::I2F), new[&v]),
            Rep::I64 => (Op::Conv(Conv::L2F), new[&v]),
            _ => {
                let w = f.inst(Op::Conv(Conv::Zext), smallvec![new[&v]], Rep::I64, 0);
                then.insert(v, w);
                (Op::AK(Alu::Or, if rep == Rep::Ref { abi::TAG_REF } else { abi::TAG_INT } as i64), w)
            }
        };
        (f.insts[v as usize].op, f.insts[v as usize].a) = (op, smallvec![x]);
    }
    for &b in order {
        let list = std::mem::take(&mut f.bm(b).insts);
        let (old, stay): (Vec<V>, Vec<V>) = list.into_iter().partition(|v| new.contains_key(v));
        let n = stay.iter().take_while(|&&v| f.op(v) == &Op::Phi).count();
        let made = old.iter().flat_map(|v| then.get(v).copied().into_iter().chain([*v]));
        let k = f.bm(b);
        k.insts = stay[..n].iter().copied().chain(old.iter().map(|v| new[v])).chain(made).chain(stay[n..].iter().copied()).collect();
    }
    !phis.is_empty()
}
fn top(m: &FxHashMap<V, V>, mut v: V) -> V {
    while m[&v] != v {
        v = m[&v];
    }
    v
}
