//! From source text to the JavaScript-level form. Builds SSA directly, after Braun and others (CC 2013), and
//! records what each branch proves about the values it tests.

mod arguments;
mod birth;
mod bundle;
mod class;
mod cond;
mod expr;
mod gather;
mod hidden;
mod once;
mod pairs;
mod parts;
mod pattern;
mod proof;
mod prototypes;
mod said;
mod scope;
mod split;
mod stmt;
mod streams;
mod symbols;
mod tagged;
mod tails;

use crate::ir::*;
use indexmap::IndexSet;
use oxc_allocator::Allocator;
use oxc_ast::ast::*;
use oxc_semantic::{Scoping, SemanticBuilder};
use oxc_span::{GetSpan, SourceType, Span};
use crate::builtins::Bi;
use oxc_syntax::symbol::SymbolId;
use rustc_hash::{FxHashMap, FxHashSet};
use scope::{Class as Storage, Scopes};
use smallvec::smallvec;
pub use birth::{Birth, Event};
pub use split::RETURN;
use std::rc::Rc;
pub use symbols::Atoms;

pub struct GlobalInfo {
    pub name: String,
    /// Never assigned after its declaration.
    pub constant: bool,
    /// A variable, rather than a property of `globalThis`.
    pub declared: bool,
    /// It's `undefined` until its declaration runs, or its first assignment.
    pub hoisted: bool,
    /// The function it belongs to, by the number of its scope.
    pub scope: u32,
}
pub struct Method {
    pub name: Atom,
    pub kind: u8,
    pub is_static: bool,
    pub f: FnId,
    pub caps: u16,
}
/// A name that only the code of one class knows.
pub struct Private {
    /// What the class calls itself.
    pub class: Atom,
    /// It's a method or has a getter or setter, rather than a field.
    pub method: bool,
    pub is_static: bool,
}
impl Private {
    /// Must an object have it itself? Methods and accessors come from its class.
    pub fn own(&self) -> bool {
        self.is_static || !self.method
    }
}
pub struct ClassInfo {
    pub name: Atom,
    pub ctor: FnId,
    pub has_parent: bool,
    pub ctor_caps: u16,
    pub methods: Vec<Method>,
    /// What the constructor does before anything else can see the object, and the declared fields that it gives.
    pub birth: Rc<Birth>,
    pub fields: Vec<Atom>,
    /// The declaration runs once.
    pub once: bool,
    /// Static fields that the class has before anything can look at it.
    pub statics: Vec<Atom>,
    /// A plain function that something uses with `new`.
    pub plain: bool,
    /// One of the language's own classes: its place in `abi::NATIVE`, counted from 1, and the private name under which
    /// the runtime finds what its objects are about.
    pub native: u8,
    pub held: Atom,
}
impl ClassInfo {
    pub fn new(name: Atom) -> ClassInfo {
        ClassInfo {
            name,
            ctor: 0,
            has_parent: false,
            ctor_caps: 0,
            methods: vec![],
            birth: Rc::new(Birth { clean: true, ..Birth::default() }),
            fields: vec![],
            once: false,
            statics: vec![],
            plain: false,
            native: 0,
            held: 0,
        }
    }
}
#[derive(Default)]
pub struct Program {
    pub atoms: Atoms,
    pub fns: Vec<Func>,
    pub globals: Vec<GlobalInfo>,
    pub classes: Vec<ClassInfo>,
    /// What plain functions that use `this` would be as classes.
    pub makers: FxHashMap<FnId, ClassInfo>,
    pub privates: FxHashMap<Atom, Private>,
    /// What methods do to an object that nothing else can see yet.
    pub births: FxHashMap<FnId, Rc<Birth>>,
    /// The name under which an object keeps what it inherits from, if that isn't known while compiling. It's private, so
    /// nothing else can see it.
    pub above: Atom,
    /// `Symbol.iterator`, if the program may give its own objects such a method.
    pub iterator: Option<Atom>,
    /// The same for `Symbol.asyncIterator`. The library looks for it too.
    pub async_iterator: Option<Atom>,
    /// `Symbol.toStringTag`, if it may say what one of them is.
    pub tag: Option<Atom>,
    /// Built-ins written in JavaScript.
    pub library: FxHashMap<String, FnId>,
    /// If the program's own code has to wait for something, its second half, and what it was before it was split, with
    /// the same numbers for blocks and values.
    pub whole: Option<(FnId, Func)>,
    /// Whether names of properties that a loop goes over are looked at one at a time.
    pub cases: bool,
    /// Some object has its own `toString` or `valueOf`, so turning a value into a primitive can run code.
    pub coercions: bool,
    /// It makes proxies, so reading any property can run code.
    pub proxies: bool,
    /// Objects that it makes from parsed JSON have to be like those that it makes itself. See `infer/adopt.rs`.
    pub adopts: bool,
    /// Some object has a method called `then`, so what's waited for may be one.
    pub thens: bool,
    /// The same, or some object of a class that this compiler added does.
    pub conversions: bool,
    /// Patterns, with their flags, that name Unicode properties, and the same without.
    pub spelled: FxHashMap<(Atom, u32), Atom>,
    /// Where a `catch` begins that always throws again.
    pub again: FxHashSet<u32>,
    /// The program is to stop where it gets to something that isn't supported yet, instead of being refused for it.
    pub stops: bool,
    pub file: String,
    pub source: String,
    /// What the source was, if it isn't what's in the file.
    pub origin: Option<bundle::Origin>,
    /// Where in the source the classes of the language are that this compiler added.
    pub given: std::ops::Range<u32>,
}
impl Program {
    pub fn at(&self, pos: u32) -> String {
        let (text, pos) = self.origin.as_ref().map_or((&self.source, pos), |o| (&o.text, o.place(pos)));
        let before = &text[..(pos as usize).min(text.len())];
        let line = before.matches('\n').count() + 1;
        let col = before.len() - before.rfind('\n').map_or(0, |i| i + 1) + 1;
        format!("{}:{line}:{col}", self.file)
    }
}

/// A variable during SSA construction.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Var {
    Sym(SymbolId),
    This,
    /// Everything the function was called with.
    Args,
    /// The compiler's own.
    Tmp(u32),
}
/// Memory whose current value is already in hand.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Mem {
    Prop(V, Atom),
    Global(u32),
    Cell(SymbolId),
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Path {
    Var(Var),
    Mem(Mem),
}
pub(crate) enum Ctl<'a> {
    /// What it goes over, if that has to know when the loop ends early, and where it is in the source if the loop waits
    /// for each item.
    Loop { labels: Vec<String>, brk: B, cont: B, iter: Option<(V, Option<u32>)> },
    Switch { brk: B },
    Label { label: String, brk: B },
    Finally(&'a BlockStatement<'a>),
    /// Leaving a protected region restores this handler.
    Region(Option<B>),
}
struct Slots {
    vars: FxHashMap<Var, u16>,
}

/// State for the function being lowered.
pub(crate) struct Cx<'a> {
    f: Func,
    cur: B,
    dead: bool,
    scope_owner: u32,
    vars: FxHashMap<(B, Var), V>,
    sealed: Vec<bool>,
    incomplete: FxHashMap<B, Vec<(Var, V)>>,
    known: FxHashMap<B, FxHashMap<Mem, V>>,
    now: FxHashMap<Mem, V>,
    /// Which property a value was read from, and which path a value was read through.
    read_from: FxHashMap<V, (V, Atom)>,
    came_by: FxHashMap<V, Path>,
    /// What tests prove, and where branches meet that a value comes from.
    proofs: FxHashMap<V, proof::Proof>,
    meets: FxHashMap<V, B>,
    /// What variables gave that never hold anything but numbers.
    numbers: FxHashSet<V>,
    /// The same with one symbol, or nothing yet.
    symbols: FxHashMap<V, Atom>,
    captures: Vec<(SymbolId, bool)>, // variable, and whether it's captured as a cell
    /// Which of `this` and `arguments` an arrow function shares with what's around it.
    shares: Vec<Var>,
    ctl: Vec<Ctl<'a>>,
    handler: Option<B>,
    slots: Vec<Slots>,
    class: Option<(u32, bool)>,
    /// What a derived class declares. Its fields get their values as soon as `super` is back.
    fields: &'a [ClassElement<'a>],
    /// Where an optional chain ends early.
    chain: Vec<(B, Var)>,
    /// How the program writes the value that is taken apart next, and what to call it if it isn't iterable.
    said: Option<(String, Option<String>)>,
    temps: u32,
    /// The value of a field is being read, which the program doesn't see as a part of the constructor.
    in_field: bool,
    /// What is being returned, while `finally` blocks on the way out are lowered.
    leaving: Option<V>,
}

pub struct Front<'a> {
    pub(crate) p: Program,
    pub(crate) scoping: Scoping,
    pub(crate) scopes: Scopes,
    runs: once::Runs,
    pub(crate) cx: Cx<'a>,
    pub(crate) errors: Vec<(u32, String)>,
    /// The functions around what is being lowered, as numbers of their scopes.
    inside: Vec<u32>,
    /// The private names of the classes around what is being lowered, and the classes whose static parts are.
    privates: Vec<FxHashMap<String, Atom>>,
    defining: Vec<SymbolId>,
    /// Names that have a getter or setter somewhere, so reading them twice may differ.
    accessors: FxHashSet<Atom>,
    /// Any name may, because the program defines a property that this can't see.
    any_accessor: bool,
    /// Objects themselves may have getters, not only what they inherit from.
    own_getters: bool,
    /// Something has a getter that a computed key can name, or a number can.
    getters: bool,
    number_getters: bool,
    /// Going over something may run code of the program.
    iterators: bool,
    numbers: FxHashSet<SymbolId>,
    /// The program defines `valueOf` or `toString`, so arithmetic may run its code.
    /// Properties of `globalThis` that the program assigns.
    pub(crate) global_props: FxHashMap<Atom, u32>,
    /// Symbols, by where the program makes them.
    symbols: FxHashMap<u32, Atom>,
    /// The variable that holds `console`, if the program does more with it than calling what it has.
    console: Option<u32>,
}

/// Lowers the library, then the program.
/// `converts` says that turning an object into a primitive can run code of the program, whether or not it shows, and
/// `proxies` that it makes some.
pub fn run(file: &str, source: &str, stops: bool, (converts, proxies): (bool, bool)) -> Result<Program, String> {
    let (mut text, mut origin, mut given) = (source.to_string(), None, 0..0);
    if let Some((new, from)) = bundle::rewrite(source) {
        (text, origin) = (new, Some(from));
    }
    if let Some((new, at)) = parts::add(file, &text, &mut origin) {
        (text, given) = (new, at);
    }
    let source = text.as_str();
    let library = include_str!("../library.js").to_string() + &replacers();
    let mut p = Program { file: "library.js".into(), source: library, stops, ..Default::default() };
    p.above = p.atoms.secret("prototype");
    p.privates.insert(p.above, Private { class: p.above, method: false, is_static: false });
    if source.contains("Symbol") && source.contains("iterator") {
        p.iterator = p.atoms.known("iterator");
    }
    if source.contains("await") && source.contains("for") || source.contains("asyncIterator") {
        p.async_iterator = p.atoms.known("asyncIterator");
    }
    if source.contains("toStringTag") {
        p.tag = p.atoms.known("toStringTag");
    }
    // Function 0 is the program's module body. Its place is filled last.
    p.fns.push(Func::new("main".into(), FnKind::Main));
    let (mut p, _) = module(p)?;
    for i in 1..p.fns.len() {
        (p.fns[i].ours, p.fns[i].once, p.fns[i].after, p.fns[i].scope) = (true, false, None, u32::MAX);
        let name = p.fns[i].name.clone();
        if name == "$bound" {
            (p.fns[i].sort, p.fns[i].nameless) = (ibex4_abi::FN_BOUND, true);
        } else if name.starts_with('$') {
            p.library.insert(name, i as FnId);
        }
    }
    (p.file, p.coercions, p.proxies, p.thens) = (file.into(), converts, proxies, proxies);
    (p.source, p.origin, p.given) = (source.into(), origin, given);
    let (mut p, main) = module(p)?;
    let waits = main.rpo().iter().any(|&b| main.b(b).insts.iter().any(|&v| matches!(main.op(v), Op::Await | Op::Next(_))));
    p.fns[0] = main;
    if waits {
        split::run(&mut p, 0);
    }
    Ok(p)
}

/// `replace` with a function, for patterns with each number of groups up to nine.
fn replacers() -> String {
    let each = |n: usize, text: &str| (1..=n).map(|i| text.replace('N', &i.to_string())).collect::<String>();
    let text = |n: usize| {
        let (places, groups) = (each(n, "const aN = $$start(re, N), bN = $$end(re, N);\n"), each(n, "aN < 0 ? undefined : s.slice(aN, bN), "));
        let text = include_str!("replace.js").replace("$replaceN", &format!("$replace{n}")).replace("/* count */", &(n + 1).to_string());
        text.replace("/* places */", &places).replace("/* groups */ ", &groups)
    };
    (0..10).map(text).collect()
}

/// Parses one module and lowers its functions into the program. Returns the module's own body too.
fn module(mut p: Program) -> Result<(Program, Func), String> {
    let source = p.source.clone();
    let source = source.as_str();
    let arena = Allocator::default();
    let ty = SourceType::from_path(&p.file).unwrap_or_default().with_module(true);
    let parsed = oxc_parser::Parser::new(&arena, source, ty).parse();
    macro_rules! render {
        ($d:expr) => {
            Err($d.iter().map(|d| d.clone().render_with_source_code(source).to_string()).collect::<Vec<_>>().join("\n"))
        };
    }
    if !parsed.diagnostics.is_empty() {
        return render!(parsed.diagnostics);
    }
    let program = arena.alloc(parsed.program);
    let built = SemanticBuilder::new().with_build_nodes(true).with_check_syntax_error(true).build(program);
    if !built.diagnostics.is_empty() {
        return render!(built.diagnostics);
    }
    let scoping = built.semantic.into_scoping();
    let mut runs = once::Runs::new(program, &scoping);
    p.again = std::mem::take(&mut runs.again);
    let scopes = Scopes::new(program, &scoping, &mut p, &runs);
    let mut main = Cx::new("main".into(), FnKind::Main, 0);
    main.f.scope = scoping.root_scope_id().index() as u32;
    let mut l = Front { p, scoping, scopes, runs, cx: main, errors: vec![], inside: vec![], privates: vec![], defining: vec![], accessors: Default::default(), any_accessor: false, own_getters: false, getters: false, number_getters: false, iterators: false, numbers: Default::default(), global_props: Default::default(), symbols: Default::default(), console: None };
    l.numbers = hidden::numbers(program, &l.scoping);
    expr::Special { l: &mut l }.scan(program);
    if l.p.library.is_empty() {
        // Nothing here knows the program yet.
        (l.getters, l.number_getters, l.iterators, l.p.coercions) = (true, true, true, true);
    }
    l.start(0);
    let undef = l.emit(Op::Undef, &[], 0);
    l.write(Var::This, undef);
    l.make_console();
    l.enter_scope(program.scope_id.get().unwrap(), &program.body);
    for s in &program.body {
        l.stmt(s);
    }
    l.finish();
    let mut main = std::mem::replace(&mut l.cx, Cx::new(String::new(), FnKind::Main, 0)).f;
    if l.errors.is_empty() {
        gather::run(&mut main, l.p.atoms.find("__proto__"));
        return Ok((l.p, main));
    }
    l.errors.sort();
    l.errors.dedup();
    Err(l.errors.iter().map(|(pos, m)| format!("{}: {m}", l.p.at(*pos))).collect::<Vec<_>>().join("\n"))
}

impl<'a> Cx<'a> {
    fn new(name: String, kind: FnKind, owner: u32) -> Cx<'a> {
        Cx {
            f: Func::new(name, kind),
            cur: 0,
            dead: false,
            scope_owner: owner,
            vars: Default::default(),
            sealed: vec![true],
            incomplete: Default::default(),
            known: Default::default(),
            now: Default::default(),
            read_from: Default::default(),
            came_by: Default::default(),
            proofs: Default::default(),
            meets: Default::default(),
            numbers: Default::default(),
            symbols: Default::default(),
            captures: vec![],
            shares: vec![],
            ctl: vec![],
            handler: None,
            slots: vec![],
            class: None,
            chain: vec![],
            said: None,
            fields: &[],
            temps: 0,
            in_field: false,
            leaving: None,
        }
    }
}

impl<'a> Front<'a> {
    // ----- blocks -----
    pub(crate) fn block(&mut self) -> B {
        self.cx.sealed.push(false);
        self.cx.f.block()
    }
    /// Continues in a block whose predecessors are all known.
    pub(crate) fn start(&mut self, b: B) {
        self.seal(b);
        self.enter(b);
        let preds = self.cx.f.b(b).preds.clone();
        self.cx.now = match preds.split_first() {
            None => Default::default(),
            Some((p, rest)) => {
                let mut m = self.cx.known.get(p).cloned().unwrap_or_default();
                m.retain(|k, v| rest.iter().all(|q| self.cx.known.get(q).is_some_and(|x| x.get(k) == Some(v))));
                m
            }
        };
    }
    /// Continues in a loop's first block, whose back edges come later.
    pub(crate) fn start_loop(&mut self, b: B) {
        self.enter(b);
        let p = self.cx.f.b(b).preds.first();
        self.cx.now = p.and_then(|p| self.cx.known.get(p)).cloned().unwrap_or_default();
        self.forget(None);
    }
    fn enter(&mut self, b: B) {
        self.cx.cur = b;
        self.cx.dead = b != 0 && self.cx.f.b(b).preds.is_empty();
        self.cx.f.bm(b).handler = self.cx.handler;
    }
    pub(crate) fn seal(&mut self, b: B) {
        if std::mem::replace(&mut self.cx.sealed[b as usize], true) {
            return;
        }
        for (var, phi) in self.cx.incomplete.remove(&b).unwrap_or_default() {
            self.fill_phi(b, var, phi);
        }
    }
    pub(crate) fn end(&mut self, t: Term) {
        if self.cx.dead {
            return;
        }
        let cur = self.cx.cur;
        for s in t.succs() {
            self.cx.f.add_edge(cur, s);
        }
        self.cx.f.bm(cur).term = t;
        let now = std::mem::take(&mut self.cx.now);
        self.cx.known.insert(cur, now);
        self.cx.dead = true;
    }
    pub(crate) fn jump(&mut self, b: B) {
        self.end(Term::Jmp(b));
    }
    fn finish(&mut self) {
        if !self.cx.dead {
            let u = self.emit(Op::Undef, &[], 0);
            self.end(Term::Ret(Some(u)));
        }
        for b in 0..self.cx.f.blocks.len() as B {
            self.seal(b);
            if self.cx.f.b(b).term == Term::None {
                self.cx.f.bm(b).term = Term::Dead;
            }
        }
        self.cx.f.cleanup();
        self.cx.f.trivial_phis();
        verify(&self.cx.f, "the front end");
    }

    // ----- instructions -----
    pub(crate) fn emit(&mut self, op: Op, a: &[V], pos: u32) -> V {
        if self.cx.dead {
            // Unreachable code still needs values to talk about.
            return self.cx.f.inst(Op::Undef, smallvec![], Rep::None, pos);
        }
        let hidden = self.hides(&op, a);
        let v = self.cx.f.push(self.cx.cur, op, a, Rep::None, pos);
        if hidden {
            self.forget(None);
        }
        v
    }
    /// Notes how the program writes what this calls or goes over.
    pub(crate) fn tell(&mut self, v: V, said: String) -> V {
        let a = self.p.atoms.str(&said);
        self.cx.f.said.insert(v, a);
        v
    }
    /// Whether the program ever gets here is for others to say.
    pub(crate) fn unsupported(&mut self, span: Span, what: &str) -> V {
        let a = self.p.atoms.str(what);
        self.emit(Op::Stop(a), &[], span.start)
    }
    pub(crate) fn undef(&mut self) -> V {
        self.emit(Op::Undef, &[], 0)
    }
    pub(crate) fn temp(&mut self) -> Var {
        self.cx.temps += 1;
        Var::Tmp(self.cx.temps)
    }
    pub(crate) fn number(&mut self, n: f64) -> V {
        self.emit(Op::Num(F::new(n)), &[], 0)
    }

    // ----- variables -----
    pub(crate) fn write(&mut self, var: Var, v: V) {
        let b = self.cx.cur;
        self.cx.vars.insert((b, var), v);
    }
    /// An assignment the program makes, as opposed to something learned: handlers must see it.
    pub(crate) fn assign(&mut self, var: Var, v: V, pos: u32) {
        self.write(var, v);
        let slots: Vec<u16> = self.cx.slots.iter().filter_map(|s| s.vars.get(&var).copied()).collect();
        for s in slots {
            self.emit(Op::SlotStore(s), &[v], pos);
        }
    }
    pub(crate) fn read(&mut self, var: Var) -> V {
        let b = self.cx.cur;
        self.read_in(b, var)
    }
    fn read_in(&mut self, b: B, var: Var) -> V {
        let mut path = vec![];
        let mut x = b;
        let v = loop {
            if let Some(&v) = self.cx.vars.get(&(x, var)) {
                break v;
            }
            path.push(x);
            if !self.cx.sealed[x as usize] {
                let v = self.phi(x, smallvec![]);
                self.cx.incomplete.entry(x).or_default().push((var, v));
                break v;
            }
            match *self.cx.f.b(x).preds {
                [] => break self.initial(x, var),
                // A switch can enter a block along several edges.
                [p, ref rest @ ..] if rest.iter().all(|&q| q == p) => x = p,
                _ => {
                    let v = self.phi(x, smallvec![]);
                    self.cx.vars.insert((x, var), v);
                    self.fill_phi(x, var, v);
                    break v;
                }
            }
        };
        for x in path {
            self.cx.vars.insert((x, var), v);
        }
        v
    }
    fn phi(&mut self, b: B, a: Args) -> V {
        let v = self.cx.f.inst(Op::Phi, a, Rep::None, 0);
        self.cx.f.bm(b).insts.insert(0, v);
        self.cx.meets.insert(v, b);
        v
    }
    fn fill_phi(&mut self, b: B, var: Var, phi: V) {
        let preds = self.cx.f.b(b).preds.clone();
        let a: Args = preds.iter().map(|&p| self.read_in(p, var)).collect();
        self.cx.f.insts[phi as usize].a = a;
    }
    /// The value of a variable at the function's start: a captured one, or nothing yet.
    fn initial(&mut self, b: B, var: Var) -> V {
        let op = match var {
            Var::This | Var::Args if self.cx.f.kind == FnKind::Arrow => {
                self.cx.shares.push(var);
                Op::Capture(u16::MAX - (self.cx.shares.len() - 1) as u16) // numbered when the closure is made
            }
            Var::This => Op::This,
            Var::Args => Op::Rest(0),
            Var::Sym(s) if self.scopes.itself(s) == Some(self.cx.scope_owner) => Op::SelfFn,
            Var::Sym(s) if self.scopes.owner_of(s) != self.cx.scope_owner => Op::Capture(self.capture(s, false)),
            _ => Op::Empty,
        };
        if b != 0 && !matches!(op, Op::Capture(_) | Op::This | Op::Rest(_) | Op::SelfFn) {
            // An unreachable block: any value will do.
            return self.cx.f.inst(Op::Undef, smallvec![], Rep::None, 0);
        }
        let v = self.cx.f.inst(op, smallvec![], Rep::None, 0);
        self.cx.f.bm(0).insts.insert(0, v);
        self.cx.vars.insert((0, var), v);
        v
    }
    pub(crate) fn capture(&mut self, s: SymbolId, cell: bool) -> u16 {
        if let Some(i) = self.cx.captures.iter().position(|c| c.0 == s) {
            return i as u16;
        }
        self.cx.captures.push((s, cell));
        self.cx.captures.len() as u16 - 1
    }
    /// The cell holding a captured variable that changes.
    pub(crate) fn cell(&mut self, s: SymbolId) -> V {
        let var = Var::Sym(s);
        if self.scopes.owner_of(s) == self.cx.scope_owner {
            return self.read(var);
        }
        if let Some(&v) = self.cx.vars.get(&(0, var)) {
            return v;
        }
        let i = self.capture(s, true);
        let v = self.cx.f.inst(Op::Capture(i), smallvec![], Rep::None, 0);
        self.cx.f.bm(0).insts.insert(0, v);
        self.cx.vars.insert((0, var), v);
        v
    }
    /// Is this in the function that is all the variable holds?
    fn within(&self, s: SymbolId) -> bool {
        self.scopes.itself(s).is_some_and(|f| self.inside.contains(&f))
    }
    pub(crate) fn storage(&self, s: SymbolId) -> Storage {
        if self.within(s) { Storage::Local } else { self.scopes.class(s) }
    }
    /// Makes sure that a variable's declaration has run, given what's in its place if it hasn't.
    fn check_init(&mut self, s: SymbolId, v: V, pos: u32) -> V {
        let name = self.p.atoms.str(self.scoping.symbol_name(s));
        self.emit(Op::CheckInit(name), &[v], pos)
    }
    /// Throws if this is before the variable's declaration. Gives nothing if it isn't.
    fn check_early(&mut self, s: SymbolId, pos: u32) -> Option<V> {
        if self.scopes.owner_of(s) != self.cx.scope_owner || self.within(s) || !self.scopes.too_early(s, pos) || self.defining.contains(&s) {
            return None;
        }
        let v = self.emit(Op::Empty, &[], pos);
        Some(self.check_init(s, v, pos))
    }
    pub(crate) fn load_sym(&mut self, s: SymbolId, span: Span) -> V {
        let v = self.load(s, span);
        if self.numbers.contains(&s) {
            self.cx.numbers.insert(v);
        }
        if let Some(a) = self.symbol_in(s) {
            self.cx.symbols.insert(v, a);
        }
        v
    }
    fn load(&mut self, s: SymbolId, span: Span) -> V {
        let pos = span.start;
        if let Some(v) = self.check_early(s, pos) {
            return v;
        }
        let (key, v) = match self.storage(s) {
            Storage::Local => {
                let mut v = self.read(Var::Sym(s));
                if self.scopes.switched(s) {
                    v = self.check_init(s, v, pos);
                }
                self.cx.came_by.insert(v, Path::Var(Var::Sym(s)));
                return v;
            }
            Storage::Global(g) => {
                let key = Mem::Global(g);
                if let Some(&v) = self.cx.now.get(&key) {
                    return v;
                }
                (key, self.emit(Op::GetGlobal(g), &[], pos))
            }
            Storage::Cell => {
                let key = Mem::Cell(s);
                if let Some(&v) = self.cx.now.get(&key) {
                    return v;
                }
                let c = self.cell(s);
                let v = self.emit(Op::GetCell, &[c], pos);
                (key, if self.scopes.late(s) { v } else { self.check_init(s, v, pos) })
            }
        };
        self.cx.now.insert(key, v);
        self.cx.came_by.insert(v, Path::Mem(key));
        v
    }
    pub(crate) fn store_sym(&mut self, s: SymbolId, v: V, init: bool, span: Span) {
        let pos = span.start;
        if !init && self.scopes.is_const(&self.scoping, s) {
            self.unsupported(span, "assigning to a constant");
        }
        if !init && self.scopes.lexical(s) {
            if self.check_early(s, pos).is_some() {
                return;
            }
            // A function can assign before the declaration has run, and what a `switch` declares may never exist.
            match self.storage(s) {
                Storage::Local if self.scopes.switched(s) => {
                    let old = self.read(Var::Sym(s));
                    self.check_init(s, old, pos);
                }
                Storage::Global(g) if self.scopes.owner_of(s) != self.cx.scope_owner && !self.cx.now.contains_key(&Mem::Global(g)) => {
                    self.emit(Op::GetGlobal(g), &[], pos);
                }
                Storage::Cell if !self.scopes.late(s) && !self.cx.now.contains_key(&Mem::Cell(s)) => {
                    let c = self.cell(s);
                    let old = self.emit(Op::GetCell, &[c], pos);
                    self.check_init(s, old, pos);
                }
                _ => {}
            }
        }
        match self.storage(s) {
            Storage::Local => self.assign(Var::Sym(s), v, pos),
            Storage::Global(g) => {
                self.emit(if init { Op::InitGlobal(g) } else { Op::SetGlobal(g) }, &[v], pos);
                self.cx.now.insert(Mem::Global(g), v);
            }
            Storage::Cell => {
                if init && self.scopes.late(s) {
                    let c = self.emit(Op::NewCell, &[v], pos);
                    self.write(Var::Sym(s), c);
                } else {
                    let c = self.cell(s);
                    self.emit(Op::SetCell, &[c, v], pos);
                }
                self.cx.now.insert(Mem::Cell(s), v);
            }
        }
    }
    /// Drops what's known about memory that something else may have changed. Constants stay.
    pub(crate) fn forget(&mut self, name: Option<Atom>) {
        let globals = &self.p.globals;
        self.cx.now.retain(|k, _| match (k, name) {
            (Mem::Global(g), None) => globals[*g as usize].constant,
            (Mem::Prop(_, a), Some(b)) => *a != b,
            (_, Some(_)) => true,
            _ => false,
        });
    }
    /// The same where a function waits. A declaration that hasn't run yet may run meanwhile.
    pub(crate) fn waited(&mut self) {
        self.forget(None);
        let globals = &self.p.globals;
        self.cx.now.retain(|k, _| !matches!(k, Mem::Global(g) if globals[*g as usize].hoisted));
    }
    pub(crate) fn current(&mut self, p: Path) -> Option<V> {
        match p {
            Path::Var(v) => Some(self.read(v)),
            Path::Mem(m) => self.cx.now.get(&m).copied(),
        }
    }
    pub(crate) fn learn(&mut self, p: Path, v: V) {
        self.cx.came_by.insert(v, p);
        match p {
            Path::Var(x) => self.write(x, v),
            Path::Mem(m) => {
                self.cx.now.insert(m, v);
            }
        }
    }

    // ----- functions -----
    pub(crate) fn function(
        &mut self, name: String, kind: FnKind, steps: Steps, scope: u32, params: Option<&'a FormalParameters<'a>>, body: Body<'a>, own_name: Option<SymbolId>, class: Option<(u32, bool)>, fields: &'a [ClassElement<'a>], span: Span,
    ) -> (FnId, Vec<V>) {
        let id = self.p.fns.len() as FnId;
        self.p.fns.push(Func::new(name.clone(), kind));
        let mut cx = Cx::new(name, kind, scope);
        (cx.f.pos, cx.f.steps, cx.f.class) = (span.start, steps, class);
        (cx.f.scope, cx.f.once, cx.f.after) = (scope, steps == Steps::One && self.runs.once(scope), self.runs.after.get(&scope).copied());
        cx.f.sort = match steps {
            _ if matches!(kind, FnKind::Ctor | FnKind::DerivedCtor) => ibex4_abi::FN_CLASS,
            Steps::One => ibex4_abi::FN_PLAIN,
            Steps::Awaits => ibex4_abi::FN_ASYNC,
            Steps::Yields => ibex4_abi::FN_GENERATOR,
            Steps::Both => ibex4_abi::FN_STREAM,
        };
        cx.class = class;
        cx.fields = fields;
        let outer = std::mem::replace(&mut self.cx, cx);
        self.inside.push(scope);
        self.enter(0);
        self.cx.dead = false;
        self.cx.f.nparams = params.map_or(0, |p| p.items.len()) as u16;
        self.cx.f.expects = params.map_or(0, |p| p.items.iter().take_while(|p| p.initializer.is_none()).count()) as u16;
        self.declare(scope);
        if self.scopes.symbols_in.get(&scope).is_some_and(|all| all.iter().any(|s| self.scopes.twice.contains(s))) {
            self.unsupported(span, "a `var` that repeats a parameter which the default value of another one uses in a function");
        }
        if let (FnKind::Ctor, Body::Block(_)) = (kind, &body) {
            self.init_fields(fields);
        }
        for (i, p) in params.iter().flat_map(|p| &p.items).enumerate() {
            let mut v = self.emit(Op::Param(i as u16), &[], p.span.start);
            if let Some(d) = &p.initializer {
                v = self.with_default(v, d, pattern::name_of(&p.pattern));
            } else {
                self.cx.said = Some((String::new(), None));
            }
            self.bind(&p.pattern, v, true);
        }
        if let Some((r, n)) = params.and_then(|p| Some((p.rest.as_ref()?, p.items.len() as u16))) {
            let v = self.emit(Op::Rest(n), &[], r.span.start);
            self.bind(&r.rest.argument, v, true);
        }
        if let Some(id) = own_name {
            let v = self.emit(Op::SelfFn, &[], span.start);
            self.store_sym(id, v, true, span);
        }
        if steps != Steps::One {
            self.emit(Op::Start, &[], span.start);
        }
        match body {
            Body::Block(b) => {
                self.hoist(b);
                b.iter().for_each(|s| self.stmt(s));
            }
            Body::Expr(e) => {
                let v = self.expr(e);
                self.end(Term::Ret(Some(v)));
            }
            Body::Default => self.default_ctor(fields, span),
        }
        self.finish();
        self.inside.pop();
        let done = std::mem::replace(&mut self.cx, outer);
        let mut f = done.f;
        let n = done.captures.len() as u16;
        for i in &mut f.insts {
            if let Op::Capture(k @ 0xFFF0..) = i.op {
                i.op = Op::Capture(n + (u16::MAX - k));
            }
        }
        if let (Some(&all), true) = (done.vars.get(&(0, Var::Args)), kind != FnKind::Arrow && params.is_some_and(|p| p.rest.is_some())) {
            f.insts[all as usize].op = Op::Undef;
            let what = self.p.atoms.str("`arguments` next to a rest parameter");
            let stop = f.inst(Op::Stop(what), smallvec![], Rep::None, span.start);
            f.bm(0).insts.insert(0, stop);
        }
        gather::run(&mut f, self.p.atoms.find("__proto__"));
        if steps == Steps::One {
            tails::run(&mut f);
        }
        self.p.fns[id as usize] = f;
        if steps != Steps::One {
            split::run(&mut self.p, id);
        }
        let mut caps: Vec<V> = done
            .captures
            .iter()
            .map(|&(s, cell)| if cell { self.cell(s) } else { self.read(Var::Sym(s)) })
            .collect();
        caps.extend(done.shares.iter().map(|&x| self.read(x)));
        (id, caps)
    }
}

pub(crate) enum Body<'a> {
    Block(&'a [Statement<'a>]),
    Expr(&'a Expression<'a>),
    /// The constructor a class gets when it doesn't write one.
    Default,
}
