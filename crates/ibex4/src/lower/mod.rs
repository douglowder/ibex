//! From the JavaScript-level form to the machine-level one. Each function becomes a new graph in which every
//! value has a machine format, chosen from its inferred type, and every operation is one the emitter knows.
//!
//! @ref LLP 0038#7-the-compiler — lowering reads types and homes; nothing after it needs them

mod adopt;
mod among;
mod arrays;
mod buffers;
mod builtins;
mod calls;
mod dates;
mod frozen;
mod iterate;
mod letters;
mod lists;
mod makers;
mod matches;
mod objects;
mod ops;
mod places;
mod private;
mod promises;
mod proxies;
mod streams;
mod tables;
mod text;

pub use calls::wrapper;
pub use objects::admits;
pub use ops::js_int;

use crate::builtins::Bi;
use crate::image::{Fixed, Image, Native};
use crate::infer::{Infer, OKind, Obj};
use crate::ir::*;
use crate::layout::*;
use crate::rtsig::Rt;
use crate::ty::*;
use ibex4_abi as abi;
use ibex4_abi::shape;
use rustc_hash::{FxHashMap, FxHashSet};
use smallvec::{SmallVec, smallvec};

pub const NONE: V = u32::MAX;

/// An argument: a value of the source program, or one that lowering made.
#[derive(Clone, Copy, Debug)]
enum Arg {
    Src(V),
    New(V),
    Undef,
}

pub struct Low<'a> {
    pub a: &'a Infer,
    pub l: &'a Layout,
    pub im: &'a mut Image,
    pub errors: Vec<(u32, String)>,
    f: FnId,
    src: &'a Func,
    out: Func,
    cur: B,
    dead: bool,
    /// The lowered form of each source value.
    val: Vec<V>,
    entry: FxHashMap<B, B>,
    /// The source block each new block came from.
    owner: Vec<B>,
    from: B,
    phis: Vec<(V, V, B)>,
    pos: u32,
    /// The instruction being lowered.
    now: V,
    uses: Vec<u32>,
    /// The first machine-level value made for the current instruction.
    first: V,
    /// Array-method calls that the call consuming their result computes in its own loop.
    fused: Vec<bool>,
    /// Loops and patterns that go over a string itself, not over an array of its characters.
    texts: FxHashSet<V>,
    /// Where strings that are parts of others come from: the whole string, and the two positions given to `slice`.
    cuts: FxHashMap<V, (V, V, V)>,
    /// The properties so far of objects that are made in one go.
    parts: FxHashMap<V, Vec<(Atom, Arg)>>,
    /// The built-in that is being called, if the instruction can call several.
    calling: Option<Bi>,
    /// Estimate a quotient only when the remainder is checked.
    estimate: bool,
    intrem: bool,
    /// Do places that read a property remember where it was?
    places: bool,
    /// Does the program check every type?
    check: bool,
    /// What values are known to be in the branch that is being made.
    narrowed: FxHashMap<V, &'a Ty>,
    /// For the names that a `for-in` loop goes over, the shape of the object that has them (see `vm::LISTS`).
    lists: FxHashMap<V, V>,
    /// Methods that are being read from values that aren't of some kind, or aren't without properties of their own.
    tried: Vec<(V, among::Among)>,
    /// A loop is being made that nothing may lead to, because the code before it turned out not to go on.
    hoped: bool,
    /// What stands for values that such code would have made.
    lacking: Vec<V>,
    /// Methods that weren't read where the program does, except from a proxy.
    unread: FxHashSet<V>,
    /// The call being made is of a function that a proxy asks, whose copy for one name is meant.
    asking: bool,
}

/// Functions for native regular expressions come after all others.
pub fn run(a: &Infer, l: &Layout, im: &mut Image, opt: &crate::opt::Opt, check: bool) -> Result<Vec<Option<Func>>, String> {
    let mut out = vec![];
    let mut patterns = vec![];
    for (source, flags) in a.known_patterns().into_iter().filter(|_| opt.on("patterns")) {
        let (text, f) = (a.p.atoms.get(a.p.spelled(source, flags)), (a.p.fns.len() + patterns.len()) as FnId);
        if let Some((g, groups)) = crate::pattern::compile(im, &text, flags, false) {
            patterns.push(Some(g));
            let wide = crate::pattern::compile(im, &text, flags, true).map(|x| patterns.push(Some(x.0)));
            im.patterns.push(Native { source, flags, groups, f, wide: wide.map(|_| f + 1) });
        }
    }
    let mut errors = vec![];
    for f in 0..a.p.fns.len() as FnId {
        if !a.fns[f as usize].reached {
            out.push(None);
            continue;
        }
        let src = &a.p.fns[f as usize];
        let mut uses = vec![0; src.insts.len()];
        for b in src.rpo() {
            src.b(b).insts.iter().flat_map(|&v| src.args(v)).chain(&src.b(b).term.uses()).for_each(|&x| uses[x as usize] += 1);
        }
        let mut w = Low {
            a,
            l,
            im,
            errors: vec![],
            f,
            src,
            out: Func::new(src.name.clone(), src.kind),
            cur: 0,
            dead: false,
            val: vec![NONE; src.insts.len()],
            entry: Default::default(),
            owner: vec![0],
            from: 0,
            phis: vec![],
            pos: src.pos,
            now: 0,
            uses,
            first: 0,
            fused: vec![false; src.insts.len()],
            texts: Low::find_texts(a, f, src),
            cuts: Default::default(),
            parts: Default::default(),
            calling: None,
            estimate: opt.on("estimate"),
            intrem: opt.on("intrem"),
            places: opt.on("places"),
            check,
            narrowed: Default::default(),
            lists: Default::default(),
            tried: vec![],
            hoped: false,
            lacking: vec![],
            unread: Default::default(),
            asking: false,
        };
        w.function();
        errors.append(&mut w.errors);
        let mut g = w.out;
        g.cleanup();
        g.trivial_phis();
        verify(&g, "lowering");
        out.push(Some(g));
    }
    out.extend(patterns);
    im.adopts = adopt::types(a, l, im)?;
    // Only functions that can be running twice need to check the stack.
    out.iter_mut().zip(&l.recursive).filter_map(|(g, &r)| Some((g.as_mut()?, r))).for_each(|(g, r)| g.recursive = r);
    errors.sort();
    errors.dedup();
    if errors.is_empty() {
        return Ok(out);
    }
    Err(errors.iter().map(|(pos, m)| format!("{}: {m}", a.p.at(*pos))).collect::<Vec<_>>().join("\n"))
}

impl<'a> Low<'a> {
    /// The object that an instruction makes.
    fn site(&self, v: V, k: u8) -> Option<Obj> {
        self.a.site(self.f, v, self.calling, k)
    }
    /// Makes code for calling a built-in, unless that isn't supported.
    fn calling(&mut self, b: Bi, run: impl FnOnce(&mut Self)) {
        let outer = self.calling;
        self.calling = outer.or(Some(b));
        match self.a.stopped(self.f, self.now, self.calling) {
            Some(what) => self.unsupported(what),
            None => run(self),
        }
        self.calling = outer;
    }
    fn unsupported(&mut self, what: &str) {
        let what = format!("{what} isn't supported yet");
        if self.a.p.stops {
            self.give_up(&what);
            return self.im.stops.push((self.pos, what));
        }
        self.errors.push((self.pos, what));
        self.stop();
    }
    /// Ends the program, which says where it was and why.
    fn give_up(&mut self, why: &str) {
        let text = self.text(&format!("{}: {why}", self.a.p.at(self.pos)));
        self.rt(Rt::stop, &[text]);
    }

    // ----- building -----
    fn e(&mut self, op: Op, a: &[V], rep: Rep) -> V {
        self.out.push(self.cur, op, a, rep, self.pos)
    }
    fn i(&mut self, n: i64) -> V {
        self.k(n, Rep::I32)
    }
    fn k(&mut self, n: i64, rep: Rep) -> V {
        self.e(Op::I(n), &[], rep)
    }
    fn f(&mut self, n: f64) -> V {
        self.e(Op::Num(F::new(n)), &[], Rep::F64)
    }
    fn alu(&mut self, op: Alu, a: V, b: V) -> V {
        let r = self.out.rep(a);
        self.e(Op::A(op), &[a, b], r)
    }
    fn aluk(&mut self, op: Alu, a: V, k: i64) -> V {
        let r = self.out.rep(a);
        self.e(Op::AK(op, k), &[a], r)
    }
    fn fpu(&mut self, op: Fpu, a: V, b: V) -> V {
        self.e(Op::FA(op), &[a, b], Rep::F64)
    }
    fn cv(&mut self, c: Conv, a: V, r: Rep) -> V {
        self.e(Op::Conv(c), &[a], r)
    }
    fn cmp(&mut self, c: Cc, a: V, b: V) -> V {
        let r = self.out.rep(a);
        debug_assert_eq!(r, self.out.rep(b));
        self.e(Op::Cmp(c, r), &[a, b], Rep::Bool)
    }
    fn cmpk(&mut self, c: Cc, a: V, k: i64) -> V {
        let r = self.out.rep(a);
        self.e(Op::CmpK(c, r, k), &[a], Rep::Bool)
    }
    fn sel(&mut self, c: V, a: V, b: V) -> V {
        let r = self.out.rep(a);
        self.e(Op::Sel, &[c, a, b], r)
    }
    fn ptr(&mut self, r: V) -> V {
        self.e(Op::PtrOf, &[r], Rep::Ptr)
    }
    fn vm(&mut self) -> V {
        self.e(Op::VmPtr(0), &[], Rep::Ptr)
    }
    fn ld(&mut self, m: Mt, p: V, off: u32, al: Alias, r: Rep) -> V {
        self.e(Op::Ld(m, off as i32, al), &[p], r)
    }
    fn st(&mut self, m: Mt, p: V, off: u32, al: Alias, x: V) {
        self.e(Op::St(m, off as i32, al), &[p, x], Rep::None);
    }
    fn rt(&mut self, f: Rt, a: &[V]) -> V {
        let s = f.sig();
        debug_assert_eq!(a.len(), s.args.len(), "{f:?}");
        let a: Vec<V> = a.iter().zip(s.args).map(|(&x, &r)| self.conv(x, r)).collect();
        let v = self.e(Op::CallRt(f), &a, s.ret);
        if f.has('x') {
            self.stop();
        }
        v
    }

    // ----- control flow -----
    fn block(&mut self, cold: bool) -> B {
        let b = self.out.block();
        let h = self.out.b(self.cur).handler;
        let c = self.out.b(self.cur).cold;
        self.out.bm(b).handler = h;
        self.out.bm(b).cold = cold || c;
        self.owner.push(self.from);
        b
    }
    fn end(&mut self, t: Term) {
        if self.dead {
            return;
        }
        for s in t.succs() {
            self.out.add_edge(self.cur, s);
        }
        self.out.bm(self.cur).term = t;
        self.dead = true;
    }
    /// Nothing after this runs.
    fn stop(&mut self) {
        self.end(Term::Dead);
    }
    fn go(&mut self, b: B) {
        self.end(Term::Jmp(b));
    }
    /// Continues in a block whose edges have all been added.
    fn start(&mut self, b: B) {
        self.cur = b;
        self.dead = self.out.b(b).preds.is_empty();
        if self.dead {
            self.out.bm(b).term = Term::Dead;
        }
    }
    /// Branches, and continues in the block for `true`. Returns the other.
    fn unless(&mut self, c: V, cold: bool) -> B {
        let (t, e) = (self.block(false), self.block(cold));
        self.end(Term::Br(c, t, e));
        self.start(t);
        e
    }
    /// Ends the current block with a value for a merge.
    fn arm(&mut self, arms: &mut Vec<(B, V)>, v: V) {
        if !self.dead {
            arms.push((self.cur, v));
            self.dead = true;
        }
    }
    /// Continues where all the arms meet, with their value.
    fn meet(&mut self, arms: Vec<(B, V)>, rep: Rep) -> V {
        let cold = !arms.is_empty() && arms.iter().all(|a| self.out.b(a.0).cold);
        let b = self.block(cold);
        self.out.bm(b).cold = cold;
        for &(p, _) in &arms {
            self.out.bm(p).term = Term::Jmp(b);
            self.out.add_edge(p, b);
        }
        self.start(b);
        if rep == Rep::None || self.dead {
            return NONE;
        }
        if arms.len() == 1 {
            return arms[0].1;
        }
        let a: Vec<V> = arms.iter().map(|a| a.1).collect();
        self.e(Op::Phi, &a, rep)
    }
    /// `fast` when the condition holds, and `slow`, rarely, when it doesn't.
    fn either(&mut self, ok: V, rep: Rep, fast: impl FnOnce(&mut Self) -> V, slow: impl FnOnce(&mut Self) -> V) -> V {
        let mut arms = vec![];
        let other = self.unless(ok, true);
        let v = fast(self);
        let v = if self.dead || rep == Rep::None { v } else { self.conv(v, rep) };
        self.arm(&mut arms, v);
        self.start(other);
        let v = slow(self);
        let v = if self.dead || rep == Rep::None { v } else { self.conv(v, rep) };
        self.arm(&mut arms, v);
        self.meet(arms, rep)
    }
    /// A loop that runs `body` for 0, 1, ... below `n`, with values carried from one turn to the next. The body
    /// returns their new values, or none to leave early with what it passes to `out`.
    fn count(&mut self, n: V, init: &[V], body: impl FnOnce(&mut Self, V, &[V]) -> Vec<V>) -> Vec<V> {
        let zero = self.i(0);
        let any = self.cmp(Cc::Lt, zero, n);
        let (head, exit) = (self.block(false), self.block(false));
        let before = self.cur;
        self.end(Term::Br(any, head, exit));
        // The back edge comes later, so the phis are filled in by hand.
        self.cur = head;
        self.dead = false;
        let i = self.e(Op::Phi, &[zero], Rep::I32);
        self.out.range.insert(i, (0, abi::MAX_LEN as i64 - 1));
        let vars: Vec<V> = init.iter().map(|&x| { let r = self.out.rep(x); self.e(Op::Phi, &[x], r) }).collect();
        let next = body(self, i, &vars);
        let mut last = NO_BLOCK;
        if !self.dead {
            let i2 = self.aluk(Alu::Add, i, 1);
            self.out.range.insert(i2, (1, abi::MAX_LEN as i64));
            let more = self.cmp(Cc::Lt, i2, n);
            last = self.cur;
            self.end(Term::Br(more, head, exit));
            self.out.insts[i as usize].a.push(i2);
            for (&v, &x) in vars.iter().zip(&next) {
                self.out.insts[v as usize].a.push(x);
            }
        }
        self.start(exit);
        init.iter()
            .enumerate()
            .map(|(k, &x)| {
                let r = self.out.rep(x);
                let a: Vec<V> = self.out.b(exit).preds.clone().iter().map(|&p| if p == before { x } else { debug_assert_eq!(p, last); next[k] }).collect();
                self.e(Op::Phi, &a, r)
            })
            .collect()
    }

    // ----- values -----
    fn ty(&self, v: V) -> &'a Ty {
        if let Some(t) = self.narrowed.get(&v) {
            return t;
        }
        &self.a.fns[self.f as usize].vals[v as usize]
    }
    fn atom(&mut self, a: Atom) -> V {
        let r = self.im.atom(&self.a.p.atoms, self.l, a);
        self.k(r as i64, Rep::Ref)
    }
    fn text(&mut self, s: &str) -> V {
        let r = self.im.text(&self.a.p.atoms, self.l, s);
        self.k(r as i64, Rep::Ref)
    }
    /// `undefined`, for something that isn't there. Where the result can only be a number the analysis knows that it's
    /// always there, as when a loop reads an object under the names that it lists.
    fn missing(&mut self, rep: Rep) -> V {
        if matches!(rep, Rep::I32 | Rep::I64 | Rep::F64) {
            self.stop();
            return NONE;
        }
        self.known(Known::Odd(abi::UNDEF), rep)
    }
    fn known(&mut self, k: Known, want: Rep) -> V {
        let r = match k {
            Known::Num(n) => {
                let x = if want == Rep::Any || want == Rep::Loose || want.float() || n.fract() != 0.0 || n.is_nan() || (n == 0.0 && n.is_sign_negative()) || n.abs() > EXACT {
                    self.f(n)
                } else if n >= I32_MIN && n <= I32_MAX {
                    self.k(n as i64, Rep::I32)
                } else {
                    self.k(n as i64, Rep::I64)
                };
                return self.conv(x, want);
            }
            Known::Odd(r) => r,
            Known::Str(a) | Known::Sym(a) => self.im.atom(&self.a.p.atoms, self.l, a),
            Known::Func(f) => self.fn_object(f),
            Known::Class(c) => self.class_object(c),
            Known::Proto(c) => self.proto_object(c),
            Known::Builtin(b) | Known::Standard(b) => self.im.builtin(b),
        };
        let x = self.k(r as i64, Rep::Ref);
        if want == Rep::Ref && r >= 40 {
            self.out.range.insert(x, (40, u32::MAX as i64));
        }
        self.conv(x, want)
    }
    fn fn_object(&mut self, f: FnId) -> u32 {
        let o = self.a.find_single(OKind::Function(f)).unwrap();
        self.im.object(Fixed::Func(f), self.l.shape[&o], 16)
    }
    fn proto_object(&mut self, c: u32) -> u32 {
        self.im.object(Fixed::Proto(c), shape::PLAIN, 16)
    }
    fn class_object(&mut self, c: u32) -> u32 {
        let o = self.a.find_single(OKind::Class(c)).unwrap();
        self.im.object(Fixed::Class(c), self.l.shape[&o], self.l.sizes[&o].max(16))
    }
    /// A source value in whatever format it has.
    fn raw(&mut self, v: V) -> V {
        if let Some(k) = constant(self.a, self.ty(v)) {
            let r = rep_of(self.ty(v));
            return self.known(k, r);
        }
        let x = self.val[v as usize];
        if x == NONE && (self.hoped || !self.errors.is_empty()) {
            let x = match rep_of(self.ty(v)) {
                Rep::F64 => self.f(0.0),
                r => self.k(0, r),
            };
            self.lacking.push(x);
            return x;
        }
        assert!(x != NONE, "{}: v{v} = {:?} was never lowered, type {:?}\n{}", self.src.name, self.src.op(v), self.ty(v), self.src.dump(&|a| self.a.p.atoms.get(a)));
        x
    }
    /// A source value in a given format. Its type must allow that.
    fn get(&mut self, v: V, want: Rep) -> V {
        if let Some(k) = constant(self.a, self.ty(v)) {
            return self.known(k, want);
        }
        let x = self.raw(v);
        self.conv(x, want)
    }
    fn conv(&mut self, x: V, to: Rep) -> V {
        use Rep::*;
        let from = self.out.rep(x);
        if from == to || to == None {
            return x;
        }
        match (from, to) {
            (I32, F64) => self.cv(Conv::I2F, x, F64),
            (I32, I64) => self.cv(Conv::Sext, x, I64),
            (Bool, I32) => self.e(Op::Copy, &[x], I32),
            (Bool, F64 | I64) => {
                let i = self.conv(x, I32);
                self.conv(i, to)
            }
            (I32, AnyI | Loose) => {
                let w = self.cv(Conv::Zext, x, I64);
                self.e(Op::AK(Alu::Or, abi::TAG_INT as i64), &[w], to)
            }
            (I32 | I64, Any | Loose) => {
                let f = self.conv(x, F64);
                self.cv(Conv::F2Bits, f, to)
            }
            (Bool, Ref) => {
                let n = self.e(Op::AK(Alu::Shl, 3), &[x], Ref);
                self.aluk(Alu::Add, n, abi::FALSE as i64)
            }
            (Bool, Any | AnyI | Loose) => {
                let r = self.conv(x, Ref);
                self.conv(r, to)
            }
            (Ref, Bool) => {
                let n = self.e(Op::AK(Alu::Shr, 3), &[x], I32);
                self.e(Op::AK(Alu::And, 1), &[n], Bool)
            }
            (Ref, Any | AnyI | Loose) => {
                let w = self.cv(Conv::Zext, x, I64);
                self.e(Op::AK(Alu::Or, abi::TAG_REF as i64), &[w], to)
            }
            (I64, F64) => self.cv(Conv::L2F, x, F64),
            (I64, I32) => self.cv(Conv::Low, x, I32),
            (I64, AnyI) | (F64, AnyI) => {
                let i = self.conv(x, I32);
                self.conv(i, AnyI)
            }
            (F64, I64) => self.cv(Conv::F2L, x, I64),
            (F64, I32) => self.cv(Conv::F2I, x, I32),
            (F64, Any | Loose) => self.cv(Conv::F2Bits, x, to),
            (Any, F64) => self.cv(Conv::Bits2F, x, F64),
            (AnyI, I32) => self.cv(Conv::Low, x, I32),
            (AnyI, F64 | I64) | (Any, I32 | I64) => {
                let m = self.conv(x, if from == AnyI { I32 } else { F64 });
                self.conv(m, to)
            }
            (Loose, F64 | I32 | I64) => {
                let int = self.e(Op::Tag(Tag::Int), &[x], Bool);
                let low = self.cv(Conv::Low, x, I32);
                let f = self.cv(Conv::Bits2F, x, F64);
                let (a, b) = (self.conv(low, to), self.conv(f, to));
                self.sel(int, a, b)
            }
            (Any | AnyI | Loose, Ref) => self.cv(Conv::Low, x, Ref),
            (Any | AnyI | Loose, Bool) => {
                let r = self.conv(x, Ref);
                self.conv(r, Bool)
            }
            (Loose | AnyI, Any) => {
                let int = self.e(Op::Tag(Tag::Int), &[x], Bool);
                let low = self.cv(Conv::Low, x, I32);
                let y = self.conv(low, Any);
                let x = self.e(Op::Copy, &[x], Any);
                self.sel(int, y, x)
            }
            (Loose | Any, AnyI) => {
                let num = self.e(Op::Tag(Tag::Double), &[x], Bool);
                let f = self.cv(Conv::Bits2F, x, F64);
                let y = self.conv(f, AnyI);
                let x = self.e(Op::Copy, &[x], AnyI);
                self.sel(num, y, x)
            }
            (Any | AnyI, Loose) => self.e(Op::Copy, &[x], Loose),
            (Ref, Ptr) => self.ptr(x),
            (Ptr, Ref) => self.e(Op::RefOf, &[x], Ref),
            _ => panic!("no conversion from {from:?} to {to:?} for {:?} in {}", self.src.op(self.now), self.src.name),
        }
    }
    /// Records the result of a source instruction.
    fn set(&mut self, v: V, x: V) {
        if !self.dead && x != NONE {
            // The type describes `x` everywhere only if this instruction made it and nothing has tested it yet.
            if x >= self.first && !(self.first..self.out.insts.len() as V).any(|i| self.out.args(i).contains(&x)) {
                self.learn(x, self.ty(v));
            }
            self.val[v as usize] = x;
        }
    }
    /// Remembers what the type says about a number or a reference, for the passes that don't see types.
    fn learn(&mut self, x: V, t: &Ty) {
        let r = match self.out.rep(x) {
            Rep::I32 | Rep::I64 if t.only(NUM) && t.num.int && t.num.lo >= -EXACT && t.num.hi <= EXACT => (t.num.lo as i64, t.num.hi as i64),
            // For a double, that it's a whole number at all, and not -0.
            Rep::F64 if t.only(NUM) && t.num.exact_int() && !t.num.nz => (t.num.lo as i64, t.num.hi as i64),
            Rep::Ref if !t.may(UNDEF | NULL | BOOL | EMPTY) && t.k != 0 => (40, u32::MAX as i64),
            _ => return,
        };
        let e = self.out.range.entry(x).or_insert(r);
        *e = (e.0.max(r.0), e.1.min(r.1));
    }

    // ----- functions -----
    fn live(&self, b: B) -> bool {
        self.a.fns[self.f as usize].live[b as usize]
    }
    fn taken(&self, from: B, to: B) -> bool {
        self.a.fns[self.f as usize].edges.contains(&(from, to))
    }
    fn function(&mut self) {
        let s = &self.l.sigs[self.f as usize];
        let mut p = vec![];
        if s.env {
            p.push(Rep::Ref);
        }
        p.extend(s.this);
        p.extend(s.params.iter().map(|x| x.1));
        p.extend(s.rest.map(|_| if s.counted { Rep::I32 } else { Rep::Ref }));
        self.out.params = p;
        self.out.ret = s.ret.0;
        self.out.nslots = self.src.nslots;
        self.out.pos = self.src.pos;
        // Machine-level parameters: the closure, `this`, then the rest.
        let order: Vec<B> = self.src.rpo().into_iter().filter(|&b| self.live(b)).collect();
        self.entry.insert(0, 0);
        for &b in &order[1..] {
            self.from = b;
            let n = self.out.block();
            self.owner.push(b);
            self.entry.insert(b, n);
        }
        for &b in &order {
            let mut h = self.src.b(b).handler;
            while let Some(x) = h.filter(|&x| self.idle(x)) {
                h = self.src.b(x).handler;
            }
            let h = h.filter(|&h| self.live(h)).map(|h| self.entry[&h]);
            let n = self.entry[&b];
            self.out.bm(n).handler = h;
        }
        self.find_chains(&order);
        let polls = self.loops_to_poll();
        let mut done = FxHashSet::default();
        for &b in &order {
            self.from = b;
            self.cur = self.entry[&b];
            self.dead = false;
            // Lowering may have found that nothing leads here. In a loop, what does may only come later.
            if b != 0 && self.out.b(self.cur).preds.is_empty() {
                if self.src.b(b).preds.iter().any(|&p| p != b && !done.contains(&p) && self.taken(p, b)) {
                    self.hoped = true;
                } else {
                    self.start(self.cur);
                }
            }
            done.insert(b);
            let mut phis = true;
            for &v in &self.src.b(b).insts {
                if self.dead {
                    break;
                }
                (self.pos, self.now) = (self.src.insts[v as usize].pos, v);
                self.first = self.out.insts.len() as V;
                if self.src.op(v) == &Op::Phi {
                    let r = rep_of(self.ty(v));
                    if r != Rep::None && constant(self.a, self.ty(v)).is_none() {
                        let x = self.e(Op::Phi, &[], r);
                        self.set(v, x);
                        self.phis.push((v, x, b));
                    }
                    continue;
                }
                if std::mem::replace(&mut phis, false) {
                    if polls.contains(&b) {
                        self.e(Op::Poll, &[], Rep::None);
                    }
                    let phis = self.src.b(b).insts.iter().take_while(|&&v| self.src.op(v) == &Op::Phi);
                    phis.for_each(|&v| self.check(v));
                }
                self.inst(v);
                self.check(v);
            }
            if !self.dead {
                if phis && polls.contains(&b) {
                    self.e(Op::Poll, &[], Rep::None);
                }
                self.term(b);
            }
        }
        if self.hoped {
            self.drop_unreached();
        }
        self.fill_phis();
    }
    /// In a program that checks itself: is this value what its type says?
    fn check(&mut self, v: V) {
        let t = self.ty(v);
        // A text that nobody uses isn't made into the one name that it is.
        if !self.check || self.dead || t.is_none() || self.val[v as usize] == NONE || self.uses[v as usize] == 0 || constant(self.a, t).is_some() {
            return;
        }
        // The type of an iteration says what is gone through, which may take another object. A method that isn't read
        // until it's called has no value yet.
        if *self.src.op(v) == Op::IterInit || self.is_record(v) || self.unread.contains(&v) {
            return;
        }
        let x = self.raw(v);
        let x = self.conv(x, Rep::Loose);
        let mut shaped = self.k(1, Rep::Bool);
        // The shapes that these objects can have, if compiled code relies on them.
        let shape = |&o: &Obj| match self.a.obj(o).kind {
            OKind::Array => Some(self.l.elem(o).array()),
            OKind::Typed(k) => Some(shape::TYPED + k as u32),
            OKind::Proxy => Some(shape::PROXY),
            _ => self.l.shape.get(&o).copied().filter(|_| self.l.stable(self.a, o)),
        };
        let list: Option<Vec<u32>> = t.objs.list().iter().map(shape).collect();
        if let Some(list) = list.filter(|l| t.may(OBJ) && !t.objs.any() && l.len() < 20) {
            let r = self.conv(x, Rep::Ref);
            let p = self.ptr(r);
            let s = self.ld(Mt::W, p, 0, Alias::Shape, Rep::I32);
            shaped = list.iter().fold(self.k(0, Rep::Bool), |ok, &n| {
                let is = self.cmpk(Cc::Eq, s, n as i64);
                self.e(Op::A(Alu::Or), &[ok, is], Rep::Bool)
            });
        }
        // A text that can only be one of a few is that name itself.
        let mut named = self.k(1, Rep::Bool);
        if t.may(STR) && !t.strs.any() && t.strs.list().len() < 20 {
            let r = self.conv(x, Rep::Ref);
            named = t.strs.list().iter().fold(self.k(0, Rep::Bool), |ok, &n| {
                let n = self.known(Known::Str(n), Rep::Ref);
                let is = self.cmp(Cc::Eq, r, n);
                self.e(Op::A(Alu::Or), &[ok, is], Rep::Bool)
            });
        }
        let n = &t.num;
        let what = t.k as i64 | (n.int as i64) << 16 | (n.nan as i64) << 17 | (n.nz as i64) << 18;
        let (what, lo, hi) = (self.i(what), self.f(n.lo), self.f(n.hi));
        let (shaped, named) = (self.conv(shaped, Rep::I32), self.conv(named, Rep::I32));
        let named = self.aluk(Alu::Shl, named, 1);
        let shaped = self.alu(Alu::Or, shaped, named);
        let shaped = if t.strs == crate::ty::Set::Numbers { self.aluk(Alu::Or, shaped, 4) } else { shaped };
        let (f, v) = (self.i(self.f as i64), self.i(v as i64));
        self.rt(Rt::check_type, &[x, what, lo, hi, shaped, f, v]);
    }
    /// Takes out loops that nothing led to after all.
    fn drop_unreached(&mut self) {
        let live: FxHashSet<B> = self.out.rpo().into_iter().collect();
        for (i, b) in self.out.blocks.iter_mut().enumerate() {
            if live.contains(&(i as B)) {
                b.preds.retain(|p| live.contains(p));
            } else {
                (b.insts, b.preds, b.term) = (vec![], smallvec![], Term::Dead);
            }
        }
        let entry = &self.entry;
        self.phis.retain(|p| live.contains(&entry[&p.2]));
        let lacks = self.lacking.iter().any(|x| self.out.blocks.iter().any(|b| b.insts.contains(x)));
        assert!(!lacks || !self.errors.is_empty(), "{} uses a value that was never lowered\n{}", self.src.name, self.src.dump(&|a| self.a.p.atoms.get(a)));
    }
    fn fill_phis(&mut self) {
        for (v, x, b) in std::mem::take(&mut self.phis) {
            let to = self.entry[&b];
            let rep = self.out.rep(x);
            for p in self.out.b(to).preds.clone() {
                let from = self.owner[p as usize];
                let k = self.src.b(b).preds.iter().position(|&q| q == from).unwrap();
                let arg = self.src.args(v)[k];
                // The value is converted at the end of the block that leads here.
                self.cur = p;
                self.dead = false;
                let y = self.get(arg, rep);
                self.out.insts[x as usize].a.push(y);
            }
        }
    }
    /// Loops that could run for a long time without anything else checking for interrupts.
    fn loops_to_poll(&self) -> Vec<B> {
        let d = Dom::new(self.src);
        let l = Loops::new(self.src, &d);
        // Going on in the middle of a loop gives it a second way in, and such loops have no header.
        let odd = |b: B, s: B| d.pos[s as usize] <= d.pos[b as usize] && !d.dominates(s, b);
        let mut out: Vec<B> = d.order.iter().flat_map(|&b| self.src.b(b).term.succs().into_iter().filter(move |&s| odd(b, s))).collect();
        for i in 0..l.header.len() {
            let inner = l.parent.contains(&Some(i));
            // A loop over a generator counts too, but not toward an end.
            let calls = l.blocks[i].iter().flat_map(|&b| &self.src.b(b).insts).any(|&v| matches!(self.src.op(v), Op::Call | Op::New | Op::NewSpread | Op::CallSpread) || self.src.op(v) == &Op::IterDone && self.runs(self.src.args(v)[0]));
            fn bound(k: &Rk) -> bool {
                match k {
                    Rk::Lt | Rk::Le | Rk::Gt | Rk::Ge | Rk::Index => true,
                    Rk::Plus(k) | Rk::Minus(k) | Rk::From(k) => bound(k),
                    _ => false,
                }
            }
            let counted = self.src.b(l.header[i]).insts.iter().take_while(|&&v| self.src.op(v) == &Op::Phi).any(|&v| {
                let t = self.ty(v);
                t.only(NUM) && t.num.fits_i32() && self.src.args(v).iter().any(|&x| matches!(self.src.op(x), Op::Refine(k) if bound(k)))
            });
            if inner || calls || !counted {
                out.push(l.header[i]);
            }
        }
        out
    }

    fn term(&mut self, b: B) {
        let t = &self.src.b(b).term;
        self.pos = self.src.b(b).insts.last().map_or(self.pos, |&v| self.src.insts[v as usize].pos);
        match t {
            Term::Jmp(t) => {
                let t = self.entry[t];
                self.go(t);
            }
            Term::Br(c, yes, no) => match (self.taken(b, *yes), self.taken(b, *no)) {
                (true, true) => {
                    let c = self.truthy(*c);
                    let (y, n) = (self.entry[yes], self.entry[no]);
                    self.end(Term::Br(c, y, n));
                }
                (true, false) => self.go(self.entry[yes]),
                (false, true) => self.go(self.entry[no]),
                _ => self.stop(),
            },
            Term::Cases(v, cases, default) => {
                let cases: Vec<(Const, B)> = cases.iter().copied().filter(|c| self.taken(b, c.1) && crate::infer::admits(self.ty(*v), c.0)).collect();
                let d = self.taken(b, *default).then_some(*default);
                self.cases(*v, &cases, d);
            }
            Term::Ret(v) => {
                let r = self.out.ret;
                let x = match v {
                    Some(v) if r != Rep::None => Some(self.get(*v, r)),
                    _ => None,
                };
                self.end(Term::Ret(x));
            }
            Term::Throw(v) => {
                let x = self.get(*v, Rep::Loose);
                self.rt(Rt::throw_value, &[x]);
            }
            Term::Try(body, handler) => {
                let (x, y) = (self.entry[body], (self.live(*handler) && !self.idle(*handler)).then(|| self.entry[handler]));
                match y {
                    Some(y) => self.end(Term::Try(x, y)),
                    None => self.go(x),
                }
            }
            _ => self.stop(),
        }
    }

    fn inst(&mut self, v: V) {
        let op = self.src.op(v).clone();
        let a: SmallVec<[V; 3]> = self.src.insts[v as usize].a.clone();
        let t = self.ty(v);
        // The value of something that always gives the same result is made where it's used.
        let fixed = constant(self.a, t).is_some();
        // Code after an operand that never arrives never runs.
        if a.iter().any(|&x| self.ty(x).is_none() && !matches!(op, Op::Phi)) && self.src.args(v).iter().any(|&x| self.val[x as usize] == NONE && self.src.op(x).gives()) {
            return self.stop();
        }
        if self.fused[v as usize] {
            return;
        }
        if let Some(what) = self.a.stopped(self.f, v, None) {
            return self.unsupported(what);
        }
        if !fixed && self.uses[v as usize] > 0 && self.a.makes_name(self.f, v) {
            return self.few_texts(v);
        }
        self.usual(v);
    }
    /// What an instruction does by itself.
    fn usual(&mut self, v: V) {
        if self.at_proxy(v) {
            return;
        }
        let op = self.src.op(v).clone();
        let a: SmallVec<[V; 3]> = self.src.insts[v as usize].a.clone();
        let t = self.ty(v);
        let fixed = constant(self.a, t).is_some();
        match op {
            Op::Num(_) | Op::Str(_) | Op::Sym(_) | Op::Undef | Op::Null | Op::Bool(_) | Op::Empty | Op::Builtin(_) => {}
            Op::Stop(what) if a.len() == 1 => {
                for &o in self.objs(a[0]).iter().filter(|&&o| self.a.looks(o)) {
                    let x = self.raw(a[0]);
                    let (_, s, _) = self.any_shape(x);
                    let ok = self.cmpk(Cc::Ne, s, self.l.shape[&o] as i64);
                    let bad = self.unless(ok, true);
                    let good = self.cur;
                    self.start(bad);
                    self.give_up(&format!("{} isn't supported yet", self.a.p.atoms.get(what)));
                    self.start(good);
                }
            }
            Op::Stop(what) => {
                if constant(self.a, self.ty(a[0])) != constant(self.a, self.ty(a[1])) {
                    let (x, y) = (self.raw(a[0]), self.get(a[1], Rep::Loose));
                    let x = self.conv(x, Rep::Loose);
                    let same = self.cmp(Cc::Eq, x, y);
                    let bad = self.unless(same, true);
                    let good = self.cur;
                    self.start(bad);
                    self.give_up(&format!("{} isn't supported yet", self.a.p.atoms.get(what)));
                    self.start(good);
                }
            }
            Op::Copy => self.alias(v, a[0]),
            Op::CheckInit(name) => {
                if self.ty(a[0]).may(EMPTY) {
                    let ok = self.is_kind(a[0], !EMPTY);
                    let bad = self.unless(ok, true);
                    let good = self.cur;
                    self.start(bad);
                    let n = self.atom(name);
                    self.rt(Rt::throw_dead_zone, &[n]);
                    self.start(good);
                    if t.is_none() {
                        return self.stop();
                    }
                }
                self.alias(v, a[0]);
            }
            Op::Refine(_) => {
                if t.is_none() {
                    return self.stop();
                }
                if !fixed {
                    self.alias(v, a[0]);
                }
            }
            Op::Param(i) => {
                let s = &self.l.sigs[self.f as usize];
                if let Some(k) = s.params.iter().position(|p| p.0 == i) {
                    let n = s.env as usize + s.this.is_some() as usize + k;
                    let x = self.param(n);
                    self.set(v, x);
                }
            }
            Op::This => {
                if self.l.sigs[self.f as usize].this.is_some() {
                    let n = self.l.sigs[self.f as usize].env as usize;
                    let x = self.param(n);
                    self.set(v, x);
                }
            }
            Op::Capture(_) | Op::SelfFn if fixed => {}
            Op::Capture(i) => {
                let env = self.param(0);
                let p = self.ptr(env);
                let f = self.a.origin(self.f);
                let (off, s) = self.l.caps[f as usize].0[i as usize];
                let x = self.ld(s.mt(), p, off, Alias::Cap(f, i as u32), s.rep());
                self.set(v, x);
            }
            // Without a closure of its own it only calls itself, which takes none.
            Op::SelfFn => {
                if self.l.sigs[self.f as usize].env {
                    let env = self.param(0);
                    self.set(v, env);
                }
            }
            Op::SlotStore(n) => {
                let x = self.get(a[0], Rep::Loose);
                self.e(Op::SlotStore(n), &[x], Rep::None);
            }
            Op::SlotLoad(n) => {
                let x = self.e(Op::SlotLoad(n), &[], Rep::Loose);
                self.set(v, x);
            }
            Op::Caught => {
                let p = self.vm();
                let x = self.ld(Mt::D, p, abi::vm::EXC, Alias::Vm, Rep::Loose);
                self.set(v, x);
            }
            Op::GetGlobal(g) => self.get_global(v, g),
            Op::SetGlobal(g) | Op::InitGlobal(g) => {
                let s = self.l.globals[g as usize];
                if constant(self.a, &self.a.globals[g as usize].ty).is_some() && self.a.p.globals[g as usize].constant && !s.checked {
                    return;
                }
                let x = self.get(a[0], s.slot.rep());
                let p = self.vm();
                self.st(s.slot.mt(), p, s.off, Alias::Global(g), x);
            }
            Op::Hoist(g) => {
                if self.a.early.contains(&g) {
                    let s = self.l.globals[g as usize];
                    let x = self.known(Known::Odd(abi::UNDEF), s.slot.rep());
                    let p = self.vm();
                    self.st(s.slot.mt(), p, s.off, Alias::Global(g), x);
                }
            }
            Op::NoName(n) => {
                let n = self.atom(n);
                self.rt(Rt::throw_undeclared, &[n]);
            }
            Op::NewCell | Op::GetCell | Op::SetCell => self.cell(v, &op, &a),
            Op::Bin(op) => self.binary(v, op, a[0], a[1]),
            Op::Un(op) => self.unary(v, op, a[0]),
            Op::NewObj(_) | Op::Made | Op::GetProp(_) | Op::SetProp(_) | Op::DefProp(_) | Op::DelProp(_) | Op::DelElem | Op::CopyProps | Op::ObjRest(_) | Op::DefMethod(..) | Op::SuperGet(_) => self.object_op(v, &op, &a),
            Op::GetElem | Op::SetElem | Op::DefElem | Op::NewArr | Op::ArrPush | Op::ArrSpread | Op::Items | Op::Rest(_) => self.array_op(v, &op, &a),
            Op::IterInit | Op::IterDone | Op::IterValue | Op::IterTake | Op::IterRest | Op::IterClose | Op::IterFail | Op::IterThrow | Op::IterReturn | Op::IterResult | Op::ForInKeys | Op::ForInHas => self.iterate(v, &op, &a),
            Op::Frame(_) | Op::Keep(_) | Op::Take(_) | Op::Begin | Op::Fail | Op::Busy => self.generator(v, &op, &a),
            Op::Ask(..) | Op::Answer(_) | Op::Refuse | Op::Asked | Op::First(_) | Op::FirstMode | Op::Got(_) => self.stream(v, &op, &a),
            Op::NewPromise | Op::Resolve | Op::Reject | Op::Ready | Op::Settled | Op::Park(_) | Op::Sent(_) | Op::Step | Op::May => self.promise(v, &op, &a),
            Op::Closure(_) | Op::Class(_) | Op::Call | Op::CallSpread | Op::New | Op::NewSpread | Op::SuperCall | Op::SuperForward | Op::SuperSpread | Op::Regex(..) => self.call_op(v, &op, &a),
            op => self.unsupported(&format!("{op:?}")),
        }
        if !self.dead && self.src.op(v).gives() && t.is_none() {
            self.stop();
        }
    }
    fn alias(&mut self, v: V, from: V) {
        if constant(self.a, self.ty(from)).is_some() {
            let r = rep_of(self.ty(v));
            let x = self.get(from, r);
            return self.set(v, x);
        }
        let x = self.raw(from);
        // A value that is now known to be one kind of thing is unwrapped once, here.
        let (have, want) = (self.out.rep(x), rep_of(self.ty(v)));
        let x = if have.untyped() && !want.untyped() || (have == Rep::Ref && want == Rep::Bool) { self.conv(x, want) } else { x };
        self.set(v, x);
    }
    fn param(&mut self, n: usize) -> V {
        let r = self.out.params[n];
        // Parameters are all read at the start, so each has one definition that reaches everything.
        for &v in &self.out.b(0).insts {
            if self.out.op(v) == &Op::Param(n as u16) {
                return v;
            }
        }
        let v = self.out.inst(Op::Param(n as u16), smallvec![], r, self.pos);
        self.out.bm(0).insts.insert(0, v);
        v
    }
    fn get_global(&mut self, v: V, g: u32) {
        let s = self.l.globals[g as usize];
        if constant(self.a, self.ty(v)).is_some() && !s.checked {
            return;
        }
        let p = self.vm();
        let x = self.ld(s.slot.mt(), p, s.off, Alias::Global(g), s.slot.rep());
        if s.checked {
            let r = self.conv(x, Rep::Ref);
            let ok = if s.slot.store == abi::Store::Any {
                self.e(Op::CmpK(Cc::Ne, Rep::Any, (abi::TAG_REF | abi::EMPTY as u64) as i64), &[x], Rep::Bool)
            } else {
                self.cmpk(Cc::Ne, r, abi::EMPTY as i64)
            };
            let bad = self.unless(ok, true);
            let good = self.cur;
            self.start(bad);
            let name = self.a.p.globals[g as usize].name.clone();
            let n = self.text(&name);
            self.rt(Rt::throw_dead_zone, &[n]);
            self.start(good);
        }
        self.set(v, x);
    }
    fn cell(&mut self, v: V, op: &Op, a: &[V]) {
        let base = if matches!(op, Op::NewCell) { v } else { a[0] };
        let o = self.ty(base).objs.list()[0];
        let (c, s) = (self.l.class(o), self.l.elem(o));
        match op {
            Op::NewCell => {
                let x = self.get(a[0], s.rep());
                let n = match s.store {
                    abi::Store::Ref => shape::CELL_REF,
                    abi::Store::Any => shape::CELL_ANY,
                    _ => shape::CELL_RAW,
                };
                let p = self.alloc(16, n);
                self.st(s.mt(), p, abi::CELL_VALUE, Alias::Cell(c), x);
                let r = self.conv(p, Rep::Ref);
                self.set(v, r);
            }
            Op::GetCell => {
                let r = self.get(a[0], Rep::Ref);
                let p = self.ptr(r);
                let x = self.ld(s.mt(), p, abi::CELL_VALUE, Alias::Cell(c), s.rep());
                self.set(v, x);
            }
            _ => {
                let r = self.get(a[0], Rep::Ref);
                let x = self.get(a[1], s.rep());
                let p = self.ptr(r);
                self.st(s.mt(), p, abi::CELL_VALUE, Alias::Cell(c), x);
                self.barrier(p, 0, self.ty(a[1]));
            }
        }
    }
    /// A new object with its header written.
    fn alloc(&mut self, size: u32, shape: u32) -> V {
        let p = self.e(Op::Alloc(size), &[], Rep::Ptr);
        self.header(p, 0, shape);
        p
    }
    fn header(&mut self, p: V, off: u32, shape: u32) {
        let h = self.k(shape as i64, Rep::I64);
        self.st(Mt::D, p, off, Alias::Shape, h);
    }
    /// Follows a store into an object that may have survived a collection.
    fn barrier(&mut self, p: V, off: i32, t: &Ty) {
        // Values that aren't in the heap need no record.
        if t.may(STR | OBJ | SYM | BIG) && constant(self.a, t).is_none() && !t.few_names() {
            self.e(Op::Barrier(off), &[p], Rep::None);
        }
    }
    fn objs(&self, v: V) -> &'a [Obj] {
        self.ty(v).objs.list()
    }
}
