//! Destructuring, for declarations, parameters and assignments.

use super::expr::Place;
use super::*;

/// The name a pattern gives a function without one.
pub(crate) fn name_of<'b>(p: &'b BindingPattern) -> Option<&'b str> {
    p.get_binding_identifier().map(|i| i.name.as_str())
}

impl<'a> Front<'a> {
    pub(crate) fn with_default(&mut self, v: V, d: &'a Expression<'a>, name: Option<&str>) -> V {
        let pos = d.span().start;
        let (given, missing, end, out) = (self.block(), self.block(), self.block(), self.temp());
        // Named so that the test can teach the kept value that it isn't undefined.
        self.write(out, v);
        self.cx.came_by.insert(v, Path::Var(out));
        let u = self.undef();
        let c = self.emit(Op::Bin(BinOp::SEq), &[v, u], pos);
        self.branch(c, missing, given, vec![], vec![(v, Rk::Not(crate::ty::UNDEF), None)], pos);
        self.start(given);
        self.jump(end);
        self.start(missing);
        let x = self.named(d, name);
        self.write(out, x);
        self.jump(end);
        self.start(end);
        self.read(out)
    }
    /// Starts to take apart a list.
    fn open(&mut self, v: V, said: Option<(String, Option<String>)>, pos: u32) -> V {
        let v = self.over(v, pos);
        let it = self.emit(Op::IterInit, &[v], pos);
        said.and_then(|s| s.1).map_or(it, |s| self.tell(it, s))
    }
    /// The first thing a pattern reads fails if there's nothing to take apart. The error then says what that was, but, as
    /// in V8, not for a `usual` read: a property with a known name and a default value.
    fn first(&mut self, x: V, said: &mut Option<(String, Option<String>)>, usual: bool) -> V {
        said.take().filter(|_| !usual).map_or(x, |s| self.tell(x, s.0))
    }
    pub(crate) fn bind(&mut self, p: &'a BindingPattern<'a>, v: V, init: bool) {
        let mut said = self.cx.said.take();
        match p {
            BindingPattern::BindingIdentifier(i) => self.store_sym(i.symbol_id(), v, init, i.span),
            BindingPattern::AssignmentPattern(a) => {
                let v = self.with_default(v, &a.right, name_of(&a.left));
                self.bind(&a.left, v, init);
            }
            BindingPattern::ObjectPattern(o) => {
                let (mut taken, mut keys) = (vec![], vec![]);
                if o.properties.first().map_or(o.rest.is_none(), |p| worked_out(&p.key, p.computed)) {
                    self.some_object(v, &mut said, o.span.start);
                }
                for p in &o.properties {
                    let pos = p.span.start;
                    let x = match self.prop_key(&p.key, p.computed) {
                        Ok(a) => {
                            taken.push(a);
                            self.get(v, a, pos)
                        }
                        Err(k) => {
                            keys.push(k);
                            self.emit(Op::GetElem, &[v, k], pos)
                        }
                    };
                    let x = self.first(x, &mut said, keys.is_empty() && matches!(p.value, BindingPattern::AssignmentPattern(_)));
                    self.bind(&p.value, x, init);
                }
                if let Some(r) = &o.rest {
                    let x = self.others(v, taken, keys, r.span.start);
                    let x = self.first(x, &mut said, false);
                    self.bind(&r.argument, x, init);
                }
            }
            BindingPattern::ArrayPattern(a) => {
                let pos = a.span.start;
                let it = self.open(v, said, pos);
                let take = |l: &mut Self| {
                    for (i, e) in a.elements.iter().enumerate() {
                        let n = l.number(i as f64);
                        let x = l.emit(Op::IterTake, &[it, n], pos);
                        if let Some(e) = e {
                            l.bind(e, x, init);
                        }
                    }
                };
                // Assigning to a plain name can't fail.
                if a.elements.iter().flatten().all(|e| matches!(e, BindingPattern::BindingIdentifier(_))) { take(self) } else { self.closing(it, pos, take) }
                if let Some(r) = &a.rest {
                    let n = self.number(a.elements.len() as f64);
                    let x = self.emit(Op::IterRest, &[it, n], pos);
                    self.bind(&r.argument, x, init);
                } else {
                    self.emit(Op::IterClose, &[it], pos);
                }
            }
        }
    }
    pub(crate) fn assign_to(&mut self, t: &'a AssignmentTarget<'a>, v: V) {
        let mut said = self.cx.said.take();
        match t {
            AssignmentTarget::ArrayAssignmentTarget(a) => {
                let pos = a.span.start;
                let it = self.open(v, said, pos);
                self.closing(it, pos, |l| {
                    for (i, e) in a.elements.iter().enumerate() {
                        let to = e.as_ref().and_then(|e| l.ahead(goal(e)));
                        let n = l.number(i as f64);
                        let x = l.emit(Op::IterTake, &[it, n], pos);
                        if let Some(e) = e {
                            l.assign_default(e, to, x);
                        }
                    }
                });
                if let Some(r) = &a.rest {
                    let mut to = None;
                    if self.shows(&r.target) {
                        self.closing(it, pos, |l| to = l.ahead(&r.target));
                    } else {
                        to = self.ahead(&r.target);
                    }
                    let n = self.number(a.elements.len() as f64);
                    let x = self.emit(Op::IterRest, &[it, n], pos);
                    self.assign_at(&r.target, to, x);
                } else {
                    self.emit(Op::IterClose, &[it], pos);
                }
            }
            AssignmentTarget::ObjectAssignmentTarget(o) => {
                let (mut taken, mut keys) = (vec![], vec![]);
                // As in V8, the place that the first property goes to is worked out before this fails.
                let early = match o.properties.first() {
                    Some(AssignmentTargetProperty::AssignmentTargetPropertyProperty(p)) => worked_out(&p.name, p.computed),
                    Some(_) => false,
                    None => o.rest.is_none(),
                };
                if early {
                    self.some_object(v, &mut said, o.span.start);
                }
                for p in &o.properties {
                    match p {
                        AssignmentTargetProperty::AssignmentTargetPropertyIdentifier(p) => {
                            let a = self.p.atoms.str(&p.binding.name);
                            taken.push(a);
                            let x = self.get(v, a, p.span.start);
                            let mut x = self.first(x, &mut said, p.init.is_some());
                            if let Some(d) = &p.init {
                                x = self.with_default(x, d, Some(&p.binding.name));
                            }
                            match self.symbol(&p.binding) {
                                Some(s) => self.store_sym(s, x, false, p.span),
                                None => {
                                    self.unsupported(p.span, "assigning to an undeclared name");
                                }
                            }
                        }
                        AssignmentTargetProperty::AssignmentTargetPropertyProperty(p) => {
                            let key = self.prop_key(&p.name, p.computed);
                            let to = self.ahead(goal(&p.binding));
                            let x = match key {
                                Ok(a) => {
                                    taken.push(a);
                                    self.get(v, a, p.span.start)
                                }
                                Err(k) => {
                                    keys.push(k);
                                    self.emit(Op::GetElem, &[v, k], p.span.start)
                                }
                            };
                            let x = self.first(x, &mut said, to.is_some() || keys.is_empty() && matches!(p.binding, AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(_)));
                            self.assign_default(&p.binding, to, x);
                        }
                    }
                }
                if let Some(r) = &o.rest {
                    let to = self.ahead(&r.target);
                    let x = self.others(v, taken, keys, r.span.start);
                    let x = self.first(x, &mut said, to.is_some());
                    self.assign_at(&r.target, to, x);
                }
            }
            t => {
                let p = self.place(t.to_simple_assignment_target());
                self.store_place(&p, v, t.span());
            }
        }
    }
    /// An object with the properties that a pattern hasn't taken, some of them by keys known only at run time.
    fn others(&mut self, v: V, taken: Vec<Atom>, keys: Vec<V>, pos: u32) -> V {
        let mut args = vec![v];
        if !keys.is_empty() {
            args.push(self.emit(Op::NewArr, &keys, pos));
        }
        self.emit(Op::ObjRest(taken.into()), &args, pos)
    }
    /// Fails if there's nothing to take apart, before anything else in the pattern runs.
    fn some_object(&mut self, v: V, said: &mut Option<(String, Option<String>)>, pos: u32) {
        let (none, some, null) = (self.block(), self.block(), self.emit(Op::Null, &[], pos));
        let c = self.emit(Op::Bin(BinOp::Eq), &[v, null], pos);
        self.branch(c, none, some, vec![], vec![(v, Rk::Not(crate::ty::NULLISH), None)], pos);
        self.start(none);
        let x = self.emit(Op::ObjRest([].into()), &[v], pos);
        self.first(x, said, false);
        self.jump(some);
        self.start(some);
    }
    /// Can the program tell when the place that this names is worked out?
    fn shows(&self, t: &AssignmentTarget) -> bool {
        let plain = |e: &Expression| matches!(e, Expression::Identifier(_) | Expression::ThisExpression(_) | Expression::StringLiteral(_) | Expression::NumericLiteral(_));
        match t {
            AssignmentTarget::StaticMemberExpression(m) => !plain(&m.object),
            AssignmentTarget::ComputedMemberExpression(m) => !plain(&m.object) || !plain(&m.expression),
            AssignmentTarget::PrivateFieldExpression(m) => !plain(&m.object),
            _ => false,
        }
    }
    /// The property that a value goes to, if that's what the target is. It's worked out before the value is read.
    fn ahead(&mut self, t: &'a AssignmentTarget<'a>) -> Option<Place> {
        match t {
            AssignmentTarget::ArrayAssignmentTarget(_) | AssignmentTarget::ObjectAssignmentTarget(_) | AssignmentTarget::AssignmentTargetIdentifier(_) => None,
            t => Some(self.place(t.to_simple_assignment_target())),
        }
    }
    fn assign_at(&mut self, t: &'a AssignmentTarget<'a>, to: Option<Place>, v: V) {
        match to {
            Some(p) => self.store_place(&p, v, t.span()),
            None => self.assign_to(t, v),
        }
    }
    fn assign_default(&mut self, t: &'a AssignmentTargetMaybeDefault<'a>, to: Option<Place>, v: V) {
        let v = if let AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(d) = t { self.with_default(v, &d.init, super::expr::plain(&d.binding)) } else { v };
        self.assign_at(goal(t), to, v);
    }
}
/// Is this key only known once the program has worked it out?
fn worked_out(k: &PropertyKey, computed: bool) -> bool {
    computed && !matches!(k, PropertyKey::StringLiteral(_) | PropertyKey::NumericLiteral(_))
}
/// What a part of a pattern assigns to, without its default value.
fn goal<'a>(t: &'a AssignmentTargetMaybeDefault<'a>) -> &'a AssignmentTarget<'a> {
    if let AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(d) = t { &d.binding } else { t.to_assignment_target() }
}
