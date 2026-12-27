//! Bundlers write a few small functions into every program: one that runs a module when something first asks for it,
//! one that makes an object of what a module exports, and so on. Each is used for all the modules, so everything they
//! have in common would be all that is known about any. Here the text of such a function takes the place of its name
//! where it's called, if that happens once. Those that copy properties give way to objects that are written out.
//!
//! This changes the program's text, which is then parsed again. Messages still name the places in the original.
//!
//! @ref LLP 0038#7-the-compiler — each module's exports are an object of their own

use super::once::Runs;
use super::scope::owner;
use oxc_allocator::{Allocator, Vec as List};
use oxc_ast::ast::*;
use oxc_ast_visit::{Visit, walk};
use oxc_semantic::{Scoping, SemanticBuilder};
use oxc_span::{GetSpan, SourceType, Span};
use oxc_syntax::reference::ReferenceId;
use oxc_syntax::scope::{ScopeFlags, ScopeId};
use oxc_syntax::symbol::SymbolId;
use rustc_hash::{FxHashMap, FxHashSet};
use std::fmt::Write;

use super::Front;
use crate::ir::{Op, V};

/// How often the text is gone over. What was put in place can hold more of the same.
const ROUNDS: usize = 8;
/// How long a function may be that is written out where it's called, and how much all of that may add.
const SMALL: u32 = 1000;
const ROOM: u32 = 1 << 16;
/// Stops the program unless two values are the same. Only what is written here can call it.
const STAYS: &str = "$$stays";
/// Gives a value back, unless it's a function that looks at `this`, which stops the program.
const FREE: &str = "$$free";
/// Names that an object has from the one it inherits from, which a module's exports don't hide.
const INHERITED: &str = " __proto__ constructor hasOwnProperty isPrototypeOf propertyIsEnumerable toLocaleString toString valueOf __defineGetter__ __defineSetter__ __lookupGetter__ __lookupSetter__ call apply bind arguments caller ";

/// Where the parts of a text come from that was changed.
#[derive(Default)]
pub struct Origin {
    pub text: String,
    /// For each time: where a part begins, where it was, and whether it's a copy.
    rounds: Vec<Vec<(u32, u32, bool)>>,
}
impl Origin {
    pub fn of(text: &str) -> Origin {
        Origin { text: text.into(), rounds: vec![] }
    }
    pub fn add(&mut self, parts: Vec<(u32, u32, bool)>) {
        self.rounds.push(parts);
    }
    pub fn place(&self, pos: u32) -> u32 {
        self.rounds.iter().rev().fold(pos, |pos, r| {
            let (new, old, copy) = r[r.partition_point(|p| p.0 <= pos) - 1];
            if copy { old + pos - new } else { old }
        })
    }
}

enum Part {
    Copy(Span),
    New(String),
}
use Part::*;
struct Edit {
    at: Span,
    parts: Vec<Part>,
}

/// Changes the program's text as long as there is something to gain. Returns the new one and what it was made from.
pub fn rewrite(text: &str) -> Option<(String, Origin)> {
    let mut from = Origin::default();
    let mut now = text.to_string();
    while from.rounds.len() < ROUNDS {
        let arena = Allocator::default();
        let Some(edits) = Text::new(&arena, &now).map(|t| t.edits(!from.rounds.is_empty())).filter(|e| !e.is_empty()) else { break };
        let (new, parts) = apply(&now, edits);
        now = new;
        from.rounds.push(parts);
    }
    from.text = text.into();
    (!from.rounds.is_empty()).then_some((now, from))
}
fn apply(text: &str, mut edits: Vec<Edit>) -> (String, Vec<(u32, u32, bool)>) {
    edits.sort_by_key(|e| (e.at.start, e.at.end));
    let (mut out, mut parts, mut done) = (String::new(), vec![], 0);
    let copy = |out: &mut String, from: u32, to: u32, parts: &mut Vec<_>| {
        parts.push((out.len() as u32, from, true));
        out.push_str(&text[from as usize..to as usize]);
    };
    for e in edits {
        // What is inside something that changes has to wait for the next time.
        if e.at.start < done {
            continue;
        }
        copy(&mut out, done, e.at.start, &mut parts);
        for p in e.parts {
            match p {
                Copy(s) => copy(&mut out, s.start, s.end, &mut parts),
                New(t) => {
                    parts.push((out.len() as u32, e.at.start, false));
                    out.push_str(&t);
                }
            }
        }
        done = e.at.end;
    }
    copy(&mut out, done, text.len() as u32, &mut parts);
    (out, parts)
}

/// What a function that a bundler wrote is for.
#[derive(Clone, Copy, PartialEq)]
enum Helper {
    /// Makes the object that `import * as x` gives for a module that isn't one of the language.
    Namespace,
    /// Gives an object getters, and setters that do nothing, that are given too, or none.
    Exports(Setters),
    /// Makes the object that `require` gives for a module of the language.
    Required,
    /// Loads what isn't in the bundle, which always fails.
    Require,
}
#[derive(Clone, Copy, PartialEq)]
enum Setters {
    Ignored,
    Given,
    None,
    /// None, and the getters can't be removed.
    Fixed,
}

/// What a variable is declared with.
struct Init {
    at: Span,
    /// The statement, if it does nothing else.
    alone: Option<Span>,
    kind: Kind,
}
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// A function that runs from start to end, and where its text goes on after its name.
    Function(u32),
    Arrow,
    /// Nothing happens when this is evaluated.
    Pure,
    /// There is no value.
    Empty,
    /// A call of a function with another one, which is here.
    Given(Span),
    Other,
}

struct Text<'t> {
    text: &'t str,
    s: Scoping,
    runs: Runs,
    look: Look,
    comments: Vec<Span>,
}
#[derive(Default)]
struct Look {
    /// Every name of a variable, in order.
    names: Vec<Name>,
    inits: FxHashMap<SymbolId, Init>,
    /// The last variable that the text itself declares.
    last: Option<SymbolId>,
    classes: Vec<Span>,
    /// Where the scopes of function declarations are, which exist before the statements around them run.
    hoisted: FxHashSet<u32>,
    /// Where statements begin that are only an expression, and names that stand for a property of the same name too.
    starts: FxHashSet<u32>,
    short: FxHashSet<u32>,
    /// What is read from a variable, how often it's called, and whether something it has is changed.
    read: FxHashMap<SymbolId, Vec<String>>,
    called: FxHashMap<SymbolId, usize>,
    /// Names that are called as methods of a variable.
    methods: FxHashSet<(SymbolId, String)>,
    /// `f(x)`, for two variables, and where that is.
    passed: Vec<(ReferenceId, SymbolId, Span)>,
    /// Before this the program only defines things.
    begins: u32,
    changed: FxHashSet<SymbolId>,
    /// `x = f(a, 1)`: the two variables, where `f` and `a` are, and whether there's a second argument that is true.
    made: Vec<(ReferenceId, SymbolId, Span, Span, Option<bool>)>,
    /// `x = {}; f(x, …)`: the variable, the object, the second statement, `f`, and the parts of what it's given.
    filled: Vec<Filled>,
    symbols: Vec<Option<SymbolId>>,
}
struct Name {
    at: Span,
    v: Option<SymbolId>,
    r: Option<ReferenceId>,
}
struct Filled {
    v: SymbolId,
    name: String,
    object: Span,
    statement: Span,
    f: ReferenceId,
    /// Each name, what its getter gives, and the parameter and the body of its setter.
    parts: Vec<(Span, Span, Option<(Span, Span)>)>,
    /// There is a third argument.
    given: bool,
}

impl<'t> Text<'t> {
    fn new(arena: &'t Allocator, text: &'t str) -> Option<Text<'t>> {
        let parsed = oxc_parser::Parser::new(arena, text, SourceType::mjs()).parse();
        if !parsed.diagnostics.is_empty() {
            return None;
        }
        let program = arena.alloc(parsed.program);
        let built = SemanticBuilder::new().with_build_nodes(true).with_check_syntax_error(true).build(program);
        if !built.diagnostics.is_empty() {
            return None;
        }
        let s = built.semantic.into_scoping();
        let runs = Runs::new(program, &s);
        let references = (0..s.references_len()).map(|i| s.get_reference(ReferenceId::from_usize(i)).symbol_id()).collect();
        let mut look = Look { symbols: references, ..Default::default() };
        look.visit_program(program);
        look.names.sort_by_key(|n| n.at.start);
        Some(Text { text, s, runs, look, comments: program.comments.iter().map(|c| c.span).collect() })
    }
    fn refs(&self, v: SymbolId) -> &[ReferenceId] {
        self.s.get_resolved_reference_ids(v)
    }
    fn names_in(&self, at: Span) -> &[Name] {
        let n = &self.look.names;
        &n[n.partition_point(|x| x.at.start < at.start)..n.partition_point(|x| x.at.start < at.end)]
    }
    fn declared_in(&self, v: SymbolId, at: Span) -> bool {
        at.contains_inclusive(self.s.symbol_span(v))
    }
    /// What a variable always holds once it's declared.
    fn constant(&self, v: SymbolId) -> Option<&Init> {
        let same = self.s.symbol_redeclarations(v).is_empty() && !self.refs(v).iter().any(|&r| self.s.get_reference(r).is_write());
        self.look.inits.get(&v).filter(|_| same)
    }
    /// The same for a reference to it, if it has been declared whenever control gets there.
    fn held(&self, r: ReferenceId, at: Span) -> Option<(SymbolId, &Init)> {
        let r = self.s.get_reference(r);
        let v = r.symbol_id()?;
        let init = self.constant(v)?;
        let home = self.s.symbol_scope_id(v);
        let later = init.at.end <= self.look.begins || at.start > init.at.end && self.s.scope_ancestors(r.scope_id()).take_while(|&s| s != home).all(|s| !self.look.hoisted.contains(&(s.index() as u32)));
        (later || init.kind != Kind::Arrow && self.s.symbol_flags(v).is_function()).then_some((v, init))
    }

    /// A function's text without what may differ in it: spaces, comments, and the names of its variables. Names from
    /// outside give way to what they stand for.
    fn plain(&self, at: Span, depth: u32) -> String {
        let (mut out, mut own, mut pos) = (String::new(), vec![], at.start);
        let mut number = |v: SymbolId| own.iter().position(|&x| x == v).unwrap_or_else(|| (own.push(v), own.len() - 1).1);
        let within = |s: &&Span| at.contains_inclusive(**s);
        let mut stops: Vec<(Span, Option<&Name>)> = self.names_in(at).iter().map(|n| (n.at, Some(n))).chain(self.comments.iter().filter(within).map(|&c| (c, None))).collect();
        stops.sort_by_key(|s| s.0.start);
        let bare = |out: &mut String, from: u32, to: u32| out.extend(self.text[from as usize..to.max(from) as usize].chars().filter(|c| !c.is_whitespace()));
        for (s, n) in stops {
            bare(&mut out, pos, s.start);
            pos = s.end;
            let Some(n) = n else { continue };
            let name = s.source_text(self.text);
            if self.look.short.contains(&s.start) {
                let _ = write!(out, "{name}:");
            }
            let outside = n.v.filter(|&v| !self.declared_in(v, at)).and_then(|v| self.constant(v)).filter(|i| i.kind != Kind::Other && depth < 4);
            let _ = match (n.v, outside) {
                (None, _) => write!(out, "{name}"),
                (_, Some(i)) => write!(out, "<{}>", self.plain(i.at, depth + 1)),
                (Some(v), _) => write!(out, "${}", number(v)),
            };
        }
        bare(&mut out, pos, at.end);
        out
    }
    /// The functions that bundlers wrote, by the variables that hold them.
    fn helpers(&self) -> FxHashMap<SymbolId, Helper> {
        let mut out = FxHashMap::default();
        if !self.text.contains("defineProperty") && !self.text.contains("typeof require") {
            return out;
        }
        let known = known();
        let longest = known.iter().map(|k| k.0.len()).max().unwrap_or(0) as u32;
        let root = self.s.root_scope_id();
        for (&v, i) in &self.look.inits {
            let may = matches!(i.kind, Kind::Function(_) | Kind::Arrow | Kind::Given(_)) && i.at.size() < longest * 2;
            if may && self.s.symbol_scope_id(v) == root && self.constant(v).is_some() {
                let text = self.plain(i.at, 0);
                out.extend(known.iter().find(|k| k.0 == text).map(|k| (v, k.1)));
            }
        }
        out
    }

    fn edits(&self, unused: bool) -> Vec<Edit> {
        let helpers = self.helpers();
        let mut out = vec![];
        self.namespaces(&helpers, &mut out);
        self.exports(&helpers, &mut out);
        for (&v, _) in helpers.iter().filter(|h| *h.1 == Helper::Require) {
            let i = &self.look.inits[&v];
            if let (Kind::Given(f), true) = (i.kind, self.look.called.get(&v).map_or(0, |n| *n) == self.refs(v).len()) {
                out.push(Edit { at: i.at, parts: vec![Copy(f)] });
            }
        }
        self.copies(&helpers, &mut out);
        // Nothing asks any more for what the others needed.
        if unused || !out.is_empty() {
            for (&v, i) in &self.look.inits {
                let idle = i.kind != Kind::Other && !matches!(i.kind, Kind::Given(_)) && self.refs(v).is_empty() && self.s.symbol_redeclarations(v).is_empty();
                if let Some(at) = i.alone.filter(|_| idle && self.s.symbol_scope_id(v) == self.s.root_scope_id()) {
                    out.push(Edit { at, parts: vec![New(";".into())] });
                }
            }
        }
        out
    }
    /// Functions that make others which keep their variables, or classes, where they're called once.
    fn copies(&self, helpers: &FxHashMap<SymbolId, Helper>, out: &mut Vec<Edit>) {
        let mut room = ROOM;
        for &(r, at) in &self.runs.calls {
            let Some((v, i)) = self.held(r, at).filter(|(v, i)| i.at.size() <= SMALL.min(room) && !helpers.contains_key(v)) else { continue };
            let text = i.at.source_text(self.text);
            // What these mean depends on where an arrow function is.
            let bound = i.kind == Kind::Arrow && ["this", "arguments", "new.target"].iter().any(|x| text.contains(x));
            let scope = self.s.get_reference(r).scope_id();
            let same = |n: &Name| n.v.is_some_and(|v| self.declared_in(v, i.at)) || self.s.find_binding(scope, n.at.source_text(self.text).into()) == n.v;
            if bound || self.declared_in(v, i.at) && !self.refs(v).iter().all(|&r| self.position(r, i.at).is_none()) || !self.makes(i.at) || !self.names_in(i.at).iter().filter(|n| n.r.is_some()).all(same) {
                continue;
            }
            let mut parts = match i.kind {
                Kind::Function(rest) => vec![New("(function".into()), Copy(Span::new(rest, i.at.end)), New(")".into())],
                Kind::Arrow => vec![New("(".into()), Copy(i.at), New(")".into())],
                _ => continue,
            };
            // A line may not begin with a parenthesis unless the one before it has ended.
            if self.look.starts.contains(&at.start) {
                parts.insert(0, New("0, ".into()));
            }
            room -= i.at.size();
            out.push(Edit { at, parts });
        }
    }
    fn position(&self, r: ReferenceId, at: Span) -> Option<Span> {
        self.names_in(at).iter().find(|n| n.r == Some(r)).map(|n| n.at)
    }
    fn makes(&self, at: Span) -> bool {
        let kept = |n: &Name| match (n.v, n.r) {
            (Some(v), Some(r)) if self.declared_in(v, at) => owner(&self.s, self.s.get_reference(r).scope_id()) != owner(&self.s, self.s.symbol_scope_id(v)),
            _ => false,
        };
        self.look.classes.iter().any(|&c| at.contains_inclusive(c)) || self.names_in(at).iter().any(kept)
    }

    /// Objects that the program only reads named properties from, each of which is one of the module's.
    fn namespaces(&self, helpers: &FxHashMap<SymbolId, Helper>, out: &mut Vec<Edit>) {
        struct Group {
            /// The function that gives the module, or where there's something else.
            module: Result<SymbolId, u32>,
            node: bool,
            /// Each name that is read, and whether it's called too, with this object as `this`.
            names: Vec<(String, bool)>,
            sites: Vec<Span>,
            helper: SymbolId,
        }
        let mut groups: Vec<Group> = vec![];
        for (r, v, f, arg, second) in &self.look.made {
            let Some((helper, _)) = self.held(*r, *f).filter(|h| helpers.get(&h.0) == Some(&Helper::Namespace)) else { continue };
            let refs = self.refs(*v);
            let writes = refs.iter().filter(|&&r| self.s.get_reference(r).is_write()).count();
            let reads = self.look.read.get(v).map_or(&[][..], |x| x);
            let shadowed = self.s.find_binding(self.s.get_reference(*r).scope_id(), "Object".into()).is_some();
            let declared = self.look.inits.get(v).is_some_and(|i| i.kind != Kind::Empty) as usize;
            let plain = !self.look.changed.contains(v) && self.s.symbol_redeclarations(*v).is_empty() && writes + declared == 1 && reads.len() + writes == refs.len();
            if !plain || shadowed || second.is_none() || reads.iter().any(|n| INHERITED.contains(&format!(" {n} "))) || [STAYS, FREE].iter().any(|n| self.text.contains(n)) {
                continue;
            }
            // Asking for the same module again gives the same object.
            let call = self.text[arg.start as usize..arg.end as usize].strip_suffix("()");
            let module = self.names_in(*arg).first().filter(|n| Some(n.at.source_text(self.text)) == call).and_then(|n| n.v).ok_or(arg.start);
            let node = second.unwrap();
            let i = groups.iter().position(|g| g.module == module && g.node == node).unwrap_or_else(|| {
                groups.push(Group { module, node, names: vec![], sites: vec![], helper });
                groups.len() - 1
            });
            groups[i].sites.push(*f);
            for n in reads {
                let called = self.look.methods.contains(&(*v, n.clone()));
                match groups[i].names.iter_mut().find(|x| x.0 == *n) {
                    Some(x) => x.1 |= called,
                    None => groups[i].names.push((n.clone(), called)),
                }
            }
        }
        let (first, mut lists) = (self.fresh("module"), vec![]);
        for (i, g) in groups.iter().enumerate() {
            // Two functions may give the same module. That can't be told from here, so it's looked up.
            let seen = (groups.iter().filter(|x| x.node == g.node).count() > 1).then(|| format!("{first}_{}", g.node as u32));
            let make = written(&g.names, g.node, seen.as_deref(), g.sites.len() > 1);
            let after = |helper: SymbolId| Span::empty(self.look.inits[&helper].alone.map_or(0, |s| s.end));
            if let Some(name) = seen.filter(|n| !lists.contains(n)) {
                out.push(Edit { at: after(g.helper), parts: vec![New(format!("\nconst {name} = [];"))] });
                lists.push(name);
            }
            if let [at] = g.sites[..] {
                out.push(Edit { at, parts: vec![New(format!("((m) => {{ {make} }})"))] });
                continue;
            }
            let name = format!("{first}_{}_{i}", g.node as u32);
            out.push(Edit { at: after(g.helper), parts: vec![New(format!("\nconst {name} = ((f, m, n) => (x) => {{ if (f) n = f(f = 0, m = x); {STAYS}(x, m); return n; }})((_, m) => {{ {make} }});"))] });
            out.extend(g.sites.iter().map(|&at| Edit { at, parts: vec![New(name.clone())] }));
        }
    }
    /// The beginning of names that the program doesn't have.
    fn fresh(&self, what: &str) -> String {
        (0..).map(|i| format!("${what}{i}")).find(|n| !self.text.contains(n.as_str())).unwrap()
    }
    /// Objects that get all their properties at once, right after they are made.
    fn exports(&self, helpers: &FxHashMap<SymbolId, Helper>, out: &mut Vec<Edit>) {
        let first = self.fresh("required");
        for (i, x) in self.look.filled.iter().enumerate() {
            let Some(Helper::Exports(set)) = self.held(x.f, x.statement).and_then(|h| helpers.get(&h.0).copied()) else { continue };
            if x.given != (set == Setters::Given) {
                continue;
            }
            // What `require` gives is another object, with a getter for each of these. It's always the same.
            let asked = self.look.passed.iter().filter(|p| p.1 == x.v && self.held(p.0, p.2).is_some_and(|h| helpers.get(&h.0) == Some(&Helper::Required)));
            let sites: Vec<Span> = asked.map(|p| p.2).collect();
            if !sites.is_empty() {
                let mut all = String::new();
                for (key, ..) in &x.parts {
                    let key = key.source_text(self.text);
                    let _ = match key.starts_with(['"', '\'', '[']) {
                        true => write!(all, "get {key}() {{ return {}[{key}]; }}, ", x.name),
                        false if key == "__esModule" => Ok(()),
                        false => write!(all, "get {key}() {{ return {}.{key}; }}, ", x.name),
                    };
                }
                let marked = "\"__esModule\", { writable: false, enumerable: false, configurable: false }";
                out.push(Edit { at: Span::empty(x.statement.end), parts: vec![New(format!("\nconst {first}_{i} = Object.defineProperty({{ __esModule: true, {all}}}, {marked});"))] });
                out.extend(sites.iter().map(|&at| Edit { at, parts: vec![New(format!("{first}_{i}"))] }));
            }
            let statement = |parts| Edit { at: x.statement, parts };
            if let (1, Some(at)) = (self.refs(x.v).len(), self.look.inits.get(&x.v).and_then(|i| i.alone)) {
                out.push(statement(vec![New(";".into())]));
                out.push(Edit { at, parts: vec![New(";".into())] });
                continue;
            }
            // Properties that can't be removed are only the same to a program that doesn't try.
            if set == Setters::Fixed && (self.look.changed.contains(&x.v) || self.look.read.get(&x.v).map_or(0, |r| r.len()) + 1 != self.refs(x.v).len()) {
                continue;
            }
            let mut parts = vec![New("{ ".into())];
            for &(key, body, setter) in &x.parts {
                parts.extend([New("get ".into()), Copy(key), New("() { return ".into()), Copy(body), New("; }, ".into())]);
                match setter {
                    Some((p, body)) => parts.extend([New("set ".into()), Copy(key), New("(".into()), Copy(p), New(") { ".into()), Copy(body), New("; }, ".into())]),
                    None if set == Setters::Ignored => parts.extend([New("set ".into()), Copy(key), New("(_) {}, ".into())]),
                    None => {}
                }
            }
            parts.push(New("}".into()));
            out.push(Edit { at: x.object, parts });
            out.push(statement(vec![New(";".into())]));
        }
    }
}

/// The body of a function that makes the object for the module `m`. Only what the module itself has when that happens is
/// ever there. A module that is a function gives a new object each time, which may have more by then.
fn written(names: &[(String, bool)], node: bool, seen: Option<&str>, again: bool) -> String {
    let (mut before, mut parts) = (String::new(), String::new());
    if let Some(list) = seen {
        let _ = write!(before, "{STAYS}({list}.includes(m), false); {list}.push(m); ");
    }
    let others = names.iter().any(|n| n.0 != "default");
    if !node || others {
        before += "const o = m !== null && (typeof m === \"object\" || typeof m === \"function\"); ";
    }
    if others {
        let _ = write!(before, "{STAYS}(o || m == null, true); ");
    }
    for (i, (n, called)) in names.iter().enumerate() {
        let free = |x: &str| if *called { format!("{FREE}({x})") } else { x.to_string() };
        let value = free(&format!("m.{n}"));
        let none = if again { format!("({STAYS}(typeof m === \"function\" && Object.hasOwn(m, \"{n}\"), false), void 0)") } else { "void 0".into() };
        let _ = match n.as_str() {
            "default" if node => write!(parts, "{}, ", if *called { "get default() { return $$free(m); }" } else { "default: m" }),
            "default" => write!(before, "const h{i} = o && !!m.__esModule && Object.hasOwn(m, \"default\"); ").and(write!(parts, "get default() {{ return h{i} ? {value} : {}; }}, ", free("m"))),
            _ => write!(before, "const h{i} = o && Object.hasOwn(m, \"{n}\"); {STAYS}(o && !h{i} && \"{n}\" in m, false); ").and(write!(parts, "get {n}() {{ return h{i} ? {value} : {none}; }}, ")),
        };
    }
    format!("{before}return {{ {parts}}};")
}

impl<'a> Front<'a> {
    /// A call that this file has written.
    pub(super) fn written_call(&mut self, c: &'a CallExpression<'a>) -> Option<V> {
        let Expression::Identifier(i) = &c.callee else { return None };
        if !matches!(i.name.as_str(), STAYS | FREE) || self.p.origin.as_ref().is_none_or(|o| o.text.contains(i.name.as_str())) {
            return None;
        }
        let a: Vec<V> = c.arguments.iter().map(|x| self.expr(x.to_expression())).collect();
        let what = if i.name == FREE { "a function that looks at `this`, called on what a module exports," } else { "a module whose exports change after others have asked for them" };
        let what = self.p.atoms.str(what);
        self.emit(Op::Stop(what), &a, c.span.start);
        Some(a[0])
    }
}

fn known() -> Vec<(String, Helper)> {
    include_str!("helpers.js").split("// ---- ").skip(1).map(|part| {
        let (title, text) = part.split_once('\n').unwrap();
        let helper = match title {
            "namespace" => Helper::Namespace,
            "exports, setters ignored" => Helper::Exports(Setters::Ignored),
            "exports, setters given" => Helper::Exports(Setters::Given),
            "exports, no setters" => Helper::Exports(Setters::None),
            "exports, fixed" => Helper::Exports(Setters::Fixed),
            "required" => Helper::Required,
            _ => Helper::Require,
        };
        let arena = Allocator::default();
        let t = Text::new(&arena, text).unwrap();
        (t.plain(t.look.inits[&t.look.last.unwrap()].at, 0), helper)
    }).collect()
}

fn inner<'b, 'a>(e: &'b Expression<'a>) -> &'b Expression<'a> {
    e.get_inner_expression()
}
/// The parts of an object whose values are all functions that do nothing but evaluate something.
fn values(o: &ObjectExpression, params: usize) -> Option<Vec<(String, Span, Option<Span>, Span)>> {
    o.properties.iter().map(|p| {
        let ObjectPropertyKind::ObjectProperty(p) = p else { return None };
        let Expression::ArrowFunctionExpression(f) = inner(&p.value) else { return None };
        let body = f.body.as_expression().filter(|_| !f.r#async && !p.computed && !p.method && p.kind == PropertyKind::Init)?;
        let name = p.key.static_name()?;
        let param = f.params.items.first();
        if f.params.items.len() != params || f.params.rest.is_some() || param.is_some_and(|p| p.pattern.get_binding_identifier().is_none() || p.initializer.is_some()) {
            return None;
        }
        Some((name.as_str()?.to_string(), p.key.span(), param.map(|p| p.span), body.span()))
    }).collect()
}

impl Look {
    fn symbol(&self, r: Option<ReferenceId>) -> Option<SymbolId> {
        self.symbols[r?.index()]
    }
    fn variable(&self, e: &Expression) -> Option<(SymbolId, ReferenceId)> {
        let Expression::Identifier(i) = inner(e) else { return None };
        Some((self.symbol(i.reference_id.get())?, i.reference_id.get()?))
    }
    fn kind(&self, e: &Expression) -> Kind {
        match inner(e) {
            Expression::FunctionExpression(f) if !f.r#async && !f.generator => Kind::Function(f.id.as_ref().map_or(f.span.start + "function".len() as u32, |i| i.span.end)),
            Expression::ArrowFunctionExpression(f) if !f.r#async => Kind::Arrow,
            Expression::CallExpression(c) => match (inner(&c.callee), &c.arguments[..]) {
                (Expression::ArrowFunctionExpression(_), [x]) => match x.as_expression().map(inner) {
                    Some(Expression::FunctionExpression(f)) => Kind::Given(f.span),
                    _ => Kind::Other,
                },
                _ => Kind::Other,
            },
            // What the language gives, by name.
            Expression::StaticMemberExpression(_) if self.standard(e) => Kind::Pure,
            _ => Kind::Other,
        }
    }
    fn standard(&self, e: &Expression) -> bool {
        match inner(e) {
            Expression::StaticMemberExpression(m) => self.standard(&m.object),
            Expression::Identifier(i) => self.symbol(i.reference_id.get()).is_none() && matches!(i.name.as_str(), "Object" | "Array" | "Function" | "String" | "Symbol"),
            _ => false,
        }
    }
    /// A variable gets what a function gives for one or two arguments.
    fn makes(&mut self, v: SymbolId, e: &Expression) {
        let Expression::CallExpression(c) = inner(e) else { return };
        let Some((_, r)) = self.variable(&c.callee).filter(|_| !c.optional) else { return };
        let second = match &c.arguments[..] {
            [_] => Some(false),
            [_, Argument::NumericLiteral(n)] => Some(n.value != 0.0),
            _ => None,
        };
        if let Some(x) = c.arguments.first().and_then(|x| x.as_expression()) {
            self.made.push((r, v, c.callee.span(), x.span(), second));
        }
    }
    fn fills(&mut self, a: &Statement, b: &Statement) {
        let (Statement::VariableDeclaration(d), Statement::ExpressionStatement(e)) = (a, b) else { return };
        let Some((Some(x), Some(Expression::ObjectExpression(o)))) = d.declarations.last().map(|d| (d.id.get_binding_identifier(), &d.init)) else { return };
        let Expression::CallExpression(c) = inner(&e.expression) else { return };
        let Some((_, f)) = self.variable(&c.callee).filter(|_| o.properties.is_empty() && !c.optional) else { return };
        let mut given = c.arguments.iter().map(|x| x.as_expression().map(inner));
        let (Some(Some(first)), Some(Some(Expression::ObjectExpression(all)))) = (given.next(), given.next()) else { return };
        let third = given.next();
        if self.variable(first).map(|v| v.0) != Some(x.symbol_id()) || given.next().is_some() {
            return;
        }
        let setters = match third {
            None => vec![],
            Some(Some(Expression::ObjectExpression(all))) => match values(all, 1) {
                Some(all) => all,
                None => return,
            },
            _ => return,
        };
        let Some(all) = values(all, 0) else { return };
        let setter = |n: &String| setters.iter().find(|s| s.0 == *n).map(|s| (s.2.unwrap(), s.3));
        let parts = all.iter().map(|(n, key, _, body)| (*key, *body, setter(n))).collect();
        self.filled.push(Filled { v: x.symbol_id(), name: x.name.to_string(), object: o.span, statement: e.span, f, parts, given: third.is_some() });
    }
    /// Does evaluating this run nothing that is defined elsewhere?
    fn idle(&self, e: &Expression) -> bool {
        match inner(e) {
            Expression::FunctionExpression(_) | Expression::ArrowFunctionExpression(_) | Expression::NumericLiteral(_) | Expression::StringLiteral(_) => true,
            Expression::ArrayExpression(a) => a.elements.is_empty(),
            Expression::ObjectExpression(o) => o.properties.is_empty(),
            Expression::CallExpression(c) => {
                let makes = matches!(inner(&c.callee), Expression::ArrowFunctionExpression(f) if f.body.as_expression().is_some_and(|b| self.idle(b)));
                makes && c.arguments.iter().all(|x| x.as_expression().is_some_and(|x| self.idle(x)))
            }
            _ => self.standard(e),
        }
    }
    /// What is changed or removed isn't only read.
    fn changes(&mut self, e: &Expression) {
        if let Some((v, _)) = self.variable(e) {
            self.changed.insert(v);
        }
    }
    fn number(s: &std::cell::Cell<Option<ScopeId>>) -> u32 {
        s.get().map_or(u32::MAX, |s| s.index() as u32)
    }
}
impl<'a> Visit<'a> for Look {
    fn visit_program(&mut self, p: &Program<'a>) {
        let defines = |s: &&Statement<'a>| match s {
            Statement::FunctionDeclaration(_) | Statement::EmptyStatement(_) | Statement::ImportDeclaration(_) => true,
            Statement::VariableDeclaration(d) => d.declarations.iter().all(|d| d.id.get_binding_identifier().is_some() && d.init.as_ref().is_none_or(|x| self.idle(x))),
            _ => false,
        };
        self.begins = p.body.iter().take_while(defines).last().map_or(0, |s| s.span().end);
        walk::walk_program(self, p);
    }
    fn visit_statements(&mut self, all: &List<'a, Statement<'a>>) {
        all.windows(2).for_each(|x| self.fills(&x[0], &x[1]));
        let mut last = None;
        for s in all {
            if let Statement::VariableDeclaration(d) = s {
                if let [d1] = &d.declarations[..] {
                    if let Some(i) = d1.id.get_binding_identifier() {
                        let (at, kind) = d1.init.as_ref().map_or((d1.span, Kind::Empty), |x| (inner(x).span(), self.kind(x)));
                        self.inits.insert(i.symbol_id(), Init { at, alone: Some(d.span), kind });
                        last = Some(i.symbol_id());
                    }
                }
            }
        }
        walk::walk_statements(self, all);
        self.last = last;
    }
    fn visit_expression_statement(&mut self, e: &ExpressionStatement<'a>) {
        self.starts.insert(e.span.start);
        walk::walk_expression_statement(self, e);
    }
    fn visit_variable_declarator(&mut self, d: &VariableDeclarator<'a>) {
        if let (Some(i), Some(x)) = (d.id.get_binding_identifier(), &d.init) {
            let init = Init { at: inner(x).span(), alone: None, kind: self.kind(x) };
            self.inits.entry(i.symbol_id()).or_insert(init);
            self.makes(i.symbol_id(), x);
        }
        walk::walk_variable_declarator(self, d);
    }
    fn visit_function(&mut self, f: &Function<'a>, flags: ScopeFlags) {
        if let Some(i) = f.id.as_ref().filter(|_| f.is_declaration()) {
            self.hoisted.insert(Self::number(&f.scope_id));
            if !f.r#async && !f.generator {
                self.inits.insert(i.symbol_id(), Init { at: f.span, alone: Some(f.span), kind: Kind::Function(i.span.end) });
            }
        }
        walk::walk_function(self, f, flags);
    }
    fn visit_class(&mut self, c: &Class<'a>) {
        self.classes.push(c.span);
        walk::walk_class(self, c);
    }
    fn visit_binding_identifier(&mut self, i: &BindingIdentifier<'a>) {
        self.names.push(Name { at: i.span, v: Some(i.symbol_id()), r: None });
    }
    fn visit_identifier_reference(&mut self, i: &IdentifierReference<'a>) {
        let r = i.reference_id.get();
        self.names.push(Name { at: i.span, v: self.symbol(r), r });
    }
    fn visit_object_property(&mut self, p: &ObjectProperty<'a>) {
        if p.shorthand {
            self.short.insert(p.span.start);
        }
        walk::walk_object_property(self, p);
    }
    fn visit_binding_property(&mut self, p: &BindingProperty<'a>) {
        if p.shorthand {
            self.short.insert(p.span.start);
        }
        walk::walk_binding_property(self, p);
    }
    fn visit_assignment_expression(&mut self, a: &AssignmentExpression<'a>) {
        if let (AssignmentTarget::AssignmentTargetIdentifier(i), true) = (&a.left, a.operator.is_assign()) {
            if let Some(v) = self.symbol(i.reference_id.get()) {
                self.makes(v, &a.right);
            }
        }
        walk::walk_assignment_expression(self, a);
    }
    fn visit_simple_assignment_target(&mut self, t: &SimpleAssignmentTarget<'a>) {
        if let SimpleAssignmentTarget::StaticMemberExpression(m) = t {
            self.changes(&m.object);
        }
        walk::walk_simple_assignment_target(self, t);
    }
    fn visit_unary_expression(&mut self, u: &UnaryExpression<'a>) {
        if let (true, Expression::StaticMemberExpression(m)) = (u.operator.is_delete(), inner(&u.argument)) {
            self.changes(&m.object);
        }
        walk::walk_unary_expression(self, u);
    }
    fn visit_static_member_expression(&mut self, m: &StaticMemberExpression<'a>) {
        if let Some((v, _)) = self.variable(&m.object) {
            self.read.entry(v).or_default().push(m.property.name.to_string());
        }
        walk::walk_static_member_expression(self, m);
    }
    fn visit_call_expression(&mut self, c: &CallExpression<'a>) {
        if let Some((v, r)) = self.variable(&c.callee) {
            *self.called.entry(v).or_default() += 1;
            if let ([x], false) = (&c.arguments[..], c.optional) {
                self.passed.extend(x.as_expression().and_then(|x| self.variable(x)).map(|(x, _)| (r, x, c.span)));
            }
        }
        if let Expression::StaticMemberExpression(m) = inner(&c.callee) {
            self.methods.extend(self.variable(&m.object).map(|(v, _)| (v, m.property.name.to_string())));
        }
        walk::walk_call_expression(self, c);
    }
}
