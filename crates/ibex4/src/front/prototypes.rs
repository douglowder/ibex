//! What built-in classes have for their instances, such as `Object.prototype.hasOwnProperty`. No program that compiles
//! changes any of it, so it's known. And `console`, which programs can change, and is an object only for those that do
//! more with it than calling its functions.

use super::{Front, GlobalInfo};
use crate::builtins::Bi;
use crate::ir::{Op, V};
use oxc_ast::ast::*;
use oxc_span::GetSpan;

/// In the order in which Node lists them.
const CONSOLE: &[&str] = &[
    "log", "info", "debug", "warn", "error", "dir", "time", "timeEnd", "timeLog", "trace", "assert", "clear", "count", "countReset", "group", "groupEnd", "table",
    "dirxml", "groupCollapsed", "Console", "profile", "profileEnd", "timeStamp", "context", "createTask",
];

impl<'a> Front<'a> {
    pub(super) fn is_console(&self, e: &Expression<'a>) -> bool {
        matches!(e.get_inner_expression(), Expression::Identifier(i) if i.name == "console" && self.symbol(i).is_none())
    }
    pub(super) fn need_console(&mut self) {
        if self.console.is_none() {
            self.p.globals.push(GlobalInfo { name: "console".into(), constant: true, declared: false, hoisted: false, scope: u32::MAX });
            self.console = Some(self.p.globals.len() as u32 - 1);
        }
    }
    /// The program starts with this.
    pub(super) fn make_console(&mut self) {
        let Some(g) = self.console else { return };
        let tag = *self.p.tag.get_or_insert_with(|| self.p.atoms.known("toStringTag").unwrap());
        let all: Vec<V> = CONSOLE.iter().map(|n| self.emit(Op::Builtin(Bi::find(&format!("console.{n}")).unwrap()), &[], 0)).collect();
        let names: Vec<_> = CONSOLE.iter().map(|n| self.p.atoms.str(n)).collect();
        let o = self.emit(Op::NewObj(names.into()), &all, 0);
        let x = self.p.atoms.str("console");
        let x = self.emit(Op::Str(x), &[], 0);
        self.emit(Op::DefProp(tag), &[o, x], 0);
        self.emit(Op::SetGlobal(g), &[o], 0);
    }
    /// The class, if this is the prototype of a built-in one.
    pub(super) fn is_prototype(&self, e: &'a Expression<'a>) -> Option<&'a str> {
        let Expression::StaticMemberExpression(p) = e.get_inner_expression() else { return None };
        let Expression::Identifier(i) = p.object.get_inner_expression() else { return None };
        (p.property.name == "prototype" && self.symbol(i).is_none() && Bi::find(&i.name).is_some()).then(|| i.name.as_str())
    }
    /// `X.prototype.name` of a built-in class, if that's a method.
    pub(super) fn of_prototype(&mut self, m: &'a MemberExpression<'a>) -> Option<V> {
        let of = self.is_prototype(m.object())?;
        let name = match m {
            MemberExpression::StaticMemberExpression(m) => self.p.atoms.str(&m.property.name),
            MemberExpression::ComputedMemberExpression(m) => self.literal_key(&m.expression)?.ok()?,
            MemberExpression::PrivateFieldExpression(_) => return None,
        };
        let found = match &*self.p.atoms.get(name) {
            _ if Some(name) == self.p.iterator => Bi::method(ibex4_abi::family(of), "\0iterator"),
            _ if self.p.atoms.symbol(name).is_some() => None,
            n => Bi::method(ibex4_abi::family(of), n),
        };
        found.map(|b| self.emit(Op::Builtin(b), &[], m.span().start))
    }
}
