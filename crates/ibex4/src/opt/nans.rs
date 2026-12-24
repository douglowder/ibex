//! Typed arrays can hold NaNs with any bits, and some of those look like tagged values. What is loaded from one goes
//! through `Canon`, which replaces them with the ordinary NaN. This drops that where nothing could tell. Tagged values
//! are NaNs too, so in a calculation a missing element is as good as the `undefined` that it stands for.

use crate::ir::*;
use rustc_hash::FxHashMap;

pub fn run(f: &mut Func) {
    // These pass a NaN on as it is. Arithmetic gives the ordinary one, whatever went in.
    let on = |op: &Op| matches!(op, Op::Phi | Op::Copy | Op::Sel | Op::F1(Fun::Neg | Fun::Abs) | Op::Conv(Conv::Bits2F));
    let blind = |op: &Op| {
        on(op)
            || matches!(op, Op::Cmp(_, r) | Op::CmpK(_, r, _) if r.float())
            || matches!(op, Op::FA(_) | Op::F1(_) | Op::Conv(Conv::F2I | Conv::F2L | Conv::JsI32))
            || matches!(op, Op::St(Mt::Raw | Mt::F32, ..) | Op::StX(Mt::Raw | Mt::F32, _))
    };
    let numbers = |v: V| f.rep(v).float() || f.rep(v) == Rep::Any;
    let mut work: Vec<V> = vec![];
    for b in f.rpo() {
        for &v in f.b(b).insts.iter().filter(|&&v| !blind(f.op(v)) || on(f.op(v)) && !numbers(v)) {
            work.extend(f.args(v));
        }
        work.extend(f.b(b).term.uses());
    }
    let mut seen = vec![false; f.insts.len()];
    while let Some(v) = work.pop() {
        if numbers(v) && !std::mem::replace(&mut seen[v as usize], true) && on(f.op(v)) {
            work.extend(f.args(v));
        }
    }
    let mut drop: FxHashMap<V, V> = Default::default();
    let mut odd = false;
    let nan = |k: i64| f64::from_bits(k as u64).is_nan();
    for v in f.rpo().into_iter().flat_map(|b| &f.b(b).insts).copied().filter(|&v| !seen[v as usize]) {
        let a = f.args(v);
        match f.op(v) {
            Op::F1(Fun::Canon) => {
                odd = true;
                drop.insert(v, a[0]);
            }
            // `x`, or one NaN in place of another.
            Op::Sel if f.rep(v) == Rep::Any && f.int(a[1]).is_some_and(nan) => {
                if matches!(*f.op(a[0]), Op::CmpK(Cc::Eq, Rep::Any, k) if nan(k)) && f.args(a[0])[0] == a[2] {
                    odd = true;
                    drop.insert(v, a[2]);
                }
            }
            _ => {}
        }
    }
    f.odd_nans |= odd;
    f.replace(&drop);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Does a number from a typed array keep its `Canon` when it goes through these operations and into memory?
    fn stays(ops: &[Op], into: Mt) -> bool {
        let mut f = Func::new("f".into(), FnKind::Main);
        let p = f.push(0, Op::Param(0), &[], Rep::Ptr, 0);
        let mut x = f.push(0, Op::Ld(Mt::Raw, 0, Alias::Vm), &[p], Rep::F64, 0);
        for op in [Op::F1(Fun::Canon)].iter().chain(ops) {
            let a = [x, x];
            x = f.push(0, op.clone(), &a[..if matches!(op, Op::FA(_)) { 2 } else { 1 }], Rep::F64, 0);
        }
        f.push(0, Op::St(into, 8, Alias::Vm), &[p, x], Rep::None, 0);
        f.bm(0).term = Term::Ret(None);
        run(&mut f);
        verify(&f, "nans");
        let kept = f.b(0).insts.iter().any(|&v| f.args(v).iter().any(|&a| f.op(a) == &Op::F1(Fun::Canon)));
        assert_eq!(f.odd_nans, !kept);
        kept
    }
    #[test]
    fn only_where_the_bits_can_be_seen() {
        // Among tagged values, an unusual NaN would be taken for one. Negating keeps what makes it unusual.
        assert!(stays(&[], Mt::D));
        assert!(stays(&[Op::F1(Fun::Neg)], Mt::D));
        assert!(stays(&[Op::F1(Fun::Abs), Op::F1(Fun::Neg)], Mt::D));
        // Arithmetic gives the ordinary NaN, and typed arrays may hold any.
        assert!(!stays(&[Op::FA(Fpu::Add)], Mt::D));
        assert!(!stays(&[Op::F1(Fun::Neg), Op::F1(Fun::Sqrt)], Mt::D));
        assert!(!stays(&[], Mt::Raw));
        assert!(!stays(&[Op::F1(Fun::Neg)], Mt::F32));
    }
}
