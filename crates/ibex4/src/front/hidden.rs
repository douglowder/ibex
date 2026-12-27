//! Code of the program that runs without being called where it does: getters, conversions of objects, and iterators.
//! What was read from memory before may have changed after it.
//!
//! Most keys and operands are numbers, which run nothing. Finds the variables that never hold anything else.

use super::*;
use crate::ty;
use oxc_ast_visit::{Visit, walk};
use oxc_syntax::operator::{AssignmentOperator, BinaryOperator, UnaryOperator};

/// What is assigned to each variable, if all of that can be numbers: the other variables it depends on.
struct Writes<'s> {
    s: &'s Scoping,
    from: FxHashMap<SymbolId, Vec<SymbolId>>,
    /// How many assignments of each there are among those.
    count: FxHashMap<SymbolId, usize>,
    other: FxHashSet<SymbolId>,
}
/// The variables that hold nothing but numbers, or undefined before they get one.
pub(super) fn numbers(p: &oxc_ast::ast::Program, s: &Scoping) -> FxHashSet<SymbolId> {
    let mut w = Writes { s, from: Default::default(), count: Default::default(), other: Default::default() };
    w.visit_program(p);
    let written = |v: SymbolId| s.get_resolved_reference_ids(v).iter().filter(|&&r| s.get_reference(r).is_write()).count();
    let mut out: FxHashSet<SymbolId> = w.from.keys().copied().filter(|v| !w.other.contains(v) && w.count.get(v).copied().unwrap_or(0) == written(*v)).collect();
    loop {
        let gone: Vec<SymbolId> = out.iter().copied().filter(|v| !w.from[v].iter().all(|x| out.contains(x))).collect();
        if gone.is_empty() {
            return out;
        }
        out.retain(|v| !gone.contains(v));
    }
}
impl Writes<'_> {
    fn variable(&self, i: &IdentifierReference) -> Option<SymbolId> {
        self.s.get_reference(i.reference_id.get()?).symbol_id()
    }
    /// If this is a number whenever some variables hold numbers: which ones.
    fn number(&self, e: &Expression) -> Option<Vec<SymbolId>> {
        let both = |a: &Expression, b: &Expression| Some([self.number(a)?, self.number(b)?].concat());
        match e.get_inner_expression() {
            Expression::NumericLiteral(_) | Expression::UpdateExpression(_) => Some(vec![]),
            Expression::UnaryExpression(u) if matches!(u.operator, UnaryOperator::UnaryNegation | UnaryOperator::UnaryPlus | UnaryOperator::BitwiseNot) => Some(vec![]),
            Expression::BinaryExpression(b) if b.operator == BinaryOperator::Addition => both(&b.left, &b.right),
            Expression::BinaryExpression(b) if b.operator.is_arithmetic() || b.operator.is_bitwise() => Some(vec![]),
            Expression::ConditionalExpression(c) => both(&c.consequent, &c.alternate),
            Expression::LogicalExpression(l) => both(&l.left, &l.right),
            Expression::SequenceExpression(s) => self.number(s.expressions.last()?),
            Expression::AssignmentExpression(a) => self.assigned(a),
            Expression::Identifier(i) => match self.variable(i) {
                Some(v) => Some(vec![v]),
                None => matches!(&*i.name, "undefined" | "NaN" | "Infinity").then(Vec::new),
            },
            Expression::CallExpression(c) => {
                let Expression::StaticMemberExpression(m) = c.callee.get_inner_expression() else { return None };
                let math = matches!(m.object.get_inner_expression(), Expression::Identifier(i) if i.name == "Math" && self.variable(i).is_none());
                math.then(Vec::new)
            }
            _ => None,
        }
    }
    fn assigned(&self, a: &AssignmentExpression) -> Option<Vec<SymbolId>> {
        match a.operator {
            AssignmentOperator::Assign | AssignmentOperator::Addition | AssignmentOperator::LogicalAnd | AssignmentOperator::LogicalOr | AssignmentOperator::LogicalNullish => {
                let mut from = self.number(&a.right)?;
                if let (AssignmentTarget::AssignmentTargetIdentifier(i), true) = (&a.left, a.operator != AssignmentOperator::Assign) {
                    from.push(self.variable(i)?);
                }
                Some(from)
            }
            _ => Some(vec![]),
        }
    }
    fn write(&mut self, v: SymbolId, x: Option<Vec<SymbolId>>) {
        match x {
            Some(from) => self.from.entry(v).or_default().extend(from),
            None => drop(self.other.insert(v)),
        }
    }
}
impl<'a> Visit<'a> for Writes<'_> {
    fn visit_binding_identifier(&mut self, i: &BindingIdentifier<'a>) {
        self.other.insert(i.symbol_id());
    }
    fn visit_for_statement_left(&mut self, l: &ForStatementLeft<'a>) {
        match l {
            ForStatementLeft::VariableDeclaration(d) => d.declarations.iter().for_each(|d| self.visit_binding_pattern(&d.id)),
            _ => walk::walk_for_statement_left(self, l),
        }
    }
    fn visit_variable_declarator(&mut self, d: &VariableDeclarator<'a>) {
        match d.id.get_binding_identifier() {
            Some(i) => {
                let x = d.init.as_ref().map_or(Some(vec![]), |x| self.number(x));
                self.write(i.symbol_id(), x);
            }
            None => self.visit_binding_pattern(&d.id),
        }
        d.init.iter().for_each(|x| self.visit_expression(x));
    }
    fn visit_assignment_expression(&mut self, a: &AssignmentExpression<'a>) {
        if let AssignmentTarget::AssignmentTargetIdentifier(i) = &a.left {
            if let Some(v) = self.variable(i) {
                *self.count.entry(v).or_default() += 1;
                let x = self.assigned(a);
                self.write(v, x);
            }
        }
        walk::walk_assignment_expression(self, a);
    }
    fn visit_update_expression(&mut self, u: &UpdateExpression<'a>) {
        if let SimpleAssignmentTarget::AssignmentTargetIdentifier(i) = &u.argument {
            if let Some(v) = self.variable(i) {
                *self.count.entry(v).or_default() += 1;
                self.write(v, Some(vec![]));
            }
        }
        walk::walk_update_expression(self, u);
    }
}

impl Front<'_> {
    /// Is this surely a number, or undefined?
    fn is_number(&self, v: V) -> bool {
        let f = &self.cx.f;
        self.cx.numbers.contains(&v)
            || match f.op(v) {
                Op::Num(_) | Op::Undef => true,
                Op::Bin(BinOp::Add) => f.args(v).iter().all(|&x| self.is_number(x)),
                Op::Bin(b) => matches!(b, BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod | BinOp::Exp | BinOp::And | BinOp::Or | BinOp::Xor | BinOp::Shl | BinOp::Shr | BinOp::Ushr),
                Op::Un(u) => matches!(u, UnOp::Neg | UnOp::Plus | UnOp::BitNot | UnOp::Inc | UnOp::Dec | UnOp::ToNumeric),
                Op::Copy | Op::Refine(_) => self.is_number(f.args(v)[0]),
                _ => false,
            }
    }
    /// Is this surely not an object?
    fn is_simple(&self, v: V) -> bool {
        let f = &self.cx.f;
        match f.op(v) {
            _ if self.cx.symbols.contains_key(&v) => true,
            Op::Str(_) | Op::Sym(_) | Op::Null | Op::Bool(_) | Op::Bin(_) | Op::Un(_) => true,
            Op::Refine(Rk::Is(k)) if k & ty::OBJ == 0 => true,
            Op::Copy | Op::Refine(_) => self.is_simple(f.args(v)[0]),
            _ => self.is_number(v),
        }
    }
    /// Can this instruction run such code?
    pub(super) fn hides(&self, op: &Op, a: &[V]) -> bool {
        let converts = |v: V| self.p.coercions && !self.is_simple(v);
        let nothing = |v: V| matches!(self.cx.f.op(v), Op::Null | Op::Undef);
        match op {
            Op::GetElem => match self.cx.symbols.get(&a[1]) {
                Some(&n) => self.is_special(n),
                None => converts(a[1]) || self.getters && (self.number_getters || !self.is_number(a[1])),
            },
            Op::SuperGet(n) => self.is_special(*n),
            // The length of an array becomes a number.
            Op::SetProp(n) => self.p.atoms.bytes(*n) == b"length" && converts(a[1]),
            Op::ObjRest(_) => self.own_getters,
            Op::Un(u) => !matches!(u, UnOp::Not | UnOp::TypeOf) && converts(a[0]),
            Op::Bin(BinOp::SEq | BinOp::SNe | BinOp::InstanceOf) => false,
            Op::Bin(BinOp::Eq | BinOp::Ne) => !nothing(a[0]) && !nothing(a[1]) && (converts(a[0]) || converts(a[1])),
            Op::Bin(BinOp::In) => converts(a[0]) || self.p.proxies,
            Op::Bin(_) => converts(a[0]) || converts(a[1]),
            Op::IterTake | Op::IterRest | Op::IterClose => self.iterators,
            _ => false,
        }
    }
}
