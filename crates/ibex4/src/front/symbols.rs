//! Names: texts, and what no text is equal to: a class's private names, and symbols.
//!
//! A symbol that the program makes in one place, which runs at most once, is a name that the compiler knows, as is one
//! from the registry whose text is written out. A property under such a name is like any other.
//!
//! @ref LLP 0038#4-values-and-objects — a symbol is a name that no text is equal to

use super::*;
use oxc_syntax::operator::LogicalOperator;

/// A byte that text never has. In a name that no text is equal to, it's followed by a number.
const SECRET: u8 = 0xFF;
/// Those of the language's own symbols that programs can use, though it doesn't look for all of them yet.
const KNOWN: [&str; 5] = ["iterator", "asyncIterator", "toStringTag", "dispose", "asyncDispose"];

/// Interned strings: property names and string constants.
#[derive(Default)]
pub struct Atoms {
    all: IndexSet<Box<[u8]>, rustc_hash::FxBuildHasher>,
    symbols: FxHashMap<Atom, Symbol>,
}
/// What describes a symbol, and whether it's from the registry.
#[derive(Clone, PartialEq)]
pub struct Symbol {
    pub about: Option<String>,
    pub shared: bool,
    /// The name it has as a property of `Symbol`.
    known: Option<&'static str>,
}
impl Symbol {
    pub fn new(about: Option<String>, shared: bool) -> Symbol {
        Symbol { about, shared, known: None }
    }
}
impl Atoms {
    pub fn add(&mut self, s: &[u8]) -> Atom {
        match self.all.get_index_of(s) {
            Some(i) => i as Atom,
            None => self.all.insert_full(s.into()).0 as Atom,
        }
    }
    pub fn str(&mut self, s: &str) -> Atom {
        self.add(s.as_bytes())
    }
    pub fn find(&self, s: &str) -> Option<Atom> {
        self.find_bytes(s.as_bytes())
    }
    pub fn find_bytes(&self, s: &[u8]) -> Option<Atom> {
        self.all.get_index_of(s).map(|i| i as Atom)
    }
    /// A name that nothing else is equal to, not even the same text: what a class calls `#name`, or a symbol.
    pub fn secret(&mut self, shown: &str) -> Atom {
        let n = self.all.len() as u32;
        self.all.insert([shown.as_bytes(), &[SECRET], &n.to_le_bytes()].concat().into());
        n
    }
    pub fn is_secret(&self, a: Atom) -> bool {
        matches!(self.all[a as usize][..], [.., SECRET, _, _, _, _])
    }
    pub fn make(&mut self, s: Symbol) -> Atom {
        let a = self.secret(&format!("Symbol({})", s.about.as_deref().unwrap_or("")));
        self.symbols.insert(a, s);
        a
    }
    /// One that can be had in several places, and is the same in all of them.
    pub fn same(&mut self, s: Symbol) -> Atom {
        let old = self.symbols.iter().find(|x| *x.1 == s).map(|x| *x.0);
        old.unwrap_or_else(|| self.make(s))
    }
    /// One of the language's own.
    pub fn known(&mut self, name: &str) -> Option<Atom> {
        let known = KNOWN.into_iter().find(|n| *n == name)?;
        Some(self.same(Symbol { about: Some(format!("Symbol.{name}")), shared: false, known: Some(known) }))
    }
    pub fn symbol(&self, a: Atom) -> Option<&Symbol> {
        self.symbols.get(&a)
    }
    pub fn get(&self, a: Atom) -> String {
        String::from_utf8_lossy(self.bytes(a)).into_owned()
    }
    /// What a function is called that is the value of a property with this name.
    pub fn label(&self, a: Atom) -> String {
        match self.symbol(a) {
            Some(s) => s.about.as_ref().map_or(String::new(), |t| format!("[{t}]")),
            None => self.get(a),
        }
    }
    /// UTF-8, except that a lone surrogate is encoded as if it were a character.
    pub fn bytes(&self, a: Atom) -> &[u8] {
        let s = &self.all[a as usize];
        if self.is_secret(a) { &s[..s.len() - 5] } else { s }
    }
    /// Does this name a position in an array or a string?
    pub fn is_index(&self, a: Atom) -> bool {
        let s = self.bytes(a);
        let digits = (1..=10).contains(&s.len()) && s.iter().all(|c| c.is_ascii_digit()) && (s[0] != b'0' || s.len() == 1);
        digits && s.iter().fold(0, |n, &c| n * 10 + (c - b'0') as u64) < u32::MAX as u64
    }
    /// Can this be a number written out?
    pub fn is_numeric(&self, a: Atom) -> bool {
        let s = self.bytes(a);
        matches!(s.first(), Some(b'0'..=b'9' | b'-')) || matches!(s, b"NaN" | b"Infinity")
    }
}

/// The text that a call describes a symbol with, if it's written out. `None` inside means that there's no such text.
fn text(c: &CallExpression) -> Option<Option<String>> {
    match c.arguments.first().map(|a| a.as_expression().map(|e| e.get_inner_expression())) {
        None => Some(None),
        Some(Some(Expression::StringLiteral(s))) => s.value.as_str().map(|s| Some(s.into())),
        Some(Some(Expression::TemplateLiteral(t))) if t.expressions.is_empty() => t.quasis.first().and_then(|q| q.value.cooked.as_ref()?.as_str()).map(|s| Some(s.into())),
        _ => None,
    }
}
/// Which symbol a call gives each time that it runs, and whether that is the same one each time. `free` says whether a
/// name isn't declared in the program.
pub(super) fn made(c: &CallExpression, free: impl Fn(&IdentifierReference) -> bool) -> Option<(Symbol, bool)> {
    if c.optional || c.arguments.len() > 1 {
        return None;
    }
    match c.callee.get_inner_expression() {
        Expression::Identifier(i) if i.name == "Symbol" && free(i) => Some((Symbol::new(text(c)?, false), false)),
        Expression::StaticMemberExpression(m) if m.property.name == "for" && !m.optional => match m.object.get_inner_expression() {
            Expression::Identifier(i) if i.name == "Symbol" && free(i) => Some((Symbol::new(Some(text(c)??), true), true)),
            _ => None,
        },
        _ => None,
    }
}

/// Where a variable has its symbol from: a call at this position, or `Symbol` itself.
#[derive(Clone, Copy)]
pub enum Source {
    Call(u32),
    Known(&'static str),
}
impl Source {
    pub fn of(x: &Expression, free: impl Fn(&IdentifierReference) -> bool) -> Option<Source> {
        match x.get_inner_expression() {
            Expression::CallExpression(c) => made(c, free).map(|_| Source::Call(c.span.start)),
            Expression::StaticMemberExpression(m) if !m.optional => match m.object.get_inner_expression() {
                Expression::Identifier(i) if i.name == "Symbol" && free(i) => KNOWN.into_iter().find(|n| *n == m.property.name).map(Source::Known),
                _ => None,
            },
            _ => None,
        }
    }
}

impl<'a> Front<'a> {
    /// The symbol that a call gives, if the compiler can know it.
    fn symbol_of(&mut self, c: &CallExpression) -> Option<Atom> {
        let (s, same) = made(c, |i| self.symbol(i).is_none())?;
        if same { Some(self.p.atoms.same(s)) } else { self.symbol_at(c.span.start) }
    }
    /// The symbol that the call at this position makes, the only time that it runs.
    fn symbol_at(&mut self, pos: u32) -> Option<Atom> {
        let s = self.runs.symbols.get(&pos)?.clone();
        if s.shared {
            return Some(self.p.atoms.same(s));
        }
        if let Some(&a) = self.symbols.get(&pos) {
            return Some(a);
        }
        let a = self.p.atoms.make(s);
        self.symbols.insert(pos, a);
        Some(a)
    }
    pub(super) fn symbol_call(&mut self, c: &CallExpression) -> Option<V> {
        let a = self.symbol_of(c)?;
        Some(self.emit(Op::Sym(a), &[], c.span.start))
    }
    /// `Symbol.iterator` and the like.
    pub(super) fn known_symbol(&mut self, name: &str) -> Option<Atom> {
        self.p.atoms.known(name)
    }
    /// The symbol that the key of a property is, if that can be told from how it's written.
    pub(super) fn symbol_key(&mut self, e: &Expression) -> Option<Atom> {
        match e.get_inner_expression() {
            Expression::StaticMemberExpression(m) => match m.object.get_inner_expression() {
                Expression::Identifier(i) if self.hidden(&i.name, i.span).unwrap_or(&i.name) == "Symbol" && !m.optional && self.symbol(i).is_none() => self.known_symbol(&m.property.name),
                _ => None,
            },
            Expression::CallExpression(c) => self.symbol_of(c).filter(|&a| self.p.atoms.symbol(a).unwrap().shared),
            // One that some hosts lack, with something to take its place.
            Expression::LogicalExpression(l) if matches!(l.operator, LogicalOperator::Coalesce | LogicalOperator::Or) => self.symbol_key(&l.left),
            _ => None,
        }
    }
    /// The only thing that a variable ever holds, if that's a symbol.
    pub(super) fn symbol_in(&mut self, s: SymbolId) -> Option<Atom> {
        match *self.runs.named.get(&s)? {
            Source::Call(at) => self.symbol_at(at),
            Source::Known(name) => self.known_symbol(name),
        }
    }
    /// The symbol that a key is, also if a variable says so. That may have no value yet.
    pub(super) fn symbol_named(&mut self, e: &Expression) -> Option<Atom> {
        match e.get_inner_expression() {
            Expression::Identifier(i) => self.symbol(i).and_then(|s| self.symbol_in(s)),
            _ => self.symbol_key(e),
        }
    }
    /// The key of something that's made with its name. If a variable says that name, the program stops when it has no value.
    pub(super) fn fixed_key(&mut self, k: &'a PropertyKey<'a>, computed: bool) -> Result<Atom, V> {
        match k.as_expression().filter(|_| computed).and_then(|e| self.held_symbol(e)) {
            Some(a) => Ok(a),
            None => self.prop_key(k, computed),
        }
    }
    /// The only symbol that a variable ever holds.
    pub(super) fn held_symbol(&mut self, e: &'a Expression<'a>) -> Option<Atom> {
        if !matches!(e.get_inner_expression(), Expression::Identifier(_)) {
            return None;
        }
        let a = self.symbol_named(e)?;
        let (v, s) = (self.expr(e), self.emit(Op::Sym(a), &[], e.span().start));
        let what = self.p.atoms.str("a name whose variable has no value yet");
        self.emit(Op::Stop(what), &[v, s], e.span().start);
        Some(a)
    }
}
