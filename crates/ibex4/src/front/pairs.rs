//! Functions of `Object` whose results are taken apart right away, so that they needn't be made in full.
//!
//! @ref LLP 0038#7-the-compiler — `Object.entries` in a loop makes no array for each pair

use super::*;

/// Which calls on `Object.entries(o)` go over the pairs one at a time. The callback isn't given the whole array if it has
/// no more than this many parameters.
const STEPS: [(&str, &str, usize); 8] = [
    ("map", "%entriesMap", 2),
    ("forEach", "%entriesForEach", 2),
    ("some", "%entriesSome", 2),
    ("every", "%entriesEvery", 2),
    ("filter", "%entriesFilter", 2),
    ("find", "%entriesFind", 2),
    ("flatMap", "%entriesFlatMap", 2),
    ("reduce", "%entriesReduce", 3),
];

impl<'a> Front<'a> {
    /// The arguments of `Object.name(…)`, if this is such a call.
    pub(super) fn of_object(&self, e: &'a Expression<'a>, name: &str) -> Option<&'a [Argument<'a>]> {
        let Expression::CallExpression(c) = e.get_inner_expression() else { return None };
        self.calls_object(c, name)
    }
    pub(super) fn calls_object(&self, c: &'a CallExpression<'a>, name: &str) -> Option<&'a [Argument<'a>]> {
        let Expression::StaticMemberExpression(m) = c.callee.get_inner_expression() else { return None };
        let Expression::Identifier(i) = m.object.get_inner_expression() else { return None };
        let is = i.name == "Object" && m.property.name == name && !m.optional && !c.optional && self.symbol(i).is_none();
        (is && !c.arguments.iter().any(|a| a.is_spread())).then_some(&c.arguments[..])
    }
    /// Calls a built-in with an object as its only or first argument.
    pub(super) fn ask(&mut self, name: &str, args: &[V], pos: u32) -> V {
        let (f, this) = (self.emit(Op::Builtin(Bi::find(name).unwrap()), &[], pos), self.undef());
        let a: Vec<V> = [f, this].iter().chain(args).copied().collect();
        let v = self.emit(Op::Call, &a, pos);
        self.forget(None);
        v
    }
    /// `Object.assign({ … }, a, b)`, which is `{ …, ...a, ...b }` except that `b` is there before `a` is copied, and that
    /// assigning asks the object's own setters.
    pub(super) fn assigned(&mut self, c: &'a CallExpression<'a>) -> Option<V> {
        let args = self.calls_object(c, "assign")?;
        let Expression::ObjectExpression(o) = args.first()?.as_expression()?.get_inner_expression() else { return None };
        if o.properties.iter().any(|p| matches!(p, ObjectPropertyKind::ObjectProperty(p) if p.kind != PropertyKind::Init)) {
            return None;
        }
        Some(self.object(o, &args[1..]))
    }
    /// `Object.entries(o).map(f)` and the like.
    pub(super) fn over_entries(&mut self, c: &'a CallExpression<'a>) -> Option<V> {
        let Expression::StaticMemberExpression(m) = c.callee.get_inner_expression() else { return None };
        let &(_, name, most) = STEPS.iter().find(|s| s.0 == m.property.name).filter(|_| !m.optional && !c.optional && !self.own_getters)?;
        let [o] = self.of_object(&m.object, "entries")? else { return None };
        let n = if name.ends_with("Reduce") { 2 } else { 1 };
        if c.arguments.len() != n || c.arguments.iter().any(|a| a.is_spread()) {
            return None;
        }
        let params = match c.arguments[0].as_expression()?.get_inner_expression() {
            Expression::ArrowFunctionExpression(f) => &f.params,
            Expression::FunctionExpression(f) => &f.params,
            _ => return None,
        };
        if params.items.len() > most || params.rest.is_some() {
            return None;
        }
        // The names are asked for before the callback is there, but nobody can tell: making a function does nothing else.
        let pos = c.span.start;
        let o = self.expr(o.to_expression());
        let args: Vec<V> = [o].into_iter().chain(c.arguments.iter().map(|a| self.expr(a.to_expression())).collect::<Vec<_>>()).collect();
        Some(self.ask(name, &args, pos))
    }
}
