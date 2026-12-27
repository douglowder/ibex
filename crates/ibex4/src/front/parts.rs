//! Classes of the language that are written in JavaScript. The text of each that a program uses is put in front of its
//! own, so that a program without a use for one gets nothing of it.
//!
//! In there, a name that begins with `$$` is that of something built in, whatever the program calls its own things.
//!
//! @ref LLP 0038#4-values-and-objects — a class of the language is compiled like any other

use super::Front;
use super::bundle::Origin;
use crate::builtins::Bi;
use crate::ir::V;
use oxc_allocator::Allocator;
use oxc_ast::ast::*;
use oxc_ast_visit::{Visit, walk};
use oxc_semantic::{Scoping, SemanticBuilder};
use oxc_span::{SourceType, Span};
use oxc_syntax::symbol::SymbolId;
use rustc_hash::{FxHashMap, FxHashSet};
use std::ops::Range;

/// The names that programs know them by, and their text.
const PARTS: &[(&str, &str)] = &[
    (AGGREGATE, include_str!("../parts/aggregate.js")),
    ("DataView", include_str!("../parts/dataview.js")),
    ("Date", include_str!("../parts/date.js")),
    ("FinalizationRegistry", include_str!("../parts/registry.js")),
    ("WeakRef", include_str!("../parts/weakref.js")),
    ("$$baseMap", include_str!("../parts/map.js")),
    ("$$baseSet", include_str!("../parts/set.js")),
    ("$$baseWeakMap", include_str!("../parts/weakmap.js")),
    ("$$baseWeakSet", include_str!("../parts/weakset.js")),
    (TEXTS, include_str!("../parts/string.js")),
];
/// The one that `Promise.any` needs, which is in the same part.
const AGGREGATE: &str = "AggregateError";
/// What the names of classes begin with that take the place of built-in ones only for classes that extend those.
const BASE: &str = "$$base";
/// The one that `new String` makes objects of too.
const TEXTS: &str = "$$baseString";

/// What a program uses that it doesn't declare, and where first.
struct Used<'s> {
    scoping: &'s Scoping,
    first: FxHashMap<&'static str, u32>,
    /// Properties of `globalThis` that the program assigns. It has to do without those that are here.
    own: FxHashSet<String>,
}
impl Used<'_> {
    fn free(&self, i: &IdentifierReference) -> bool {
        i.reference_id.get().is_none_or(|r| self.scoping.get_reference(r).symbol_id().is_none())
    }
    fn uses(&mut self, name: &str, pos: u32) {
        if let Some(p) = PARTS.iter().find(|p| p.0 == name) {
            self.first.entry(p.0).or_insert(pos);
        }
    }
    /// The property of `globalThis` that an expression names.
    fn global<'b>(&self, m: &'b StaticMemberExpression) -> Option<&'b str> {
        matches!(m.object.get_inner_expression(), Expression::Identifier(i) if i.name == "globalThis" && self.free(i)).then_some(m.property.name.as_str())
    }
}
impl<'a> Visit<'a> for Used<'_> {
    fn visit_class(&mut self, c: &Class<'a>) {
        if let Some(Expression::Identifier(i)) = c.heritage.as_ref().map(|h| h.expression.get_inner_expression()).filter(|e| matches!(e, Expression::Identifier(i) if self.free(i))) {
            self.uses(&format!("{BASE}{}", i.name), c.span.start);
        }
        walk::walk_class(self, c);
    }
    fn visit_new_expression(&mut self, n: &NewExpression<'a>) {
        if matches!(n.callee.get_inner_expression(), Expression::Identifier(i) if i.name == "String" && self.free(i)) {
            self.uses(TEXTS, n.span.start);
        }
        walk::walk_new_expression(self, n);
    }
    fn visit_identifier_reference(&mut self, i: &IdentifierReference<'a>) {
        if self.free(i) {
            self.uses(&i.name, i.span.start);
        }
    }
    fn visit_static_member_expression(&mut self, m: &StaticMemberExpression<'a>) {
        if let Some(name) = self.global(m) {
            self.uses(name, m.span.start);
        }
        if m.property.name == "any" && matches!(&m.object, Expression::Identifier(i) if i.name == "Promise" && self.free(i)) {
            self.uses(AGGREGATE, m.span.start);
        }
        // Some functions of a class are there without it.
        if !matches!(&m.object, Expression::Identifier(i) if self.free(i) && Bi::find(&format!("{}.{}", i.name, m.property.name)).is_some()) {
            walk::walk_static_member_expression(self, m);
        }
    }
    fn visit_simple_assignment_target(&mut self, t: &SimpleAssignmentTarget<'a>) {
        if let SimpleAssignmentTarget::StaticMemberExpression(m) = t {
            self.own.extend(self.global(m).map(String::from));
        }
        walk::walk_simple_assignment_target(self, t);
    }
}

/// The program's text with what it needs, and where that is. `from` then says where everything was before.
pub fn add(file: &str, text: &str, from: &mut Option<Origin>) -> Option<(String, Range<u32>)> {
    let mentions = |name: &str| match name.strip_prefix(BASE) {
        Some(_) if name == TEXTS && text.match_indices("String").any(|(i, _)| text[..i].trim_end_matches([' ', '\n', '(']).ends_with("new")) => true,
        Some(name) => text.contains("extends") && text.contains(name),
        None => text.contains(name) || name == AGGREGATE && text.contains(".any"),
    };
    if !PARTS.iter().any(|p| mentions(p.0)) {
        return None;
    }
    let arena = Allocator::default();
    let parsed = oxc_parser::Parser::new(&arena, text, SourceType::from_path(file).unwrap_or_default().with_module(true)).parse();
    if !parsed.diagnostics.is_empty() {
        return None;
    }
    let scoping = SemanticBuilder::new().build(&parsed.program).semantic.into_scoping();
    let mut used = Used { scoping: &scoping, first: Default::default(), own: Default::default() };
    used.visit_program(&parsed.program);
    let needed = |name: &str| used.first.get(name).copied().filter(|_| !used.own.contains(name) && scoping.get_root_binding(name.into()).is_none());
    let parts: Vec<(u32, &str)> = PARTS.iter().filter_map(|p| Some((needed(p.0)?, p.1))).collect();
    if parts.is_empty() {
        return None;
    }
    // A first line that says what runs the program has to stay the first.
    let start = if text.starts_with("#!") { text.find('\n').map_or(text.len(), |i| i + 1) } else { 0 };
    let (mut out, mut round) = (text[..start].to_string(), vec![(0, 0, true)]);
    for (first, part) in parts {
        round.push((out.len() as u32, first, false));
        out += part;
    }
    let end = out.len() as u32;
    round.push((end, start as u32, true));
    out += &text[start..];
    from.get_or_insert_with(|| Origin::of(text)).add(round);
    Some((out, start as u32..end))
}

impl<'a> Front<'a> {
    /// Is this place in one of the parts?
    pub(super) fn is_given(&self, pos: u32) -> bool {
        self.p.given.contains(&pos)
    }
    /// The variable that holds a class from here, if the program got it.
    pub(super) fn given(&self, name: &str) -> Option<SymbolId> {
        let s = self.scoping.get_root_binding(name.into())?;
        self.is_given(self.scoping.symbol_span(s).start).then_some(s)
    }
    /// The class from here that a class extends if it's written to extend a built-in one.
    pub(super) fn base(&mut self, e: &Expression<'a>) -> Option<V> {
        let Expression::Identifier(i) = e.get_inner_expression() else { return None };
        let s = self.given(&format!("{BASE}{}", i.name)).filter(|_| self.symbol(i).is_none())?;
        Some(self.load_sym(s, i.span))
    }
    /// The class from here that `new String` makes an object of.
    pub(super) fn class_of_texts(&mut self, callee: &Expression<'a>) -> Option<V> {
        let Expression::Identifier(i) = callee.get_inner_expression() else { return None };
        if i.name == "String" { self.base(callee) } else { None }
    }
    /// What the program calls a class. In the text of those here that are bases it's longer.
    pub(super) fn shown<'b>(&self, name: &'b str, pos: u32) -> &'b str {
        if self.is_given(pos) { name.strip_prefix(BASE).unwrap_or(name) } else { name }
    }
    /// What the name of something built in is without what the library and the parts here write in front of it.
    pub(super) fn hidden<'b>(&self, name: &'b str, span: Span) -> Option<&'b str> {
        // Only the library itself is compiled while there is none.
        name.strip_prefix("$$").filter(|_| self.p.library.is_empty() || self.is_given(span.start))
    }
    /// A call from here that says what is missing.
    pub(super) fn missing_part(&mut self, c: &CallExpression<'a>) -> Option<V> {
        let Expression::Identifier(i) = &c.callee else { return None };
        let [Argument::StringLiteral(what)] = &c.arguments[..] else { return None };
        (i.name == "$$unsupported" && self.is_given(c.span.start)).then(|| self.unsupported(c.span, &what.value.display().to_string()))
    }
    /// `Date(…)`, which gives the text of the time now.
    pub(super) fn date_call(&mut self, c: &'a CallExpression<'a>) -> Option<V> {
        let class = self.given("Date")?;
        let named = match c.callee.get_inner_expression() {
            Expression::Identifier(i) => self.symbol(i) == Some(class),
            Expression::StaticMemberExpression(m) => m.property.name == "Date" && self.is_global_this(&m.object),
            _ => false,
        };
        if !named {
            return None;
        }
        let pos = c.span.start;
        self.arguments(&c.arguments, &mut vec![], pos);
        let (now, whole) = (self.ask("Date.now", &[], pos), self.number(0.0));
        Some(self.ask("%dateText", &[now, whole], pos))
    }
    /// What a method of a class from here calls itself when it's called on something else.
    pub(super) fn whole_name(&mut self, class: &str, m: &MethodDefinition<'a>, label: &str) -> Option<crate::ir::Atom> {
        if !self.is_given(m.span.start) {
            return None;
        }
        let how = match m.kind {
            MethodDefinitionKind::Get => "get ",
            MethodDefinitionKind::Set => "set ",
            // Those that only read a date have a sentence of their own.
            _ if class == "Date" && (label.starts_with("get") && label != "getYear" || label == "valueOf") => return Some(self.p.atoms.str("this is not a Date object.")),
            _ => "",
        };
        Some(self.p.atoms.str(&format!("{how}{class}.prototype.{label}")))
    }
}
