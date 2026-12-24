//! Conditions: lowered to branches, with what each side proves attached to the variables involved.

use super::*;
use crate::ty;
use oxc_syntax::operator::*;
use std::sync::Arc;

/// A fact: this value satisfies this rule, perhaps relative to another value.
type Fact = (V, Rk, Option<V>);

impl<'a> Front<'a> {
    /// Records a fact for the variable or property the value came from, and for the object it was read from.
    pub(crate) fn narrow(&mut self, v: V, k: Rk, other: Option<V>, pos: u32) {
        if self.cx.dead {
            return;
        }
        let from = self.cx.read_from.get(&v).copied();
        if let Some(other) = other {
            self.parts(v, &k, other, pos);
        }
        if let Some(r) = self.refine(v, k.clone(), other.as_slice(), pos) {
            if let Some(from) = from {
                self.cx.read_from.insert(r, from);
            }
        }
        if let (Some((obj, name)), None) = (from, other) {
            if !self.is_special(name) {
                self.refine(obj, Rk::Prop(name, Arc::new(k)), &[], pos);
            }
        }
    }
    fn refine(&mut self, v: V, k: Rk, other: &[V], pos: u32) -> Option<V> {
        let p = self.cx.came_by.get(&v).copied()?;
        if self.current(p) != Some(v) {
            return None;
        }
        let args: Vec<V> = [v].iter().chain(other).copied().collect();
        let r = self.emit(Op::Refine(k), &args, pos);
        self.learn(p, r);
        Some(r)
    }
    /// What a comparison with a sum or a difference says about its parts: from `i + 3 < n`, that `i` is below `n - 3`.
    fn parts(&mut self, v: V, k: &Rk, other: V, pos: u32) {
        let Some(swapped) = k.swap() else { return };
        let (k, back) = (Arc::new(k.clone()), Arc::new(swapped));
        let sides = match (self.cx.f.op(v), self.cx.f.args(v)) {
            (Op::Bin(BinOp::Add), &[x, y]) => [(x, y, Rk::Plus(k.clone())), (y, x, Rk::Plus(k))],
            (Op::Bin(BinOp::Sub), &[x, y]) => [(x, y, Rk::Minus(k)), (y, x, Rk::From(back))],
            _ => return,
        };
        for (x, y, k) in sides {
            self.refine(x, k, &[y, other], pos);
        }
    }
    pub(crate) fn branch(&mut self, c: V, t: B, f: B, yes: Vec<Fact>, no: Vec<Fact>, pos: u32) {
        let (a, b) = (self.block(), self.block());
        self.end(Term::Br(c, a, b));
        for (e, to, facts) in [(a, t, yes), (b, f, no)] {
            self.start(e);
            for (v, k, o) in facts {
                self.narrow(v, k, o, pos);
            }
            self.jump(to);
        }
    }
    pub(crate) fn cond(&mut self, e: &'a Expression<'a>, t: B, f: B) {
        let pos = e.span().start;
        match e.get_inner_expression() {
            Expression::UnaryExpression(u) if u.operator.is_not() => self.cond(&u.argument, f, t),
            Expression::BooleanLiteral(b) => self.jump(if b.value { t } else { f }),
            Expression::LogicalExpression(l) if l.operator != LogicalOperator::Coalesce => {
                let m = self.block();
                if l.operator == LogicalOperator::And { self.cond(&l.left, m, f) } else { self.cond(&l.left, t, m) }
                self.start(m);
                self.cond(&l.right, t, f);
            }
            Expression::BinaryExpression(b) => {
                let (c, yes, no) = self.compare(b);
                self.branch(c, t, f, yes, no, pos);
            }
            Expression::CallExpression(c) if self.builtin_callee(&c.callee) == Some("Array.isArray") && c.arguments.len() == 1 && !c.arguments[0].is_spread() => {
                let v = self.expr(c.arguments[0].to_expression());
                let g = self.emit(Op::Builtin(Bi::find("Array.isArray").unwrap()), &[], pos);
                let u = self.undef();
                let r = self.emit(Op::Call, &[g, u, v], pos);
                self.branch(r, t, f, vec![(v, Rk::IsArray, None)], vec![(v, Rk::NotArray, None)], pos);
            }
            e => {
                let v = self.expr(e);
                self.branch(v, t, f, vec![(v, Rk::Truthy, None)], vec![(v, Rk::Falsy, None)], pos);
            }
        }
    }

    /// A binary operation, with what its being true or false proves.
    pub(crate) fn compare(&mut self, b: &'a BinaryExpression<'a>) -> (V, Vec<Fact>, Vec<Fact>) {
        use BinaryOperator as O;
        let pos = b.span.start;
        let (l, r) = (b.left.get_inner_expression(), b.right.get_inner_expression());
        let equal = matches!(b.operator, O::StrictEquality | O::Equality);
        let equality = equal || matches!(b.operator, O::StrictInequality | O::Inequality);
        // typeof x === "string"
        if equality {
            for (x, y) in [(l, r), (r, l)] {
                let (Expression::UnaryExpression(u), Expression::StringLiteral(s)) = (x, y) else { continue };
                if !u.operator.is_typeof() {
                    continue;
                }
                let v = self.operand(&u.argument);
                let kind = self.emit(Op::Un(UnOp::TypeOf), &[v], pos);
                let name = self.p.atoms.add(s.value.as_bytes());
                let name = self.emit(Op::Str(name), &[], pos);
                let c = self.emit(Op::Bin(if equal { BinOp::SEq } else { BinOp::SNe }), &[kind, name], pos);
                let mask = match s.value.as_str().unwrap_or("") {
                    "undefined" => ty::UNDEF,
                    "string" => ty::STR,
                    "number" => ty::NUM,
                    "boolean" => ty::BOOL,
                    "symbol" => ty::SYM,
                    "bigint" => ty::BIG,
                    "function" => {
                        let (t, f) = (vec![(v, Rk::Callable, None)], vec![(v, Rk::NotCallable, None)]);
                        return if equal { (c, t, f) } else { (c, f, t) };
                    }
                    "object" => {
                        let (t, f) = (vec![(v, Rk::Object, None)], vec![(v, Rk::NotObject, None)]);
                        return if equal { (c, t, f) } else { (c, f, t) };
                    }
                    _ => return (c, vec![], vec![]),
                };
                let (t, f) = (vec![(v, Rk::Is(mask), None)], vec![(v, Rk::Not(mask), None)]);
                return if equal { (c, t, f) } else { (c, f, t) };
            }
        }
        let x = self.expr(&b.left);
        let y = self.expr(&b.right);
        let op = match b.operator {
            O::Equality => BinOp::Eq,
            O::Inequality => BinOp::Ne,
            O::StrictEquality => BinOp::SEq,
            O::StrictInequality => BinOp::SNe,
            O::LessThan => BinOp::Lt,
            O::LessEqualThan => BinOp::Le,
            O::GreaterThan => BinOp::Gt,
            O::GreaterEqualThan => BinOp::Ge,
            O::Addition => BinOp::Add,
            O::Subtraction => BinOp::Sub,
            O::Multiplication => BinOp::Mul,
            O::Division => BinOp::Div,
            O::Remainder => BinOp::Mod,
            O::Exponential => BinOp::Exp,
            O::ShiftLeft => BinOp::Shl,
            O::ShiftRight => BinOp::Shr,
            O::ShiftRightZeroFill => BinOp::Ushr,
            O::BitwiseOR => BinOp::Or,
            O::BitwiseXOR => BinOp::Xor,
            O::BitwiseAnd => BinOp::And,
            O::In => BinOp::In,
            O::Instanceof => BinOp::InstanceOf,
        };
        let c = self.emit(Op::Bin(op), &[x, y], pos);
        if self.p.coercions {
            self.forget(None);
        }
        let pair = |k: Rk, m: Rk| vec![(x, k, Some(y)), (y, m, Some(x))];
        let (yes, no) = match op {
            BinOp::Lt => (pair(Rk::Lt, Rk::Gt), pair(Rk::NotLt, Rk::NotGt)),
            BinOp::Le => (pair(Rk::Le, Rk::Ge), pair(Rk::NotLe, Rk::NotGe)),
            BinOp::Gt => (pair(Rk::Gt, Rk::Lt), pair(Rk::NotGt, Rk::NotLt)),
            BinOp::Ge => (pair(Rk::Ge, Rk::Le), pair(Rk::NotGe, Rk::NotLe)),
            BinOp::InstanceOf => (vec![(x, Rk::IsInstance, Some(y))], vec![(x, Rk::NotInstance, Some(y))]),
            BinOp::Eq | BinOp::Ne | BinOp::SEq | BinOp::SNe => {
                let strict = matches!(op, BinOp::SEq | BinOp::SNe);
                let side = [(x, r), (y, l)].into_iter().find_map(|(v, e)| Some((v, self.literal(e)?)));
                let (yes, no) = match side {
                    Some((v, Const::Null | Const::Undef)) if !strict => (vec![(v, Rk::Is(ty::NULLISH), None)], vec![(v, Rk::Not(ty::NULLISH), None)]),
                    Some((v, c @ (Const::Null | Const::Undef))) => {
                        let m = if c == Const::Null { ty::NULL } else { ty::UNDEF };
                        (vec![(v, Rk::Is(m), None)], vec![(v, Rk::Not(m), None)])
                    }
                    Some((v, c)) if strict => (vec![(v, Rk::In([c].into()), None)], vec![(v, Rk::Out([c].into()), None)]),
                    None if strict => (pair(Rk::Same, Rk::Same), vec![]),
                    _ => (vec![], vec![]),
                };
                if matches!(op, BinOp::Eq | BinOp::SEq) { (yes, no) } else { (no, yes) }
            }
            _ => (vec![], vec![]),
        };
        (c, yes, no)
    }
    pub(crate) fn literal(&mut self, e: &Expression) -> Option<Const> {
        Some(match e.get_inner_expression() {
            Expression::StringLiteral(s) => Const::Str(self.p.atoms.add(s.value.as_bytes())),
            Expression::NumericLiteral(n) => Const::Num(F::new(n.value)),
            Expression::BooleanLiteral(b) => Const::Bool(b.value),
            Expression::NullLiteral(_) => Const::Null,
            Expression::Identifier(i) if i.name == "undefined" => Const::Undef,
            Expression::UnaryExpression(u) if u.operator == oxc_syntax::operator::UnaryOperator::UnaryNegation => match &u.argument {
                Expression::NumericLiteral(n) if n.value != 0.0 => Const::Num(F::new(-n.value)),
                _ => return None,
            },
            _ => return None,
        })
    }
}
