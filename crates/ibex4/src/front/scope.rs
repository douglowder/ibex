//! Where each variable lives: a register, a global slot, or a cell shared with closures.

use super::once::Runs;
use super::{GlobalInfo, Program};
use oxc_ast::ast::*;
use oxc_ast_visit::{Visit, walk};
use oxc_semantic::Scoping;
use oxc_span::GetSpan;
use oxc_syntax::reference::ReferenceId;
use oxc_syntax::scope::{ScopeFlags, ScopeId};
use oxc_syntax::symbol::{SymbolFlags, SymbolId};
use rustc_hash::{FxHashMap, FxHashSet};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Class {
    /// In a register. Closures that use it copy it, because it never changes after they are made.
    Local,
    Global(u32),
    /// Captured and changing: on the heap.
    Cell,
}

pub struct Scopes {
    class: Vec<Class>,
    owner: Vec<u32>,
    /// Where each variable's declaration ends, and whether reading it earlier in the text is an error.
    ready: Vec<(u32, bool)>,
    sooner: FxHashMap<SymbolId, Vec<(u32, u32)>>,
    /// Is a captured variable's cell made only when its declaration runs, because nothing looks for it earlier?
    late: Vec<bool>,
    /// Is a variable declared in a `switch`? Then its declaration may never run, wherever it stands in the text.
    switched: Vec<bool>,
    /// The function that is all a variable ever holds. In there, the variable means the function that is running.
    itself: Vec<Option<u32>>,
    /// Parameters that a `var` repeats, which functions among the default values know. Those don't see the `var`.
    pub twice: FxHashSet<SymbolId>,
    /// Assignments by position, to find what a `try` block changes.
    pub writes: Vec<(u32, SymbolId)>,
    pub symbols_in: FxHashMap<u32, Vec<SymbolId>>,
}

/// The function whose variables a scope's variables belong to, as that function's scope number.
pub(super) fn owner(s: &Scoping, mut id: ScopeId) -> u32 {
    loop {
        let f = s.scope_flags(id);
        if f.intersects(ScopeFlags::Function | ScopeFlags::ClassStaticBlock) {
            return id.index() as u32;
        }
        match s.scope_parent_id(id) {
            Some(p) => id = p,
            None => return id.index() as u32,
        }
    }
}

#[derive(Default)]
struct Facts {
    at: FxHashMap<ReferenceId, u32>,
    params: FxHashSet<SymbolId>,
    /// Functions among the default values of parameters.
    among: FxHashSet<u32>,
    in_params: bool,
    /// For each function scope: where its closure is made. A declaration is made when its block is entered.
    made: FxHashMap<u32, u32>,
    /// Where a variable has its value: nowhere before this, and not in these places, which run before that although they
    /// come after it in the text.
    ready: FxHashMap<SymbolId, u32>,
    sooner: FxHashMap<SymbolId, Vec<(u32, u32)>>,
    /// Which function a variable is declared with, and how many declarations it has.
    with: FxHashMap<SymbolId, u32>,
    times: FxHashMap<SymbolId, u32>,
    /// Scopes of blocks inside loops. Every turn has its own copy of their variables.
    turns: FxHashSet<u32>,
    /// Scopes of `switch` statements.
    switches: FxHashSet<u32>,
    loops: u32,
    /// Where the class begins whose field's value is being read. Its constructor evaluates that, so what it mentions is
    /// captured, as by a function.
    class: Option<u32>,
    field: Option<u32>,
    fields: FxHashMap<ReferenceId, u32>,
}
impl Facts {
    /// Notes where the names in a pattern have their values: each one right after its own part.
    fn bound(&mut self, p: &BindingPattern, sooner: &mut Vec<(u32, u32)>) {
        match p {
            BindingPattern::BindingIdentifier(i) => self.bound_at(i, i.span.end, sooner),
            BindingPattern::AssignmentPattern(a) => match &a.left {
                BindingPattern::BindingIdentifier(i) => self.bound_at(i, a.span.end, sooner),
                inner => {
                    sooner.push((a.right.span().start, a.right.span().end));
                    self.bound(inner, sooner);
                    sooner.pop();
                }
            },
            BindingPattern::ObjectPattern(o) => {
                o.properties.iter().for_each(|p| self.bound(&p.value, sooner));
                o.rest.iter().for_each(|r| self.bound(&r.argument, sooner));
            }
            BindingPattern::ArrayPattern(a) => {
                a.elements.iter().flatten().for_each(|e| self.bound(e, sooner));
                a.rest.iter().for_each(|r| self.bound(&r.argument, sooner));
            }
        }
    }
    fn bound_at(&mut self, i: &BindingIdentifier, at: u32, sooner: &[(u32, u32)]) {
        self.ready.insert(i.symbol_id(), at);
        if !sooner.is_empty() {
            self.sooner.insert(i.symbol_id(), sooner.to_vec());
        }
    }
    fn in_loop(&mut self, walk: impl FnOnce(&mut Self)) {
        self.loops += 1;
        walk(self);
        self.loops -= 1;
    }
    fn in_function(&mut self, walk: impl FnOnce(&mut Self)) {
        let (field, params) = (self.field.take(), std::mem::take(&mut self.in_params));
        walk(self);
        (self.field, self.in_params) = (field, params);
    }
}
impl<'a> Visit<'a> for Facts {
    fn enter_scope(&mut self, _: ScopeFlags, id: &std::cell::Cell<Option<ScopeId>>) {
        if self.loops > 0 {
            self.turns.extend(id.get().map(|s| s.index() as u32));
        }
    }
    fn visit_formal_parameters(&mut self, p: &FormalParameters<'a>) {
        let above = std::mem::replace(&mut self.in_params, true);
        walk::walk_formal_parameters(self, p);
        self.in_params = above;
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
    fn visit_switch_statement(&mut self, s: &SwitchStatement<'a>) {
        self.switches.extend(s.scope_id.get().map(|s| s.index() as u32));
        walk::walk_switch_statement(self, s);
    }
    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        if let Some(r) = id.reference_id.get() {
            self.at.insert(r, id.span.start);
            self.fields.extend(self.field.map(|at| (r, at)));
        }
    }
    fn visit_binding_identifier(&mut self, id: &BindingIdentifier<'a>) {
        *self.times.entry(id.symbol_id()).or_default() += 1;
    }
    fn visit_function(&mut self, f: &Function<'a>, flags: ScopeFlags) {
        if let Some(s) = f.scope_id.get() {
            self.among.extend(self.in_params.then_some(s.index() as u32));
            self.made.insert(s.index() as u32, if f.is_declaration() { 0 } else { f.span.start });
            if let Some(id) = f.id.as_ref().filter(|_| f.is_declaration()) {
                self.with.insert(id.symbol_id(), s.index() as u32);
            }
        }
        self.in_function(|s| walk::walk_function(s, f, flags));
    }
    fn visit_arrow_function_expression(&mut self, f: &ArrowFunctionExpression<'a>) {
        if let Some(s) = f.scope_id.get() {
            self.among.extend(self.in_params.then_some(s.index() as u32));
            self.made.insert(s.index() as u32, f.span.start);
        }
        self.in_function(|s| walk::walk_arrow_function_expression(s, f));
    }
    fn visit_variable_declarator(&mut self, d: &VariableDeclarator<'a>) {
        match d.id.get_binding_identifier() {
            Some(id) => drop(self.ready.insert(id.symbol_id(), d.span.end)),
            None => self.bound(&d.id, &mut d.init.iter().map(|x| (x.span().start, x.span().end)).collect()),
        }
        let f = match d.init.as_ref().map(|x| x.get_inner_expression()) {
            Some(Expression::ArrowFunctionExpression(f)) => f.scope_id.get(),
            Some(Expression::FunctionExpression(f)) => f.scope_id.get(),
            _ => None,
        };
        if let (Some(f), Some(id)) = (f, d.id.get_binding_identifier()) {
            self.with.insert(id.symbol_id(), f.index() as u32);
        }
        walk::walk_variable_declarator(self, d);
    }
    fn visit_class(&mut self, c: &Class_<'a>) {
        if let Some(id) = &c.id {
            self.ready.insert(id.symbol_id(), c.span.end);
        }
        let above = self.class.replace(c.span.start);
        walk::walk_class(self, c);
        self.class = above;
    }
    fn visit_property_definition(&mut self, p: &PropertyDefinition<'a>) {
        let above = self.field;
        self.field = self.class.filter(|_| !p.r#static);
        // The constructor finds a computed name too, which is always the same.
        walk::walk_property_key(self, &p.key);
        p.value.iter().for_each(|v| self.visit_expression(v));
        self.field = above;
    }
    fn visit_static_block(&mut self, b: &StaticBlock<'a>) {
        if let Some(s) = b.scope_id.get() {
            self.made.insert(s.index() as u32, b.span.start);
        }
        self.in_function(|s| walk::walk_static_block(s, b));
    }
    fn visit_formal_parameter(&mut self, p: &FormalParameter<'a>) {
        self.params.extend(p.pattern.get_binding_identifiers().iter().map(|id| id.symbol_id()));
        match p.pattern.get_binding_identifier() {
            Some(id) => drop(self.ready.insert(id.symbol_id(), p.span().end)),
            None => self.bound(&p.pattern, &mut p.initializer.iter().map(|x| (x.span().start, x.span().end)).collect()),
        }
        walk::walk_formal_parameter(self, p);
    }
}
use oxc_ast::ast::Class as Class_;

impl Scopes {
    pub fn new(program: &oxc_ast::ast::Program, s: &Scoping, p: &mut Program, runs: &Runs) -> Scopes {
        let mut facts = Facts::default();
        facts.visit_program(program);
        // Functions whose variables exist once.
        let mut once: FxHashMap<u32, bool> = Default::default();
        let mut out = Scopes { class: vec![], owner: vec![], ready: vec![], sooner: std::mem::take(&mut facts.sooner), late: vec![], switched: vec![], itself: vec![], writes: vec![], twice: Default::default(), symbols_in: Default::default() };
        for id in s.symbol_ids() {
            let scope = s.symbol_scope_id(id);
            let own = owner(s, scope);
            let flags = s.symbol_flags(id);
            // Declared functions exist from the start of their block, but may be made in any order.
            let declared_fn = flags.contains(SymbolFlags::Function) && !flags.contains(SymbolFlags::FunctionExpression);
            let ready = if declared_fn { 1 } else { facts.ready.get(&id).copied().unwrap_or(0) };
            let sooner = out.sooner.get(&id);
            let before = |at: u32| at < ready || sooner.is_some_and(|l| l.iter().any(|&(a, b)| (a..b).contains(&at)));
            let is_var = flags.contains(SymbolFlags::FunctionScopedVariable) && !facts.params.contains(&id);
            let switched = facts.switches.contains(&(scope.index() as u32));
            let (mut captured, mut early) = (false, switched);
            let refs = s.get_resolved_reference_ids(id);
            let written = refs.iter().any(|&r| s.get_reference(r).is_write());
            // Each turn of a loop has its own constant, but all share one `var`.
            let itself = facts.with.get(&id).copied().filter(|_| !written && !is_var && facts.times.get(&id) == Some(&1));
            for &rid in refs {
                let r = s.get_reference(rid);
                if r.is_write() {
                    out.writes.push((facts.at.get(&rid).copied().unwrap_or(0), id));
                }
                // The function made directly inside the owner is the one that would copy the variable.
                let mut f = owner(s, r.scope_id());
                if f == own {
                    if let Some(&at) = facts.fields.get(&rid) {
                        (captured, early) = (true, early || before(at));
                    }
                    continue;
                }
                while let Some(up) = s.scope_parent_id(ScopeId::from_usize(f as usize)).map(|x| owner(s, x)) {
                    if up == own {
                        break;
                    }
                    f = up;
                }
                if itself == Some(f) {
                    continue;
                }
                captured = true;
                if facts.among.contains(&f) && facts.params.contains(&id) && facts.times.get(&id) > Some(&1) {
                    out.twice.insert(id);
                }
                early |= before(facts.made.get(&f).copied().unwrap_or(0));
            }
            let lexical = flags.intersects(SymbolFlags::BlockScopedVariable | SymbolFlags::ConstVariable | SymbolFlags::Class);
            let class = if !captured {
                Class::Local
            } else if *once.entry(own).or_insert_with(|| runs.once(own)) && !facts.turns.contains(&(scope.index() as u32)) {
                let hoisted = !lexical && !declared_fn && !facts.params.contains(&id);
                p.globals.push(GlobalInfo { name: s.symbol_name(id).into(), constant: !written, declared: true, hoisted, scope: own });
                Class::Global(p.globals.len() as u32 - 1)
            } else if written || early || is_var {
                Class::Cell
            } else {
                Class::Local
            };
            out.class.push(class);
            out.owner.push(own);
            out.itself.push(itself);
            out.late.push(class == Class::Cell && !early && !is_var);
            // A parameter can't be read before it has its value either, unless a `var` or another one has the same name.
            out.ready.push((ready, lexical || facts.params.contains(&id) && facts.times.get(&id) == Some(&1)));
            out.switched.push(switched && lexical);
            out.symbols_in.entry(scope.index() as u32).or_default().push(id);
        }
        out.writes.sort_by_key(|w| w.0);
        out
    }
    pub fn class(&self, s: SymbolId) -> Class {
        self.class[s.index()]
    }
    pub fn owner_of(&self, s: SymbolId) -> u32 {
        self.owner[s.index()]
    }
    pub fn itself(&self, s: SymbolId) -> Option<u32> {
        self.itself[s.index()]
    }
    pub fn late(&self, s: SymbolId) -> bool {
        self.late[s.index()]
    }
    pub fn switched(&self, s: SymbolId) -> bool {
        self.switched[s.index()]
    }
    /// Is this place in the variable's own function sure to come before its declaration has run?
    pub fn too_early(&self, s: SymbolId, pos: u32) -> bool {
        let (ready, lexical) = self.ready[s.index()];
        lexical && (pos < ready || self.sooner.get(&s).is_some_and(|l| l.iter().any(|&(a, b)| (a..b).contains(&pos))))
    }
    pub fn lexical(&self, s: SymbolId) -> bool {
        self.ready[s.index()].1
    }
    pub fn is_const(&self, s: &Scoping, id: SymbolId) -> bool {
        s.symbol_flags(id).contains(SymbolFlags::ConstVariable)
    }
}
