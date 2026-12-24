//! Whole-program inference: which functions run, what every value can be, and what every object holds.
//!
//! One abstract object stands for everything made at one place in the program. The analysis is flow-insensitive
//! for memory and flow-sensitive for variables, because the front end renames a variable wherever a test teaches
//! something about it.
//!
//! @ref LLP 0038#7-the-compiler — the facts every later stage uses

mod again;
mod builtins;
pub use builtins::inherited;
mod eval;
mod known;
mod refine;
pub mod regex;

pub use known::Answer;

pub use eval::{ERROR_PROPS, Root, error_kind, num_of};
pub use refine::admits;

use crate::builtins::{Bi, constant_of};
use crate::front::Program;
use crate::ir::*;
use crate::ty::*;
use indexmap::IndexMap;
use rustc_hash::{FxBuildHasher, FxHashMap, FxHashSet};
use std::collections::VecDeque;

pub type Obj = u32;
/// In place of an object that isn't known.
pub const NO_OBJ: Obj = u32::MAX;
/// An instruction whose value depends on some memory.
pub type Reader = (FnId, V);

/// One abstract memory location.
#[derive(Clone, Debug)]
pub struct Cell {
    pub ty: Ty,
    /// In order.
    pub readers: Vec<Reader>,
    grown: u32,
}
impl Default for Cell {
    fn default() -> Cell {
        Cell { ty: Ty::none(), readers: vec![], grown: 0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OKind {
    Literal,
    Array,
    Function(FnId),
    Class(u32),
    Proto(u32),
    Instance(u32),
    Builtin(Bi),
    Map,
    Set,
    Typed(u8),
    Regex,
    Error,
    /// An object from `JSON.parse`: any name may be there.
    Json,
    /// A variable shared with closures.
    Cell,
    Iter,
    Generator(FnId),
    Promise,
}

#[derive(Clone, Debug, Default)]
pub struct Prop {
    pub cell: Cell,
    /// Present from the moment anything can see the object, and never removed.
    pub always: bool,
    /// Present from that moment, though something may remove it later.
    pub born: bool,
    /// It was found that it isn't always there, or comes after others, which is final.
    lost: bool,
    behind: bool,
    pub exists: bool,
    /// Functions of an accessor property.
    pub get: Option<Ty>,
    pub set: Option<Ty>,
    /// The constructor always assigns it before anything can see the object.
    pub assigned: bool,
    /// The program itself writes it.
    pub stored: bool,
    /// Attributes were changed, or may change, so stores go through the runtime.
    pub guarded: bool,
    /// It isn't listed, as an error's message.
    pub hidden: bool,
    /// The object may only inherit it, though the value is at home all the same. Only errors have such.
    pub lent: bool,
    /// The object may be seen before it has this getter or setter.
    pub late: bool,
    /// Under which names the object itself also has its getter and its setter, if they capture variables.
    pub beside: [Option<Atom>; 2],
}
impl Prop {
    /// If it has a getter or a setter, does it always?
    pub fn steady(&self) -> bool {
        !self.stored && self.there()
    }
    /// If it has or had one, is the property always there?
    fn there(&self) -> bool {
        !self.late && !self.lost
    }
    /// Is it listed whenever it's there?
    pub fn plain(&self) -> bool {
        !self.guarded && !self.hidden && !self.lent
    }
    /// May it ever be listed?
    pub fn listed(&self) -> bool {
        self.guarded || !self.hidden && !self.lent
    }
}

#[derive(Clone, Debug)]
pub struct AObj {
    pub kind: OKind,
    pub props: IndexMap<Atom, Prop, FxBuildHasher>,
    /// Array elements, map values, set members, a cell's content, or values under names known only at run time.
    pub elem: Cell,
    /// Map keys.
    pub key: Cell,
    pub len: Cell,
    /// Elements by position, for a literal array whose length never changes.
    pub tuple: Option<Vec<Cell>>,
    /// Written under names known only at run time.
    pub dict: bool,
    /// Surely made by a built-in class of errors, and perhaps without a message.
    pub error: bool,
    pub bare: bool,
    /// It inherits nothing, not even what every object does.
    pub rootless: bool,
    pub holes: bool,
    /// The program itself leaves holes in it.
    pub gaps: bool,
    pub shrinks: bool,
    /// Perhaps written at numbers that aren't positions, such as -1 or 1.5, which are names of properties.
    pub beside: bool,
    /// Passed to `Object.freeze`, so stores into it have to ask, and its shape changes.
    pub frozen: bool,
    /// The runtime made it, or may have copied it, which gives it a shape of its own.
    pub cloned: bool,
    /// An array that can hold anything, because what makes it doesn't know its type.
    pub generic: bool,
    pub proto: Option<Obj>,
    /// For an iterator, what it goes over and whether it gives values, keys or both.
    pub over: Vec<(Obj, u8)>,
    /// Interested in every property.
    watch: Vec<Reader>,
    pub site: Reader,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Work {
    Inst(FnId, V),
    Block(FnId, B),
    Term(FnId, B),
}

#[derive(Default)]
pub struct FnFacts {
    pub reached: bool,
    pub vals: Vec<Ty>,
    pub live: Vec<bool>,
    pub edges: FxHashSet<(B, B)>,
    pub params: Vec<Cell>,
    pub this: Cell,
    pub ret: Cell,
    pub caps: Vec<Cell>,
    slots: Vec<Cell>,
    grown: Vec<u8>,
    users: Vec<Vec<Work>>,
    block_of: Vec<B>,
    /// How many of each block's instructions have yet to give a value. Until they all do, nothing gets past it.
    pending: Vec<u32>,
    pub callers: Vec<Reader>,
    /// Called by the runtime, with untyped arguments.
    pub escapes: bool,
    /// Uses the argument list beyond its declared parameters.
    pub rest: Option<(u16, Obj)>,
    /// Its declaration runs once.
    pub once: bool,
}

pub struct Infer {
    pub p: Program,
    pub objs: Vec<AObj>,
    pub fns: Vec<FnFacts>,
    pub globals: Vec<Cell>,
    /// Everything the program throws.
    pub thrown: Cell,
    /// Functions each instruction can run.
    callees: FxHashMap<Reader, Vec<FnId>>,
    sites: FxHashMap<(FnId, V, u8), Obj>,
    /// Each call's own copies of library functions, by the function that was copied.
    libs: FxHashMap<(FnId, V, FnId), FnId>,
    /// More than 0 while working out what a built-in calls. A built-in that's called that way knows nothing of what the
    /// compiler expects, so the objects it makes are kept apart from the others.
    nested: u32,
    /// Arrays that share the memory of another, and that one.
    pub views: FxHashSet<(Obj, Obj)>,
    singles: FxHashMap<OKind, Obj>,
    /// What is known of the regular expressions that each place makes.
    patterns: FxHashMap<Obj, Option<regex::Pattern>>,
    /// Properties that instances always have, but that come after some that only some have.
    late: Vec<(Obj, Atom)>,
    /// Those that come after a message that an error may already have.
    after: Vec<(Obj, Atom)>,
    /// The parent of each class.
    pub parents: Vec<Cell>,
    work: VecDeque<Work>,
    queued: FxHashSet<Work>,
    pub errors: Vec<(u32, String)>,
    /// What some of the things that a value can be don't have yet, by the instruction that asks for it.
    doubts: FxHashMap<Reader, Vec<((u16, Obj), String)>>,
    /// Which of them is being asked: a kind of value, and which object.
    asked: (u16, Obj),
    /// Blocks of the main program that can run more than once.
    repeats: Vec<bool>,
    /// Instructions interested in every object with a `toJSON` method.
    json: Vec<Reader>,
    /// Those that rely on a loop going over nothing but strings.
    points: Vec<Reader>,
    /// The instruction being looked at, and the first that changed anything since this was forgotten.
    at: Reader,
    changed: Option<Reader>,
}

pub fn run(p: Program) -> Result<Infer, String> {
    let (n, g, c) = (p.fns.len(), p.globals.len(), p.classes.len());
    let mut a = Infer {
        p,
        objs: vec![],
        fns: (0..n).map(|_| FnFacts::default()).collect(),
        globals: vec![Cell::default(); g],
        thrown: Cell::default(),
        callees: Default::default(),
        sites: Default::default(),
        libs: Default::default(),
        nested: 0,
        views: Default::default(),
        singles: Default::default(),
        patterns: Default::default(),
        late: vec![],
        after: vec![],
        parents: vec![Cell::default(); c],
        work: Default::default(),
        queued: Default::default(),
        errors: vec![],
        doubts: Default::default(),
        asked: (0, 0),
        repeats: vec![],
        json: vec![],
        points: vec![],
        at: (0, 0),
        changed: None,
    };
    let (_, main) = a.main();
    a.repeats = Loops::new(main, &Dom::new(main)).of.iter().map(|l| l.is_some()).collect();
    a.reach(0);
    a.settle();
    loop {
        while a.keep_order() {
            a.settle();
        }
        if !a.look_again() {
            break;
        }
    }
    let (any, seen) = a.reached_from(|op| op == Err("structuredClone"));
    a.objs.iter_mut().enumerate().for_each(|(o, x)| x.cloned |= any || seen.contains(&(o as Obj)));
    // The runtime can find any getter or setter of a class.
    for m in a.p.classes.iter().flat_map(|c| &c.methods).filter(|m| m.kind != 0) {
        a.fns[m.f as usize].escapes = true;
    }
    a.plain_loops();
    a.settle_doubts();
    a.errors.sort();
    a.errors.dedup();
    if a.errors.is_empty() {
        return Ok(a);
    }
    Err(a.errors.iter().map(|(pos, m)| format!("{}: {m}", a.p.at(*pos))).collect::<Vec<_>>().join("\n"))
}

impl Infer {
    /// Works until nothing changes.
    fn settle(&mut self) {
        while let Some(w) = self.work.pop_front() {
            self.queued.remove(&w);
            match w {
                Work::Inst(f, v) => {
                    let b = self.fns[f as usize].block_of[v as usize];
                    if b != NO_BLOCK && self.fns[f as usize].live[b as usize] {
                        self.inst(f, v);
                    }
                }
                Work::Block(f, b) => {
                    for v in self.p.fns[f as usize].b(b).insts.clone() {
                        self.inst(f, v);
                    }
                    self.term(f, b);
                }
                Work::Term(f, b) => {
                    if self.fns[f as usize].live[b as usize] {
                        self.term(f, b);
                    }
                }
            }
        }
    }
    /// An object lists its properties in the order it got them. So if a program lists those of an object whose
    /// constructor may have added one property before another, the second can't be there from the start.
    fn keep_order(&mut self) -> bool {
        // What an error's class assigns after a message comes before it if the error got none from the built-in class.
        let message = self.p.atoms.find("message");
        let unsure = |o: Obj| message.and_then(|n| self.obj(o).props.get(&n)).is_some_and(|p| p.hidden && p.lent);
        let after = self.after.iter().filter(|x| unsure(x.0)).copied();
        // A static method that's given attributes may be listed from then on, and that's before all static fields.
        let given = |o: Obj, n: Atom| self.obj(o).dict && self.obj(o).frozen || self.obj(o).props.get(&n).is_some_and(|p| p.guarded);
        let statics = self.p.classes.iter().enumerate().filter_map(|(c, x)| {
            let o = self.find_single(OKind::Class(c as u32))?;
            x.methods.iter().any(|m| m.is_static && given(o, m.name)).then(|| x.statics.iter().map(move |&n| (o, n)))
        });
        let late: Vec<(Obj, Atom)> = self.late.iter().copied().chain(after).chain(statics.flatten()).filter(|(o, n)| self.obj(*o).props[n].born).collect();
        if late.is_empty() {
            return false;
        }
        let (any, seen) = self.reached_from(|op| match op {
            Err(n) => ["Object.keys", "Object.values", "Object.entries", "Object.assign", "structuredClone", "JSON.stringify"].contains(&n) || n.starts_with("console."),
            Ok(op) => matches!(op, Op::CopyProps | Op::ObjRest(_) | Op::ForInKeys),
        });
        let late: Vec<_> = late.into_iter().filter(|(o, _)| any || seen.contains(o)).collect();
        for &(o, n) in &late {
            self.lose(o, n);
            let p = &mut self.objs[o as usize].props[&n];
            (p.born, p.behind) = (false, true);
        }
        !late.is_empty()
    }
    /// Every object that can be reached from what some operations or built-ins are given, and whether that could be any.
    fn reached_from(&self, which: impl Fn(Result<&Op, &str>) -> bool) -> (bool, FxHashSet<Obj>) {
        let (mut any, mut seen, mut work): (bool, FxHashSet<Obj>, Vec<Obj>) = (false, Default::default(), vec![]);
        let mut add = |t: &Ty, work: &mut Vec<Obj>| {
            any |= t.objs.any();
            work.extend(t.objs.list());
        };
        for (f, x) in self.fns.iter().enumerate().filter(|(_, x)| x.reached) {
            let g = &self.p.fns[f];
            for v in g.rpo().into_iter().flat_map(|b| &g.b(b).insts).copied() {
                let a = g.args(v);
                let listed = match g.op(v) {
                    Op::Call => x.vals[a[0] as usize].objs.any() || x.vals[a[0] as usize].objs.list().iter().any(|&o| matches!(self.obj(o).kind, OKind::Builtin(b) if which(Err(b.name())))),
                    op => which(Ok(op)),
                };
                if listed {
                    a.iter().for_each(|&y| add(&x.vals[y as usize], &mut work));
                }
            }
        }
        while let Some(o) = work.pop() {
            if seen.insert(o) {
                let x = self.obj(o);
                let cells = x.props.values().map(|p| &p.cell).chain([&x.elem, &x.key]).chain(x.tuple.iter().flatten());
                cells.for_each(|c| add(&c.ty, &mut work));
            }
        }
        (any, seen)
    }
}

/// The numbers a loop compares a variable with on the way back to its phi: where it is likely to stop growing.
fn limits(g: &Func, vals: &[Ty], phi: V) -> Vec<f64> {
    let (mut work, mut seen, mut with, mut parts) = (vec![phi], vec![], vec![], vec![]);
    while let Some(v) = work.pop() {
        if seen.contains(&v) || seen.len() > 24 {
            continue;
        }
        seen.push(v);
        match g.op(v) {
            Op::Phi | Op::Copy | Op::Un(_) | Op::Bin(BinOp::Add | BinOp::Sub) => work.extend(g.args(v)),
            Op::Refine(k @ (Rk::Plus(_) | Rk::Minus(_) | Rk::From(_))) => {
                let a = g.args(v);
                work.push(a[0]);
                parts.extend(refine::apart(k, &vals[a[1] as usize].num, &vals[a[2] as usize].num));
            }
            Op::Refine(_) => {
                work.push(g.args(v)[0]);
                with.extend(g.args(v).get(1));
            }
            _ => {}
        }
    }
    with.retain(|y| !seen.contains(y));
    with.iter().map(|&y| vals[y as usize].num).chain(parts).flat_map(|n| [n.lo - 1.0, n.lo, n.hi - 1.0, n.hi]).collect()
}

impl Infer {
    fn queue(&mut self, w: Work) {
        if self.queued.insert(w) {
            self.work.push_back(w);
        }
    }
    fn wake(&mut self, readers: Vec<Reader>) {
        for (f, v) in readers {
            self.queue(Work::Inst(f, v));
        }
    }
    pub(crate) fn unsupported(&mut self, f: FnId, v: V, what: &str) -> Ty {
        let pos = self.p.fns[f as usize].insts[v as usize].pos;
        self.errors.push((pos, format!("{what} isn't supported yet")));
        Ty::any()
    }

    /// The same, if nothing else can be read here. Otherwise the runtime is asked, and stops the program if it has to.
    pub(crate) fn doubt(&mut self, r: Reader, what: String) -> Ty {
        let (asked, all) = (self.asked, self.doubts.entry(r).or_default());
        if all.iter().all(|x| x.0 != asked) {
            all.push((asked, what));
        }
        Ty::none()
    }
    pub fn is_doubtful(&self, f: FnId, v: V) -> bool {
        self.doubts.contains_key(&(f, v))
    }
    fn settle_doubts(&mut self) {
        let mut all = std::mem::take(&mut self.doubts);
        all.retain(|&(f, v), list| {
            let g = &self.p.fns[f as usize];
            let t = match g.op(v) {
                Op::GetProp(_) => self.ty(f, g.args(v)[0]),
                Op::New => self.ty(f, g.args(v)[1]),
                _ => return false,
            };
            let lacks = |k: u16, o: Obj| list.iter().any(|x| x.0 == (k, o));
            let sure = !t.objs.any() && [STR, NUM, BOOL | SYM | BIG].iter().all(|&k| !t.may(k) || lacks(k, 0)) && t.objs.list().iter().all(|&o| lacks(OBJ, o));
            if sure {
                list.drain(..).for_each(|(_, what)| self.errors.push((g.insts[v as usize].pos, format!("{what} isn't supported yet"))));
            }
            !sure
        });
        self.doubts = all;
    }

    /// The program's own code, and the function it's in, which has the same numbers for blocks and values.
    pub fn main(&self) -> (FnId, &Func) {
        self.p.whole.as_ref().map_or((0, &self.p.fns[0]), |w| (w.0, &w.1))
    }
    /// Does this instruction run at most once?
    pub(crate) fn once(&self, f: FnId, v: V) -> bool {
        f == self.main().0 && self.repeats.get(self.fns[f as usize].block_of[v as usize] as usize) == Some(&false)
    }
    /// Prepares a function the first time something can call it.
    pub(crate) fn reach(&mut self, f: FnId) {
        if self.fns[f as usize].reached {
            return;
        }
        let g = &self.p.fns[f as usize];
        let mut users: Vec<Vec<Work>> = vec![vec![]; g.insts.len()];
        let mut block_of = vec![NO_BLOCK; g.insts.len()];
        let mut pending = vec![0; g.blocks.len()];
        for b in g.rpo() {
            for &v in &g.b(b).insts {
                block_of[v as usize] = b;
                pending[b as usize] += g.op(v).gives() as u32;
                for &x in g.args(v) {
                    users[x as usize].push(Work::Inst(f, v));
                }
            }
            for x in g.b(b).term.uses() {
                users[x as usize].push(Work::Term(f, b));
            }
        }
        let x = &mut self.fns[f as usize];
        x.reached = true;
        x.vals = vec![Ty::none(); g.insts.len()];
        x.grown = vec![0; g.insts.len()];
        x.live = vec![false; g.blocks.len()];
        x.live[0] = true;
        x.params.resize_with(x.params.len().max(g.nparams as usize), Cell::default);
        x.slots.resize_with(g.nslots as usize, Cell::default);
        x.users = users;
        x.block_of = block_of;
        x.pending = pending;
        self.queue(Work::Block(f, 0));
    }

    fn inst(&mut self, f: FnId, v: V) {
        self.at = (f, v);
        let t = self.eval(f, v);
        let x = &mut self.fns[f as usize];
        let old = &x.vals[v as usize];
        let mut new = old.join(&t);
        if new == *old {
            return;
        }
        self.changed.get_or_insert((f, v));
        if old.is_none() && self.p.fns[f as usize].op(v).gives() {
            let b = x.block_of[v as usize];
            x.pending[b as usize] -= 1;
            if x.pending[b as usize] == 0 && self.queued.insert(Work::Term(f, b)) {
                self.work.push_back(Work::Term(f, b));
            }
        }
        // Loops settle because a phi that keeps growing jumps to the next landmark.
        if self.p.fns[f as usize].op(v) == &Op::Phi {
            x.grown[v as usize] = x.grown[v as usize].saturating_add(1);
            if x.grown[v as usize] > 5 {
                let near = if x.grown[v as usize] <= 40 { limits(&self.p.fns[f as usize], &x.vals, v) } else { vec![] };
                new.num = new.num.widen(&old.num, &near);
            }
        }
        x.vals[v as usize] = new;
        for w in x.users[v as usize].clone() {
            self.queue(w);
        }
    }
    fn edge(&mut self, f: FnId, from: B, to: B) {
        let x = &mut self.fns[f as usize];
        if !x.edges.insert((from, to)) {
            return;
        }
        if !std::mem::replace(&mut x.live[to as usize], true) {
            self.queue(Work::Block(f, to));
            return;
        }
        for v in self.p.fns[f as usize].b(to).insts.clone() {
            if self.p.fns[f as usize].op(v) != &Op::Phi {
                break;
            }
            self.queue(Work::Inst(f, v));
        }
    }
    fn term(&mut self, f: FnId, b: B) {
        if self.fns[f as usize].pending[b as usize] > 0 {
            return;
        }
        let t = self.p.fns[f as usize].b(b).term.clone();
        match t {
            Term::Br(c, yes, no) => match self.ty(f, c).truth() {
                _ if self.ty(f, c).is_none() => {}
                Some(true) => self.edge(f, b, yes),
                Some(false) => self.edge(f, b, no),
                None => {
                    self.edge(f, b, yes);
                    self.edge(f, b, no);
                }
            },
            Term::Cases(v, cases, default) => {
                let t = self.ty(f, v).clone();
                if t.is_none() {
                    return;
                }
                let mut rest = t.clone();
                for (c, to) in &cases {
                    if refine::admits(&t, *c) {
                        self.edge(f, b, *to);
                    }
                    rest = refine::without(&rest, *c);
                }
                if !rest.is_none() {
                    self.edge(f, b, default);
                }
            }
            Term::Ret(v) => {
                let t = v.map_or(Ty::kinds(UNDEF), |v| self.ty(f, v).clone());
                let mut c = std::mem::take(&mut self.fns[f as usize].ret);
                self.grow(&mut c, &t);
                self.fns[f as usize].ret = c;
            }
            Term::Throw(v) => {
                let t = self.ty(f, v).clone();
                self.raise(&t);
            }
            t => {
                for s in t.succs() {
                    self.edge(f, b, s);
                }
            }
        }
    }

    /// Functions an instruction can run.
    pub fn calls_at(&self, f: FnId, v: V) -> Vec<FnId> {
        self.callees.get(&(f, v)).cloned().unwrap_or_default()
    }
    /// Takes out the question how to go over something where no object has a way of its own.
    fn plain_loops(&mut self) {
        let Some(name) = self.p.iterator else { return };
        for g in 0..self.fns.len() {
            let f = &self.p.fns[g];
            let mut same: FxHashMap<V, V> = Default::default();
            for (v, i) in f.insts.iter().enumerate().filter(|(_, i)| i.op == Op::Call && i.a.len() >= 3) {
                let asks = matches!(f.op(i.a[0]), Op::Builtin(b) if b.name() == "%iterable");
                let Some(t) = self.fns[g].vals.get(i.a[2] as usize).filter(|t| asks && !t.objs.any()) else { continue };
                if !t.objs.list().iter().any(|&o| self.is_ours(o) && self.inherits(o, name)) {
                    same.insert(v as V, i.a[2]);
                }
            }
            if !same.is_empty() {
                self.p.fns[g].replace(&same);
            }
        }
    }
    /// Does the program give an object or what it inherits from a property of this name?
    fn inherits(&self, o: Obj, name: Atom) -> bool {
        let x = self.obj(o);
        x.props.get(&name).is_some_and(|p| p.exists) || x.proto.is_some_and(|p| self.inherits(p, name))
    }
    /// Does any property have a getter or a setter?
    pub fn has_accessors(&self) -> bool {
        self.objs.iter().any(|o| o.props.values().any(|p| p.get.is_some() || p.set.is_some()))
    }
    /// The generator that a value always is, by the number of the function that goes on with it.
    pub fn generator(&self, t: &Ty) -> Option<FnId> {
        match (t.only(OBJ), t.objs.list()) {
            (true, &[o]) => if let OKind::Generator(g) = self.obj(o).kind { Some(g) } else { None },
            _ => None,
        }
    }
    /// Is this the second half of a generator, with nothing to do when it's told to stop early? That takes following
    /// what each `yield` does when it's told to return.
    pub fn quiet(&self, f: FnId) -> bool {
        let g = &self.p.fns[f as usize];
        let Some(h) = g.halves.as_ref().filter(|h| h.resume == f) else { return false };
        let stops = |mut b: B| loop {
            let harmless = |&v: &V| match g.op(v) {
                Op::IterClose => self.ty(f, g.args(v)[0]).objs.list().iter().all(|&o| !matches!(self.obj(o).kind, OKind::Generator(_))),
                Op::Phi | Op::Copy | Op::Undef | Op::Num(_) | Op::Bool(_) | Op::Keep(_) => true,
                _ => false,
            };
            match g.b(b).term {
                _ if !g.b(b).insts.iter().all(harmless) => return false,
                Term::Jmp(t) => b = t,
                Term::Ret(_) => return true,
                _ => return false,
            }
        };
        !h.careful || g.rpo().iter().all(|&b| match &g.b(b).term {
            Term::Cases(v, to, _) if g.op(*v) == &Op::Copy && g.op(g.args(*v)[0]) == &Op::Param(2) => to.iter().all(|c| c.0 != Const::Num(F::new(crate::front::RETURN)) || stops(c.1)),
            _ => true,
        })
    }
    /// Functions that can be running more than once at a time.
    pub fn recursive(&self) -> Vec<bool> {
        let calls = self.call_graph();
        (0..calls.len())
            .map(|f| {
                let mut seen = vec![false; calls.len()];
                let mut work = calls[f].clone();
                while let Some(g) = work.pop() {
                    if !std::mem::replace(&mut seen[g as usize], true) {
                        work.extend(&calls[g as usize]);
                    }
                }
                // A generator can be entered in two ways.
                seen[f] || self.p.fns[f].halves.as_ref().is_some_and(|h| seen[h.resume as usize] || seen[h.stop as usize])
            })
            .collect()
    }
    /// Functions each function can run directly.
    pub fn call_graph(&self) -> Vec<Vec<FnId>> {
        let mut out = vec![vec![]; self.fns.len()];
        for (&(f, _), g) in &self.callees {
            for &g in g {
                if !out[f as usize].contains(&g) {
                    out[f as usize].push(g);
                }
            }
        }
        out
    }
    /// Does a function only compute? It reads nothing that changes, writes nothing, and can't fail.
    pub fn is_plain(&self, f: FnId) -> bool {
        let (g, x) = (&self.p.fns[f as usize], &self.fns[f as usize]);
        let loops = Loops::new(g, &Dom::new(g));
        loops.header.is_empty()
            && g.rpo().into_iter().filter(|&b| x.live[b as usize]).flat_map(|b| &g.b(b).insts).all(|&v| {
                let t = |i: usize| &x.vals[g.args(v)[i] as usize];
                match g.op(v) {
                    Op::Num(_) | Op::Str(_) | Op::Undef | Op::Null | Op::Bool(_) | Op::Param(_) | Op::Phi | Op::Copy | Op::Refine(_) | Op::Capture(_) => true,
                    Op::GetGlobal(g) => self.p.globals[*g as usize].constant,
                    Op::Bin(BinOp::In | BinOp::InstanceOf) => false,
                    Op::Bin(_) => !t(0).may(OBJ | BIG | SYM) && !t(1).may(OBJ | BIG | SYM),
                    Op::Un(UnOp::Not | UnOp::TypeOf) => true,
                    Op::Un(_) => !t(0).may(OBJ | BIG | SYM),
                    Op::GetProp(n) => t(0).only(OBJ) && t(0).objs.list().iter().all(|&o| {
                        let o = self.obj(o);
                        !o.dict && matches!(o.kind, OKind::Literal | OKind::Instance(_)) && o.props.get(n).is_some_and(|p| p.always && p.get.is_none())
                    }),
                    _ => false,
                }
            })
    }
    /// A function with no captured variables whose declaration runs once needs only one object, made in advance.
    pub fn is_static(&self, f: FnId) -> bool {
        self.fns[f as usize].caps.is_empty() && self.fns[f as usize].once
    }

    /// The built-in kind of error that this class extends, directly or not.
    pub fn error_of(&self, c: u32) -> Option<i64> {
        self.parents[c as usize].ty.objs.list().iter().find_map(|&p| match self.obj(p).kind {
            OKind::Class(p) => self.error_of(p),
            OKind::Builtin(b) => error_kind(b),
            _ => None,
        })
    }

    pub fn ty(&self, f: FnId, v: V) -> &Ty {
        &self.fns[f as usize].vals[v as usize]
    }

    // ----- memory -----
    /// Notes something that is thrown, or that a promise fails with.
    fn raise(&mut self, t: &Ty) {
        let mut c = std::mem::take(&mut self.thrown);
        self.grow(&mut c, t);
        self.thrown = c;
    }
    /// Adds to what a location may hold, and re-examines whatever reads it.
    fn grow(&mut self, c: &mut Cell, t: &Ty) -> bool {
        let mut new = c.ty.join(t);
        if new == c.ty {
            return false;
        }
        self.changed.get_or_insert(self.at);
        c.grown += 1;
        if c.grown > 12 {
            new.num = new.num.widen(&c.ty.num, &[]);
        }
        c.ty = new;
        self.wake(c.readers.clone());
        true
    }
    fn note(c: &mut Cell, r: Reader) {
        if let Err(at) = c.readers.binary_search(&r) {
            c.readers.insert(at, r);
        }
    }

    // ----- abstract objects -----
    pub(crate) fn object(&mut self, kind: OKind, site: Reader) -> Obj {
        self.objs.push(AObj {
            kind,
            props: Default::default(),
            elem: Cell::default(),
            key: Cell::default(),
            len: Cell::default(),
            tuple: None,
            dict: false,
            error: false,
            bare: false,
            rootless: false,
            holes: false,
            shrinks: false,
            beside: false,
            gaps: false,
            frozen: false,
            cloned: self.nested > 0,
            generic: self.nested > 0,
            proto: None,
            over: vec![],
            watch: vec![],
            site,
        });
        self.wake(self.json.clone());
        self.objs.len() as Obj - 1
    }
    /// The object made at this instruction. `k` tells apart several made by one instruction.
    pub(crate) fn at(&mut self, f: FnId, v: V, k: u8, kind: OKind) -> Obj {
        let k = if self.nested > 0 { k | 64 } else { k };
        if let Some(&o) = self.sites.get(&(f, v, k)) {
            if self.obj(o).kind != kind {
                self.unsupported(f, v, "a call that can make two different kinds of objects");
            }
            return o;
        }
        let o = self.object(kind, (f, v));
        self.sites.insert((f, v, k), o);
        o
    }
    pub fn site(&self, f: FnId, v: V, k: u8) -> Option<Obj> {
        self.sites.get(&(f, v, k)).copied()
    }
    /// The one object of a kind that has only one.
    pub(crate) fn single(&mut self, kind: OKind) -> Obj {
        if let Some(&o) = self.singles.get(&kind) {
            return o;
        }
        let o = self.object(kind, (0, 0));
        self.singles.insert(kind, o);
        o
    }
    pub fn find_single(&self, kind: OKind) -> Option<Obj> {
        self.singles.get(&kind).copied()
    }
    pub fn obj(&self, o: Obj) -> &AObj {
        &self.objs[o as usize]
    }
    pub(crate) fn elem_read(&mut self, o: Obj, r: Reader) -> Ty {
        let x = &mut self.objs[o as usize];
        Self::note(&mut x.elem, r);
        x.elem.ty.clone()
    }
    pub(crate) fn elem_write(&mut self, o: Obj, t: &Ty) {
        let mut c = std::mem::take(&mut self.objs[o as usize].elem);
        self.grow(&mut c, t);
        self.objs[o as usize].elem = c;
    }
    pub(crate) fn key_read(&mut self, o: Obj, r: Reader) -> Ty {
        let x = &mut self.objs[o as usize];
        Self::note(&mut x.key, r);
        x.key.ty.clone()
    }
    pub(crate) fn key_write(&mut self, o: Obj, t: &Ty) {
        let mut c = std::mem::take(&mut self.objs[o as usize].key);
        self.grow(&mut c, t);
        self.objs[o as usize].key = c;
    }
    pub(crate) fn len_read(&mut self, o: Obj, r: Reader) -> Ty {
        let x = &mut self.objs[o as usize];
        Self::note(&mut x.len, r);
        x.len.ty.clone()
    }
    /// Is this element certainly there, as far as is known? Lengths may turn out to vary more.
    pub(super) fn inside(&mut self, f: FnId, o: Obj, base: V, index: V, r: Reader) -> bool {
        let yes = self.in_bounds(f, o, base, index);
        if yes {
            self.len_read(o, r);
            self.elem_read(o, r); // It hears when the array may get shorter.
        }
        yes
    }
    pub(crate) fn len_write(&mut self, o: Obj, n: Num) {
        let mut c = std::mem::take(&mut self.objs[o as usize].len);
        self.grow(&mut c, &Ty::num(n));
        self.objs[o as usize].len = c;
    }
    /// An array whose length or positions can change no longer has a type for each position.
    pub(crate) fn resize(&mut self, o: Obj) {
        if self.objs[o as usize].kind != OKind::Array {
            return;
        }
        if let Some(t) = self.objs[o as usize].tuple.take() {
            for c in t {
                self.elem_write(o, &c.ty);
                self.wake(c.readers);
            }
            let r = self.objs[o as usize].elem.readers.clone();
            self.wake(r);
        }
        self.len_write(o, Num::ints(0.0, ibex4_abi::MAX_LEN as f64));
    }
    /// A new array with these elements.
    pub(crate) fn array_of(&mut self, o: Obj, items: &[Ty]) {
        let len = self.objs[o as usize].len.ty.clone();
        if !len.is_none() && len.num.single() != Some(items.len() as f64) {
            // What makes it was called with an unknown number of arguments.
            self.resize(o);
        } else if len.is_none() && items.len() <= 32 {
            self.objs[o as usize].tuple = Some(vec![Cell::default(); items.len()]);
        }
        self.len_write(o, Num::constant(items.len() as f64));
        for (i, t) in items.iter().enumerate() {
            if t.may(EMPTY) {
                self.objs[o as usize].holes = true;
                self.objs[o as usize].gaps = true;
            }
            let t = t.drop(EMPTY);
            if self.objs[o as usize].tuple.is_some() {
                let mut c = std::mem::take(&mut self.objs[o as usize].tuple.as_mut().unwrap()[i]);
                self.grow(&mut c, &t);
                self.objs[o as usize].tuple.as_mut().unwrap()[i] = c;
            }
            self.elem_write(o, &t);
        }
    }

    // ----- properties -----
    pub(crate) fn atom(&mut self, s: &str) -> Atom {
        self.p.atoms.str(s)
    }
    fn method(&mut self, ty: &str, name: Atom) -> Option<Ty> {
        let n = if Some(name) == self.p.iterator { "\0iterator".into() } else { self.p.atoms.get(name) };
        let b = Bi::method(ty, &n).or_else(|| Bi::find(&format!("Object#{n}")))?;
        Some(Ty::obj(self.single(OKind::Builtin(b))))
    }
    /// What a built-in class has under a name, unless the program gave it something else.
    fn of_class(&mut self, b: Bi, name: Atom, r: Reader) -> Option<Ty> {
        let n = self.p.atoms.get(name).to_string();
        if let Some(x) = constant_of(b.name(), &n) {
            return Some(Ty::num(Num::constant(x)));
        }
        if ibex4_abi::STATICS.iter().any(|(c, list)| *c == b.name() && list.split(' ').any(|x| x == n)) {
            return Some(self.unsupported(r.0, r.1, &format!("`{}.{n}`", b.name())));
        }
        Some(Ty::obj(self.single(OKind::Builtin(Bi::of_class(b.name(), &n)?))))
    }
    /// What a kind of value gives for a name that nothing in the program defined.
    fn member(&mut self, ty: &str, name: Atom, r: Reader) -> Ty {
        if let Some(t) = self.method(ty, name) {
            return t;
        }
        let n = self.p.atoms.get(name);
        if n == "constructor" && !matches!(ty, "Typed" | "Iterator") {
            if let Some(b) = Bi::find(ty) {
                return Ty::obj(self.single(OKind::Builtin(b)));
            }
        }
        if ibex4_abi::STANDARD.iter().any(|(t, list)| (*t == ty || *t == "Object") && list.split(' ').any(|x| x == n)) {
            let what = format!("`{ty}.prototype.{n}`");
            return if self.p.fns[r.0 as usize].op(r.1) == &Op::GetProp(name) { self.doubt(r, what) } else { self.unsupported(r.0, r.1, &what) };
        }
        Ty::kinds(UNDEF)
    }
    /// How long a string can be.
    fn lengths(&self, t: &Ty) -> Num {
        let long = |&a: &Atom| self.p.atoms.get(a).encode_utf16().count() as f64;
        match t.strs.list().iter().map(long).collect::<Vec<_>>() {
            all if t.strs.any() || all.is_empty() => Num::ints(0.0, (1u32 << 29) as f64),
            all => Num::ints(all.iter().copied().fold(f64::INFINITY, f64::min), all.iter().copied().fold(0.0, f64::max)),
        }
    }
    /// Is this a name that no text stands for, so that nothing lists it?
    pub fn is_unlisted(&self, name: Atom) -> bool {
        self.is_private(name) || Some(name) == self.p.iterator
    }
    pub fn is_private(&self, name: Atom) -> bool {
        self.p.privates.contains_key(&name)
    }
    /// Where an object has a private name: itself, or on what it's an instance of. Whoever looks is told when that changes.
    fn find_private(&mut self, o: Obj, name: Atom, r: Reader) -> Option<Obj> {
        let own = self.p.privates[&name].own();
        let mut at = Some(o);
        while let Some(x) = at {
            let p = self.objs[x as usize].props.entry(name).or_default();
            Self::note(&mut p.cell, r);
            if p.exists {
                break;
            }
            at = self.obj(x).proto.filter(|_| !own);
        }
        at
    }
    /// What reading a property gives, for any kind of base.
    pub(crate) fn get_prop(&mut self, t: &Ty, name: Atom, r: Reader) -> Ty {
        let mut out = Ty::none();
        if self.is_private(name) {
            return t.objs.list().iter().fold(out, |out, &o| out.join(&self.obj_prop(o, name, o, r)));
        }
        let outer = self.asked;
        self.asked = (STR, 0);
        if t.may(STR) {
            let x = match self.p.atoms.bytes(name) {
                b"length" => Ty::num(self.lengths(t)),
                _ if self.p.atoms.is_index(name) => Ty::kinds(STR | UNDEF),
                _ => self.member("String", name, r),
            };
            out = out.join(&x);
        }
        self.asked = (NUM, 0);
        if t.may(NUM) {
            out = out.join(&self.member("Number", name, r));
        }
        self.asked = (BOOL | SYM | BIG, 0);
        if t.may(BOOL) && self.p.atoms.bytes(name) == b"constructor" {
            out = out.join(&self.member("Boolean", name, r));
        }
        if t.may(SYM | BIG) || t.may(BOOL) && self.p.atoms.bytes(name) != b"constructor" {
            out = out.join(&self.member("Object", name, r));
        }
        for &o in t.objs.list() {
            self.asked = (OBJ, o);
            out = out.join(&self.obj_prop(o, name, o, r));
        }
        self.asked = outer;
        out
    }
    /// Reads a property of one object. `this` is the object the search started from.
    pub(crate) fn obj_prop(&mut self, o: Obj, name: Atom, this: Obj, r: Reader) -> Ty {
        let kind = self.obj(o).kind;
        if self.is_private(name) {
            // The program throws if there's no such thing.
            let Some(at) = self.find_private(o, name, r) else { return Ty::none() };
            let p = &self.obj(at).props[&name];
            let (t, get) = (p.cell.ty.clone(), p.get.clone());
            return get.map_or(t, |g| self.call_value(&g, &Ty::obj(this), &[], r));
        }
        if let Some(t) = self.about_function(o, name) {
            return t;
        }
        let is = |a: &Self, text: &str| a.p.atoms.bytes(name) == text.as_bytes();
        let named = |a: &mut Self, ty: &str| a.member(ty, name, r);
        let class = match kind {
            OKind::Array | OKind::Typed(_) if is(self, "length") => return self.len_read(o, r),
            OKind::Map | OKind::Set if is(self, "size") => return Ty::num(Num::ints(0.0, ibex4_abi::MAX_LEN as f64)),
            OKind::Iter | OKind::Generator(_) => return named(self, "Iterator"),
            OKind::Regex => match self.regex_prop(o, name, r) {
                Some(t) => return t,
                None => "RegExp",
            },
            OKind::Typed(k) if is(self, "byteLength") => return Ty::num(Num::ints(0.0, (ibex4_abi::MAX_LEN as f64 * ibex4_abi::TYPED_SIZES[k as usize] as f64).min(i32::MAX as f64))),
            OKind::Typed(k) if is(self, "BYTES_PER_ELEMENT") => return Ty::num(Num::constant(ibex4_abi::TYPED_SIZES[k as usize] as f64)),
            OKind::Typed(k) if is(self, "constructor") => return Ty::obj(self.single(OKind::Builtin(Bi::find(ibex4_abi::TYPED_NAMES[k as usize]).unwrap()))),
            OKind::Typed(_) => "Typed",
            OKind::Array => "Array",
            OKind::Map => "Map",
            OKind::Set => "Set",
            OKind::Promise => "Promise",
            OKind::Builtin(b) if !self.obj(o).props.get(&name).is_some_and(|p| p.exists) && let Some(t) = self.of_class(b, name, r) => return t,
            OKind::Builtin(_) => "Function",
            _ => "",
        };
        if !class.is_empty() {
            // The program can give these properties too.
            let x = &mut self.objs[o as usize];
            let p = x.props.entry(name).or_default();
            Self::note(&mut p.cell, r);
            let mut out = p.cell.ty.clone();
            if p.exists && p.always {
                return out;
            }
            if x.dict || kind == OKind::Array && self.p.atoms.is_numeric(name) {
                Self::note(&mut x.elem, r);
                out = out.join(&x.elem.ty);
            }
            return out.join(&named(self, class));
        }
        let x = &mut self.objs[o as usize];
        let p = x.props.entry(name).or_default();
        Self::note(&mut p.cell, r);
        if p.exists && p.always && p.get.is_none() {
            return p.cell.ty.clone();
        }
        let (mut out, sure) = (p.cell.ty.clone(), p.there());
        if let Some(g) = p.get.clone() {
            out = out.join(&self.call_value(&g, &Ty::obj(this), &[], r));
            if sure {
                return out;
            }
        }
        let x = &mut self.objs[o as usize];
        if x.dict || kind == OKind::Json {
            Self::note(&mut x.elem, r);
            out = out.join(&x.elem.ty);
        }
        let (proto, rootless) = (x.proto, x.rootless);
        let up = match proto {
            Some(p) => self.obj_prop(p, name, this, r),
            None if rootless => Ty::kinds(UNDEF),
            // It can be any of them.
            None if kind == OKind::Error && self.p.atoms.bytes(name) == b"constructor" => {
                ibex4_abi::ERRORS.iter().fold(Ty::none(), |t, n| t.join(&Ty::obj(self.single(OKind::Builtin(Bi::find(n).unwrap())))))
            }
            None if matches!(kind, OKind::Function(g) if self.p.fns[g as usize].halves.is_some()) && self.p.atoms.bytes(name) == b"constructor" => {
                self.doubt(r, "`constructor` of this kind of function".into())
            }
            None => {
                let ty = if matches!(kind, OKind::Function(_) | OKind::Class(_)) { "Function" } else { "Object" };
                named(self, ty)
            }
        };
        out.join(&up)
    }
    /// What the program itself gives an object under a name, without the methods that every object has.
    pub(crate) fn given(&mut self, o: Obj, name: Atom, r: Reader) -> Ty {
        let (mut out, mut at) = (Ty::none(), Some(o));
        while let Some(x) = at.map(|i| &mut self.objs[i as usize]) {
            let p = x.props.entry(name).or_default();
            Self::note(&mut p.cell, r);
            out = out.join(&p.cell.ty);
            let (sure, get) = (p.exists && p.always || p.get.is_some() && p.there(), p.get.clone());
            if x.dict {
                Self::note(&mut x.elem, r);
                out = out.join(&x.elem.ty);
            }
            at = x.proto.filter(|_| !sure);
            if let Some(g) = get {
                out = out.join(&self.call_value(&g, &Ty::obj(o), &[], r));
            }
        }
        out
    }
    /// The `name` or `length` that every function has, unless its class defines another.
    fn about_function(&mut self, o: Obj, name: Atom) -> Option<Ty> {
        let what = match self.p.atoms.bytes(name) {
            b"name" => "name",
            b"length" => "length",
            _ => return None,
        };
        let f = match self.obj(o).kind {
            OKind::Function(f) => f,
            OKind::Class(c) => self.p.classes[c as usize].ctor,
            OKind::Builtin(b) if what == "name" => return Some(Ty::str(self.atom(b.label()))),
            OKind::Builtin(b) => return Some(Ty::num(Num::constant(ibex4_abi::expects(b.name()) as f64))),
            _ => return None,
        };
        if self.obj(o).props.get(&name).is_some_and(|p| p.exists) {
            return None;
        }
        let g = &self.p.fns[f as usize];
        Some(match what {
            "length" => Ty::num(Num::constant(g.expects as f64)),
            _ if g.nameless => Ty::string(),
            _ => {
                let name = g.name.clone();
                Ty::str(self.atom(&name))
            }
        })
    }
    /// The setter that a store may run, and whether the object may also have a property of its own by this name, which
    /// comes first.
    fn setter(&mut self, o: Obj, name: Atom, r: Reader) -> (Option<Ty>, bool) {
        let (mut at, mut own) = (Some(o), false);
        while let Some(x) = at {
            let p = self.objs[x as usize].props.entry(name).or_default();
            if x == o {
                Self::note(&mut p.cell, r);
                own = p.exists && !(p.steady() && (p.get.is_some() || p.set.is_some()));
            }
            if p.set.is_some() || x == o && p.exists && !own {
                return (p.set.clone(), own);
            }
            if p.exists && (x != o || p.always) {
                return (None, true);
            }
            at = self.obj(x).proto;
        }
        (None, true)
    }
    pub(crate) fn set_prop(&mut self, o: Obj, name: Atom, t: &Ty, define: bool, r: Reader) {
        if self.is_private(name) && !define {
            let Some(at) = self.find_private(o, name, r) else { return };
            if let Some(s) = self.obj(at).props[&name].set.clone() {
                self.call_value(&s, &Ty::obj(o), std::slice::from_ref(t), r);
            } else if !self.p.privates[&name].method {
                self.put(o, name, t);
            }
            return;
        }
        if !define {
            let (setter, own) = self.setter(o, name, r);
            if let Some(s) = setter {
                self.call_value(&s, &Ty::obj(o), std::slice::from_ref(t), r);
            }
            if !own {
                return;
            }
        }
        if self.p.atoms.bytes(name) == b"length" && self.obj(o).kind == OKind::Array {
            self.coerce(t, r);
            self.punch(o);
            return self.shrink(o);
        }
        if !self.closed(o, name) {
            self.put(o, name, t);
            if self.obj(o).kind == OKind::Array && self.p.atoms.is_numeric(name) {
                // A number names it too.
                self.objs[o as usize].beside = true;
                self.elem_write(o, t);
            }
        }
    }
    /// Is this a property that can't be changed, which the runtime says, or not yet?
    fn closed(&self, o: Obj, name: Atom) -> bool {
        let n = self.p.atoms.bytes(name);
        match self.obj(o).kind {
            OKind::Regex => regex::fixed(n),
            OKind::Typed(_) => n == b"length",
            OKind::Map | OKind::Set => n == b"size",
            OKind::Builtin(_) => matches!(n, b"name" | b"length" | b"prototype"),
            OKind::Function(_) | OKind::Class(_) => matches!(n, b"name" | b"length") && !self.obj(o).props.get(&name).is_some_and(|p| p.exists),
            k => matches!(k, OKind::Iter | OKind::Generator(_)),
        }
    }
    /// Records a value for an ordinary property.
    pub(crate) fn put(&mut self, o: Obj, name: Atom, t: &Ty) {
        self.hold(o, name, t);
        if !std::mem::replace(&mut self.objs[o as usize].props[&name].stored, true) {
            self.mark(o, name, false, false);
            let p = &self.obj(o).props[&name];
            if p.get.is_some() || p.set.is_some() {
                self.tell(o, name);
            }
        }
    }
    /// Notes how an error has one of its properties: without its being listed, or only inherited.
    pub(crate) fn mark(&mut self, o: Obj, name: Atom, hidden: bool, lent: bool) {
        let p = self.objs[o as usize].props.entry(name).or_default();
        let old = (p.hidden, p.lent, p.guarded);
        p.hidden |= hidden;
        p.lent |= lent;
        // The first store makes it the object's own.
        p.guarded |= p.lent && p.stored;
        if old != (p.hidden, p.lent, p.guarded) {
            self.tell(o, name);
        }
    }
    /// Something about a property has changed: whoever has looked at it, or at all of them, looks again.
    pub(crate) fn tell(&mut self, o: Obj, name: Atom) {
        let x = &self.objs[o as usize];
        let all = [&x.watch[..], &x.props[&name].cell.readers].concat();
        self.wake(all);
    }
    /// The property may have attributes from now on.
    pub(crate) fn guard(&mut self, o: Obj, name: Atom) {
        if !std::mem::replace(&mut self.objs[o as usize].props.entry(name).or_default().guarded, true) {
            self.tell(o, name);
        }
    }
    /// Adds to what a property may be, without the program writing it.
    pub(crate) fn hold(&mut self, o: Obj, name: Atom, t: &Ty) {
        let private = self.is_unlisted(name);
        let p = self.objs[o as usize].props.entry(name).or_default();
        p.hidden |= private;
        let new = !std::mem::replace(&mut p.exists, true);
        let mut c = std::mem::take(&mut p.cell);
        // A name that is only known at run time can be this one.
        let any = Some(&self.objs[o as usize]).filter(|x| x.dict && !private).map(|x| t.join(&x.elem.ty));
        let grew = self.grow(&mut c, any.as_ref().unwrap_or(t));
        if new {
            self.wake(c.readers.clone());
        }
        self.objs[o as usize].props[&name].cell = c;
        if new || grew {
            let w = self.objs[o as usize].watch.clone();
            self.wake(w);
        }
    }
    /// A property every new object has.
    pub(crate) fn born(&mut self, o: Obj, name: Atom) {
        let private = self.is_unlisted(name);
        let p = self.objs[o as usize].props.entry(name).or_default();
        (p.exists, p.born) = (true, !p.behind);
        p.hidden |= private;
        p.always = !p.lost;
    }
    /// The property may be missing from now on.
    pub(crate) fn lose(&mut self, o: Obj, name: Atom) {
        let p = self.objs[o as usize].props.entry(name).or_default();
        let first = !std::mem::replace(&mut p.lost, true) && (p.get.is_some() || p.set.is_some());
        if std::mem::replace(&mut p.always, false) || first {
            self.tell(o, name);
        }
        // An error shows what it inherits from then on, and only the next store makes the property its own again.
        if self.obj(o).error {
            let class = if let OKind::Instance(c) = self.obj(o).kind { self.error_of(c) } else { None };
            for (n, x) in [("name", ibex4_abi::ERRORS[class.unwrap_or(0) as usize]), ("message", "")] {
                if self.atom(n) == name {
                    let x = Ty::str(self.atom(x));
                    self.hold(o, name, &x);
                    self.guard(o, name);
                }
            }
        }
    }
    /// Written, or possibly written, under a name known only at run time.
    pub(crate) fn make_dict(&mut self, o: Obj, t: &Ty) {
        if !std::mem::replace(&mut self.objs[o as usize].dict, true) {
            let mut all: Vec<Reader> = self.obj(o).watch.clone();
            self.obj(o).props.values().for_each(|p| all.extend(&p.cell.readers));
            self.wake(all);
        }
        self.elem_write(o, t);
        for name in self.obj(o).props.keys().copied().collect::<Vec<_>>() {
            if self.obj(o).props[&name].exists && !self.is_unlisted(name) {
                self.put(o, name, t);
            }
        }
    }
    /// Every property's name and type, re-examining the reader when any changes. Private ones are nobody else's business.
    pub(crate) fn all_props(&mut self, o: Obj, r: Reader) -> Vec<(Atom, Ty)> {
        let x = &mut self.objs[o as usize];
        if !x.watch.contains(&r) {
            x.watch.push(r);
        }
        x.props.iter().filter(|(n, p)| p.exists && !self.p.privates.contains_key(*n) && Some(**n) != self.p.iterator).map(|(&n, p)| (n, p.cell.ty.clone())).collect()
    }

    // ----- calls -----
    /// Calls whatever functions a value can be.
    pub(crate) fn call_value(&mut self, f: &Ty, this: &Ty, args: &[Ty], r: Reader) -> Ty {
        let mut out = Ty::none();
        for &o in f.objs.list() {
            out = out.join(&match self.obj(o).kind {
                OKind::Function(g) => self.call_fn(g, this, args, r),
                OKind::Builtin(b) => self.call_builtin(b, this, args, r),
                _ => Ty::none(),
            });
        }
        out
    }
    /// The same, with the elements of an array after the other arguments.
    pub(crate) fn call_with_items(&mut self, f: &Ty, this: &Ty, args: Vec<Ty>, list: &Ty, r: Reader) -> Ty {
        let mut each = Ty::none();
        for &o in list.objs.list() {
            each = each.join(&self.elems(o, r));
        }
        let mut out = Ty::none();
        for &o in f.objs.list() {
            match self.obj(o).kind {
                OKind::Function(g) => {
                    // The runtime makes the call if it has to find out what the list is.
                    self.fns[g as usize].escapes |= !self.only_arrays(list);
                    out = out.join(&self.call_fn_with_items(g, this, args.clone(), list, r));
                }
                // Some of these can tell how many arguments there are.
                OKind::Builtin(b) => {
                    for more in [0, 1, 2, 3, 4, 16] {
                        let mut args = args.clone();
                        args.resize(args.len() + more, each.clone());
                        if more == 0 || !each.is_none() {
                            out = out.join(&self.call_builtin(b, this, &args, r));
                        }
                    }
                    if self.library_for(r.0, r.1, b).is_some() {
                        let what = format!("`{}` with arguments from an array", b.label());
                        self.unsupported(r.0, r.1, &what);
                    }
                }
                _ => {}
            }
        }
        out
    }
    pub(crate) fn call_fn_with_items(&mut self, g: FnId, this: &Ty, mut args: Vec<Ty>, list: &Ty, r: Reader) -> Ty {
        let each = list.objs.list().iter().fold(Ty::none(), |t, &o| t.join(&self.elems(o, r)));
        let n = self.p.fns[g as usize].nparams as usize;
        args.resize(args.len().max(n), each.join(&Ty::kinds(UNDEF)));
        // For the rest parameter.
        if !each.is_none() {
            args.push(each);
        }
        self.call_fn(g, this, &args, r)
    }
    pub fn only_arrays(&self, t: &Ty) -> bool {
        t.only(OBJ) && !t.objs.any() && t.objs.list().iter().all(|&o| self.obj(o).kind == OKind::Array)
    }
    pub(crate) fn call_fn(&mut self, g: FnId, this: &Ty, args: &[Ty], r: Reader) -> Ty {
        self.reach(g);
        let n = self.p.fns[g as usize].nparams as usize;
        for i in 0..n {
            let t = args.get(i).cloned().unwrap_or(Ty::kinds(UNDEF));
            self.param(g, i, &t);
        }
        if let Some((from, arr)) = self.fns[g as usize].rest {
            for t in args.iter().skip(from as usize) {
                self.elem_write(arr, t);
            }
        }
        let mut c = std::mem::take(&mut self.fns[g as usize].this);
        self.grow(&mut c, this);
        self.fns[g as usize].this = c;
        let c = self.callees.entry(r).or_default();
        if !c.contains(&g) {
            c.push(g);
        }
        let x = &mut self.fns[g as usize];
        if !x.callers.contains(&r) {
            x.callers.push(r);
        }
        Self::note(&mut x.ret, r);
        x.ret.ty.clone()
    }
    fn param(&mut self, g: FnId, i: usize, t: &Ty) {
        let mut c = std::mem::take(&mut self.fns[g as usize].params[i]);
        self.grow(&mut c, t);
        self.fns[g as usize].params[i] = c;
    }
    /// The runtime calls this function, so its arguments and result are untyped values.
    pub(crate) fn call_from_runtime(&mut self, f: &Ty, this: &Ty, args: &[Ty], r: Reader) -> Ty {
        for &o in f.objs.list() {
            if let OKind::Function(g) = self.obj(o).kind {
                self.fns[g as usize].escapes = true;
            }
        }
        self.call_back(f, this, args, r)
    }
    /// Calls what a built-in was given.
    pub(crate) fn call_back(&mut self, f: &Ty, this: &Ty, args: &[Ty], r: Reader) -> Ty {
        self.nested += 1;
        let t = self.call_value(f, this, args, r);
        self.nested -= 1;
        t
    }
}
