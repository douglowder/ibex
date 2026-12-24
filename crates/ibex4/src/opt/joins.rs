//! Text that is made only to become part of other text isn't made at all: its parts become parts of the other.

use crate::ir::*;
use ibex4_abi as abi;

/// The most parts that one text can have, well below what argument lists have room for.
const MOST: usize = 48;

/// Leaves parts of a text where the runtime looks for them.
pub fn leave(f: &mut Func, b: B, parts: &[V], pos: u32) {
    let vm = f.push(b, Op::VmPtr(0), &[], Rep::Ptr, pos);
    for (i, &x) in parts.iter().enumerate() {
        let (m, tag) = match f.rep(x) {
            Rep::I32 => (Mt::D, abi::TAG_INT),
            Rep::Ref => (Mt::D, abi::TAG_REF),
            Rep::F64 => (Mt::F64, 0),
            _ => (Mt::D, 0),
        };
        let mut x = x;
        if tag != 0 {
            let w = f.push(b, Op::Conv(Conv::Zext), &[x], Rep::I64, pos);
            x = f.push(b, Op::AK(Alu::Or, tag as i64), &[w], Rep::Loose, pos);
        }
        f.push(b, Op::St(m, (abi::vm::ARGS + 8 * i as u32) as i32, Alias::Vm), &[vm, x], Rep::None, pos);
    }
}

/// The most ways to a block that get a join of their own.
const WAYS: usize = 6;

/// `s + (c ? a : b)` adds whichever it is where that would be made, if it's a text of parts itself.
fn split(f: &mut Func) {
    let mut any = false;
    let n = uses(f);
    let d = Dom::new(f);
    for &b in &d.order {
        let k = f.b(b);
        if !(2..=WAYS).contains(&k.preds.len()) || f.catches(b) || k.preds.iter().any(|&p| d.pos[p as usize] >= d.pos[b as usize]) {
            continue;
        }
        let list = k.insts.clone();
        let phis = list.iter().take_while(|&&v| f.op(v) == &Op::Phi).count();
        let Some(j) = list.iter().position(|&v| f.op(v) == &Op::Join) else { continue };
        let (v, args) = (list[j], f.args(list[j]).to_vec());
        let once = |x: V| n.get(x as usize) == Some(&1);
        let made = |x: V| list[..phis].contains(&x) && once(x) && f.args(x).iter().any(|&y| matches!(f.op(y), Op::Join | Op::Char) && once(y));
        // The join moves ahead of what comes before it in this block.
        let moves = list[phis..j].iter().all(|&v| pure(f.op(v)) || matches!(f.op(v), Op::Ld(..))) && !args.iter().any(|x| list[phis..].contains(x));
        if !moves || !args.iter().any(|&x| made(x)) {
            continue;
        }
        let mut new = Args::new();
        for i in 0..f.b(b).preds.len() {
            let mut p = f.b(b).preds[i];
            if f.b(p).term.succs().len() > 1 {
                let nth = f.b(b).preds[..i].iter().filter(|&&q| q == p).count();
                let k = f.b(p).term.succs().iter().enumerate().filter(|x| *x.1 == b).nth(nth).unwrap().0;
                p = f.split_edge(p, k);
            }
            let a: Vec<V> = args.iter().map(|x| if list[..phis].contains(x) { f.args(*x)[i] } else { *x }).collect();
            new.push(f.push(p, Op::Join, &a, Rep::Ref, f.insts[v as usize].pos));
        }
        (f.insts[v as usize].op, f.insts[v as usize].a) = (Op::Phi, new);
        f.bm(b).insts.remove(j);
        f.bm(b).insts.insert(0, v);
        any = true;
    }
    // What the pieces met in would still count as a use of them.
    if any {
        sweep(f);
    }
}

pub fn run(f: &mut Func) {
    split(f);
    let n = uses(f);
    let d = Dom::new(f);
    let l = Loops::new(f, &d);
    let mut home = vec![NO_BLOCK; f.insts.len()];
    for &b in &d.order {
        for v in f.b(b).insts.clone() {
            home[v as usize] = b;
            if f.op(v) != &Op::Join {
                continue;
            }
            let old = f.insts[v as usize].a.clone();
            let mut new = Args::new();
            for (i, &x) in old.iter().enumerate() {
                let part = f.op(x) == &Op::Join
                    && n[x as usize] == 1
                    // What a loop finds ready each time shouldn't be made each time.
                    && l.of[b as usize].is_none_or(|i| l.contains(i, home[x as usize]))
                    && new.len() + f.args(x).len() + old.len() - i <= MOST;
                if part {
                    new.extend_from_slice(&f.insts[x as usize].a);
                } else {
                    new.push(x);
                }
            }
            f.insts[v as usize].a = new;
        }
    }
    sweep(f);
}
