//! Finds functions that run at most once: called where they are written, called from one place that runs once itself,
//! or given to something that calls them at most once, as bundlers do with the modules of a program. Their variables
//! can be where those of the program itself are, and what they make exists once.

use super::symbols::{Source, Symbol, made};
use crate::builtins::Bi;
use oxc_allocator::Vec as List;
use oxc_ast::ast::*;
use oxc_ast_visit::{Visit, walk};
use oxc_semantic::Scoping;
use oxc_span::Span;
use oxc_syntax::operator::{AssignmentOperator, LogicalOperator, UnaryOperator};
use oxc_syntax::reference::ReferenceId;
use oxc_syntax::scope::{ScopeFlags, ScopeId};
use oxc_syntax::symbol::SymbolId;
use rustc_hash::{FxHashMap, FxHashSet};

/// Functions go by the numbers of their scopes. This one stands for code that can run any number of times.
const OFTEN: u32 = u32::MAX;

#[derive(Default)]
pub struct Runs {
    root: u32,
    /// Functions that run at most once each time that another one does.
    within: FxHashMap<u32, u32>,
    /// Functions that don't return before another one has run.
    pub after: FxHashMap<u32, u32>,
    /// Where a `catch` begins whose exception is always thrown again.
    pub again: FxHashSet<u32>,
    /// Calls that give the same symbol whenever they run, by position, and variables that never hold any but one of those.
    pub symbols: FxHashMap<u32, Symbol>,
    pub named: FxHashMap<SymbolId, Source>,
    /// Calls that run at most once, of functions that others call too: the name, and where it is.
    pub calls: Vec<(ReferenceId, Span)>,
}
impl Runs {
    pub fn new(p: &oxc_ast::ast::Program, s: &Scoping) -> Runs {
        let root = s.root_scope_id().index() as u32;
        let mut all = Sites { s, inside: vec![(root, 0)], calls: vec![], given: vec![], held: Default::default(), times: Default::default(), plain: Default::default(), made: Default::default(), again: Default::default(), symbols: vec![], named: vec![], valued: Default::default() };
        all.visit_program(p);
        let refs = |v: SymbolId| s.get_resolved_reference_ids(v);
        let held = |v: SymbolId| all.held.get(&v).copied().filter(|_| all.times.get(&v) == Some(&1) && !refs(v).iter().any(|&r| s.get_reference(r).is_write()));
        let known = |w: Who| match w {
            Who::Written(f) => Some(f),
            Who::Held(v) => held(v),
        };
        let mut look = Takers { s, made: &all.made, wanted: all.given.iter().filter_map(|g| Some((known(g.1)?, g.2))).collect(), found: Default::default() };
        look.visit_program(p);
        let mut out = Runs { root, again: std::mem::take(&mut all.again), ..Default::default() };
        let mut times: FxHashMap<u32, u32> = Default::default();
        for &(who, site, _) in &all.calls {
            let Some(f) = known(who) else { continue };
            *times.entry(f).or_default() += 1;
            let only = match who {
                Who::Written(_) => true,
                Who::Held(v) => refs(v).len() == 1,
            };
            if only && !site.again && all.plain.contains(&f) {
                out.within.insert(f, site.f);
            }
        }
        for &(f, who, i, count, site) in &all.given {
            let Some(taker) = known(who) else { continue };
            let Some(&first) = look.found.get(&(taker, i)) else { continue };
            if !site.again && all.plain.contains(&f) {
                out.within.insert(f, site.f);
                // Nothing is given for the variable that says whether it has run.
                if let Some(first) = first.filter(|x| times.get(&taker) == Some(&1) && x.unless.is_none_or(|k| k >= count)) {
                    out.after.insert(first.at, f);
                }
            }
        }
        for &(who, site, name) in &all.calls {
            if let (Who::Held(v), Some(name)) = (who, name) {
                let once = known(who).is_some() && refs(v).len() > 1 && !site.again && out.once(site.f);
                out.calls.extend(once.then_some(name));
            }
        }
        for (at, s, site) in std::mem::take(&mut all.symbols) {
            if s.shared || !site.again && out.once(site.f) {
                out.symbols.insert(at, s);
            }
        }
        for &(v, from) in &all.named {
            let writes = refs(v).iter().filter(|&&r| s.get_reference(r).is_write()).count();
            let only = all.times.get(&v) == Some(&1) && writes + all.valued.contains(&v) as usize == 1;
            if only && !matches!(from, Source::Call(at) if !out.symbols.contains_key(&at)) {
                out.named.insert(v, from);
            }
        }
        out
    }
    /// Does this function run at most once?
    pub fn once(&self, mut f: u32) -> bool {
        for _ in 0..self.within.len() + 1 {
            match self.within.get(&f) {
                _ if f == self.root => return true,
                Some(&g) => f = g,
                None => return false,
            }
        }
        false
    }
}

/// The function that a call means: written on the spot, or all that a variable ever holds.
#[derive(Clone, Copy)]
enum Who {
    Written(u32),
    Held(SymbolId),
}
/// A function that begins with calling the one that was given, unless this parameter says that it has done that before.
#[derive(Clone, Copy)]
struct First {
    at: u32,
    unless: Option<usize>,
}
/// The function that something is in, and whether that can happen again while it runs.
#[derive(Clone, Copy)]
struct Site {
    f: u32,
    again: bool,
}

/// Without parentheses, and without what stands before the last comma if it does nothing.
fn bare<'b, 'a>(e: &'b Expression<'a>) -> &'b Expression<'a> {
    match e.get_inner_expression() {
        Expression::SequenceExpression(s) if s.expressions[..s.expressions.len() - 1].iter().all(|x| x.is_literal()) => bare(s.expressions.last().unwrap()),
        e => e,
    }
}
fn number(s: &std::cell::Cell<Option<ScopeId>>) -> u32 {
    s.get().map_or(OFTEN, |s| s.index() as u32)
}
fn written(e: &Expression) -> Option<u32> {
    match bare(e) {
        Expression::ArrowFunctionExpression(f) => Some(number(&f.scope_id)),
        Expression::FunctionExpression(f) => Some(number(&f.scope_id)),
        _ => None,
    }
}
fn variable(s: &Scoping, e: &Expression) -> Option<SymbolId> {
    if let Expression::Identifier(i) = bare(e) { symbol(s, i.reference_id.get()?) } else { None }
}
fn symbol(s: &Scoping, r: ReferenceId) -> Option<SymbolId> {
    s.get_reference(r).symbol_id()
}
/// Always true, or always false, whatever else it does.
fn truth(e: &Expression) -> Option<bool> {
    Some(match e.get_inner_expression() {
        Expression::ObjectExpression(_) | Expression::ArrayExpression(_) | Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_) | Expression::NewExpression(_) => true,
        Expression::NumericLiteral(n) => n.value != 0.0,
        Expression::BooleanLiteral(b) => b.value,
        Expression::NullLiteral(_) => false,
        Expression::Identifier(i) if i.name == "undefined" => false,
        _ => return None,
    })
}
/// The variable that an expression first assigns, and what.
fn assigns<'b, 'a>(s: &Scoping, e: &'b Expression<'a>) -> Option<(SymbolId, &'b Expression<'a>)> {
    match e.get_inner_expression() {
        Expression::StaticMemberExpression(m) => assigns(s, &m.object),
        Expression::AssignmentExpression(a) if a.operator == AssignmentOperator::Assign => match &a.left {
            AssignmentTarget::AssignmentTargetIdentifier(i) => Some((symbol(s, i.reference_id.get()?)?, &a.right)),
            _ => None,
        },
        _ => None,
    }
}

/// Where functions are called, and what they're given.
struct Sites<'s> {
    s: &'s Scoping,
    /// The functions around, each with the loops in it that are.
    inside: Vec<(u32, u32)>,
    calls: Vec<(Who, Site, Option<(ReferenceId, Span)>)>,
    /// Functions written as arguments: what is called, which argument it is, and how many there are.
    given: Vec<(u32, Who, usize, usize, Site)>,
    /// The functions that variables are declared with, and how often each variable is declared.
    held: FxHashMap<SymbolId, u32>,
    times: FxHashMap<SymbolId, u32>,
    /// Functions that run from start to end, and that can't call themselves by a name of their own.
    plain: FxHashSet<u32>,
    /// Properties of `globalThis` that the program assigns.
    made: FxHashSet<String>,
    again: FxHashSet<u32>,
    /// Calls that make symbols, what is made there, and variables that get a symbol.
    symbols: Vec<(u32, Symbol, Site)>,
    named: Vec<(SymbolId, Source)>,
    /// Variables whose declarations give them a value.
    valued: FxHashSet<SymbolId>,
}
impl Sites<'_> {
    fn site(&self) -> Site {
        let &(f, loops) = self.inside.last().unwrap();
        Site { f, again: loops > 0 }
    }
    fn within(&mut self, f: u32, walk: impl FnOnce(&mut Self)) {
        self.inside.push((f, 0));
        walk(self);
        self.inside.pop();
    }
    fn in_loop(&mut self, walk: impl FnOnce(&mut Self)) {
        self.inside.last_mut().unwrap().1 += 1;
        walk(self);
        self.inside.last_mut().unwrap().1 -= 1;
    }
    /// Does what follows a statement always throw what a `catch` in it has kept?
    fn rethrows(&mut self, x: &Statement, next: &Statement) {
        let mut x = x;
        let t = loop {
            match x {
                Statement::IfStatement(i) if i.alternate.is_none() => x = &i.consequent,
                Statement::BlockStatement(b) if b.body.len() == 1 => x = &b.body[0],
                Statement::TryStatement(t) if t.finalizer.is_none() => break t,
                _ => return,
            }
        };
        let (Some(c), Statement::IfStatement(i)) = (&t.handler, next) else { return };
        let [Statement::ExpressionStatement(e)] = &c.body.body[..] else { return };
        let throws = match &i.consequent {
            Statement::BlockStatement(b) => matches!(b.body.first(), Some(Statement::ThrowStatement(_))),
            s => matches!(s, Statement::ThrowStatement(_)),
        };
        let kept = assigns(self.s, &e.expression).filter(|a| truth(a.1) == Some(true) && matches!(e.expression.get_inner_expression(), Expression::AssignmentExpression(_)));
        if throws && kept.is_some_and(|a| variable(self.s, &i.test) == Some(a.0)) {
            self.again.insert(c.span.start);
        }
    }
}
impl Sites<'_> {
    /// A variable gets this value.
    fn names(&mut self, v: SymbolId, x: &Expression) {
        let from = Source::of(x, |i| self.is_free(i));
        self.named.extend(from.map(|x| (v, x)));
    }
    fn is_free(&self, i: &IdentifierReference) -> bool {
        i.reference_id.get().is_some_and(|r| symbol(self.s, r).is_none())
    }
}
impl<'a> Visit<'a> for Sites<'_> {
    fn visit_statements(&mut self, all: &List<'a, Statement<'a>>) {
        all.windows(2).for_each(|x| self.rethrows(&x[0], &x[1]));
        walk::walk_statements(self, all);
    }
    fn visit_for_statement(&mut self, f: &ForStatement<'a>) {
        self.in_loop(|s| walk::walk_for_statement(s, f));
    }
    fn visit_for_in_statement(&mut self, f: &ForInStatement<'a>) {
        self.in_loop(|s| walk::walk_for_in_statement(s, f));
    }
    fn visit_for_of_statement(&mut self, f: &ForOfStatement<'a>) {
        self.in_loop(|s| walk::walk_for_of_statement(s, f));
    }
    fn visit_while_statement(&mut self, w: &WhileStatement<'a>) {
        self.in_loop(|s| walk::walk_while_statement(s, w));
    }
    fn visit_do_while_statement(&mut self, w: &DoWhileStatement<'a>) {
        self.in_loop(|s| walk::walk_do_while_statement(s, w));
    }
    fn visit_function(&mut self, f: &Function<'a>, flags: ScopeFlags) {
        let n = number(&f.scope_id);
        let named = f.id.as_ref().filter(|i| !f.is_declaration() && !self.s.get_resolved_reference_ids(i.symbol_id()).is_empty());
        if !f.generator && !f.r#async && named.is_none() {
            self.plain.insert(n);
        }
        if let Some(i) = f.id.as_ref().filter(|_| f.is_declaration()) {
            self.held.insert(i.symbol_id(), n);
        }
        self.within(n, |s| walk::walk_function(s, f, flags));
    }
    fn visit_arrow_function_expression(&mut self, f: &ArrowFunctionExpression<'a>) {
        let n = number(&f.scope_id);
        if !f.r#async {
            self.plain.insert(n);
        }
        self.within(n, |s| walk::walk_arrow_function_expression(s, f));
    }
    fn visit_static_block(&mut self, b: &StaticBlock<'a>) {
        let n = number(&b.scope_id);
        self.plain.insert(n);
        self.calls.push((Who::Written(n), self.site(), None));
        self.within(n, |s| walk::walk_static_block(s, b));
    }
    fn visit_property_definition(&mut self, p: &PropertyDefinition<'a>) {
        walk::walk_property_key(self, &p.key);
        let Some(v) = &p.value else { return };
        // Each instance gets its own.
        if p.r#static { self.visit_expression(v) } else { self.within(OFTEN, |s| s.visit_expression(v)) }
    }
    fn visit_binding_identifier(&mut self, i: &BindingIdentifier<'a>) {
        *self.times.entry(i.symbol_id()).or_default() += 1;
    }
    fn visit_variable_declarator(&mut self, d: &VariableDeclarator<'a>) {
        if let (Some(i), Some(f)) = (d.id.get_binding_identifier(), d.init.as_ref().and_then(written)) {
            self.held.insert(i.symbol_id(), f);
        }
        if let (Some(i), Some(x)) = (d.id.get_binding_identifier(), &d.init) {
            self.valued.insert(i.symbol_id());
            self.names(i.symbol_id(), x);
        }
        walk::walk_variable_declarator(self, d);
    }
    fn visit_assignment_expression(&mut self, a: &AssignmentExpression<'a>) {
        if let AssignmentTarget::StaticMemberExpression(m) = &a.left {
            self.made.insert(m.property.name.to_string());
        }
        if let (AssignmentTarget::AssignmentTargetIdentifier(i), AssignmentOperator::Assign) = (&a.left, a.operator) {
            if let Some(v) = i.reference_id.get().and_then(|r| symbol(self.s, r)) {
                self.names(v, &a.right);
            }
        }
        walk::walk_assignment_expression(self, a);
    }
    fn visit_call_expression(&mut self, c: &CallExpression<'a>) {
        if let Some((s, _)) = made(c, |i| self.is_free(i)) {
            self.symbols.push((c.span.start, s, self.site()));
        }
        let (mut callee, mut skip) = (bare(&c.callee), 0);
        if let Expression::StaticMemberExpression(m) = callee {
            if written(&m.object).is_some() && matches!(m.property.name.as_str(), "call" | "apply") {
                callee = bare(&m.object);
                // What `apply` passes on isn't written out.
                skip = if m.property.name == "call" { 1 } else { c.arguments.len() };
            }
        }
        let who = written(callee).map(Who::Written).or_else(|| variable(self.s, callee).map(Who::Held));
        if let Some(who) = who {
            let site = self.site();
            let name = if let Expression::Identifier(i) = callee { i.reference_id.get().map(|r| (r, i.span)) } else { None };
            self.calls.push((who, site, name.filter(|_| !c.optional)));
            let count = if c.arguments.iter().any(|x| x.is_spread()) { usize::MAX } else { c.arguments.len().saturating_sub(skip) };
            for (i, x) in c.arguments.iter().take_while(|x| !x.is_spread()).enumerate().skip(skip) {
                self.given.extend(x.as_expression().and_then(written).map(|f| (f, who, i - skip, count, site)));
            }
        }
        walk::walk_call_expression(self, c);
    }
}

/// Functions that are given others: does each call one of its parameters at most once, and which function in it does?
struct Takers<'s> {
    s: &'s Scoping,
    made: &'s FxHashSet<String>,
    wanted: FxHashSet<(u32, usize)>,
    found: FxHashMap<(u32, usize), Option<First>>,
}
impl Takers<'_> {
    fn look<'a>(&mut self, n: u32, params: &FormalParameters<'a>, run: impl Fn(&mut Uses)) {
        for (i, p) in params.items.iter().enumerate().filter(|(i, _)| self.wanted.contains(&(n, *i))) {
            let Some(id) = p.pattern.get_binding_identifier().filter(|_| p.initializer.is_none()) else { continue };
            let mut u = Uses { s: self.s, made: self.made, p: id.symbol_id(), inside: vec![n], loops: 0, now: Some(0), most: 0, calls: 0, closing: 0, guarded: None, nested: false, other: false, guard: None, at: None };
            run(&mut u);
            if !u.once() {
                continue;
            }
            let unless = u.guarded.and_then(|m| params.items.iter().position(|p| p.pattern.get_binding_identifier().is_some_and(|i| i.symbol_id() == m)));
            let at = u.at.filter(|_| u.calls == 1 && (u.closing == 1 || unless.is_some()));
            self.found.insert((n, i), at.map(|at| First { at, unless: unless.filter(|_| u.closing == 0) }));
        }
    }
}
impl<'a> Visit<'a> for Takers<'_> {
    fn visit_function(&mut self, f: &Function<'a>, flags: ScopeFlags) {
        self.look(number(&f.scope_id), &f.params, |u| walk::walk_function(u, f, flags));
        walk::walk_function(self, f, flags);
    }
    fn visit_arrow_function_expression(&mut self, f: &ArrowFunctionExpression<'a>) {
        self.look(number(&f.scope_id), &f.params, |u| walk::walk_arrow_function_expression(u, f));
        walk::walk_arrow_function_expression(self, f);
    }
}

/// What a function does with one of its parameters.
struct Uses<'s> {
    s: &'s Scoping,
    made: &'s FxHashSet<String>,
    p: SymbolId,
    inside: Vec<u32>,
    loops: u32,
    /// How often it may have been called when control is here, if it can be, and at most on any way that has ended.
    now: Option<u32>,
    most: u32,
    calls: u32,
    /// Calls like `f(f = 0)`: whatever happens, the next one finds something else.
    closing: u32,
    /// `m`, if there's a call like `m || f(m = {})`, which doesn't happen again either.
    guarded: Option<SymbolId>,
    /// In a function inside this one, or in a loop.
    nested: bool,
    /// It's used in some other way.
    other: bool,
    guard: Option<SymbolId>,
    /// The function that does nothing else before such a call.
    at: Option<u32>,
}
impl<'a> Uses<'_> {
    /// Whatever the function is given here is called at most once.
    fn once(&self) -> bool {
        let few = self.closing == 0 && !self.nested && self.most.max(self.now.unwrap_or(0)) <= 1;
        !self.other && (self.closing == self.calls || self.guarded.is_some() && self.calls == 1 || few)
    }
    fn is(&self, e: &Expression<'a>) -> bool {
        variable(self.s, e) == Some(self.p)
    }
    /// Asking whether it's there does nothing with it.
    fn test(&mut self, e: &Expression<'a>) {
        match e.get_inner_expression() {
            Expression::UnaryExpression(u) if u.operator == UnaryOperator::LogicalNot => self.test(&u.argument),
            e if self.is(e) => {}
            _ => self.visit_expression(e),
        }
    }
    /// One of two ways goes on here.
    fn either(&mut self, one: impl FnOnce(&mut Self), two: impl FnOnce(&mut Self)) {
        let before = self.now;
        one(self);
        let after = std::mem::replace(&mut self.now, before);
        two(self);
        self.now = self.now.max(after);
    }
    fn guarded(&mut self, m: Option<SymbolId>, run: impl FnOnce(&mut Self)) {
        let old = std::mem::replace(&mut self.guard, m);
        run(self);
        self.guard = old;
    }
    fn within(&mut self, f: u32, run: impl FnOnce(&mut Self)) {
        if self.inside.last() == Some(&f) {
            return run(self); // The function itself.
        }
        self.inside.push(f);
        let (loops, now, most, guard) = (std::mem::take(&mut self.loops), self.now, self.most, self.guard.take());
        run(self);
        (self.loops, self.now, self.most, self.guard) = (loops, now, most, guard);
        self.inside.pop();
    }
    fn in_loop(&mut self, run: impl FnOnce(&mut Self)) {
        self.loops += 1;
        self.guarded(None, run);
        self.loops -= 1;
    }
    /// If the first thing that a function does is such a call, unless it was made before, that function says so.
    fn first(&mut self, e: &Expression<'a>) {
        let e = match e.get_inner_expression() {
            Expression::SequenceExpression(s) => s.expressions[0].get_inner_expression(),
            e => e,
        };
        let Expression::LogicalExpression(l) = e else { return };
        if l.operator == LogicalOperator::Or && matches!(l.right.get_inner_expression(), Expression::CallExpression(c) if self.is(&c.callee)) {
            self.at = self.inside.last().copied();
        }
    }
    fn first_statement(&mut self, s: Option<&Statement<'a>>) {
        match s {
            Some(Statement::ExpressionStatement(e)) => self.first(&e.expression),
            Some(Statement::ReturnStatement(r)) => r.argument.iter().for_each(|e| self.first(e)),
            Some(Statement::IfStatement(i)) if i.alternate.is_none() && self.is(&i.test) => {
                let s = match &i.consequent {
                    Statement::TryStatement(t) => t.block.body.first(),
                    Statement::BlockStatement(b) => match b.body.first() {
                        Some(Statement::TryStatement(t)) => t.block.body.first(),
                        s => s,
                    },
                    s => Some(s),
                };
                let Some(Statement::ExpressionStatement(e)) = s else { return };
                let e = match e.expression.get_inner_expression() {
                    Expression::AssignmentExpression(a) => a.right.get_inner_expression(),
                    e => e,
                };
                if matches!(e, Expression::CallExpression(c) if self.is(&c.callee)) {
                    self.at = self.inside.last().copied();
                }
            }
            _ => {}
        }
    }
}
impl<'a> Visit<'a> for Uses<'_> {
    fn visit_function(&mut self, f: &Function<'a>, flags: ScopeFlags) {
        self.within(number(&f.scope_id), |s| {
            s.first_statement(f.body.as_ref().and_then(|b| b.statements.first()));
            walk::walk_function(s, f, flags);
        });
    }
    fn visit_arrow_function_expression(&mut self, f: &ArrowFunctionExpression<'a>) {
        self.within(number(&f.scope_id), |s| {
            match &f.body {
                ArrowFunctionBody::FunctionBody(b) => s.first_statement(b.statements.first()),
                e => s.first(e.to_expression()),
            }
            walk::walk_arrow_function_expression(s, f);
        });
    }
    fn visit_property_definition(&mut self, p: &PropertyDefinition<'a>) {
        self.within(OFTEN, |s| walk::walk_property_definition(s, p));
    }
    fn visit_static_block(&mut self, b: &StaticBlock<'a>) {
        self.within(OFTEN, |s| walk::walk_static_block(s, b));
    }
    fn visit_for_statement(&mut self, f: &ForStatement<'a>) {
        self.in_loop(|s| walk::walk_for_statement(s, f));
    }
    fn visit_for_in_statement(&mut self, f: &ForInStatement<'a>) {
        self.in_loop(|s| walk::walk_for_in_statement(s, f));
    }
    fn visit_for_of_statement(&mut self, f: &ForOfStatement<'a>) {
        self.in_loop(|s| walk::walk_for_of_statement(s, f));
    }
    fn visit_while_statement(&mut self, w: &WhileStatement<'a>) {
        self.in_loop(|s| walk::walk_while_statement(s, w));
    }
    fn visit_do_while_statement(&mut self, w: &DoWhileStatement<'a>) {
        self.in_loop(|s| walk::walk_do_while_statement(s, w));
    }
    fn visit_identifier_reference(&mut self, i: &IdentifierReference<'a>) {
        let v = i.reference_id.get().and_then(|r| symbol(self.s, r));
        self.other |= v == Some(self.p) || v.is_none() && i.name == "arguments";
    }
    fn visit_if_statement(&mut self, i: &IfStatement<'a>) {
        self.test(&i.test);
        let unset = match i.test.get_inner_expression() {
            Expression::UnaryExpression(u) if u.operator == UnaryOperator::LogicalNot => variable(self.s, &u.argument),
            _ => None,
        };
        self.either(|s| s.guarded(unset, |s| s.visit_statement(&i.consequent)), |s| i.alternate.iter().for_each(|x| s.visit_statement(x)));
    }
    fn visit_conditional_expression(&mut self, c: &ConditionalExpression<'a>) {
        self.test(&c.test);
        self.either(|s| s.visit_expression(&c.consequent), |s| s.visit_expression(&c.alternate));
    }
    fn visit_logical_expression(&mut self, l: &LogicalExpression<'a>) {
        if l.operator == LogicalOperator::And { self.test(&l.left) } else { self.visit_expression(&l.left) }
        let m = variable(self.s, &l.left).filter(|_| l.operator == LogicalOperator::Or);
        self.either(|s| s.guarded(m, |s| s.visit_expression(&l.right)), |_| {});
    }
    fn visit_return_statement(&mut self, r: &ReturnStatement<'a>) {
        walk::walk_return_statement(self, r);
        self.most = self.most.max(self.now.take().unwrap_or(0));
    }
    fn visit_throw_statement(&mut self, t: &ThrowStatement<'a>) {
        walk::walk_throw_statement(self, t);
        self.most = self.most.max(self.now.take().unwrap_or(0));
    }
    fn visit_try_statement(&mut self, t: &TryStatement<'a>) {
        self.visit_block_statement(&t.block);
        // What was thrown can come from anywhere in there.
        let (after, any) = (self.now, self.most.max(self.now.unwrap_or(0)));
        if let Some(c) = &t.handler {
            self.now = Some(any);
            self.visit_catch_clause(c);
            self.now = self.now.max(after);
        }
        if let Some(f) = &t.finalizer {
            let calls = self.calls;
            self.visit_block_statement(f);
            self.other |= self.calls > calls;
        }
    }
    fn visit_switch_statement(&mut self, s: &SwitchStatement<'a>) {
        self.visit_expression(&s.discriminant);
        let before = self.now;
        for c in &s.cases {
            self.now = self.now.max(before);
            self.visit_switch_case(c);
        }
        self.now = self.now.max(before);
    }
    fn visit_call_expression(&mut self, c: &CallExpression<'a>) {
        let callee = bare(&c.callee);
        if !self.is(callee) {
            // A name that nothing declares throws before any argument is looked at.
            if let Expression::Identifier(i) = callee {
                let free = i.reference_id.get().is_some_and(|r| symbol(self.s, r).is_none());
                if free && !super::expr::is_standard(&i.name) && Bi::find(&i.name).is_none() && !self.made.contains(i.name.as_str()) {
                    return;
                }
            }
            return walk::walk_call_expression(self, c);
        }
        let mut closing = false;
        for x in &c.arguments {
            match x.as_expression().and_then(|e| Some((e, assigns(self.s, e)?))) {
                Some((e, (v, to))) if v == self.p && truth(to) == Some(false) && matches!(e.get_inner_expression(), Expression::AssignmentExpression(_)) => closing = true,
                Some((_, (v, to))) if Some(v) == self.guard && truth(to) == Some(true) => {
                    let writes = self.s.get_resolved_reference_ids(v).iter().filter(|&&r| self.s.get_reference(r).is_write()).count();
                    self.guarded = Some(v).filter(|_| writes == 1 && self.loops == 0);
                    self.visit_argument(x);
                }
                _ => self.visit_argument(x),
            }
        }
        self.calls += 1;
        self.closing += closing as u32;
        self.nested |= self.inside.len() > 1 || self.loops > 0;
        self.now = self.now.map(|n| n + 1);
    }
}
