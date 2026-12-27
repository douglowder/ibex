//! Exact unsigned indices that have passed through a double.

use crate::ir::*;
use ibex4_abi as abi;
use rustc_hash::FxHashMap;

// See LLP 0038.018 §2 — success implies an exact signed index.
const _: () = assert!(abi::MAX_LEN <= i32::MAX as u32);

fn unsigned(f: &Func, x: V) -> Option<V> {
    if f.op(x) != &Op::Conv(Conv::L2F) { return None; }
    let w = f.args(x)[0];
    (f.op(w) == &Op::Conv(Conv::Zext)).then(|| f.args(w)[0]).filter(|&v| f.rep(v) == Rep::I32)
}

/// For bounds tests only, let missing values take the largest unsigned word.
/// All arrays are shorter than that. Other consumers still see the double.
fn word(f: &mut Func, x: V, at: &[B]) -> Option<V> {
    if let Some(v) = unsigned(f, x) { return Some(v); }
    if f.op(x) != &Op::Phi || f.rep(x) != Rep::F64 { return None; }
    let b = at[x as usize];
    if f.catches(b) || f.args(x).iter().any(|&v| unsigned(f, v).is_none() && !matches!(f.op(v), Op::Num(k) if k.get().is_nan())) { return None; }
    let pos = f.insts[x as usize].pos;
    let mut a = Args::new();
    for i in 0..f.args(x).len() {
        let p = f.b(b).preds[i];
        a.push(match unsigned(f, f.args(x)[i]) {
            Some(v) => v,
            None => f.push(p, Op::I(-1), &[], Rep::I32, pos),
        });
    }
    let w = f.inst(Op::Phi, a, Rep::I32, pos);
    f.bm(b).insts.insert(0, w);
    Some(w)
}

fn check(f: &Func, c: V) -> Option<(V, V, V)> {
    if f.op(c) != &Op::A(Alu::And) { return None; }
    let (eq, lt) = (f.args(c)[0], f.args(c)[1]);
    if f.op(eq) != &Op::Cmp(Cc::Eq, Rep::F64) { return None; }
    let (x, y) = (f.args(eq)[0], f.args(eq)[1]);
    if f.op(y) != &Op::Conv(Conv::I2F) { return None; }
    let i = f.args(y)[0];
    if f.op(i) != &Op::Conv(Conv::JsI32) || f.args(i) != [x] { return None; }
    let n = match *f.op(lt) {
        Op::Cmp(Cc::Hi, Rep::I32) if f.args(lt)[1] == i => f.args(lt)[0],
        Op::Cmp(Cc::Lo, Rep::I32) if f.args(lt)[0] == i => f.args(lt)[1],
        _ => return None,
    };
    if !matches!(*f.op(n), Op::Ld(Mt::W, off, Alias::ArrLen(_)) if off == abi::ARR_LEN as i32) { return None; }
    Some((x, i, n))
}

/// Keep the bounds tests independent. If n is odd, 2*x may be in range without 2*x+1.
/// Compare before doubling and use the low bits only for loads on the success edge.
pub fn run(f: &mut Func) -> bool {
    let mut at = vec![NO_BLOCK; f.insts.len()];
    for (b, block) in f.blocks.iter().enumerate() {
        for &v in &block.insts { at[v as usize] = b as B; }
    }
    let mut words = FxHashMap::default();
    let mut changed = false;
    for b in f.rpo() {
        let Term::Br(c, yes, no) = f.b(b).term else { continue };
        if f.b(yes).preds.as_slice() != [b] || f.b(b).cold || yes == no { continue; }
        let Some((x, i, n)) = check(f, c) else { continue };
        if f.op(x) != &Op::FA(Fpu::Add) { continue; }
        let (a, z) = (f.args(x)[0], f.args(x)[1]);
        let (v, second) = if a == z {
            (a, false)
        } else if matches!(f.op(z), Op::Num(k) if k.get() == 1.0) && f.op(a) == &Op::FA(Fpu::Add) && f.args(a)[0] == f.args(a)[1] {
            (f.args(a)[0], true)
        } else { continue };
        let loads: Vec<_> = f.b(yes).insts.iter().copied().filter(|&u| matches!(f.op(u), Op::LdX(_, Alias::Elem(_))) && f.args(u)[1] == i).collect();
        if loads.is_empty() { continue; }
        let Some(w) = *words.entry(v).or_insert_with(|| word(f, v, &at)) else { continue };
        let pos = f.insts[c as usize].pos;
        let t = if second { n } else { f.push(b, Op::AK(Alu::Add, 1), &[n], Rep::I32, pos) };
        let limit = f.push(b, Op::AK(Alu::Shr, 1), &[t], Rep::I32, pos);
        let test = f.push(b, Op::Cmp(Cc::Lo, Rep::I32), &[w, limit], Rep::Bool, pos);
        f.bm(b).term = Term::Br(test, yes, no);
        let j = f.push(b, Op::A(Alu::Add), &[w, w], Rep::I32, pos);
        let j = if second { f.push(b, Op::AK(Alu::Add, 1), &[j], Rep::I32, pos) } else { j };
        for u in loads { f.insts[u as usize].a[1] = j; }
        changed = true;
    }
    if changed { sweep(f); }
    changed
}

// See LLP 0038.018 §3 — speculate header access only.
/// The storage offset is in the header even when the array is empty.
/// Read it before the branch when the length was already read here.
/// Value numbering reuses the offset until an effect invalidates it.
pub fn storage(f: &mut Func) -> bool {
    let mut changed = false;
    for b in f.rpo() {
        let Term::Br(_, yes, _) = f.b(b).term else { continue };
        if f.b(yes).preds.as_slice() != [b] || f.b(b).cold { continue; }
        let Some(&v) = f.b(yes).insts.first() else { continue };
        let Op::Ld(Mt::W, off, Alias::ArrStore(k)) = *f.op(v) else { continue };
        if off != abi::ARR_STORE as i32 { continue; }
        if !f.b(b).insts.iter().any(|&u| matches!(*f.op(u), Op::Ld(Mt::W, off, Alias::ArrLen(j)) if off == abi::ARR_LEN as i32 && j == k) && f.args(v) == f.args(u)) { continue; }
        f.bm(yes).insts.remove(0);
        f.bm(b).insts.push(v);
        if let Some(&u) = f.b(yes).insts.first() && f.op(u) == &Op::PtrOf && f.args(u) == [v] {
            f.bm(yes).insts.remove(0);
            f.bm(b).insts.push(u);
        }
        changed = true;
    }
    changed
}

/// Does the word contain the low 32 bits of this wide value? The two additions can survive separately.
fn lower_half(f: &Func, word: V, x: V) -> bool {
    if f.op(word) == &Op::Conv(Conv::Low) { return f.args(word) == [x]; }
    let add = Op::A(Alu::Add);
    f.op(word) == &add && f.op(x) == &add && f.args(x).iter().zip(f.args(word)).all(|(&a, &b)|
        f.op(a) == &Op::Conv(Conv::Zext) && f.args(a) == [b])
}

pub(super) fn length(f: &Func, n: V) -> bool {
    matches!(*f.op(n), Op::Ld(Mt::W, off, Alias::ArrLen(_)) if off == abi::ARR_LEN as i32)
}

/// Recognize x == sign_extend(i) && i <u n, where i is the low word of x.
fn index(f: &Func, c: V) -> Option<(V, V)> {
    if f.op(c) != &Op::A(Alu::And) { return None; }
    let (eq, lt) = (f.args(c)[0], f.args(c)[1]);
    if f.op(eq) != &Op::Cmp(Cc::Eq, Rep::I64) { return None; }
    let (i, n) = match *f.op(lt) {
        Op::Cmp(Cc::Hi, Rep::I32) => (f.args(lt)[1], f.args(lt)[0]),
        Op::Cmp(Cc::Lo, Rep::I32) => (f.args(lt)[0], f.args(lt)[1]),
        _ => return None,
    };
    let (a, b) = (f.args(eq)[0], f.args(eq)[1]);
    let extends = |v| f.op(v) == &Op::Conv(Conv::Sext) && f.args(v) == [i];
    let x = if extends(a) { b } else if extends(b) { a } else { return None };
    if f.rep(x) != Rep::I64 || !lower_half(f, i, x) { return None; }
    let lengths = f.op(n) == &Op::Phi && !f.args(n).is_empty() && f.args(n).iter().all(|&v| length(f, v));
    (length(f, n) || lengths).then_some((x, n))
}

// See LLP 0038.020 §3 — every index below an array length fits a signed word.
pub fn wide(f: &mut Func) {
    let mut changed = false;
    for b in f.rpo() {
        let Term::Br(c, yes, no) = f.b(b).term else { continue };
        if f.b(b).cold { continue; }
        let Some((x, n)) = index(f, c) else { continue };
        let pos = f.insts[c as usize].pos;
        let len = f.push(b, Op::Conv(Conv::Zext), &[n], Rep::I64, pos);
        let test = f.push(b, Op::Cmp(Cc::Lo, Rep::I64), &[x, len], Rep::Bool, pos);
        f.bm(b).term = Term::Br(test, yes, no);
        changed = true;
    }
    if changed { sweep(f); }
}

// See LLP 0038.023 §2 — a successful unsigned comparison proves the upper bits are zero.
fn checked(f: &Func, mut b: B, i: V) -> Option<V> {
    if f.rep(i) != Rep::I32 || !matches!(f.op(i), Op::Conv(Conv::Low) | Op::A(Alu::Add)) { return None; }
    // Stay on a short, unambiguous chain. A join can also arrive from a miss.
    for _ in 0..12 {
        if b == 0 { break; }
        let &[p] = f.b(b).preds.as_slice() else { break };
        if let Term::Br(c, yes, no) = f.b(p).term
            && b == yes && yes != no
            && f.op(c) == &Op::Cmp(Cc::Lo, Rep::I64)
        {
            let (x, n) = (f.args(c)[0], f.args(c)[1]);
            if f.rep(x) == Rep::I64 && f.op(n) == &Op::Conv(Conv::Zext)
                && f.rep(f.args(n)[0]) == Rep::I32 && lower_half(f, i, x) {
                return Some(x);
            }
        }
        b = p;
    }
    None
}

pub fn addresses(f: &mut Func) {
    let mut changed = false;
    for b in f.rpo() {
        if f.b(b).cold { continue; }
        for j in 0..f.b(b).insts.len() {
            let v = f.b(b).insts[j];
            if matches!(f.op(v), Op::LdX(_, Alias::Elem(_)))
                && let Some(x) = checked(f, b, f.args(v)[1]) {
                f.insts[v as usize].a[1] = x;
                changed = true;
            }
        }
    }
    if changed { sweep(f); }
}
