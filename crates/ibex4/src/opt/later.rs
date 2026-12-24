//! What only rare paths use is worked out there, so that the usual path neither computes it nor keeps it in a register.

use crate::ir::*;
use crate::rtsig::Rt;
use rustc_hash::FxHashMap;
use smallvec::{SmallVec, smallvec};

/// The most places that one computation may move to.
const MOST: usize = 4;

/// A use of a value: the instruction and which argument it is, or a block whose end uses it.
type Use = Result<(V, usize), B>;
/// Where a value is needed: somewhere in a block, or on the way from the first block to the second, by its nth edge.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    In(B),
    On(B, usize),
}

struct Later<'a> {
    f: &'a mut Func,
    home: Vec<B>,
    uses: Vec<SmallVec<[Use; 4]>>,
    depth: Vec<u32>,
}

pub fn run(f: &mut Func) -> bool {
    if !f.blocks.iter().any(|b| b.cold) {
        return false;
    }
    let d = Dom::new(f);
    let l = Loops::new(f, &d);
    let mut s = Later { home: vec![NO_BLOCK; f.insts.len()], uses: vec![smallvec![]; f.insts.len()], depth: l.depth, f };
    for &b in &d.order {
        for v in s.f.b(b).insts.clone() {
            s.home[v as usize] = b;
            s.note(v, true);
        }
        for x in s.f.b(b).term.uses() {
            s.uses[x as usize].push(Err(b));
        }
    }
    let mut any = false;
    // Whatever uses a value is moved before the value itself, which can then follow.
    for &b in d.order.iter().rev().filter(|&&b| !s.f.b(b).cold).collect::<Vec<_>>() {
        for v in s.f.b(b).insts.clone().into_iter().rev() {
            if let Some(to) = s.places(b, v) {
                s.go(b, v, &to);
                any = true;
            }
        }
    }
    any
}

/// Can this be computed at any later time, with the same result?
fn free(f: &Func, v: V) -> bool {
    match f.op(v) {
        Op::A(_) | Op::AK(..) | Op::AShl(..) | Op::Cmp(..) | Op::CmpK(..) | Op::Not | Op::Sel | Op::Copy | Op::Conv(_) | Op::F1(_) | Op::FA(_) | Op::Tag(_) | Op::PtrOf | Op::RefOf | Op::Short(_) => true,
        Op::Ld(_, _, a) | Op::LdX(_, a) => *a == Alias::Frozen,
        Op::CallRt(r) => pure(&Op::CallRt(*r)) && !r.has('r') && *r != Rt::flat,
        _ => false,
    }
}

impl Later<'_> {
    /// Adds an instruction to the uses of what it uses, or takes it out.
    fn note(&mut self, v: V, add: bool) {
        for (i, &x) in self.f.args(v).iter().enumerate() {
            let list = &mut self.uses[x as usize];
            if add { list.push(Ok((v, i))) } else { list.retain(|u| *u != Ok((v, i))) }
        }
    }
    /// The rare places where a value is needed, if there are no others.
    fn places(&self, b: B, v: V) -> Option<Vec<Place>> {
        let mut out = vec![];
        if !free(self.f, v) || self.uses[v as usize].is_empty() {
            return None;
        }
        for &u in &self.uses[v as usize] {
            let p = match u {
                Err(c) => Place::In(c),
                Ok((w, i)) if self.f.op(w) == &Op::Phi => {
                    let s = self.home[w as usize];
                    let p = self.f.b(s).preds[i];
                    if self.f.b(p).cold { Place::In(p) } else { Place::On(s, i) }
                }
                Ok((w, _)) => Place::In(self.home[w as usize]),
            };
            let (Place::In(c) | Place::On(c, _)) = p;
            let edge = matches!(p, Place::On(s, i) if !matches!(self.f.b(self.f.b(s).preds[i]).term, Term::Try(..)));
            let cheap = !matches!(self.f.op(v), Op::CallRt(_) | Op::FA(_) | Op::F1(_) | Op::A(Alu::Div | Alu::Rem) | Op::AK(Alu::Div | Alu::Rem, _));
            if !self.f.b(c).cold || c == b || matches!(p, Place::On(..)) && !edge || self.depth[c as usize] > self.depth[b as usize] && !cheap {
                return None;
            }
            if !out.contains(&p) {
                out.push(p);
            }
        }
        (out.len() <= MOST).then_some(out)
    }
    /// Computes a value in these places in place of its own.
    fn go(&mut self, b: B, v: V, to: &[Place]) {
        let i = self.f.insts[v as usize].clone();
        let mut there: FxHashMap<B, V> = Default::default();
        for &p in to {
            let c = match p {
                Place::In(c) => c,
                Place::On(s, k) => {
                    let from = self.f.b(s).preds[k];
                    let before = self.f.b(s).preds[..k].iter().filter(|&&p| p == from).count();
                    let nth = self.f.b(from).term.succs().iter().enumerate().filter(|x| *x.1 == s).nth(before).unwrap().0;
                    let n = self.f.split_edge(from, nth);
                    self.depth.push(self.depth[s as usize]);
                    n
                }
            };
            let w = self.f.inst(i.op.clone(), i.a.clone(), i.rep, i.pos);
            if let Some(&r) = self.f.range.get(&v) {
                self.f.range.insert(w, r);
            }
            let at = self.f.b(c).insts.iter().take_while(|&&x| matches!(self.f.op(x), Op::Phi | Op::Caught)).count();
            self.f.bm(c).insts.insert(at, w);
            self.home.push(c);
            self.uses.push(smallvec![]);
            self.note(w, true);
            there.insert(c, w);
        }
        self.note(v, false);
        for u in std::mem::take(&mut self.uses[v as usize]) {
            let w = match u {
                Err(c) => {
                    let w = there[&c];
                    self.f.bm(c).term.map_uses(|x| if x == v { w } else { x });
                    w
                }
                Ok((user, k)) => {
                    let s = self.home[user as usize];
                    let w = there[&if self.f.op(user) == &Op::Phi { self.f.b(s).preds[k] } else { s }];
                    self.f.insts[user as usize].a[k] = w;
                    w
                }
            };
            self.uses[w as usize].push(u);
        }
        self.f.bm(b).insts.retain(|&x| x != v);
    }
}
