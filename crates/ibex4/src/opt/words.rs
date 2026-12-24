//! Short texts are put together in registers. What `${x},${y}`, `'user:' + id` or `s.slice(i, j)` gives has a few
//! characters and often is a key that nothing looks at again. Up to fifteen characters are two words, which shifts put
//! together from the words of the parts. Digits come from a table, three at a time. What turns out to be longer, or needs
//! more than a byte for some character, is left to the runtime as before.
//!
//! If such a text is looked up in a table, its hash comes from the same registers, and entries are compared with them.
//! Then only a new key has to be made a string.
//!
//! @ref LLP 0038#7-the-compiler — text is built in place

use super::effect::Facts;
use super::sums;
use super::texts::{self, Cut};
use crate::ir::*;
use crate::rtsig::Rt;
use ibex4_abi as abi;
use rustc_hash::{FxHashMap, FxHashSet};
use smallvec::smallvec;

/// The most characters, one less than fit, because a zero follows them.
const MOST: i64 = 15;
/// Whole numbers from here on have more digits than are worth making here.
const LARGE: i64 = 1_000_000;

enum Part {
    /// Characters that are known now.
    Text(Vec<u8>),
    /// A whole number, what it can be, and how many digits it has at least.
    Int(V, i64, i64, i64),
    /// A number kept as a double. Most of those that end up in texts are whole.
    Num(V),
    /// A character by its number, and whether it's sure to take one byte.
    Code(V, bool),
    /// A string of at most so many characters, and whether that's sure and also that each takes one byte.
    Short(V, i64, bool),
    /// Up to eight characters of a string.
    Cut(Cut),
    /// A part that a character is put before or after until there are so many.
    Pad(Box<Part>, i64, u8, bool),
}
fn digits(n: i64) -> i64 {
    n.max(1).ilog10() as i64 + 1
}
impl Part {
    /// How many characters there are at least, and at most.
    fn size(&self) -> (i64, i64) {
        match self {
            Part::Text(t) => (t.len() as i64, t.len() as i64),
            &Part::Int(_, _, hi, least) => (least, digits(hi.min(LARGE - 1)).max(least)),
            Part::Num(_) => (1, digits(LARGE - 1)),
            Part::Code(..) => (1, 1),
            &Part::Short(_, most, _) => (0, most),
            Part::Cut(c) => c.size.map_or((0, 8), |n| (n, n)),
            &Part::Pad(ref p, n, ..) => (p.size().0.max(n), p.size().1.max(n)),
        }
    }
}

/// What a part of a text is, if it can be done here. Whatever is made only for it is noted in `inner`.
fn part(f: &Func, facts: &Facts, n: &[u32], x: V, inner: &mut Vec<V>) -> Option<Part> {
    let once = |x: V| n.get(x as usize) == Some(&1);
    if f.rep(x) == Rep::I32 {
        let (lo, hi) = sums::range(f, x, &mut 24);
        return (lo < LARGE && hi >= 0).then_some(Part::Int(x, lo, hi, digits(lo)));
    }
    match f.op(x) {
        _ if f.rep(x) == Rep::F64 => Some(Part::Num(x)),
        _ if f.rep(x) != Rep::Ref => None,
        Op::I(at) => facts.im.narrow(*at).filter(|t| t.len() as i64 <= MOST).map(|t| Part::Text(t.to_vec())),
        Op::Char => {
            let c = f.args(x)[0];
            Some(Part::Code(c, super::narrow(f, c)))
        }
        Op::Join if f.args(x).len() == 1 && once(x) => {
            inner.push(x);
            part(f, facts, n, f.args(x)[0], inner)
        }
        Op::CallRt(Rt::str_pad) if once(x) => {
            inner.push(x);
            pad(f, facts, n, x, inner)
        }
        Op::CallRt(Rt::str_slice) => {
            inner.extend(once(x).then_some(x));
            Cut::of(f, x).filter(|c| c.size.is_none_or(|n| n <= 8)).map(Part::Cut)
        }
        _ => match texts::narrow(f, facts, x, 4) {
            Some(n) => (n <= 8).then_some(Part::Short(x, n as i64, true)),
            None => Some(Part::Short(x, 8, false)),
        },
    }
}
fn pad(f: &Func, facts: &Facts, n: &[u32], x: V, inner: &mut Vec<V>) -> Option<Part> {
    let &[s, to, by, before] = f.args(x) else { return None };
    let (to, before) = (f.int(to)?, f.int(before)? != 0);
    let &[c] = facts.im.narrow(f.int(by)?)? else { return None };
    let p = part(f, facts, n, s, inner)?;
    let (least, most) = p.size();
    (most <= 8 && (1..=7 + least.min(1)).contains(&to)).then(|| Part::Pad(Box::new(p), to, c, before))
}

/// The text that a key for a table is, before it was made flat.
fn text(f: &Func, k: V) -> Option<V> {
    let arg = |v: V, ok: fn(&Op) -> bool| ok(f.op(v)).then(|| f.args(v)[0]);
    let r = arg(arg(k, |op| *op == Op::AK(Alu::Or, abi::TAG_REF as i64))?, |op| *op == Op::Conv(Conv::Zext))?;
    Some(arg(r, |op| *op == Op::CallRt(Rt::flat)).unwrap_or(r))
}

pub fn run(f: &mut Func, facts: &Facts) -> bool {
    let n = uses(f);
    let l = Loops::new(f, &Dom::new(f));
    let mut room = f.room() as i64;
    let mut list = vec![];
    let mut finds: FxHashMap<V, Vec<V>> = Default::default();
    let mut flats: FxHashMap<V, Vec<V>> = Default::default();
    // How many uses a value has that aren't rare.
    let mut used: FxHashMap<V, u32> = Default::default();
    for b in f.rpo() {
        f.b(b).term.uses().iter().filter(|_| !f.b(b).cold).for_each(|&x| *used.entry(x).or_default() += 1);
        for &v in &f.b(b).insts {
            let place = |i: usize| if f.op(v) == &Op::Phi { f.b(b).preds[i] } else { b };
            f.args(v).iter().enumerate().filter(|x| !f.b(place(x.0)).cold).for_each(|x| *used.entry(*x.1).or_default() += 1);
            if f.op(v) == &Op::CallRt(Rt::flat) {
                flats.entry(f.args(v)[0]).or_default().push(v);
            }
            // What rarely runs, or only once, isn't worth it.
            if f.b(b).cold || f.kind == FnKind::Main && l.of[b as usize].is_none() {
                continue;
            }
            match f.op(v) {
                Op::Join | Op::CallRt(Rt::str_pad | Rt::str_slice) => list.push((b, v)),
                Op::CallRt(Rt::map_find_text) => {
                    if let Some(x) = text(f, f.args(v)[3]) {
                        finds.entry(x).or_default().push(v);
                    }
                }
                _ => {}
            }
        }
    }
    let (mut within, mut gone, mut any): (FxHashSet<V>, FxHashMap<V, V>, bool) = Default::default();
    // The last ones come first. So what is made for one of them is still there, and what comes before it in its block.
    for (b, v) in list.into_iter().rev() {
        let mut inner = vec![];
        let parts: Option<Vec<Part>> = match f.op(v) {
            _ if within.contains(&v) || used.get(&v).is_none_or(|&n| n == 0) => None,
            Op::CallRt(Rt::str_slice) => Cut::of(f, v).filter(|c| c.size.is_none_or(|n| n <= MOST)).map(|_| vec![]),
            Op::Join => f.args(v).iter().map(|&x| part(f, facts, &n, x, &mut inner)).collect(),
            _ => pad(f, facts, &n, v, &mut inner).map(|p| vec![p]),
        };
        let Some(parts) = parts else { continue };
        // Strings that could be of any length probably have a few characters.
        let few: i64 = parts.iter().map(|p| if let Part::Short(_, _, false) | Part::Cut(..) = p { 4 } else { p.size().0 }).sum();
        let unsure = parts.iter().filter(|p| matches!(p, Part::Short(_, _, false) | Part::Cut(..))).count();
        room -= 16 + 12 * parts.len() as i64;
        if few > MOST || unsure > 3 || parts.len() > 8 || room < 0 {
            continue;
        }
        if f.op(v) == &Op::Join {
            // Slices are read where they are.
            f.args(v).iter().filter(|&&x| f.op(x) == &Op::CallRt(Rt::str_slice)).for_each(|x| *used.get_mut(x).unwrap() -= 1);
        }
        let keys = finds.remove(&v).unwrap_or_default();
        let (flat, words) = make(f, b, v, parts, &inner, !keys.is_empty());
        gone.extend(flats.remove(&v).into_iter().flatten().map(|x| (x, flat)));
        for x in keys {
            room -= 40;
            if let Some(w) = words.as_ref().filter(|_| room > 0) {
                probe(f, x, w);
            }
        }
        // Only this used them.
        inner.iter().for_each(|&x| (f.insts[x as usize].op, f.insts[x as usize].a) = (Op::I(abi::BLANK as i64), smallvec![]));
        within.extend(inner);
        any = true;
    }
    if any {
        f.replace(&gone);
        f.cleanup();
        f.trivial_phis();
        sweep(f);
    }
    any
}

/// So many bits, or a value that says how many.
#[derive(Clone, Copy)]
enum Bits {
    Are(i64),
    Val(V),
}
/// Characters in a word, the first one lowest, with zeros after the last. How many bits they take, and the least and the
/// most that could be.
struct Piece {
    word: V,
    bits: Bits,
    least: i64,
    most: i64,
}
/// The characters so far.
struct Sum {
    low: Option<V>,
    high: Option<V>,
    bits: Bits,
    least: i64,
    most: i64,
}

/// What is known of a text: its two words, its length and its hash. The hash is 0 if the runtime made it, and then the
/// others mean nothing.
#[derive(Clone, Copy)]
struct Words {
    low: V,
    high: Option<V>,
    size: V,
    hash: V,
}

struct Maker<'a> {
    f: &'a mut Func,
    b: B,
    pos: u32,
    handler: Option<B>,
    /// Where to go if something doesn't hold.
    slow: Option<B>,
}
impl Maker<'_> {
    fn e(&mut self, op: Op, a: &[V], rep: Rep) -> V {
        self.f.push(self.b, op, a, rep, self.pos)
    }
    fn a(&mut self, k: Alu, x: V, y: V) -> V {
        self.e(Op::A(k), &[x, y], Rep::I64)
    }
    fn k(&mut self, k: Alu, x: V, n: i64) -> V {
        self.e(Op::AK(k, n), &[x], Rep::I64)
    }
    fn int(&mut self, n: i64) -> V {
        self.e(Op::I(n), &[], Rep::I64)
    }
    fn long(&mut self, x: V) -> V {
        self.e(Op::Conv(Conv::Zext), &[x], Rep::I64)
    }
    fn block(&mut self, cold: bool) -> B {
        let b = self.f.block();
        let k = self.f.bm(b);
        (k.cold, k.handler) = (cold, self.handler);
        b
    }
    fn go(&mut self, to: B) {
        self.f.bm(self.b).term = Term::Jmp(to);
        self.f.add_edge(self.b, to);
    }
    fn branch(&mut self, c: V, yes: B, no: B) {
        self.f.bm(self.b).term = Term::Br(c, yes, no);
        self.f.add_edge(self.b, yes);
        self.f.add_edge(self.b, no);
    }
    /// Goes on only if this holds.
    fn check(&mut self, c: V) {
        let next = self.block(false);
        let slow = match self.slow {
            Some(b) => b,
            None => self.block(true),
        };
        self.slow = Some(slow);
        self.branch(c, next, slow);
        self.b = next;
    }
    fn below(&mut self, x: V, n: i64) -> V {
        self.e(Op::CmpK(Cc::Lo, self.f.rep(x), n), &[x], Rep::Bool)
    }
    fn ld(&mut self, m: Mt, p: V, off: u32, rep: Rep) -> V {
        self.e(Op::Ld(m, off as i32, Alias::Frozen), &[p], rep)
    }
    /// What the table says about a number below 1000: three digits, and how many bits of them are zeros at the start.
    fn three(&mut self, x: V) -> (V, V) {
        let r = self.e(Op::I(abi::DIGITS as i64), &[], Rep::Ref);
        let table = self.e(Op::PtrOf, &[r], Rep::Ptr);
        let t = self.e(Op::LdX(Mt::W, Alias::Frozen), &[table, x], Rep::I32);
        let zeros = self.e(Op::AK(Alu::Shr, 24), &[t], Rep::I32);
        self.f.range.insert(zeros, (0, 16));
        let word = self.e(Op::AK(Alu::And, 0xFF_FFFF), &[t], Rep::I32);
        (self.long(word), self.long(zeros))
    }
    /// The digits of such a number without zeros before them.
    fn first(&mut self, x: V) -> (V, V) {
        let (word, zeros) = self.three(x);
        let all = self.int(24);
        (self.a(Alu::Shr, word, zeros), self.a(Alu::Sub, all, zeros))
    }
    fn number(&mut self, x: V, lo: i64, hi: i64) -> (V, Bits) {
        if hi < 1000 {
            if lo < 0 {
                let ok = self.below(x, 1000.min(hi + 1));
                self.check(ok);
            }
            if hi < 10 {
                let c = self.e(Op::AK(Alu::Add, b'0' as i64), &[x], Rep::I32);
                return (self.long(c), Bits::Are(8));
            }
            let (word, bits) = self.first(x);
            return (word, Bits::Val(bits));
        }
        let mut ways = vec![];
        let met = self.block(false);
        if lo < 1000 {
            let (short, long) = (self.block(false), self.block(false));
            let few = self.below(x, 1000);
            self.branch(few, short, long);
            self.b = short;
            ways.push(self.first(x));
            self.go(met);
            self.b = long;
        }
        if lo < 0 || hi >= LARGE {
            let ok = self.below(x, LARGE);
            self.check(ok);
        }
        let q = self.e(Op::AK(Alu::Div, 1000), &[x], Rep::I32);
        self.f.range.insert(q, (0, LARGE / 1000 - 1));
        let r = self.e(Op::AK(Alu::Rem, 1000), &[x], Rep::I32);
        self.f.range.insert(r, (0, 999));
        let ((head, m), (tail, _)) = (self.first(q), self.three(r));
        let tail = self.a(Alu::Shl, tail, m);
        ways.push((self.a(Alu::Or, head, tail), self.k(Alu::Add, m, 24)));
        self.go(met);
        self.b = met;
        let (words, sizes): (Vec<V>, Vec<V>) = ways.into_iter().unzip();
        let [word, bits] = [words, sizes].map(|a| self.e(Op::Phi, &a, Rep::I64));
        (word, Bits::Val(bits))
    }
    /// Goes on only if a double is a whole number that is small enough, which is a part of its own.
    fn whole(&mut self, p: Part) -> Part {
        match p {
            Part::Num(x) => {
                let n = self.e(Op::Conv(Conv::F2L), &[x], Rep::I64);
                // -0 is written like 0.
                if !self.f.range.contains_key(&x) {
                    let y = self.e(Op::Conv(Conv::L2F), &[n], Rep::F64);
                    let ok = self.e(Op::Cmp(Cc::Eq, Rep::F64), &[x, y], Rep::Bool);
                    self.check(ok);
                }
                let ok = self.below(n, LARGE);
                self.check(ok);
                let n = self.e(Op::Conv(Conv::Low), &[n], Rep::I32);
                self.f.range.insert(n, (0, LARGE - 1));
                Part::Int(n, 0, LARGE - 1, 1)
            }
            Part::Pad(p, to, c, before) => Part::Pad(Box::new(self.whole(*p)), to, c, before),
            p => p,
        }
    }
    fn pieces(&mut self, p: &Part) -> Vec<Piece> {
        let (least, most) = p.size();
        let (least, most) = (8 * least, 8 * most);
        match *p {
            Part::Text(ref t) => t
                .chunks(8)
                .map(|c| {
                    let mut w = [0; 8];
                    w[..c.len()].copy_from_slice(c);
                    let n = 8 * c.len() as i64;
                    Piece { word: self.int(i64::from_le_bytes(w)), bits: Bits::Are(n), least: n, most: n }
                })
                .collect(),
            Part::Num(_) => unreachable!(),
            Part::Int(x, lo, hi, _) => {
                let (word, bits) = self.number(x, lo, hi);
                vec![Piece { word, bits, least, most }]
            }
            Part::Code(c, sure) => {
                if !sure {
                    let ok = self.below(c, 256);
                    self.check(ok);
                }
                vec![Piece { word: self.long(c), bits: Bits::Are(8), least, most }]
            }
            Part::Short(x, _, sure) => {
                let p = self.e(Op::PtrOf, &[x], Rep::Ptr);
                if !sure {
                    let shape = self.ld(Mt::W, p, abi::H_SHAPE, Rep::I32);
                    let ok = self.e(Op::CmpK(Cc::Eq, Rep::I32, abi::shape::STR1 as i64), &[shape], Rep::Bool);
                    self.check(ok);
                }
                let n = self.ld(Mt::W, p, abi::STR_LEN, Rep::I32);
                if !sure {
                    let ok = self.e(Op::CmpK(Cc::Ls, Rep::I32, most / 8), &[n], Rep::Bool);
                    self.check(ok);
                }
                // One this short has its characters behind its header, with zeros after them.
                let (n, word) = (self.long(n), self.ld(Mt::D, p, abi::STR_DATA, Rep::I64));
                vec![Piece { word, bits: Bits::Val(self.k(Alu::Shl, n, 3)), least, most }]
            }
            Part::Cut(c) => {
                let (d, n) = self.cut(c, 8);
                let word = self.ld(Mt::D, d, 0, Rep::I64);
                let bits = self.k(Alu::Shl, n, 3);
                // A shift by 64 is none at all.
                let (some, all) = (self.first_bits(word, bits), self.e(Op::CmpK(Cc::Eq, Rep::I64, 64), &[bits], Rep::Bool));
                vec![Piece { word: self.e(Op::Sel, &[all, word, some], Rep::I64), bits: Bits::Val(bits), least, most }]
            }
            Part::Pad(ref p, to, c, before) => {
                let x = self.pieces(p).pop().unwrap_or(Piece { word: NO, bits: Bits::Are(0), least: 0, most: 0 });
                let word = if x.word == NO { self.int(0) } else { x.word };
                let bits = self.value(x.bits);
                let fill = i64::from_le_bytes([c; 8]);
                // So many bits are missing.
                let (all, none) = (self.int(8 * to), self.int(0));
                let gap = self.a(Alu::Sub, all, bits);
                let full = self.e(Op::CmpK(Cc::Lt, Rep::I64, 0), &[gap], Rep::Bool);
                let gap = self.e(Op::Sel, &[full, none, gap], Rep::I64);
                let word = if before {
                    let (ones, up) = (self.int(-1), self.a(Alu::Shl, word, gap));
                    let there = self.a(Alu::Shl, ones, gap);
                    let there = self.k(Alu::Xor, there, -1);
                    let more = self.k(Alu::And, there, fill);
                    self.a(Alu::Or, up, more)
                } else {
                    // What would go beyond the end is cut off first.
                    let (some, wide) = (self.int(if to < 8 { fill & ((1 << (8 * to)) - 1) } else { fill }), self.e(Op::CmpK(Cc::Lt, Rep::I64, 64), &[bits], Rep::Bool));
                    let more = self.a(Alu::Shl, some, bits);
                    let more = if to < 8 { self.k(Alu::And, more, (1 << (8 * to)) - 1) } else { more };
                    let more = self.e(Op::Sel, &[wide, more, none], Rep::I64);
                    self.a(Alu::Or, word, more)
                };
                vec![Piece { word, bits: Bits::Val(self.a(Alu::Add, bits, gap)), least, most }]
            }
        }
    }
    /// Where a part of a string is, and how many characters it has. There can be only so many.
    fn cut(&mut self, c: Cut, most: i64) -> (V, V) {
        let (mut ok, d, n) = c.find(&mut |op, a, rep| self.e(op, a, rep));
        if c.size.is_none() {
            let few = self.e(Op::CmpK(Cc::Ls, Rep::I32, most), &[n], Rep::Bool);
            ok = self.e(Op::A(Alu::And), &[ok, few], Rep::Bool);
        }
        self.check(ok);
        (d, self.long(n))
    }
    /// Characters of a string on their own: the string of one or none, or else what up to fifteen are in two words.
    fn alone(&mut self, c: Cut, key: bool, next: B) -> (V, Option<Words>, Sum) {
        let (d, n) = self.cut(c, MOST);
        let (one, more) = (self.block(false), self.block(false));
        let few = self.e(Op::CmpK(Cc::Lt, Rep::I64, 2), &[n], Rep::Bool);
        self.branch(few, one, more);
        self.b = one;
        let (c, none) = (self.ld(Mt::U8, d, 0, Rep::I32), self.e(Op::CmpK(Cc::Eq, Rep::I64, 0), &[n], Rep::Bool));
        let (x, blank) = (self.e(Op::Char, &[c], Rep::Ref), self.e(Op::I(abi::BLANK as i64), &[], Rep::Ref));
        let x = self.e(Op::Sel, &[none, blank, x], Rep::Ref);
        let words = key.then(|| {
            let (low, size, zero) = (self.long(c), self.e(Op::I(1), &[], Rep::I32), self.e(Op::I(0), &[], Rep::I32));
            let hash = self.hash(size, low, None);
            // The empty text is left to the runtime.
            Words { low, high: None, size, hash: self.e(Op::Sel, &[none, zero, hash], Rep::I32) }
        });
        self.go(next);
        self.b = more;
        let (low, high) = (self.ld(Mt::D, d, 0, Rep::I64), self.ld(Mt::D, d, 8, Rep::I64));
        let (bits, zero, long) = (self.k(Alu::Shl, n, 3), self.int(0), self.e(Op::CmpK(Cc::Ge, Rep::I64, 8), &[n], Rep::Bool));
        let (a, b) = (self.first_bits(low, bits), self.first_bits(high, bits));
        let (low, high) = (self.e(Op::Sel, &[long, low, a], Rep::I64), self.e(Op::Sel, &[long, b, zero], Rep::I64));
        (x, words, Sum { low: Some(low), high: Some(high), bits: Bits::Val(bits), least: 16, most: 8 * MOST })
    }
    /// So many of a word's lowest bits, fewer than 64.
    fn first_bits(&mut self, x: V, n: V) -> V {
        let ones = self.int(-1);
        let over = self.a(Alu::Shl, ones, n);
        self.a(Alu::AndNot, x, over)
    }
    fn value(&mut self, n: Bits) -> V {
        match n {
            Bits::Are(n) => self.int(n),
            Bits::Val(v) => v,
        }
    }
    fn or(&mut self, old: Option<V>, x: V) -> Option<V> {
        Some(old.map_or(x, |y| self.a(Alu::Or, y, x)))
    }
    fn add(&mut self, s: &mut Sum, p: Piece) {
        match s.bits {
            Bits::Are(n) if n >= 64 => {
                let w = self.k(Alu::Shl, p.word, n - 64);
                s.high = self.or(s.high, w);
            }
            Bits::Are(n) => {
                let w = self.k(Alu::Shl, p.word, n);
                s.low = self.or(s.low, w);
                if n > 0 && n + p.most > 64 {
                    let w = self.k(Alu::Shr, p.word, 64 - n);
                    s.high = self.or(s.high, w);
                }
            }
            Bits::Val(n) => {
                // Only the low six bits of the distance count.
                let w = self.a(Alu::Shl, p.word, n);
                if s.most + p.most <= 64 {
                    s.low = self.or(s.low, w);
                } else if s.least >= 64 {
                    s.high = self.or(s.high, w);
                } else {
                    // The part that goes beyond the first word. All of it stays there if nothing is before it.
                    let (half, back) = (self.k(Alu::Shr, p.word, 1), self.k(Alu::Xor, n, 63));
                    let mut over = self.a(Alu::Shr, half, back);
                    let mut w = w;
                    if s.most >= 64 {
                        let (past, zero) = (self.e(Op::CmpK(Cc::Ge, Rep::I64, 64), &[n], Rep::Bool), self.int(0));
                        over = self.e(Op::Sel, &[past, w, over], Rep::I64);
                        w = self.e(Op::Sel, &[past, zero, w], Rep::I64);
                    }
                    s.low = self.or(s.low, w);
                    s.high = self.or(s.high, over);
                }
            }
        }
        s.bits = match (s.bits, p.bits) {
            (Bits::Are(a), Bits::Are(b)) => Bits::Are(a + b),
            (Bits::Are(k), Bits::Val(v)) | (Bits::Val(v), Bits::Are(k)) => Bits::Val(self.k(Alu::Add, v, k)),
            (Bits::Val(a), Bits::Val(b)) => Bits::Val(self.a(Alu::Add, a, b)),
        };
        s.least += p.least;
        s.most += p.most;
    }
    /// The hash of a text of so many bytes, as `abi::hash` makes it.
    fn hash(&mut self, n: V, low: V, high: Option<V>) -> V {
        let (n, k) = (self.long(n), self.int(abi::HASH_STEP as i64));
        let step = |m: &mut Self, h: V, w: V| {
            let x = m.a(Alu::Xor, h, w);
            let (a, b) = (m.a(Alu::Mul, x, k), m.a(Alu::High, x, k));
            m.a(Alu::Xor, a, b)
        };
        let h = self.k(Alu::Shl, n, 1);
        let h = self.k(Alu::Xor, h, abi::hash_start(0, false) as i64);
        let mut h = step(self, h, low);
        if let Some(w) = high {
            let (more, two) = (step(self, h, w), self.e(Op::CmpK(Cc::Gt, Rep::I64, 8), &[n], Rep::Bool));
            h = self.e(Op::Sel, &[two, more, h], Rep::I64);
        }
        let h = self.e(Op::Conv(Conv::Low), &[h], Rep::I32);
        let h = self.e(Op::AK(Alu::Or, i32::MIN as i64), &[h], Rep::I32);
        self.f.range.insert(h, (i32::MIN as i64, -1));
        h
    }
    /// A string of these characters, and what is known of it if it's a key.
    fn string(&mut self, s: Sum, key: bool) -> (V, Option<Words>) {
        let bits = self.value(s.bits);
        if s.most > 8 * MOST {
            let ok = self.e(Op::CmpK(Cc::Le, Rep::I64, 8 * MOST), &[bits], Rep::Bool);
            self.check(ok);
        }
        // There's only one string of each character.
        if s.least < 16 {
            let ok = self.e(Op::CmpK(Cc::Ge, Rep::I64, 16), &[bits], Rep::Bool);
            self.check(ok);
        }
        let zero = self.int(0);
        let (low, high) = (s.low.unwrap_or(zero), (s.most >= 64).then_some(s.high.unwrap_or(zero)));
        let n = self.k(Alu::Shr, bits, 3);
        let size = self.e(Op::Conv(Conv::Low), &[n], Rep::I32);
        self.f.range.insert(size, ((s.least / 8).max(2), (s.most / 8).min(MOST)));
        // Nobody knows the hash yet otherwise.
        let hash = if key { self.hash(size, low, high) } else { self.e(Op::I(0), &[], Rep::I32) };
        let a: Vec<V> = [low].into_iter().chain(high).chain([size, hash]).collect();
        (self.e(Op::Short(high.is_some()), &a, Rep::Ref), key.then_some(Words { low, high, size, hash }))
    }
}
/// No value.
const NO: V = V::MAX;

/// Makes a text here if that can be done, or else by a call. Gives the string made flat, and if it's a key what is known.
fn make(f: &mut Func, b: B, v: V, parts: Vec<Part>, inner: &[V], key: bool) -> (V, Option<Words>) {
    let i = f.b(b).insts.iter().position(|&x| x == v).unwrap();
    let next = f.cut(b, i);
    let (handler, pos) = (f.b(b).handler, f.insts[v as usize].pos);
    let mut m = Maker { f, b, pos, handler, slow: None };
    let mut ways = Args::new();
    let mut known: Vec<Option<Words>> = vec![];
    let parts: Vec<Part> = parts.into_iter().map(|p| m.whole(p)).collect();
    // One digit is one of the strings that exist already.
    let parts = match parts[..] {
        [Part::Int(x, lo, hi, _)] if lo < 10 => {
            let (one, more) = (m.block(false), if lo < 0 || hi > 9 { Some(m.block(false)) } else { None });
            match more {
                Some(more) => {
                    let c = m.below(x, 10);
                    m.branch(c, one, more);
                }
                None => m.go(one),
            }
            m.b = one;
            let c = m.e(Op::AK(Alu::Add, b'0' as i64), &[x], Rep::I32);
            ways.push(m.e(Op::Char, &[c], Rep::Ref));
            known.push(key.then(|| {
                let (low, size) = (m.long(c), m.e(Op::I(1), &[], Rep::I32));
                Words { low, high: None, size, hash: m.hash(size, low, None) }
            }));
            m.go(next);
            m.b = more.unwrap_or(NO_BLOCK);
            // Unless it's below zero, there are two digits or more here.
            if more.is_some() { vec![Part::Int(x, if lo < 0 { lo } else { 10 }, hi, 2)] } else { vec![] }
        }
        _ => parts,
    };
    if m.b != NO_BLOCK {
        let mut s = Sum { low: None, high: None, bits: Bits::Are(0), least: 0, most: 0 };
        if let Some(c) = Cut::of(m.f, v) {
            let (x, words, sum) = m.alone(c, key, next);
            ways.push(x);
            known.push(words);
            s = sum;
        }
        for p in &parts {
            for x in m.pieces(p) {
                m.add(&mut s, x);
            }
        }
        let (r, words) = m.string(s, key);
        ways.push(r);
        known.push(words);
        m.go(next);
    }
    let mut flat = ways.clone();
    if let Some(slow) = m.slow {
        m.b = slow;
        let x = again(&mut m, v, inner, true);
        ways.push(x);
        flat.push(m.e(Op::CallRt(Rt::flat), &[x], Rep::Ref));
        known.push(None);
        m.go(next);
    }
    // It keeps its place as the first instruction after all this.
    (f.insts[v as usize].op, f.insts[v as usize].a) = (Op::Phi, ways);
    // What a way doesn't know is 0.
    let mut meet = |a: Vec<Option<V>>, rep: Rep| {
        let zero = f.push(b, Op::I(0), &[], rep, pos);
        let x = f.inst(Op::Phi, a.into_iter().map(|x| x.unwrap_or(zero)).collect(), rep, pos);
        f.bm(next).insts.insert(0, x);
        x
    };
    let flat = meet(flat.into_iter().map(Some).collect(), Rep::Ref);
    let two = known.iter().flatten().any(|w| w.high.is_some());
    let words = key.then(|| Words {
        low: meet(known.iter().map(|w| Some(w.as_ref()?.low)).collect(), Rep::I64),
        high: two.then(|| meet(known.iter().map(|w| w.as_ref()?.high).collect(), Rep::I64)),
        size: meet(known.iter().map(|w| Some(w.as_ref()?.size)).collect(), Rep::I32),
        hash: meet(known.iter().map(|w| Some(w.as_ref()?.hash)).collect(), Rep::I32),
    });
    (flat, words)
}
/// Looks for a text in a table without a string of it: `find` is a call of the runtime that does it.
fn probe(f: &mut Func, find: V, w: &Words) {
    let (b, i) = f.rpo().into_iter().find_map(|b| Some((b, f.b(b).insts.iter().position(|&v| v == find)?))).unwrap();
    let next = f.cut(b, i);
    let (handler, pos, a) = (f.b(b).handler, f.insts[find as usize].pos, f.args(find).to_vec());
    let (table, mask) = (a[0], a[1]);
    let mut m = Maker { f, b, pos, handler, slow: None };
    let [look, head, some, same, found, on, other] = [false, false, false, false, false, false, true].map(|cold| m.block(cold));
    let known = m.e(Op::CmpK(Cc::Lt, Rep::I32, 0), &[w.hash], Rep::Bool);
    m.branch(known, look, other);
    m.b = look;
    let i = m.e(Op::A(Alu::And), &[w.hash, mask], Rep::I32);
    let buckets = m.e(Op::AK(Alu::Add, abi::TABLE_BUCKETS as i64), &[table], Rep::Ptr);
    let first = m.e(Op::LdX(Mt::W, Alias::Keys), &[buckets, i], Rep::I32);
    let none = m.e(Op::I(0), &[], Rep::Ref);
    m.go(head);
    // One entry after the other that has the same place, until there are none left.
    m.b = head;
    let at = m.e(Op::Phi, &[first, first], Rep::I32);
    let end = m.e(Op::CmpK(Cc::Eq, Rep::I32, 0), &[at], Rep::Bool);
    m.branch(end, next, some);
    m.b = some;
    let at64 = m.long(at);
    let p = m.e(Op::A(Alu::Add), &[table, at64], Rep::Ptr);
    // Which entry comes next, and this one's hash.
    let more = m.e(Op::Ld(Mt::D, abi::ENTRY_NEXT as i32, Alias::Keys), &[p], Rep::I64);
    let (theirs, ours) = (m.k(Alu::Shr, more, 32), m.long(w.hash));
    let eq = m.e(Op::Cmp(Cc::Eq, Rep::I64), &[theirs, ours], Rep::Bool);
    m.branch(eq, same, on);
    m.b = on;
    let next_at = m.e(Op::Conv(Conv::Low), &[more], Rep::I32);
    m.go(head);
    m.f.insts[at as usize].a[1] = next_at;
    // Different texts hardly ever have the same hash.
    m.b = same;
    let key = m.e(Op::Ld(Mt::D, 0, Alias::Keys), &[p], Rep::Loose);
    let mut ok = m.e(Op::Tag(Tag::Ref), &[key], Rep::Bool);
    let r = m.e(Op::Conv(Conv::Low), &[key], Rep::Ref);
    let q = m.e(Op::PtrOf, &[r], Rep::Ptr);
    let shape = m.ld(Mt::W, q, abi::H_SHAPE, Rep::I32);
    let (size, low) = (m.ld(Mt::W, q, abi::STR_LEN, Rep::I32), m.ld(Mt::D, q, abi::STR_DATA, Rep::I64));
    let narrow = m.e(Op::CmpK(Cc::Eq, Rep::I32, abi::shape::STR1 as i64), &[shape], Rep::Bool);
    let mut tests = vec![narrow, m.e(Op::Cmp(Cc::Eq, Rep::I32), &[size, w.size], Rep::Bool), m.e(Op::Cmp(Cc::Eq, Rep::I64), &[low, w.low], Rep::Bool)];
    if let Some(x) = w.high {
        // Behind a string of up to seven characters there's something else.
        let high = m.ld(Mt::D, q, abi::STR_LAST, Rep::I64);
        let (eq, one) = (m.e(Op::Cmp(Cc::Eq, Rep::I64), &[high, x], Rep::Bool), m.e(Op::CmpK(Cc::Lt, Rep::I32, 8), &[w.size], Rep::Bool));
        tests.push(m.e(Op::A(Alu::Or), &[eq, one], Rep::Bool));
    }
    for x in tests {
        ok = m.e(Op::A(Alu::And), &[ok, x], Rep::Bool);
    }
    m.branch(ok, found, other);
    m.b = found;
    let e = m.e(Op::RefOf, &[p], Rep::Ref);
    m.f.range.insert(e, (40, u32::MAX as i64));
    m.go(next);
    m.b = other;
    let slow = m.e(Op::CallRt(Rt::map_find_text), &a, Rep::Ref);
    m.go(next);
    (f.insts[find as usize].op, f.insts[find as usize].a) = (Op::Phi, smallvec![none, e, slow]);
}
/// Makes something the way it was made before, with what was made only for it.
fn again(m: &mut Maker, x: V, inner: &[V], whole: bool) -> V {
    if !whole && !inner.contains(&x) {
        return x;
    }
    let (op, rep) = (m.f.op(x).clone(), m.f.rep(x));
    let a: Vec<V> = m.f.args(x).to_vec().into_iter().map(|y| again(m, y, inner, false)).collect();
    m.e(op, &a, rep)
}
