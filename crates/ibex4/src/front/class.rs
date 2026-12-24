//! Classes.
//!
//! @ref LLP 0038#4-values-and-objects — a private name is a name like any other, except that nothing else is equal to it

use super::*;
use oxc_ast_visit::{Visit, walk};

impl<'a> Front<'a> {
    pub(crate) fn class(&mut self, c: &'a oxc_ast::ast::Class<'a>, name: Option<&str>) -> V {
        let pos = c.span.start;
        let name = c.id.as_ref().map(|i| i.name.as_str()).or(name).unwrap_or("");
        let id = self.p.classes.len() as u32;
        let atom = self.p.atoms.str(name);
        self.p.classes.push(ClassInfo { name: atom, ctor: 0, has_parent: c.heritage.is_some(), ctor_caps: 0, methods: vec![], born: vec![], late: vec![], fields: vec![], early: vec![], mixed: false, clean: false, once: false, statics: vec![] });
        let mut args = vec![];
        if let Some(h) = &c.heritage {
            args.push(self.expr(&h.expression));
        }
        self.declare_privates(c);
        let ctor = c.body.body.iter().find_map(|e| match e {
            ClassElement::MethodDefinition(m) if m.kind.is_constructor() && m.value.body.is_some() => Some(m),
            _ => None,
        });
        let kind = if c.heritage.is_some() { FnKind::DerivedCtor } else { FnKind::Ctor };
        let (f, caps) = match ctor {
            Some(m) => {
                let f = &m.value;
                let scope = f.scope_id.get().unwrap().index() as u32;
                self.function(name.into(), kind, Steps::One, scope, Some(&f.params), Body::Block(&f.body.as_ref().unwrap().statements), None, Some((id, false)), &c.body.body, f.span)
            }
            None => {
                // Fields still need a function to run in. It owns no variables of the program.
                self.function(name.into(), kind, Steps::One, u32::MAX, None, Body::Default, None, Some((id, false)), &c.body.body, c.span)
            }
        };
        self.p.classes[id as usize].ctor = f;
        self.p.classes[id as usize].ctor_caps = caps.len() as u16;
        args.extend(caps);
        let mut keys = vec![];
        for e in &c.body.body {
            match e {
                ClassElement::MethodDefinition(m) if !m.kind.is_constructor() && m.value.body.is_some() => {
                    let Ok(key) = self.prop_key(&m.key, m.computed) else {
                        self.unsupported(m.span, "a computed method name");
                        continue;
                    };
                    let label = self.p.atoms.get(key);
                    let g = &m.value;
                    let steps = Steps::of(g.generator, g.r#async);
                    let scope = g.scope_id.get().unwrap().index() as u32;
                    let (f, caps) = self.function(label, FnKind::Method, steps, scope, Some(&g.params), Body::Block(&g.body.as_ref().unwrap().statements), None, Some((id, m.r#static)), &[], g.span);
                    let kind = match m.kind {
                        MethodDefinitionKind::Get => 1,
                        MethodDefinitionKind::Set => 2,
                        _ => 0,
                    };
                    self.p.classes[id as usize].methods.push(Method { name: key, kind, is_static: m.r#static, f, caps: caps.len() as u16 });
                    args.extend(caps);
                }
                ClassElement::PropertyDefinition(p) if p.r#static && !p.declare => {
                    let key = self.prop_key(&p.key, p.computed);
                    keys.push(key);
                }
                // The constructor finds the name each time, so it has to be the same one.
                ClassElement::PropertyDefinition(p) if p.computed && self.key_name(&p.key).is_none() => {
                    let fixed = matches!(p.key.as_expression(), Some(Expression::Identifier(i)) if self.scoping.get_reference(i.reference_id()).symbol_id().is_some_and(|s| self.scopes.is_const(&self.scoping, s)));
                    if !fixed {
                        self.unsupported(p.span, "a computed field name");
                    }
                }
                ClassElement::AccessorProperty(a) => {
                    self.unsupported(a.span, "an accessor field");
                }
                _ => {}
            }
        }
        self.born(id, ctor.map(|m| &**m), &c.body.body);
        let (statics, seen) = self.born_statics(c);
        self.p.classes[id as usize].statics = statics;
        let class = self.emit(Op::Class(id), &args, pos);
        self.define_statics(c, id, class, keys, seen);
        self.privates.pop();
        class
    }
    /// Gives each private name of a class a name that's equal to nothing else in the program.
    fn declare_privates(&mut self, c: &'a oxc_ast::ast::Class<'a>) {
        let class = self.p.atoms.str(c.id.as_ref().map_or(".", |i| i.name.as_str()));
        let mut names: FxHashMap<String, Atom> = Default::default();
        for e in &c.body.body {
            let (key, kind, is_static) = match e {
                ClassElement::PropertyDefinition(p) => (&p.key, None, p.r#static),
                ClassElement::MethodDefinition(m) => (&m.key, Some(m.kind), m.r#static),
                _ => continue,
            };
            let PropertyKey::PrivateIdentifier(i) = key else { continue };
            // A getter and a setter share one.
            if !names.contains_key(i.name.as_str()) {
                let a = self.p.atoms.secret(&format!("#{}", i.name));
                self.p.privates.insert(a, Private { class, method: kind.is_some(), is_static });
                names.insert(i.name.to_string(), a);
                if kind.is_some_and(|k| k.is_accessor()) {
                    self.accessors.insert(a);
                }
            }
        }
        self.privates.push(names);
    }
    pub(crate) fn private(&mut self, i: &PrivateIdentifier<'a>) -> Atom {
        self.name_of(true, &i.name)
    }
    fn name_of(&mut self, private: bool, name: &str) -> Atom {
        // The parser has made sure that a class around this declares it.
        if private { self.privates.iter().rev().find_map(|p| p.get(name).copied()).unwrap() } else { self.p.atoms.str(name) }
    }
    /// The name a class gives something, if it isn't computed.
    fn key_name(&mut self, k: &PropertyKey<'a>) -> Option<Atom> {
        match k {
            PropertyKey::PrivateIdentifier(i) => Some(self.private(i)),
            k => k.static_name().map(|n| self.p.atoms.str(&n.display().to_string())).or_else(|| self.symbol_key(k.as_expression()?)),
        }
    }
    /// Evaluates a class's static fields and blocks, in the order they're written. If one of them has a use for the class
    /// (`seen`), it's ready by then under its own name. Everybody else has to wait until all are done.
    fn define_statics(&mut self, c: &'a oxc_ast::ast::Class<'a>, id: u32, class: V, keys: Vec<Result<Atom, V>>, seen: bool) {
        let own = c.id.as_ref().map(|i| i.symbol_id());
        if let Some(s) = own.filter(|_| seen) {
            self.store_sym(s, class, true, c.span);
            self.defining.push(s);
        }
        let this = self.read(Var::This);
        let mut keys = keys.into_iter();
        for e in &c.body.body {
            match e {
                ClassElement::PropertyDefinition(p) if p.r#static && !p.declare => {
                    self.write(Var::This, class);
                    let key = keys.next().unwrap();
                    self.define_field(p, key);
                }
                ClassElement::StaticBlock(b) => {
                    let scope = b.scope_id.get().unwrap().index() as u32;
                    let (f, caps) = self.function(String::new(), FnKind::Method, Steps::One, scope, None, Body::Block(&b.body), None, Some((id, true)), &[], b.span);
                    let f = self.emit(Op::Closure(f), &caps, b.span.start);
                    self.emit(Op::Call, &[f, class], b.span.start);
                    self.forget(None);
                }
                _ => {}
            }
        }
        self.write(Var::This, this);
        if let Some(s) = own {
            if seen {
                self.defining.pop();
            } else {
                self.store_sym(s, class, true, c.span);
            }
        }
    }
    /// The static fields that are there before anything can look at the class, and whether the static parts themselves do.
    fn born_statics(&mut self, c: &'a oxc_ast::ast::Class<'a>) -> (Vec<Atom>, bool) {
        let own = c.id.as_ref().map(|i| i.symbol_id());
        let (mut names, mut open, mut seen) = (vec![], false, false);
        for e in &c.body.body {
            let mut look = FindClass { class: own, scoping: &self.scoping, reads: vec![], leaks: false, named: false };
            let key = match e {
                ClassElement::PropertyDefinition(p) if p.r#static && !p.declare => {
                    match &p.value {
                        // Nothing calls it yet.
                        Some(Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)) | None => {}
                        Some(v) => look.visit_expression(v),
                    }
                    Some(&p.key)
                }
                ClassElement::StaticBlock(b) => {
                    look.visit_static_block(b);
                    None
                }
                _ => continue,
            };
            seen |= look.leaks || look.named;
            open |= look.leaks;
            for (private, n) in look.reads {
                let a = self.name_of(private, &n);
                open |= !names.contains(&a) || self.is_special(a);
            }
            let Some(key) = key else { continue };
            // From the first one that may be missing when somebody looks, the runtime adds them.
            match self.key_name(key) {
                Some(a) if !open && !self.is_special(a) && !self.p.classes.last().unwrap().methods.iter().any(|m| m.is_static && m.name == a) => names.push(a),
                _ => open = true,
            }
        }
        (names, seen)
    }
    /// Assigns the fields a class declares.
    pub(crate) fn init_fields(&mut self, body: &'a [ClassElement<'a>]) {
        for e in body {
            let ClassElement::PropertyDefinition(p) = e else { continue };
            if !p.r#static && !p.declare {
                let key = self.prop_key(&p.key, p.computed);
                self.define_field(p, key);
            }
        }
    }
    fn define_field(&mut self, p: &'a PropertyDefinition<'a>, key: Result<Atom, V>) {
        let name = key.ok().map(|a| self.p.atoms.get(a));
        self.cx.in_field = true;
        let v = match &p.value {
            Some(e) => self.named(e, name.as_deref()),
            None => self.undef(),
        };
        self.cx.in_field = false;
        let this = self.read(Var::This);
        match key {
            Ok(a) => {
                self.emit(Op::DefProp(a), &[this, v], p.span.start);
                self.forget(Some(a));
                self.cx.now.insert(Mem::Prop(this, a), v);
            }
            Err(k) => {
                self.emit(Op::DefElem, &[this, k, v], p.span.start);
                self.forget(None);
            }
        }
    }
    pub(crate) fn default_ctor(&mut self, fields: &'a [ClassElement<'a>], span: Span) {
        if self.cx.f.kind == FnKind::DerivedCtor {
            let this = self.read(Var::This);
            let v = self.emit(Op::SuperForward, &[this], span.start);
            self.write(Var::This, v);
        }
        self.init_fields(fields);
    }
    pub(crate) fn super_call(&mut self, c: &'a CallExpression<'a>) -> V {
        if self.cx.f.kind != FnKind::DerivedCtor {
            return self.unsupported(c.span, "calling `super` in a function inside the constructor");
        }
        let this = self.read(Var::This);
        let mut a = vec![this];
        let op = if self.arguments(&c.arguments, &mut a, c.span.start) { Op::SuperSpread } else { Op::SuperCall };
        let v = self.emit(op, &a, c.span.start);
        self.forget(None);
        self.init_fields(self.cx.fields);
        v
    }

    /// Which properties every new object has before anything but its constructor can see it.
    fn born(&mut self, id: u32, ctor: Option<&MethodDefinition<'a>>, body: &'a [ClassElement<'a>]) {
        // Properties of every object, those among them that come after some that only some have, and what is read before
        // this class gives it a value.
        let (mut names, mut late, mut early): (Vec<Atom>, Vec<Atom>, Vec<Atom>) = (vec![], vec![], vec![]);
        let (mut mixed, mut fields) = (false, vec![]);
        // Adds a property, after everything that is read before it. An accessor's code sees the object.
        let mut add = |l: &mut Self, name: Option<Atom>, mixed: &mut bool, look: &dyn Fn(&mut FindReads)| {
            let mut reads = FindReads(vec![], false);
            look(&mut reads);
            // What was removed may come back, in another place.
            *mixed |= reads.1;
            for (private, n) in reads.0 {
                let a = l.name_of(private, &n);
                if l.is_special(a) {
                    return false;
                }
                if !names.contains(&a) {
                    early.push(a);
                }
            }
            let Some(a) = name else { return true };
            if l.is_special(a) {
                return false;
            }
            if early.contains(&a) {
                *mixed = true;
            } else if !names.contains(&a) {
                names.push(a);
                if *mixed {
                    late.push(a);
                }
            }
            true
        };
        let clean = (|| {
            for e in body {
                let ClassElement::PropertyDefinition(p) = e else { continue };
                if p.r#static || p.declare {
                    continue;
                }
                let Some(a) = self.key_name(&p.key) else { return false };
                fields.push(a);
                if let Some(v) = &p.value {
                    if mentions_this_expr(v) {
                        return false;
                    }
                    mixed |= assigns(|f| f.visit_expression(v));
                }
                let look = |f: &mut FindReads| p.value.iter().for_each(|v| f.visit_expression(v));
                if !add(self, Some(a), &mut mixed, &look) {
                    return false;
                }
            }
            let Some(m) = ctor else { return true };
            for v in m.value.params.items.iter().filter_map(|p| p.initializer.as_ref()) {
                if mentions_this_expr(v) || !add(self, None, &mut mixed, &|f| f.visit_expression(v)) {
                    return false;
                }
            }
            for s in m.value.body.iter().flat_map(|b| &b.statements) {
                let e = match s {
                    Statement::ExpressionStatement(e) => &e.expression,
                    s if !mentions_this(s) => {
                        mixed |= assigns(|f| f.visit_statement(s));
                        if !add(self, None, &mut mixed, &|f| f.visit_statement(s)) {
                            return false;
                        }
                        continue;
                    }
                    _ => return false,
                };
                let ok = match e {
                    Expression::AssignmentExpression(a) if a.operator.is_assign() => {
                        let own = match &a.left {
                            AssignmentTarget::StaticMemberExpression(m) if matches!(m.object, Expression::ThisExpression(_)) => Some((false, &m.property.name)),
                            AssignmentTarget::PrivateFieldExpression(m) if matches!(m.object, Expression::ThisExpression(_)) => Some((true, &m.field.name)),
                            _ => None,
                        };
                        if if own.is_some() { mentions_this_expr(&a.right) } else { mentions_this_expr(e) } {
                            return false;
                        }
                        mixed |= assigns(|f| f.visit_expression(if own.is_some() { &a.right } else { e }));
                        match own {
                            Some((private, n)) => {
                                let n = self.name_of(private, n);
                                add(self, Some(n), &mut mixed, &|f| f.visit_expression(&a.right))
                            }
                            None => add(self, None, &mut mixed, &|f| f.visit_expression(e)),
                        }
                    }
                    Expression::CallExpression(c) if matches!(c.callee, Expression::Super(_)) && !c.arguments.iter().any(|a| a.as_expression().is_none_or(mentions_this_expr)) => true,
                    e if mentions_this_expr(e) => return false,
                    e => {
                        mixed |= assigns(|f| f.visit_expression(e));
                        add(self, None, &mut mixed, &|f| f.visit_expression(e))
                    }
                };
                if !ok {
                    return false;
                }
            }
            true
        })();
        let c = &mut self.p.classes[id as usize];
        fields.retain(|n| names.contains(n));
        (c.born, c.fields, c.late, c.early, c.mixed, c.clean) = (names, fields, late, early, mixed, clean);
    }
}

/// Does this assign to a property of `this`?
fn assigns<'a>(visit: impl FnOnce(&mut FindAssigned)) -> bool {
    let mut f = FindAssigned(false);
    visit(&mut f);
    f.0
}
struct FindAssigned(bool);
impl<'a> Visit<'a> for FindAssigned {
    fn visit_simple_assignment_target(&mut self, t: &SimpleAssignmentTarget<'a>) {
        self.0 |= matches!(t, SimpleAssignmentTarget::StaticMemberExpression(m) if matches!(m.object, Expression::ThisExpression(_)));
        walk::walk_simple_assignment_target(self, t);
    }
}

/// The properties of `this` that something may read, each with whether its name is private, and whether it may remove any.
struct FindReads(Vec<(bool, String)>, bool);
impl<'a> Visit<'a> for FindReads {
    fn visit_unary_expression(&mut self, u: &UnaryExpression<'a>) {
        self.1 |= u.operator.is_delete();
        walk::walk_unary_expression(self, u);
    }
    fn visit_static_member_expression(&mut self, m: &StaticMemberExpression<'a>) {
        if let Expression::ThisExpression(_) = m.object {
            self.0.push((false, m.property.name.to_string()));
        }
        walk::walk_static_member_expression(self, m);
    }
    fn visit_private_field_expression(&mut self, m: &PrivateFieldExpression<'a>) {
        if let Expression::ThisExpression(_) = m.object {
            self.0.push((true, m.field.name.to_string()));
        }
        walk::walk_private_field_expression(self, m);
    }
    fn visit_assignment_expression(&mut self, a: &AssignmentExpression<'a>) {
        match &a.left {
            AssignmentTarget::StaticMemberExpression(m) if a.operator.is_assign() && matches!(m.object, Expression::ThisExpression(_)) => self.visit_expression(&a.right),
            AssignmentTarget::PrivateFieldExpression(m) if a.operator.is_assign() && matches!(m.object, Expression::ThisExpression(_)) => self.visit_expression(&a.right),
            _ => walk::walk_assignment_expression(self, a),
        }
    }
}

/// What a call calls a method of.
fn called_on<'b, 'a>(c: &'b CallExpression<'a>) -> Option<&'b Expression<'a>> {
    match c.callee.get_inner_expression() {
        Expression::StaticMemberExpression(m) => Some(&m.object),
        Expression::PrivateFieldExpression(m) => Some(&m.object),
        _ => None,
    }
}

/// What the static parts of a class do with the class itself.
struct FindClass<'s> {
    class: Option<SymbolId>,
    scoping: &'s Scoping,
    /// Its properties that they read, each with whether the name is private.
    reads: Vec<(bool, String)>,
    /// They pass it on, or do something else with it.
    leaks: bool,
    /// They use its name.
    named: bool,
}
impl FindClass<'_> {
    fn is_class(&mut self, e: &Expression) -> bool {
        match e {
            Expression::ThisExpression(_) => true,
            Expression::Identifier(i) if self.class.is_some() && self.scoping.get_reference(i.reference_id()).symbol_id() == self.class => {
                self.named = true;
                true
            }
            _ => false,
        }
    }
}
impl<'a> Visit<'a> for FindClass<'_> {
    fn visit_this_expression(&mut self, _: &ThisExpression) {
        self.leaks = true;
    }
    fn visit_super(&mut self, _: &Super) {
        self.leaks = true;
    }
    fn visit_identifier_reference(&mut self, i: &IdentifierReference<'a>) {
        if self.class.is_some() && self.scoping.get_reference(i.reference_id()).symbol_id() == self.class {
            (self.leaks, self.named) = (true, true);
        }
    }
    fn visit_static_member_expression(&mut self, m: &StaticMemberExpression<'a>) {
        if self.is_class(&m.object) {
            self.reads.push((false, m.property.name.to_string()));
        } else {
            walk::walk_static_member_expression(self, m);
        }
    }
    fn visit_private_field_expression(&mut self, m: &PrivateFieldExpression<'a>) {
        if self.is_class(&m.object) {
            self.reads.push((true, m.field.name.to_string()));
        } else {
            walk::walk_private_field_expression(self, m);
        }
    }
    fn visit_call_expression(&mut self, c: &CallExpression<'a>) {
        if let Some(o) = called_on(c) {
            self.leaks |= self.is_class(o);
        }
        walk::walk_call_expression(self, c);
    }
    fn visit_simple_assignment_target(&mut self, t: &SimpleAssignmentTarget<'a>) {
        self.leaks |= match t {
            SimpleAssignmentTarget::StaticMemberExpression(m) => self.is_class(&m.object),
            SimpleAssignmentTarget::PrivateFieldExpression(m) => self.is_class(&m.object),
            _ => false,
        };
        walk::walk_simple_assignment_target(self, t);
    }
    fn visit_unary_expression(&mut self, u: &UnaryExpression<'a>) {
        self.leaks |= u.operator.is_delete();
        walk::walk_unary_expression(self, u);
    }
}

/// Does this mention `this` in a way that could let something else see the object? Reading one of its own
/// properties can't.
struct FindThis(bool);
impl<'a> Visit<'a> for FindThis {
    fn visit_this_expression(&mut self, _: &ThisExpression) {
        self.0 = true;
    }
    fn visit_super(&mut self, _: &Super) {
        self.0 = true;
    }
    fn visit_static_member_expression(&mut self, m: &StaticMemberExpression<'a>) {
        if !matches!(m.object, Expression::ThisExpression(_)) {
            walk::walk_static_member_expression(self, m);
        }
    }
    fn visit_private_field_expression(&mut self, m: &PrivateFieldExpression<'a>) {
        if !matches!(m.object, Expression::ThisExpression(_)) {
            walk::walk_private_field_expression(self, m);
        }
    }
    fn visit_call_expression(&mut self, c: &CallExpression<'a>) {
        // A method call passes the object along.
        self.0 |= called_on(c).is_some_and(|o| matches!(o, Expression::ThisExpression(_)));
        walk::walk_call_expression(self, c);
    }
    fn visit_return_statement(&mut self, _: &ReturnStatement<'a>) {
        self.0 = true;
    }
}
fn mentions_this(s: &Statement) -> bool {
    let mut f = FindThis(false);
    f.visit_statement(s);
    f.0
}
fn mentions_this_expr(e: &Expression) -> bool {
    let mut f = FindThis(false);
    f.visit_expression(e);
    f.0
}
