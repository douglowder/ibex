//! Whole-program inference: which functions run, what every value can be, and what every object holds.
//!
//! One abstract object stands for everything made at one place in the program. The analysis is flow-insensitive
//! for memory and flow-sensitive for variables, because the front end renames a variable wherever a test teaches
//! something about it.
//!
//! @ref LLP 0038#7-the-compiler — the facts every later stage uses

mod again;
mod birth;
mod buffers;
mod builtins;
pub mod cases;
mod dates;
mod define;
mod dense;
mod early;
pub use builtins::inherited;
mod eval;
mod known;
mod makers;
mod props;
pub mod proxies;
pub mod adopt;
mod refine;
mod standard;
mod streams;
mod symbols;
mod texts;
mod turns;
pub mod regex;

pub use known::Answer;

pub use eval::{ERROR_PROPS, Root, error_kind, num_of};
pub use refine::admits;

use crate::builtins::{Bi, constant_of};
use crate::front::{ClassInfo, Program};
use crate::ir::*;
use crate::ty::*;
use cases::{ALL, Case, Region};
use eval::open_names;
use proxies::Trap;
use indexmap::IndexMap;
use rustc_hash::{FxBuildHasher, FxHashMap, FxHashSet};
use smallvec::{SmallVec, smallvec};
use std::collections::VecDeque;

pub type Obj = u32;
/// In place of an object that isn't known.
pub const NO_OBJ: Obj = u32::MAX;
/// A call of what can be more functions than this is one of "any function".
const MANY: usize = 4;
/// Working with more objects than this at once takes long.
const SLOW: usize = 24;
/// How much the analysis may look at: ten times what the largest program needed of those it finished with.
const PATIENCE: u64 = 5_000_000;
/// An instruction.
pub type Place = (FnId, V);
/// An instruction whose value depends on some memory, and in which case it does.
pub type Reader = (FnId, V, u32);
/// What makes an object: an instruction, or one of the built-ins that it can call, and which of those that this makes.
type Site = (FnId, V, Option<Bi>, u8);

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
    /// What the instances of a built-in class inherit from, by its place in the list of built-in functions.
    Standard(Bi),
    Map,
    Set,
    WeakMap,
    WeakSet,
    Typed(u8),
    /// An `ArrayBuffer`.
    Buffer,
    Regex,
    Error,
    /// An object from `JSON.parse`: any name may be there.
    Json,
    /// A variable shared with closures.
    Cell,
    Iter,
    Generator(FnId),
    /// An async generator's object, by the same number.
    Stream(FnId),
    Promise,
    /// What it stands for is under `elem`, and its handler under `key`.
    Proxy,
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
    /// Something deletes it.
    removed: bool,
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
impl AObj {
    /// May it have properties that nothing gave it by name?
    pub fn table(&self) -> bool {
        self.dict || self.numbered
    }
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
    /// Written under names known only at run time, and which ones those can be.
    pub dict: bool,
    pub names: Set,
    /// Written under numbers, which changes nothing about properties whose names aren't numbers.
    pub numbered: bool,
    /// Something deletes properties under names known only at run time.
    pub sheds: bool,
    /// Some of those names came from more than copying other objects, whose copies have what they have.
    pub filled: bool,
    /// The same with symbols.
    pub symbolic: bool,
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
    pub site: Place,
    /// Which of the objects made there it is.
    pub nth: u8,
    /// The object that it was made in a case for.
    pub model: Option<Obj>,
}

/// What to look at again, and in which case.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Work {
    Inst(FnId, V, u32),
    Block(FnId, B, u32),
    Term(FnId, B, u32),
}
impl Work {
    fn in_case(self, c: u32) -> Work {
        match self {
            Work::Inst(f, v, _) => Work::Inst(f, v, c),
            Work::Block(f, b, _) => Work::Block(f, b, c),
            Work::Term(f, b, _) => Work::Term(f, b, c),
        }
    }
}

#[derive(Default)]
pub struct FnFacts {
    pub reached: bool,
    pub vals: Vec<Ty>,
    pub live: Vec<bool>,
    pub edges: FxHashSet<(B, B)>,
    pub params: Vec<Cell>,
    /// The same for each object that a constructor is called for.
    given: FxHashMap<Obj, Vec<Cell>>,
    pub this: Cell,
    pub ret: Cell,
    pub caps: Vec<Cell>,
    slots: Vec<Cell>,
    grown: Vec<u8>,
    users: Vec<Vec<Work>>,
    block_of: Vec<B>,
    /// How many of each block's instructions have yet to give a value. Until they all do, nothing gets past it.
    pending: Vec<u32>,
    /// The parts that are looked at once for each thing that a value can be, which of them each block is in, and what's
    /// known in each case.
    regions: Vec<Region>,
    part_of: Vec<u32>,
    cases: Vec<Case>,
    pub callers: Vec<Place>,
    /// There were too many cases.
    crowded: bool,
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
    callees: FxHashMap<Place, Vec<FnId>>,
    /// Each function with those that call it, to list every pair once.
    met: rustc_hash::FxHashSet<(FnId, Place)>,
    sites: FxHashMap<Site, Obj>,
    /// Those that are told apart by the object that they are made in a case for.
    split: FxHashMap<Site, Vec<(Obj, Obj)>>,
    /// Each call's own copies of library functions, by the function that was copied.
    libs: FxHashMap<(FnId, V, FnId), FnId>,
    /// The copies that all calls share that can't have their own. See `library`.
    shared: FxHashMap<FnId, FnId>,
    /// What calls that are looked at once for each case are given in all of them. See `in_any_case`.
    in_all: FxHashMap<(FnId, V), Vec<Ty>>,
    /// Can what is being called be any of many functions?
    many: bool,
    /// Functions from here on are copies.
    copies: FnId,
    /// More than 0 while working out what a built-in calls. A built-in that's called that way knows nothing of what the
    /// compiler expects, so the objects it makes are kept apart from the others.
    nested: u32,
    /// Arrays that share the memory of another, and that one.
    pub views: FxHashSet<(Obj, Obj)>,
    /// Typed arrays with memory of their own, and the buffers of those whose program asks for it.
    buffers: FxHashMap<Obj, Option<Obj>>,
    singles: FxHashMap<OKind, Obj>,
    /// What is known of the regular expressions that each place makes.
    patterns: FxHashMap<Obj, Option<regex::Pattern>>,
    /// Properties that instances always have, but that come after some that only some have.
    late: Vec<(Obj, Atom)>,
    /// Those that come after a message that an error may already have.
    after: Vec<(Obj, Atom)>,
    /// Methods that constructors call, and what depends on which ones these are.
    relied: Vec<birth::Relied>,
    /// Writes behind the end of an array, and whether they fill it from the start.
    filling: FxHashMap<Place, bool>,
    /// The parent of each class.
    pub parents: Vec<Cell>,
    /// Plain functions that the program uses as classes, with the number of each.
    pub makers: FxHashMap<FnId, u32>,
    /// Classes whose prototype the program itself may look at.
    pub valued: FxHashSet<u32>,
    work: VecDeque<Work>,
    /// What takes long is left until there's nothing else to do, since it may well change again before that.
    later: VecDeque<Work>,
    queued: FxHashSet<Work>,
    pub errors: Vec<(u32, String)>,
    /// What isn't supported yet, if the program may stop there: all of an instruction, or calling one built-in.
    pub stops: FxHashMap<Place, Vec<(Option<Bi>, String)>>,
    /// The built-in that an instruction calls, while it's asked what that does.
    calling: Option<Bi>,
    /// While an object gets what others have.
    copying: bool,
    /// All that are being asked, one because of another, and those that call a function of the program somewhere.
    within: Vec<Bi>,
    pub calls_back: FxHashSet<Bi>,
    /// What some of the things that a value can be don't have yet, by the instruction that asks for it.
    doubts: FxHashMap<Place, Vec<((u16, Obj), String)>>,
    /// Which of them is being asked: a kind of value, and which object.
    asked: (u16, Obj),
    /// Blocks of the main program that can run more than once.
    repeats: FxHashMap<FnId, Vec<bool>>,
    /// Variables that something may read before their declarations have run.
    pub early: FxHashSet<u32>,
    /// Instructions interested in every object with a `toJSON` method.
    json: Vec<Reader>,
    /// Those that show things, and so what every object says it is.
    shows: Vec<Reader>,
    /// What turning objects into texts or numbers does, the number that each object has there, and the function whose
    /// instructions have the same numbers.
    turned: Vec<turns::Turn>,
    turns: FxHashMap<Obj, V>,
    turner: FnId,
    /// Something has run a function since this was forgotten.
    ran: bool,
    /// Those that rely on a loop going over nothing but strings.
    points: Vec<Reader>,
    /// Which function is being looked at in which case.
    case: (FnId, u32),
    /// The instruction being looked at, and the first that changed anything since this was forgotten.
    at: Place,
    changed: Option<Place>,
    /// Types that values have for the moment instead of their own.
    instead: Vec<(Place, Ty)>,
    /// The functions of the library that ask a proxy for each name, or for any other, and which name that is for each.
    askers: FxHashMap<(Trap, Option<Atom>), FnId>,
    asks: FxHashMap<FnId, Option<Atom>>,
    /// The copies of the functions of handlers that they call, and what each is a copy of.
    traps: FxHashMap<(FnId, Option<Atom>), FnId>,
    origins: FxHashMap<FnId, FnId>,
    /// Which names an instruction asks for, if it isn't written with one.
    asked_for: FxHashMap<Place, Vec<Option<Atom>>>,
    /// The front end has to start again, because the program makes a proxy.
    pub lacks_proxies: bool,
    /// What's known of objects that are made from parsed JSON, and whether there's hope in trying it that way.
    pub adopt: adopt::Adopt,
    pub lacks_check: bool,
    /// How many things the analysis has looked at, and which instructions had it look at most of the later ones.
    effort: u64,
    costly: FxHashMap<Place, u64>,
}

pub fn run(mut p: Program) -> Result<Infer, String> {
    p.fns.push(Func::new("conversions".into(), FnKind::Plain));
    let (n, g, c, adopts) = (p.fns.len(), p.globals.len(), p.classes.len(), p.adopts);
    let mut a = Infer {
        p,
        objs: vec![],
        fns: (0..n).map(|_| FnFacts::default()).collect(),
        globals: vec![Cell::default(); g],
        thrown: Cell::default(),
        callees: Default::default(),
        met: Default::default(),
        sites: Default::default(),
        split: Default::default(),
        libs: Default::default(),
        shared: Default::default(),
        in_all: Default::default(),
        many: false,
        copies: n as FnId,
        nested: 0,
        views: Default::default(),
        buffers: Default::default(),
        singles: Default::default(),
        patterns: Default::default(),
        late: vec![],
        after: vec![],
        relied: vec![],
        filling: Default::default(),
        parents: vec![Cell::default(); c],
        makers: Default::default(),
        valued: Default::default(),
        work: Default::default(),
        later: Default::default(),
        queued: Default::default(),
        errors: vec![],
        stops: Default::default(),
        calling: None,
        copying: false,
        within: vec![],
        calls_back: Default::default(),
        doubts: Default::default(),
        asked: (0, 0),
        repeats: Default::default(),
        early: Default::default(),
        json: vec![],
        shows: vec![],
        turned: vec![],
        turns: Default::default(),
        turner: n as FnId - 1,
        ran: false,
        points: vec![],
        case: (0, ALL),
        at: (0, 0),
        changed: None,
        instead: vec![],
        askers: Default::default(),
        asks: Default::default(),
        traps: Default::default(),
        origins: Default::default(),
        asked_for: Default::default(),
        lacks_proxies: false,
        adopt: Default::default(),
        lacks_check: false,
        effort: 0,
        costly: Default::default(),
    };
    a.adopt.on = adopts;
    let repeats = |f: &Func| Loops::new(f, &Dom::new(f)).of.iter().map(|l| l.is_some()).collect();
    let (number, main) = a.main();
    a.repeats = a.p.fns.iter().enumerate().filter(|(_, f)| f.once).map(|(i, f)| (i as FnId, repeats(f))).chain([(number, repeats(main))]).collect();
    a.start_turns();
    a.reach(0);
    a.settle();
    if a.lacks_proxies {
        return Ok(a);
    }
    loop {
        while a.effort <= a.patience() && (a.keep_methods() || a.keep_order() || a.note_early()) {
            a.settle();
        }
        if a.effort > a.patience() {
            a.lacks_check = a.adopt.could && !a.adopt.on;
            return if a.lacks_check { Ok(a) } else { Err(a.give_up()) };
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
    a.check_targets();
    a.settle_doubts();
    a.adopt.done = true;
    if a.errors.is_empty() {
        return Ok(a);
    }
    Err(a.report())
}

impl Infer {
    fn report(&mut self) -> String {
        self.errors.sort();
        self.errors.dedup();
        self.errors.iter().map(|(pos, m)| format!("{}: {m}", self.p.at(*pos))).collect::<Vec<_>>().join("\n")
    }
    /// If nearly everything can be nearly everywhere, the types would take too long, and they'd be of no use.
    fn give_up(&mut self) -> String {
        if let Some((&(f, v), _)) = self.costly.iter().max_by_key(|&(at, n)| (n, std::cmp::Reverse(at))) {
            let pos = self.p.fns[f as usize].insts[v as usize].pos;
            self.errors.push((pos, "so many different values can get here that working out the program's types would take too long".into()));
        }
        self.report()
    }
    /// How much work it may be. Another attempt is better than going on for long.
    fn patience(&self) -> u64 {
        if self.adopt.could && !self.adopt.on { PATIENCE / 5 } else { PATIENCE }
    }
    /// Works until nothing changes, or until it's too much work.
    fn settle(&mut self) {
        self.settle_once();
        while self.effort <= PATIENCE && self.keep_alike() {
            self.settle_once();
        }
    }
    fn settle_once(&mut self) {
        while self.effort <= self.patience() {
            let w = match self.work.pop_front() {
                Some(w) if self.is_slow(w) => {
                    self.later.push_back(w);
                    continue;
                }
                Some(w) => w,
                None => if let Some(w) = self.later.pop_front() { w } else { return },
            };
            self.queued.remove(&w);
            self.effort += 1;
            let (f, b, c) = match w {
                Work::Inst(f, v, c) => (f, self.fns[f as usize].block_of[v as usize], c),
                Work::Block(f, b, c) | Work::Term(f, b, c) => (f, b, c),
            };
            if b == NO_BLOCK {
                continue;
            }
            for c in self.fns[f as usize].cases_for(b, c) {
                if !self.fns[f as usize].is_live(b, c) {
                    continue;
                }
                self.case = (f, c);
                match w {
                    Work::Inst(_, v, _) => self.inst(f, v),
                    Work::Term(..) => self.term(f, b),
                    Work::Block(..) => {
                        for v in self.p.fns[f as usize].b(b).insts.clone() {
                            self.inst(f, v);
                        }
                        self.term(f, b);
                    }
                }
            }
            self.case = (0, ALL);
        }
    }
    /// Does an instruction work with values that can be a great many objects?
    fn is_slow(&self, w: Work) -> bool {
        let Work::Inst(f, v, _) = w else { return false };
        self.p.fns[f as usize].args(v).iter().any(|&x| self.fns[f as usize].vals[x as usize].objs.list().len() > SLOW)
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
fn limits(g: &Func, num: impl Fn(V) -> Num, phi: V) -> Vec<f64> {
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
                parts.extend(refine::apart(k, &num(a[1]), &num(a[2])));
            }
            Op::Refine(_) => {
                work.push(g.args(v)[0]);
                with.extend(g.args(v).get(1));
            }
            _ => {}
        }
    }
    with.retain(|y| !seen.contains(y));
    with.iter().map(|&y| num(y)).chain(parts).flat_map(|n| [n.lo - 1.0, n.lo, n.hi - 1.0, n.hi]).collect()
}

impl Infer {
    fn queue(&mut self, w: Work) {
        if self.queued.insert(w) {
            self.work.push_back(w);
        }
    }
    /// All calls of a function have to be looked at again.
    fn recall(&mut self, f: FnId) {
        for (g, v) in self.fns[f as usize].callers.clone() {
            self.queue(Work::Inst(g, v, ALL));
        }
    }
    fn wake(&mut self, readers: Vec<Reader>) {
        self.effort += readers.len() as u64;
        for (f, v, c) in readers {
            self.queue(Work::Inst(f, v, c));
        }
    }
    pub(crate) fn unsupported(&mut self, f: FnId, v: V, what: &str) -> Ty {
        if self.p.stops {
            let (which, all) = (self.calling, self.stops.entry((f, v)).or_default());
            if all.iter().all(|x| x.0 != which) {
                all.push((which, what.into()));
            }
            return Ty::none();
        }
        let pos = self.p.fns[f as usize].insts[v as usize].pos;
        self.errors.push((pos, format!("{what} isn't supported yet")));
        Ty::any()
    }

    /// What isn't supported about an instruction, or about its calling one built-in.
    pub fn stopped(&self, f: FnId, v: V, which: Option<Bi>) -> Option<&str> {
        self.stops.get(&(f, v))?.iter().find(|x| x.0 == which).map(|x| &x.1[..])
    }
    /// Asks what a built-in does that an instruction calls. If that isn't supported, other calls there still are.
    fn calling<T>(&mut self, b: Bi, r: Reader, ask: impl FnOnce(&mut Self) -> T) -> T {
        let apart = self.calling.is_none() && self.calls(r.0, r.1);
        if apart {
            self.calling = Some(b);
        }
        self.within.push(b);
        let x = ask(self);
        self.within.pop();
        if apart {
            self.calling = None;
        }
        x
    }

    /// The same, if nothing else can be read here. Otherwise the runtime is asked, and stops the program if it has to.
    pub(crate) fn doubt(&mut self, r: Reader, what: String) -> Ty {
        let (asked, all) = (self.asked, self.doubts.entry((r.0, r.1)).or_default());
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
        if self.p.stops {
            // The runtime says which it was.
            self.doubts = all;
            return;
        }
        all.retain(|&(f, v), list| {
            let g = &self.p.fns[f as usize];
            let t = match g.op(v) {
                Op::GetProp(_) | Op::SetProp(_) | Op::DefProp(_) | Op::SetElem => self.ty(f, g.args(v)[0]),
                Op::New => self.ty(f, g.args(v)[1]),
                _ => return false,
            };
            let lacks = |k: u16, o: Obj| list.iter().any(|x| x.0 == (k, o));
            let sure = !t.objs.any() && [STR, NUM, SYM, BOOL | BIG].iter().all(|&k| !t.may(k) || lacks(k, 0)) && t.objs.list().iter().all(|&o| lacks(OBJ, o));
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
        self.repeats.get(&f).is_some_and(|x| x.get(self.fns[f as usize].block_of[v as usize] as usize) == Some(&false))
    }
    /// Prepares a function the first time something can call it.
    pub(crate) fn reach(&mut self, f: FnId) {
        if self.fns[f as usize].reached {
            return;
        }
        let keys = if self.p.cases { cases::find(&mut self.p.fns[f as usize], self.p.atoms.find("constructor")) } else { vec![] };
        let g = &self.p.fns[f as usize];
        let mut users: Vec<Vec<Work>> = vec![vec![]; g.insts.len()];
        let mut block_of = vec![NO_BLOCK; g.insts.len()];
        let mut pending = vec![0; g.blocks.len()];
        for b in g.rpo() {
            for &v in &g.b(b).insts {
                block_of[v as usize] = b;
                pending[b as usize] += g.op(v).gives() as u32;
                for &x in g.args(v) {
                    users[x as usize].push(Work::Inst(f, v, ALL));
                }
                for x in texts::seen_by(g, v).into_iter().chain(keys.iter().find_map(|k| k.goes_over(v))) {
                    users[x as usize].push(Work::Inst(f, v, ALL));
                }
            }
            for x in g.b(b).term.uses() {
                users[x as usize].push(Work::Term(f, b, ALL));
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
        x.divide(g, &keys);
        self.queue(Work::Block(f, 0, ALL));
    }

    fn inst(&mut self, f: FnId, v: V) {
        self.at = (f, v);
        if f == self.turner {
            return self.turn(v);
        }
        let before = self.effort;
        let mut t = self.eval(f, v);
        if before > PATIENCE / 2 {
            *self.costly.entry((f, v)).or_default() += self.effort - before;
        }
        if t.may(STR) && t.strs.any() {
            t = self.few_texts(f, v).unwrap_or(t);
        }
        // What's found in one case is also part of what's known without it.
        let (mut c, mut known, mut more) = (self.case.1, None, false);
        while let Some(new) = self.record(f, v, c, known, &t) {
            more = true;
            if c == ALL {
                break;
            }
            let x = &self.fns[f as usize];
            (t, c, known) = (new, x.outer(c), Some(x.region_of(c)));
        }
        self.new_cases(f, v, self.case.1, more);
    }
    /// Adds to what a value can be in a case. Gives all of it, if that's more than before. The region of the case inside
    /// this one is given if it's `known` there.
    fn record(&mut self, f: FnId, v: V, c: u32, known: Option<u32>, t: &Ty) -> Option<Ty> {
        let (g, x, here) = (&self.p.fns[f as usize], &mut self.fns[f as usize], known.is_none());
        let old = x.ty(v, c);
        let mut new = old.join(t);
        if new == *old {
            return None;
        }
        self.changed.get_or_insert((f, v));
        let (first, before) = (old.is_none(), old.num);
        if here && first && g.op(v).gives() {
            let b = x.block_of[v as usize];
            let left = x.pending(b, c);
            *left -= 1;
            if *left == 0 && self.queued.insert(Work::Term(f, b, c)) {
                self.work.push_back(Work::Term(f, b, c));
            }
        }
        // Loops settle because a phi that keeps growing jumps to the next landmark.
        if here && g.op(v) == &Op::Phi {
            let n = x.grows(v, c);
            if n > 5 {
                let near = if n <= 40 { limits(g, |y| x.ty(y, c).num, v) } else { vec![] };
                new.num = new.num.widen(&before, &near);
            }
        }
        x.put(v, c, new.clone());
        self.tell_users(f, v, c, known);
        Some(new)
    }
    fn term(&mut self, f: FnId, b: B) {
        if *self.fns[f as usize].pending(b, self.case.1) > 0 {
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
    /// Takes out the question how to go over something where no object has a way of its own, and the one whether what's
    /// waited for has a `then` of its own.
    fn plain_loops(&mut self) {
        let name = self.p.iterator;
        for g in 0..self.fns.len() {
            let f = &self.p.fns[g];
            let mut same: FxHashMap<V, V> = Default::default();
            for (v, i) in f.insts.iter().enumerate().filter(|(_, i)| i.op == Op::Call && i.a.len() >= 3) {
                if matches!(f.op(i.a[0]), Op::Builtin(b) if b.name() == "%adopt") && self.library_at(g as FnId, v as V, "$adopt").is_none() {
                    same.insert(v as V, i.a[2]);
                }
                let asks = name.is_some() && matches!(f.op(i.a[0]), Op::Builtin(b) if b.name() == "%iterable");
                let Some(t) = self.fns[g].vals.get(i.a[2] as usize).filter(|t| asks && !t.objs.any()) else { continue };
                if !t.objs.list().iter().any(|&o| self.is_ours(o) && self.inherits(o, name.unwrap())) {
                    same.insert(v as V, i.a[2]);
                }
            }
            if !same.is_empty() {
                self.p.fns[g].replace(&same);
            }
        }
    }
    /// Does the program give an object or what it inherits from a property of this name?
    pub fn inherits(&self, o: Obj, name: Atom) -> bool {
        self.chain(o).iter().any(|&x| self.obj(x).props.get(&name).is_some_and(|p| p.exists))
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
                    Op::Num(_) | Op::Str(_) | Op::Sym(_) | Op::Undef | Op::Null | Op::Bool(_) | Op::Param(_) | Op::Phi | Op::Copy | Op::Refine(_) | Op::Capture(_) => true,
                    Op::GetGlobal(g) => self.p.globals[*g as usize].constant,
                    Op::Bin(BinOp::In | BinOp::InstanceOf) => false,
                    Op::Bin(_) => !t(0).may(OBJ | BIG | SYM) && !t(1).may(OBJ | BIG | SYM),
                    Op::Un(UnOp::Not | UnOp::TypeOf) => true,
                    Op::Un(_) => !t(0).may(OBJ | BIG | SYM),
                    Op::GetProp(n) => t(0).only(OBJ) && t(0).objs.list().iter().all(|&o| {
                        let open = self.is_open(o, *n);
                        let o = self.obj(o);
                        !open && matches!(o.kind, OKind::Literal | OKind::Instance(_)) && o.props.get(n).is_some_and(|p| p.always && p.get.is_none())
                    }),
                    _ => false,
                }
            })
    }
    /// A function with no captured variables whose declaration runs once needs only one object, made in advance.
    pub fn is_static(&self, f: FnId) -> bool {
        self.fns[f as usize].caps.is_empty() && self.fns[f as usize].once
    }

    /// Is there only one of this object, whatever the program does?
    pub fn exists_once(&self, o: Obj) -> bool {
        match self.obj(o).kind {
            OKind::Function(f) => self.is_static(f),
            OKind::Class(c) | OKind::Proto(c) => match &self.p.classes[c as usize] {
                k if k.plain => self.is_static(k.ctor),
                k => k.once,
            },
            OKind::Builtin(_) => true,
            _ => false,
        }
    }
    /// The built-in kind of error that this class extends, directly or not.
    pub fn error_of(&self, c: u32) -> Option<i64> {
        self.parents[c as usize].ty.objs.list().iter().find_map(|&p| match self.obj(p).kind {
            OKind::Class(p) => self.error_of(p),
            OKind::Builtin(b) => error_kind(b),
            _ => None,
        })
    }

    /// Which of the language's own classes written in JavaScript a class is, or extends.
    pub fn native_of(&self, c: u32) -> Option<u32> {
        if self.p.classes[c as usize].native != 0 {
            return Some(c);
        }
        self.parents[c as usize].ty.objs.list().iter().find_map(|&p| if let OKind::Class(p) = self.obj(p).kind { self.native_of(p) } else { None })
    }

    /// What a value can be, in the case that's being looked at.
    pub fn ty(&self, f: FnId, v: V) -> &Ty {
        if let Some(x) = self.instead.iter().rfind(|x| x.0 == (f, v)) {
            return &x.1;
        }
        let c = if self.case.0 == f { self.case.1 } else { ALL };
        self.fns[f as usize].ty(v, c)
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
    pub(crate) fn object(&mut self, kind: OKind, site: Place) -> Obj {
        self.objs.push(AObj {
            kind,
            props: Default::default(),
            elem: Cell::default(),
            key: Cell::default(),
            len: Cell::default(),
            tuple: None,
            dict: false,
            names: Set::Any,
            sheds: false,
            numbered: false,
            filled: false,
            symbolic: false,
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
            nth: 0,
            model: None,
        });
        self.wake([&self.json[..], &self.shows].concat());
        self.note_made(kind, self.objs.len() as Obj - 1);
        self.objs.len() as Obj - 1
    }
    /// The object made at this instruction, by the built-in that it calls if it can call several. `k` tells apart those
    /// that are made together.
    pub(crate) fn at(&mut self, f: FnId, v: V, k: u8, kind: OKind) -> Obj {
        let k = if self.nested > 0 { k | 64 } else { k };
        let s = (f, v, self.calling, k);
        let model = if self.splits(f, v, kind) { self.case_of(f) } else { None };
        let old = match model {
            None => self.sites.get(&s).copied(),
            Some(m) => self.split.get(&s).and_then(|l| l.iter().find(|x| x.0 == m)).map(|x| x.1),
        };
        if let Some(o) = old {
            if self.obj(o).kind != kind {
                self.unsupported(f, v, "a call that can make two different kinds of objects");
            }
            return o;
        }
        let o = self.object(kind, (f, v));
        (self.objs[o as usize].nth, self.objs[o as usize].model) = (k, model);
        match model {
            None => drop(self.sites.insert(s, o)),
            Some(m) => self.split.entry(s).or_default().push((m, o)),
        }
        o
    }
    /// The object that an instruction makes. If there are several for different cases, compiled code treats them alike.
    pub fn site(&self, f: FnId, v: V, by: Option<Bi>, k: u8) -> Option<Obj> {
        let s = (f, v, by.filter(|_| self.calls(f, v)), k);
        self.sites.get(&s).copied().or_else(|| Some(self.split.get(&s)?[0].1))
    }
    /// Can an instruction call one of several built-ins?
    fn calls(&self, f: FnId, v: V) -> bool {
        matches!(self.p.fns[f as usize].op(v), Op::Call | Op::CallSpread | Op::New)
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
        self.note_written(o, t, &Set::Any);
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

    // ----- calls -----
    /// Calls whatever functions a value can be.
    pub(crate) fn call_value(&mut self, f: &Ty, this: &Ty, args: &[Ty], r: Reader) -> Ty {
        let mut out = Ty::none();
        let before = std::mem::replace(&mut self.many, f.objs.list().len() > MANY);
        for &o in f.objs.list() {
            out = out.join(&match self.obj(o).kind {
                OKind::Function(g) => self.call_fn(g, this, args, r),
                OKind::Builtin(b) => self.calling(b, r, |a| a.call_builtin(b, this, args, r)),
                _ => Ty::none(),
            });
        }
        self.many = before;
        out
    }
    /// The same, with the elements of an array after the other arguments.
    pub(crate) fn call_with_items(&mut self, f: &Ty, this: &Ty, args: Vec<Ty>, list: &Ty, r: Reader) -> Ty {
        let mut each = Ty::none();
        for &o in list.objs.list() {
            each = each.join(&self.elems(o, r));
        }
        let mut out = Ty::none();
        let before = std::mem::replace(&mut self.many, f.objs.list().len() > MANY);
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
                            out = out.join(&self.calling(b, r, |a| a.call_builtin(b, this, &args, r)));
                        }
                    }
                    if self.library_for(r.0, r.1, b).is_some() {
                        let what = format!("`{}` with arguments from an array", b.label());
                        self.calling(b, r, |a| a.unsupported(r.0, r.1, &what));
                    }
                }
                _ => {}
            }
        }
        self.many = before;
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
        self.calls_back.extend(&self.within);
        self.ran = true;
        let n = self.p.fns[g as usize].nparams as usize;
        for i in 0..n {
            let t = args.get(i).cloned().unwrap_or(Ty::kinds(UNDEF));
            self.give(g, i, &t, this);
        }
        if let Some((from, arr)) = self.fns[g as usize].rest {
            for t in args.iter().skip(from as usize) {
                self.elem_write(arr, t);
            }
        }
        let mut c = std::mem::take(&mut self.fns[g as usize].this);
        self.grow(&mut c, this);
        self.fns[g as usize].this = c;
        let at = (r.0, r.1);
        if self.met.insert((g, at)) {
            self.callees.entry(at).or_default().push(g);
            self.fns[g as usize].callers.push(at);
        }
        let x = &mut self.fns[g as usize];
        Self::note(&mut x.ret, r);
        x.ret.ty.clone()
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
    /// Can the runtime call this, if it's a function?
    fn has_way_in(&self, o: Obj) -> bool {
        !matches!(self.obj(o).kind, OKind::Function(g) if !self.fns[g as usize].escapes)
    }
    /// Calls what a built-in was given.
    pub(crate) fn call_back(&mut self, f: &Ty, this: &Ty, args: &[Ty], r: Reader) -> Ty {
        self.nested += 1;
        let t = self.call_value(f, this, args, r);
        self.nested -= 1;
        t
    }
}
