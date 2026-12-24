//! Removes every `try` that makes no difference: around code that can't throw, or with a handler that only throws the
//! same thing again.

use super::effect::Facts;
use crate::ir::*;
use crate::rtsig::Rt;

pub fn run(f: &mut Func, facts: &Facts) -> bool {
    let mut any = false;
    loop {
        let order = f.rpo();
        let throws = |b: B| f.b(b).insts.iter().any(|&v| facts.of(f, v).changes(Alias::Vm));
        let idle = |h: B| rethrows(f, h) || !order.iter().any(|&b| f.b(b).handler == Some(h) && throws(b));
        let Some(h) = order.iter().copied().find(|&b| f.catches(b) && idle(b)) else { return any };
        let outer = f.b(h).handler;
        for b in order {
            let k = f.bm(b);
            if k.handler == Some(h) {
                k.handler = outer;
            }
            if let Term::Try(body, _) = k.term.clone() {
                if k.term == Term::Try(body, h) {
                    k.term = Term::Jmp(body);
                }
            }
        }
        f.cleanup();
        f.trivial_phis();
        any = true;
    }
}

/// Does a handler do nothing but throw what it caught?
fn rethrows(f: &Func, mut b: B) -> bool {
    let mut caught = vec![];
    loop {
        for &v in &f.b(b).insts {
            match f.op(v) {
                Op::CallRt(Rt::throw_value) => return caught.contains(&f.args(v)[0]),
                Op::Ld(Mt::D, off, Alias::Vm) if *off == ibex4_abi::vm::EXC as i32 => caught.push(v),
                Op::Ld(..) | Op::VmPtr(_) | Op::SlotLoad(_) | Op::Phi => {}
                op if op.constant() => {}
                _ => return false,
            }
        }
        let Term::Jmp(t) = f.b(b).term else { return false };
        b = t;
    }
}
