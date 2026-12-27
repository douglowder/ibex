//! What a constructor does to a new object before anything else can see it. The properties that it gives every object are
//! there from the start, as far as the rest of the program can tell, so compiled code need not ask for them. Methods that
//! the constructor calls count as well. Which method that is depends on the object's class, so the parts are put together
//! later: see `infer/birth.rs`.

use super::*;
use oxc_ast_visit::{Visit, walk};

#[derive(Clone, Copy, Debug)]
pub enum Event {
    /// The object gets a property.
    Gives(Atom),
    /// Something may read one.
    Reads(Atom),
    /// Some objects get properties here that others don't.
    Varies,
    /// It calls a method of the object, or the one `above` its class's own.
    Calls { name: Atom, above: bool, used: bool },
}
#[derive(Default)]
pub struct Birth {
    pub events: Vec<Event>,
    /// Nothing else sees the object before all of it is done.
    pub clean: bool,
    /// It returns the object.
    pub itself: bool,
}

/// Goes through code from its start, up to where something else could see the object.
struct Midwife<'l, 'a> {
    l: &'l mut Front<'a>,
    events: Vec<Event>,
}

impl<'a> Front<'a> {
    /// The same for a constructor, with its class's fields, and the names of those that every object has.
    pub(super) fn birth(&mut self, ctor: Option<(&'a FormalParameters<'a>, &'a [Statement<'a>])>, body: &'a [ClassElement<'a>]) -> (Birth, Vec<Atom>) {
        let mut m = Midwife { l: self, events: vec![] };
        let mut fields = vec![];
        let clean = m.fields(body, &mut fields) && ctor.is_none_or(|c| m.code(c.0, c.1).is_some());
        (Birth { events: m.events, clean, itself: false }, fields)
    }
    pub(super) fn birth_by_method(&mut self, f: &'a Function<'a>) -> Birth {
        let mut m = Midwife { l: self, events: vec![] };
        let itself = m.code(&f.params, &f.body.as_ref().unwrap().statements);
        Birth { events: m.events, clean: itself.is_some(), itself: itself == Some(true) }
    }
}
impl<'a> Midwife<'_, 'a> {
    fn fields(&mut self, body: &'a [ClassElement<'a>], fields: &mut Vec<Atom>) -> bool {
        for e in body {
            let ClassElement::PropertyDefinition(p) = e else { continue };
            if p.r#static || p.declare {
                continue;
            }
            let Some(a) = self.l.key_name(&p.key) else { return false };
            if !p.value.as_ref().is_none_or(|v| self.quiet(|f| f.visit_expression(v), |f| f.visit_expression(v))) || !self.gives(a) {
                return false;
            }
            fields.push(a);
        }
        true
    }
    /// Tells whether it returns the object, if nothing else sees that.
    fn code(&mut self, params: &'a FormalParameters<'a>, code: &'a [Statement<'a>]) -> Option<bool> {
        let quiet = params.items.iter().filter_map(|p| p.initializer.as_ref()).all(|v| self.quiet(|f| f.visit_expression(v), |f| f.visit_expression(v)));
        if !quiet {
            return None;
        }
        for (i, s) in code.iter().enumerate() {
            let fine = match s {
                Statement::ExpressionStatement(e) => self.expression(&e.expression, false),
                Statement::VariableDeclaration(d) if d.declarations.iter().all(|d| matches!(d.id, BindingPattern::BindingIdentifier(_))) => {
                    d.declarations.iter().filter_map(|d| d.init.as_ref()).all(|e| self.expression(e, true))
                }
                Statement::ReturnStatement(r) if i + 1 == code.len() => match &r.argument {
                    Some(Expression::ThisExpression(_)) => return Some(true),
                    Some(e) => self.expression(e, true),
                    None => true,
                },
                s => self.quiet(|f| f.visit_statement(s), |f| f.visit_statement(s)),
            };
            if !fine {
                return None;
            }
        }
        Some(false)
    }
    /// `used`: something becomes of the result.
    fn expression(&mut self, e: &'a Expression<'a>, used: bool) -> bool {
        match e {
            Expression::AssignmentExpression(a) if a.operator.is_assign() => {
                let own = match &a.left {
                    AssignmentTarget::StaticMemberExpression(m) if matches!(m.object, Expression::ThisExpression(_)) => self.l.name_of(false, &m.property.name),
                    AssignmentTarget::PrivateFieldExpression(m) if matches!(m.object, Expression::ThisExpression(_)) => self.l.name_of(true, &m.field.name),
                    _ => return self.quiet(|f| f.visit_expression(e), |f| f.visit_expression(e)),
                };
                self.expression(&a.right, true) && self.gives(own)
            }
            Expression::CallExpression(c) if matches!(c.callee, Expression::Super(_)) => !c.arguments.iter().any(|a| a.as_expression().is_none_or(mentions_this)),
            Expression::CallExpression(c) if !c.optional => {
                let (name, above) = match &c.callee {
                    Expression::StaticMemberExpression(m) if !m.optional && matches!(m.object, Expression::ThisExpression(_) | Expression::Super(_)) => {
                        (self.l.name_of(false, &m.property.name), matches!(m.object, Expression::Super(_)))
                    }
                    Expression::PrivateFieldExpression(m) if !m.optional && matches!(m.object, Expression::ThisExpression(_)) => (self.l.name_of(true, &m.field.name), false),
                    _ => return self.quiet(|f| f.visit_expression(e), |f| f.visit_expression(e)),
                };
                if !c.arguments.iter().all(|a| self.quiet(|f| f.visit_argument(a), |f| f.visit_argument(a))) || self.l.has_accessor(name) {
                    return false;
                }
                self.events.push(Event::Calls { name, above, used });
                true
            }
            e => self.quiet(|f| f.visit_expression(e), |f| f.visit_expression(e)),
        }
    }
    /// Something that calls no method of the object, and doesn't let anything else see it. Tells whether that's so.
    fn quiet(&mut self, this: impl FnOnce(&mut FindThis), look: impl FnOnce(&mut FindUses)) -> bool {
        let (mut seen, mut uses) = (FindThis(false), FindUses { reads: vec![], varies: false });
        this(&mut seen);
        if seen.0 {
            return false;
        }
        look(&mut uses);
        if uses.varies {
            self.events.push(Event::Varies);
        }
        uses.reads.into_iter().all(|(private, n)| {
            let a = self.l.name_of(private, &n);
            self.events.push(Event::Reads(a));
            // An accessor's code sees the object.
            !self.l.has_accessor(a)
        })
    }
    fn gives(&mut self, a: Atom) -> bool {
        if !self.l.has_accessor(a) {
            self.events.push(Event::Gives(a));
        }
        !self.l.has_accessor(a)
    }
}

/// The properties of `this` that something may read, each with whether its name is private. And does it assign any, or
/// remove one? What was removed may come back, in another place.
struct FindUses {
    reads: Vec<(bool, String)>,
    varies: bool,
}
impl<'a> Visit<'a> for FindUses {
    fn visit_unary_expression(&mut self, u: &UnaryExpression<'a>) {
        self.varies |= u.operator.is_delete();
        walk::walk_unary_expression(self, u);
    }
    fn visit_simple_assignment_target(&mut self, t: &SimpleAssignmentTarget<'a>) {
        self.varies |= matches!(t, SimpleAssignmentTarget::StaticMemberExpression(m) if matches!(m.object, Expression::ThisExpression(_)));
        walk::walk_simple_assignment_target(self, t);
    }
    fn visit_assignment_expression(&mut self, a: &AssignmentExpression<'a>) {
        let own = |e: &Expression| a.operator.is_assign() && matches!(e, Expression::ThisExpression(_));
        match &a.left {
            AssignmentTarget::StaticMemberExpression(m) if own(&m.object) => {
                self.varies = true;
                self.visit_expression(&a.right);
            }
            AssignmentTarget::PrivateFieldExpression(m) if own(&m.object) => self.visit_expression(&a.right),
            _ => walk::walk_assignment_expression(self, a),
        }
    }
    fn visit_static_member_expression(&mut self, m: &StaticMemberExpression<'a>) {
        if let Expression::ThisExpression(_) = m.object {
            self.reads.push((false, m.property.name.to_string()));
        }
        walk::walk_static_member_expression(self, m);
    }
    fn visit_private_field_expression(&mut self, m: &PrivateFieldExpression<'a>) {
        if let Expression::ThisExpression(_) = m.object {
            self.reads.push((true, m.field.name.to_string()));
        }
        walk::walk_private_field_expression(self, m);
    }
    /// Its `this` is another.
    fn visit_function(&mut self, _: &Function<'a>, _: oxc_syntax::scope::ScopeFlags) {}
    fn visit_property_definition(&mut self, p: &PropertyDefinition<'a>) {
        if p.computed {
            self.visit_property_key(&p.key);
        }
    }
    fn visit_static_block(&mut self, _: &StaticBlock<'a>) {}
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
        self.0 |= super::class::called_on(c).is_some_and(|o| matches!(o, Expression::ThisExpression(_)));
        walk::walk_call_expression(self, c);
    }
    fn visit_return_statement(&mut self, _: &ReturnStatement<'a>) {
        self.0 = true;
    }
    /// Its `this` is another.
    fn visit_function(&mut self, _: &Function<'a>, _: oxc_syntax::scope::ScopeFlags) {}
}
fn mentions_this(e: &Expression) -> bool {
    let mut f = FindThis(false);
    f.visit_expression(e);
    f.0
}
