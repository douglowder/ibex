//! Runs small loops four turns at a time, with one test for all four.
//!
//! In a loop of a few instructions, counting and testing is most of the work, and the processor takes no more than one
//! jump back per cycle. The turns stay in order, so nothing else changes: only the tests between them go, because the
//! one before the group has already shown that all four turns will run.

use super::copy::mend;
use super::loops::before;
use crate::ir::*;
use rustc_hash::FxHashMap;
use smallvec::smallvec;

const TURNS: i64 = 4;
/// More instructions than this keep the processor busy without help.
const LONGEST: usize = 10;

struct Plan {
    turn: V,
    next: V,
    test: V,
    step: i64,
    /// The loop goes on while `next` is below this.
    limit: Result<V, i64>,
    out: B,
}

pub fn run(f: &mut Func) -> bool {
    let mut room = f.room();
    let l = Loops::new(f, &Dom::new(f));
    let tops: Vec<B> = (0..l.header.len()).filter(|&i| l.blocks[i].len() == 1).map(|i| l.header[i]).collect();
    let mut any = false;
    for b in tops {
        let size = f.b(b).insts.len() * TURNS as usize;
        let Some(p) = plan(f, b).filter(|_| size <= room) else { continue };
        let l = Loops::new(f, &Dom::new(f));
        let i = l.header.iter().position(|&h| h == b).unwrap();
        let Some(entry) = before(f, &l, i) else { continue };
        if build(f, b, entry, &p) {
            room -= size;
            any = true;
        }
    }
    any
}

fn plan(f: &Func, b: B) -> Option<Plan> {
    let k = f.b(b);
    let Term::Br(test, x, y) = k.term else { return None };
    if k.cold || x == y || !k.insts.contains(&test) {
        return None;
    }
    let fixed = |v: V| !k.insts.contains(&v);
    let (c, next, limit) = match (f.op(test), f.args(test)) {
        (&Op::CmpK(c, Rep::I32, n), &[j]) => (c, j, Err(n)),
        (&Op::Cmp(c, Rep::I32), &[j, n]) if fixed(n) => (c, j, Ok(n)),
        (&Op::Cmp(c, Rep::I32), &[n, j]) if fixed(n) => (c.swap(), j, Ok(n)),
        _ => return None,
    };
    let limit = match (if x == b { c } else { c.negate(false) }, limit) {
        (Cc::Lt, n) => n,
        (Cc::Le, Err(n)) => Err(n.checked_add(1).filter(|&n| n <= i32::MAX as i64)?),
        _ => return None,
    };
    let &Op::AK(Alu::Add, step) = f.op(next) else { return None };
    let turn = f.args(next)[0];
    let back = k.preds.iter().position(|&p| p == b)?;
    if !(1..=64).contains(&step) || f.op(turn) != &Op::Phi || fixed(turn) || fixed(next) || f.args(turn)[back] != next || f.rep(turn) != Rep::I32 {
        return None;
    }
    // Nothing that can call, allocate or fail, and nothing that takes longer than the instructions do together.
    let work: Vec<V> = k.insts.iter().copied().filter(|&v| f.op(v) != &Op::Phi && v != next && v != test).collect();
    let simple = |v: V| pure(f.op(v)) && !f.op(v).calls() || matches!(f.op(v), Op::Ld(..) | Op::LdX(..) | Op::St(..) | Op::StX(..));
    if work.is_empty() || work.len() > LONGEST || !work.iter().all(|&v| simple(v)) {
        return None;
    }
    // Where each turn has to wait for the one before, there's nothing to gain: how long that is, from a value at the top
    // round to the one that takes its place.
    let round = |phi: V| {
        let mut after: FxHashMap<V, u32> = [(phi, 0)].into_iter().collect();
        for &v in k.insts.iter().filter(|&&v| f.op(v) != &Op::Phi) {
            let takes = match f.op(v) {
                Op::FA(_) | Op::F1(_) | Op::A(Alu::Mul) | Op::AK(Alu::Mul, _) | Op::Conv(Conv::I2F | Conv::L2F | Conv::F2I | Conv::F2L | Conv::JsI32) => 3,
                Op::A(Alu::Div | Alu::Rem) | Op::AK(Alu::Div | Alu::Rem, _) | Op::Ld(..) | Op::LdX(..) => 4,
                _ => 1,
            };
            if let Some(&t) = f.args(v).iter().filter_map(|x| after.get(x)).max() {
                after.insert(v, t + takes);
            }
        }
        after.get(&f.args(phi)[back]).copied().unwrap_or(0)
    };
    let slow = k.insts.iter().take_while(|&&v| f.op(v) == &Op::Phi).any(|&v| round(v) > 2);
    (!slow).then(|| Plan { turn, next, test, step, limit, out: if x == b { y } else { x } })
}

/// Puts a loop of whole groups before the old one, which runs the turns that are left.
fn build(f: &mut Func, b: B, entry: B, p: &Plan) -> bool {
    let old = f.b(b).clone();
    let (k, back) = (old.preds.iter().position(|&q| q == entry).unwrap(), old.preds.iter().position(|&q| q == b).unwrap());
    let start = f.args(p.turn)[k];
    let last = p.step * (TURNS - 1);
    let turns = if let (Some(a), Err(n)) = (f.int(start), p.limit) { Some((n - a + p.step - 1).div_euclid(p.step).max(1)) } else { None };
    if turns.is_some_and(|n| n < 2 * TURNS) || p.limit.is_err_and(|n| n - last < i32::MIN as i64) {
        return false;
    }
    let (w, rest) = (f.block(), f.block());
    f.bm(w).handler = old.handler;
    f.bm(rest).handler = old.handler;
    // What each value of the loop is by now.
    let mut now: FxHashMap<V, V> = Default::default();
    let phis: Vec<V> = old.insts.iter().copied().take_while(|&v| f.op(v) == &Op::Phi).collect();
    let keep = |f: &mut Func, v: V, x: V| {
        if let Some(&r) = f.range.get(&v) {
            f.range.insert(x, r);
        }
    };
    for &v in &phis {
        let init = f.args(v)[k];
        let x = f.push(w, Op::Phi, &[init], f.rep(v), 0);
        keep(f, v, x);
        now.insert(v, x);
    }
    let tops: Vec<V> = phis.iter().map(|v| now[v]).collect();
    let turn = now[&p.turn];
    let val = |now: &FxHashMap<V, V>, v: V| now.get(&v).copied().unwrap_or(v);
    for n in 1..=TURNS {
        for &v in &old.insts[phis.len()..] {
            if v == p.test {
                continue;
            }
            let i = f.insts[v as usize].clone();
            let (op, a) = if v == p.next { (Op::AK(Alu::Add, p.step * n), smallvec![turn]) } else { (i.op, i.a.iter().map(|&x| val(&now, x)).collect()) };
            let x = f.inst(op, a, i.rep, i.pos);
            f.bm(w).insts.push(x);
            keep(f, v, x);
            now.insert(v, x);
        }
        let round: Vec<V> = phis.iter().map(|&v| val(&now, f.args(v)[back])).collect();
        if n == TURNS {
            tops.iter().zip(&round).for_each(|(&t, &x)| f.insts[t as usize].a.push(x));
        }
        // After the last turn, the values at the top are still those of that turn: this is where the loop was left.
        if n < TURNS {
            phis.iter().zip(round).for_each(|(&v, x)| { now.insert(v, x); });
        }
    }
    let next = now[&p.next];
    // Would the last turn of a group that starts here still run?
    let wide = p.limit.ok().map(|n| {
        let n = f.push(entry, Op::Conv(Conv::Sext), &[n], Rep::I64, 0);
        f.push(entry, Op::AK(Alu::Add, -last), &[n], Rep::I64, 0)
    });
    let enough = |f: &mut Func, b: B, t: V| match (p.limit, wide) {
        (Ok(_), Some(n)) => {
            let t = f.push(b, Op::Conv(Conv::Sext), &[t], Rep::I64, 0);
            f.push(b, Op::Cmp(Cc::Lt, Rep::I64), &[t, n], Rep::Bool, 0)
        }
        (l, _) => f.push(b, Op::CmpK(Cc::Lt, Rep::I32, l.unwrap_err() - last), &[t], Rep::Bool, 0),
    };
    let (more, first) = (enough(f, w, next), enough(f, entry, start));
    f.bm(w).term = Term::Br(more, w, rest);
    f.bm(w).preds = smallvec![entry, w];
    f.bm(entry).term = Term::Br(first, w, b);
    f.bm(rest).preds = smallvec![w];
    if turns.is_some_and(|n| n % TURNS == 0) {
        f.bm(rest).term = Term::Jmp(p.out);
    } else {
        let left = match p.limit {
            Ok(n) => f.push(rest, Op::Cmp(Cc::Lt, Rep::I32), &[next, n], Rep::Bool, 0),
            Err(n) => f.push(rest, Op::CmpK(Cc::Lt, Rep::I32, n), &[next], Rep::Bool, 0),
        };
        f.bm(rest).term = Term::Br(left, b, p.out);
        f.bm(b).preds.push(rest);
        for &v in &phis {
            let x = val(&now, f.args(v)[back]);
            f.insts[v as usize].a.push(x);
        }
    }
    let at = f.b(p.out).preds.iter().position(|&q| q == b).unwrap();
    f.bm(p.out).preds.push(rest);
    for v in f.b(p.out).insts.clone() {
        if f.op(v) != &Op::Phi {
            break;
        }
        let x = f.args(v)[at];
        f.insts[v as usize].a.push(x);
    }
    // Whatever is used afterwards comes from one loop or the other.
    let mut fix: FxHashMap<V, Repair> = Default::default();
    for &v in old.insts.iter().filter(|&&v| f.rep(v) != Rep::None && v != p.test) {
        let mut r = Repair::new(f.rep(v));
        r.ends.insert(b, v);
        r.ends.insert(w, now[&v]);
        fix.insert(v, r);
    }
    mend(f, fix, |x| x == b || x == w);
    true
}
