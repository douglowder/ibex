//! `arguments`: an array with everything that a function was called with. A program is only given what is in it, never
//! the array, so nobody can tell that it isn't the special object that JavaScript makes.

use super::*;
use oxc_syntax::scope::ScopeId;

const AS_VALUE: &str = "`arguments` as a value";

impl<'a> Front<'a> {
    /// Arrow functions share those of the function around them. The program itself has none.
    pub(super) fn is_arguments(&self, e: &Expression) -> bool {
        matches!(e.get_inner_expression(), Expression::Identifier(i) if i.name == "arguments" && self.symbol(i).is_none())
            && self.inside.iter().any(|&s| !self.scoping.scope_flags(ScopeId::from_usize(s as usize)).is_arrow())
    }
    /// The value of an expression, where only the elements of what it gives are used.
    pub(super) fn items(&mut self, e: &'a Expression<'a>) -> V {
        if self.is_arguments(e) { self.read(Var::Args) } else { self.expr(e) }
    }
    pub(super) fn arguments_as_value(&mut self, span: Span) -> V {
        self.unsupported(span, AS_VALUE)
    }
    /// `arguments.length` and `arguments[k]`.
    pub(super) fn of_arguments(&mut self, m: &'a MemberExpression<'a>) -> Option<V> {
        if !self.is_arguments(m.object()) {
            return None;
        }
        let (list, pos) = (self.read(Var::Args), m.span().start);
        Some(match m {
            MemberExpression::StaticMemberExpression(m) if m.property.name == "length" => {
                let a = self.p.atoms.str("length");
                self.get(list, a, pos)
            }
            MemberExpression::ComputedMemberExpression(m) => {
                let saved = std::mem::take(&mut self.cx.chain);
                let k = self.expr(&m.expression);
                self.cx.chain = saved;
                let (out, yes, no, end) = (self.temp(), self.block(), self.block(), self.block());
                let (kind, name) = (self.emit(Op::Un(UnOp::TypeOf), &[k], pos), self.p.atoms.str("number"));
                let name = self.emit(Op::Str(name), &[], pos);
                let is = self.emit(Op::Bin(BinOp::SEq), &[kind, name], pos);
                self.branch(is, yes, no, vec![(k, Rk::Is(crate::ty::NUM), None)], vec![], pos);
                self.start(yes);
                let k = self.cx.came_by.get(&k).copied().and_then(|p| self.current(p)).unwrap_or(k);
                let v = self.emit(Op::GetElem, &[list, k], pos);
                self.write(out, v);
                self.jump(end);
                self.start(no);
                let v = self.unsupported(m.span, "a key of `arguments` that isn't a number");
                self.write(out, v);
                self.jump(end);
                self.start(end);
                self.read(out)
            }
            m => self.unsupported(m.span(), AS_VALUE),
        })
    }
    /// `f.apply(x, arguments)`, if that's the `apply` that every function has.
    pub(super) fn apply_arguments(&mut self, c: &'a CallExpression<'a>) -> Option<V> {
        let [this, list] = &c.arguments[..] else { return None };
        let Expression::StaticMemberExpression(m) = c.callee.get_inner_expression() else { return None };
        if m.property.name != "apply" || c.optional || !self.is_arguments(list.as_expression()?) {
            return None;
        }
        let (this, pos) = (this.as_expression()?, c.span.start);
        let (apply, f) = self.member_expr(c.callee.get_inner_expression().to_member_expression());
        let saved = std::mem::take(&mut self.cx.chain);
        let (this, list) = (self.expr(this), self.read(Var::Args));
        self.cx.chain = saved;
        let (out, yes, no, end) = (self.temp(), self.block(), self.block(), self.block());
        let usual = self.emit(Op::Builtin(Bi::find("Function#apply").unwrap()), &[], pos);
        let is = self.emit(Op::Bin(BinOp::SEq), &[apply, usual], pos);
        self.branch(is, yes, no, vec![], vec![], pos);
        self.start(yes);
        let v = self.emit(Op::CallSpread, &[f, this, list], pos);
        self.forget(None);
        let v = self.tell(v, said::said(&m.object));
        self.write(out, v);
        self.jump(end);
        self.start(no);
        let v = self.arguments_as_value(c.span);
        self.write(out, v);
        self.jump(end);
        self.start(end);
        Some(self.read(out))
    }
    /// `Array.prototype.slice.call(arguments, 1)` and the like, which do the same with the array that stands for them. If
    /// it's a variable that says which method, it has to be `slice`.
    pub(super) fn method_of_arguments(&mut self, c: &'a CallExpression<'a>) -> Option<V> {
        let (first, more) = c.arguments.split_first()?;
        let Expression::StaticMemberExpression(m) = c.callee.get_inner_expression() else { return None };
        if m.property.name != "call" || c.optional || !self.is_arguments(first.as_expression()?) {
            return None;
        }
        let pos = c.span.start;
        if let Some(name) = self.method_of_array(&m.object) {
            if !self.keeps_quiet(name, more) {
                return None;
            }
            let f = self.emit(Op::Builtin(Bi::method("Array", name)?), &[], pos);
            return Some(self.on_arguments(f, c, more));
        }
        let (_, f) = self.member_expr(c.callee.get_inner_expression().to_member_expression());
        let (out, yes, no, end) = (self.temp(), self.block(), self.block(), self.block());
        let slice = self.emit(Op::Builtin(Bi::find("Array#slice").unwrap()), &[], pos);
        let is = self.emit(Op::Bin(BinOp::SEq), &[f, slice], pos);
        self.branch(is, yes, no, vec![], vec![], pos);
        self.start(yes);
        let v = self.on_arguments(slice, c, more);
        self.write(out, v);
        self.jump(end);
        self.start(no);
        let v = self.arguments_as_value(c.span);
        self.write(out, v);
        self.jump(end);
        self.start(end);
        Some(self.read(out))
    }
    fn on_arguments(&mut self, f: V, c: &'a CallExpression<'a>, more: &'a [Argument<'a>]) -> V {
        let pos = c.span.start;
        let saved = std::mem::take(&mut self.cx.chain);
        let mut a = vec![f, self.read(Var::Args)];
        let op = if self.arguments(more, &mut a, pos) { Op::CallSpread } else { Op::Call };
        self.cx.chain = saved;
        let v = self.emit(op, &a, pos);
        self.forget(None);
        self.tell(v, said::said(&c.callee))
    }
    /// The name in `Array.prototype.name` or `[].name`.
    fn method_of_array(&self, e: &'a Expression<'a>) -> Option<&'a str> {
        let Expression::StaticMemberExpression(m) = e.get_inner_expression() else { return None };
        let empty = matches!(m.object.get_inner_expression(), Expression::ArrayExpression(a) if a.elements.is_empty());
        (empty || self.is_prototype(&m.object) == Some("Array")).then_some(m.property.name.as_str())
    }
    /// Does this method of an array neither give the array itself nor show it to a function?
    fn keeps_quiet(&self, name: &str, more: &'a [Argument<'a>]) -> bool {
        let sees = match name {
            "at" | "includes" | "indexOf" | "join" | "lastIndexOf" | "pop" | "push" | "shift" | "slice" | "splice" | "unshift" => return true,
            "every" | "filter" | "find" | "findIndex" | "findLast" | "findLastIndex" | "flatMap" | "forEach" | "map" | "some" => 2,
            "reduce" | "reduceRight" => 3,
            _ => return false,
        };
        let params = match more.first().and_then(|a| a.as_expression()).map(|e| e.get_inner_expression()) {
            Some(Expression::ArrowFunctionExpression(f)) => &f.params,
            Some(Expression::FunctionExpression(f)) if !self.p.source[f.span.start as usize..f.span.end as usize].contains("arguments") => &f.params,
            _ => return false,
        };
        params.rest.is_none() && params.items.len() <= sees
    }
}
