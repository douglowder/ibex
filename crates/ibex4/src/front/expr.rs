//! Expressions.

use super::said::said;
use super::*;
use crate::builtins::constant_of;
use crate::ty;
use oxc_ast_visit::{Visit, walk};
use oxc_syntax::operator::*;

/// Finds what makes ordinary reads special: accessors, coercion methods, and properties of `globalThis`.
pub(crate) struct Special<'l, 'a> {
    pub l: &'l mut Front<'a>,
}
impl<'a> Special<'_, 'a> {
    pub fn scan(&mut self, p: &'a oxc_ast::ast::Program<'a>) {
        self.visit_program(p);
        let any = self.l.any_accessor || self.l.p.proxies;
        self.l.getters = any || !self.l.accessors.is_empty();
        self.l.number_getters = any || self.l.accessors.iter().any(|&a| self.l.p.atoms.is_numeric(a));
        self.l.iterators |= self.l.p.iterator.is_some();
    }
    /// An accessor under a symbol.
    fn symbolic(&mut self, a: Atom) {
        self.l.accessors.insert(a);
        self.l.p.coercions |= self.l.p.tag == Some(a);
    }
    fn key(&mut self, k: &PropertyKey, accessor: bool) {
        let Some(name) = k.static_name() else {
            match k.as_expression().and_then(|e| self.l.symbol_named(e)) {
                _ if !accessor || matches!(k, PropertyKey::PrivateIdentifier(_)) => {}
                Some(a) => self.symbolic(a),
                None => {
                    self.l.any_accessor = true;
                    self.l.p.coercions |= self.l.p.tag.is_some();
                }
            }
            return;
        };
        if accessor {
            self.special(&name.display().to_string());
        }
        self.converts(&name.display().to_string(), k.span().start);
    }
    fn special(&mut self, name: &str) {
        let a = self.l.p.atoms.str(name);
        self.l.accessors.insert(a);
    }
    /// The program does something with `Object.defineProperty` other than calling it on the spot.
    fn defines(&mut self, name: &str) {
        let any = matches!(name, "defineProperty" | "defineProperties");
        self.l.any_accessor |= any;
        self.l.own_getters |= any;
    }
    /// An object may get a method of this name, which conversions then call. Those of the language's own classes do nothing
    /// that anyone else notices.
    fn converts(&mut self, name: &str, pos: u32) {
        let does = matches!(name, "valueOf" | "toString");
        self.l.p.coercions |= does && !self.l.is_given(pos);
        self.l.p.conversions |= does;
        self.l.p.thens |= name == "then";
    }
}
/// Can a descriptor have a getter or a setter? What isn't written out here may.
fn gives_getter(how: Option<&Expression>) -> bool {
    let value = |p: &ObjectPropertyKind| matches!(p, ObjectPropertyKind::ObjectProperty(p) if p.key.static_name().is_some_and(|n| n != "get" && n != "set"));
    !matches!(how.map(|e| e.get_inner_expression()), Some(Expression::ObjectExpression(o)) if o.properties.iter().all(value))
}
impl<'a> Visit<'a> for Special<'_, 'a> {
    fn visit_function(&mut self, f: &Function<'a>, flags: oxc_syntax::scope::ScopeFlags) {
        self.l.iterators |= f.generator;
        walk::walk_function(self, f, flags);
    }
    fn visit_object_property(&mut self, p: &ObjectProperty<'a>) {
        self.key(&p.key, p.kind != PropertyKind::Init);
        // Such a method can be called anything.
        self.l.p.coercions |= p.computed && is_function(&p.value) && p.key.static_name().is_none() && self.l.symbol_named(p.key.to_expression()).is_none();
        self.l.own_getters |= p.kind != PropertyKind::Init;
        walk::walk_object_property(self, p);
    }
    fn visit_identifier_name(&mut self, i: &IdentifierName<'a>) {
        self.defines(&i.name);
    }
    fn visit_call_expression(&mut self, c: &CallExpression<'a>) {
        let Expression::StaticMemberExpression(m) = &c.callee else { return walk::walk_call_expression(self, c) };
        match (m.property.name.as_str(), &c.arguments[..]) {
            ("defineProperty", [_, name, how, ..]) => {
                if gives_getter(how.as_expression()) {
                    self.l.own_getters = true;
                    match name {
                        Argument::StringLiteral(s) => self.special(&s.value.display().to_string()),
                        _ => match name.as_expression().and_then(|e| self.l.symbol_named(e)) {
                            Some(a) => self.symbolic(a),
                            None => self.l.any_accessor = true,
                        },
                    }
                }
            }
            ("defineProperties", [_, Argument::ObjectExpression(all), ..]) => {
                for p in &all.properties {
                    match p {
                        ObjectPropertyKind::ObjectProperty(p) if p.kind == PropertyKind::Init => {
                            if gives_getter(Some(&p.value)) {
                                self.l.own_getters = true;
                                self.key(&p.key, true);
                            }
                        }
                        _ => {
                            self.l.own_getters = true;
                            self.l.any_accessor = true;
                        }
                    }
                }
            }
            _ => return walk::walk_call_expression(self, c),
        }
        self.visit_expression(&m.object);
        self.visit_arguments(&c.arguments);
    }
    fn visit_property_definition(&mut self, p: &PropertyDefinition<'a>) {
        self.key(&p.key, false);
        walk::walk_property_definition(self, p);
    }
    fn visit_static_member_expression(&mut self, m: &StaticMemberExpression<'a>) {
        if self.l.is_console(&m.object) {
            return self.visit_identifier_name(&m.property);
        }
        walk::walk_static_member_expression(self, m);
    }
    fn visit_identifier_reference(&mut self, i: &IdentifierReference<'a>) {
        if i.name == "console" && self.l.symbol(i).is_none() {
            self.l.need_console();
        }
    }
    fn visit_simple_assignment_target(&mut self, t: &SimpleAssignmentTarget<'a>) {
        if let SimpleAssignmentTarget::StaticMemberExpression(m) = t {
            if self.l.is_console(&m.object) {
                self.l.need_console();
            }
            self.converts(&m.property.name, m.span.start);
        }
        walk::walk_simple_assignment_target(self, t);
    }
    fn visit_string_literal(&mut self, s: &StringLiteral<'a>) {
        self.defines(&s.value.display().to_string());
        self.converts(&s.value.display().to_string(), s.span.start);
    }
    fn visit_method_definition(&mut self, m: &MethodDefinition<'a>) {
        self.key(&m.key, m.kind.is_accessor());
        walk::walk_method_definition(self, m);
    }
    fn visit_assignment_expression(&mut self, a: &AssignmentExpression<'a>) {
        if let AssignmentTarget::ComputedMemberExpression(m) = &a.left {
            self.l.p.thens |= matches!(&m.expression, Expression::StringLiteral(s) if s.value == "then");
            self.l.p.coercions |= is_function(&a.right) && self.l.symbol_named(&m.expression).is_none();
        }
        if let AssignmentTarget::StaticMemberExpression(m) = &a.left {
            self.l.p.thens |= m.property.name == "then";
            if matches!(&m.object, Expression::Identifier(i) if i.name == "globalThis") {
                let name = self.l.p.atoms.str(&m.property.name);
                if !self.l.global_props.contains_key(&name) {
                    self.l.p.globals.push(GlobalInfo { name: m.property.name.to_string(), constant: false, declared: false, hoisted: false, scope: u32::MAX });
                    self.l.global_props.insert(name, self.l.p.globals.len() as u32 - 1);
                }
            }
        }
        walk::walk_assignment_expression(self, a);
    }
}

fn is_function(e: &Expression) -> bool {
    matches!(e.get_inner_expression(), Expression::FunctionExpression(_) | Expression::ArrowFunctionExpression(_))
}

/// Globals of the language itself, which this compiler doesn't have, or only as part of another name.
const LANGUAGE: &[&str] = &[
    "AggregateError", "AsyncDisposableStack", "Atomics", "BigInt", "BigInt64Array", "BigUint64Array", "DataView", "Date", "DisposableStack",
    "FinalizationRegistry", "Float16Array", "Function", "Intl", "Iterator", "JSON", "Math", "Object", "Promise", "Reflect", "SharedArrayBuffer",
    "SuppressedError", "WeakMap", "WeakRef", "WeakSet", "escape", "eval", "globalThis", "unescape",
];
/// Those that other hosts have. A program can ask whether they are there.
const HOST: &[&str] = &[
    "AbortController", "AbortSignal", "Blob", "BroadcastChannel", "Buffer", "Bun", "CompressionStream", "CryptoKey", "CustomEvent", "DOMException",
    "DecompressionStream", "Deno", "Event", "EventTarget", "File", "FormData", "HTMLRewriter", "Headers", "MessageChannel", "MessageEvent", "MessagePort",
    "ReadableStream", "Request", "Response", "TextDecoder", "TextEncoder", "TransformStream", "URL", "URLPattern", "URLSearchParams", "WebAssembly", "WebSocket",
    "Worker", "WritableStream", "__dirname", "__filename", "alert", "atob", "btoa", "clearImmediate", "clearInterval", "clearTimeout", "confirm", "console",
    "crypto", "exports", "fetch", "gc", "global", "module", "navigator", "performance", "process", "prompt", "queueMicrotask", "reportError", "require", "self",
    "setImmediate", "setInterval", "setTimeout",
];
/// Any other undeclared name is an error the program itself would raise.
pub(super) fn is_standard(name: &str) -> bool {
    LANGUAGE.contains(&name) || HOST.contains(&name)
}
/// Objects that hold functions which programs can call, though they can't have the object itself.
const HOLDERS: &[&str] = &["JSON", "Math", "console", "globalThis", "performance"];

/// The variable that is assigned to, if it's one.
pub(crate) fn plain<'b>(t: &'b AssignmentTarget) -> Option<&'b str> {
    if let AssignmentTarget::AssignmentTargetIdentifier(i) = t { Some(&i.name) } else { None }
}

impl<'a> Front<'a> {
    /// The full name of a built-in, when the expression names one: `Math.floor`, `parseInt`.
    pub(crate) fn builtin_callee(&self, e: &Expression) -> Option<&'static str> {
        let free = |e: &Expression| match e.get_inner_expression() {
            Expression::Identifier(i) if self.symbol(i).is_none() => Some(i.name.to_string()),
            _ => None,
        };
        let name = match e.get_inner_expression() {
            Expression::StaticMemberExpression(m) => format!("{}.{}", free(&m.object)?, m.property.name),
            e => free(e)?,
        };
        Some(Bi::find(name.strip_prefix("globalThis.").unwrap_or(&name))?.name())
    }
    pub(crate) fn symbol(&self, i: &IdentifierReference) -> Option<SymbolId> {
        self.scoping.get_reference(i.reference_id.get()?).symbol_id()
    }
    /// An expression evaluated for its kind only: a global that isn't there is `undefined` rather than an error.
    pub(crate) fn operand(&mut self, e: &'a Expression<'a>) -> V {
        match e.get_inner_expression() {
            _ if self.is_arguments(e) => self.read(Var::Args),
            Expression::Identifier(i) if self.symbol(i).is_none() => self.global(&i.name, i.span),
            Expression::StaticMemberExpression(m) if self.is_global_this(&m.object) => self.global(&m.property.name, m.span),
            _ => self.expr(e),
        }
    }
    /// A global for its kind only.
    fn global(&mut self, name: &str, span: Span) -> V {
        match self.free(name, span) {
            Some(v) => v,
            // This is of the same kind.
            None if HOLDERS.contains(&name) => self.emit(Op::Null, &[], span.start),
            None if LANGUAGE.contains(&name) => self.unsupported(span, &format!("the global `{name}`")),
            None => self.undef(),
        }
    }
    pub(super) fn is_global_this(&self, e: &Expression<'a>) -> bool {
        matches!(e.get_inner_expression(), Expression::Identifier(i) if i.name == "globalThis" && self.symbol(i).is_none())
    }
    /// A name that isn't declared in the program.
    fn free(&mut self, name: &str, span: Span) -> Option<V> {
        let pos = span.start;
        Some(match name {
            "undefined" => self.undef(),
            "NaN" => self.number(f64::NAN),
            "Infinity" => self.number(f64::INFINITY),
            "console" if self.console.is_some() => self.emit(Op::GetGlobal(self.console.unwrap()), &[], pos),
            _ => {
                let hidden = self.hidden(name, span);
                if hidden == Some("leaving") {
                    return Some(self.cx.leaving.unwrap_or_else(|| self.undef()));
                }
                if let Some(b) = hidden.and_then(|n| Bi::find(&format!("%{n}"))).or_else(|| Bi::find(hidden.unwrap_or(name))) {
                    return Some(self.emit(Op::Builtin(b), &[], pos));
                }
                if let Some(s) = self.given(name) {
                    return Some(self.load_sym(s, span));
                }
                let a = self.p.atoms.find(name)?;
                let g = *self.global_props.get(&a)?;
                self.emit(Op::GetGlobal(g), &[], pos)
            }
        })
    }
    pub(crate) fn named(&mut self, e: &'a Expression<'a>, name: Option<&str>) -> V {
        match e.get_inner_expression() {
            Expression::ArrowFunctionExpression(f) => self.arrow(f, name),
            Expression::FunctionExpression(f) => self.function_expr(f, name),
            Expression::ClassExpression(c) => self.class(c, name),
            _ => self.expr(e),
        }
    }
    pub(crate) fn function_expr(&mut self, f: &'a Function<'a>, name: Option<&str>) -> V {
        self.function_kind(f, name, FnKind::Plain, None)
    }
    pub(crate) fn function_kind(&mut self, f: &'a Function<'a>, name: Option<&str>, kind: FnKind, class: Option<(u32, bool)>) -> V {
        let own = f.id.as_ref().filter(|_| !f.is_declaration());
        let label = f.id.as_ref().map(|i| i.name.as_str()).or(name).unwrap_or("").to_string();
        let steps = Steps::of(f.generator, f.r#async);
        let scope = f.scope_id.get().unwrap().index() as u32;
        let body = Body::Block(&f.body.as_ref().unwrap().statements);
        let own = own.map(|i| i.symbol_id());
        let (id, caps) = self.function(label, kind, steps, scope, Some(&f.params), body, own, class, &[], f.span);
        if kind == FnKind::Plain && steps == Steps::One && self.p.fns[id as usize].insts.iter().any(|i| i.op == Op::This) {
            self.maker(id, f);
        }
        self.emit(Op::Closure(id), &caps, f.span.start)
    }
    fn arrow(&mut self, f: &'a ArrowFunctionExpression<'a>, name: Option<&str>) -> V {
        let body = match &f.body {
            ArrowFunctionBody::FunctionBody(b) => Body::Block(&b.statements),
            e => Body::Expr(e.to_expression()),
        };
        let scope = f.scope_id.get().unwrap().index() as u32;
        let class = self.cx.class;
        let (id, caps) = self.function(name.unwrap_or("").into(), FnKind::Arrow, Steps::of(false, f.r#async), scope, Some(&f.params), body, None, class, &[], f.span);
        self.emit(Op::Closure(id), &caps, f.span.start)
    }

    // ----- properties -----
    /// May reading this property twice give two things?
    pub(super) fn is_special(&self, name: Atom) -> bool {
        self.p.proxies || self.has_accessor(name)
    }
    /// May something have a getter or a setter of this name?
    pub(super) fn has_accessor(&self, name: Atom) -> bool {
        self.any_accessor || self.accessors.contains(&name)
    }
    /// Was this object made right here, so that it's no proxy?
    fn is_own(&self, o: V) -> bool {
        let f = &self.cx.f;
        match f.op(o) {
            Op::NewObj(_) | Op::Made | Op::ObjRest(_) => true,
            Op::This => matches!(f.kind, FnKind::Ctor | FnKind::DerivedCtor),
            Op::Refine(_) | Op::Copy => self.is_own(f.args(o)[0]),
            _ => false,
        }
    }
    pub(crate) fn get(&mut self, o: V, name: Atom, pos: u32) -> V {
        if self.p.atoms.is_index(name) {
            let n = self.p.atoms.get(name).parse().unwrap();
            let k = self.emit(Op::Num(F::new(n)), &[], pos);
            return self.elem(o, k, pos);
        }
        let key = Mem::Prop(o, name);
        if let Some(&v) = self.cx.now.get(&key) {
            return v;
        }
        let v = self.emit(Op::GetProp(name), &[o], pos);
        if self.is_special(name) && (self.has_accessor(name) || !self.is_own(o)) {
            self.forget(None);
        } else {
            self.cx.now.insert(key, v);
            self.cx.came_by.insert(v, Path::Mem(key));
        }
        self.cx.read_from.insert(v, (o, name));
        v
    }
    pub(crate) fn set(&mut self, o: V, name: Atom, v: V, pos: u32) {
        self.emit(Op::SetProp(name), &[o, v], pos);
        if self.is_special(name) && (self.has_accessor(name) || !self.is_own(o)) {
            self.forget(None);
        } else {
            self.forget(Some(name));
            if self.p.atoms.bytes(name) != b"length" {
                self.cx.now.insert(Mem::Prop(o, name), v);
            }
        }
    }
    fn elem(&mut self, o: V, k: V, pos: u32) -> V {
        self.emit(Op::GetElem, &[o, k], pos)
    }

    // ----- expressions -----
    pub(crate) fn expr(&mut self, e: &'a Expression<'a>) -> V {
        let pos = e.span().start;
        match e {
            Expression::NumericLiteral(n) => self.emit(Op::Num(F::new(n.value)), &[], pos),
            Expression::StringLiteral(s) => {
                let a = self.p.atoms.add(s.value.as_bytes());
                self.emit(Op::Str(a), &[], pos)
            }
            Expression::BooleanLiteral(b) => self.emit(Op::Bool(b.value), &[], pos),
            Expression::NullLiteral(_) => self.emit(Op::Null, &[], pos),
            Expression::Identifier(i) => match self.symbol(i) {
                Some(s) => self.load_sym(s, i.span),
                None => match self.free(&i.name, i.span) {
                    Some(v) => v,
                    None if self.is_arguments(e) => self.arguments_as_value(i.span),
                    None if is_standard(&i.name) => self.unsupported(i.span, &format!("the global `{}`", i.name)),
                    None => {
                        let a = self.p.atoms.str(&i.name);
                        self.emit(Op::NoName(a), &[], pos)
                    }
                },
            },
            Expression::NewTarget(n) => match self.cx.f.kind {
                FnKind::Arrow => self.unsupported(n.span, "`new.target` in an arrow function"),
                FnKind::Ctor | FnKind::DerivedCtor if !self.cx.in_field => {
                    let this = self.read(Var::This);
                    self.ask("%class", &[this], pos)
                }
                // It isn't if the function is ever called with `new`, which is refused then.
                _ => {
                    self.cx.f.target = true;
                    self.undef()
                }
            },
            Expression::ThisExpression(_) => {
                let v = self.read(Var::This);
                self.cx.came_by.insert(v, Path::Var(Var::This));
                v
            }
            Expression::ParenthesizedExpression(p) => self.expr(&p.expression),
            Expression::TSAsExpression(_) | Expression::TSNonNullExpression(_) | Expression::TSSatisfiesExpression(_) | Expression::TSTypeAssertion(_) => {
                self.expr(e.get_inner_expression())
            }
            Expression::SequenceExpression(s) => {
                let mut v = 0;
                for x in &s.expressions {
                    v = self.expr(x);
                }
                v
            }
            Expression::ArrowFunctionExpression(f) => self.arrow(f, None),
            Expression::FunctionExpression(f) => self.function_expr(f, None),
            Expression::ClassExpression(c) => self.class(c, None),
            Expression::TemplateLiteral(t) => {
                let mut acc: Option<V> = None;
                for (i, q) in t.quasis.iter().enumerate() {
                    let text = q.value.cooked.map(|c| c.as_bytes().to_vec()).unwrap_or_default();
                    if !text.is_empty() || (acc.is_none() && t.expressions.is_empty()) {
                        let a = self.p.atoms.add(&text);
                        let s = self.emit(Op::Str(a), &[], q.span.start);
                        acc = Some(acc.map_or(s, |a| self.emit(Op::Bin(BinOp::Add), &[a, s], q.span.start)));
                    }
                    if let Some(e) = t.expressions.get(i) {
                        let v = self.expr(e);
                        let s = self.emit(Op::Un(UnOp::ToStr), &[v], e.span().start);
                        acc = Some(acc.map_or(s, |a| self.emit(Op::Bin(BinOp::Add), &[a, s], e.span().start)));
                    }
                }
                acc.unwrap()
            }
            Expression::RegExpLiteral(r) => {
                let (p, f) = (self.p.atoms.str(&r.regex.pattern.text), self.p.atoms.str(&r.regex.flags.to_string()));
                match self.p.pattern(p, f) {
                    Err(ibex4_regex::Problem::Missing(what)) => return self.unsupported(r.span, what),
                    Err(ibex4_regex::Problem::Wrong(why)) => self.errors.push((pos, why)),
                    Ok(_) => {}
                }
                self.emit(Op::Regex(p, f), &[], pos)
            }
            Expression::ArrayExpression(a) => self.array(a),
            Expression::ObjectExpression(o) => self.object(o, &[]),
            Expression::UnaryExpression(u) => self.unary(u),
            Expression::BinaryExpression(b) => {
                let (c, yes, no) = self.compare(b);
                self.proves(c, &yes, &no);
                c
            }
            Expression::LogicalExpression(l) => {
                let (out, end, other) = (self.temp(), self.block(), self.block());
                let v = self.expr(&l.left);
                let keep = self.block();
                match l.operator {
                    // The left side can teach the right side.
                    LogicalOperator::And | LogicalOperator::Or => {
                        let p = self.proof(v);
                        let (yes, no) = if l.operator == LogicalOperator::And { (other, keep) } else { (keep, other) };
                        self.branch(v, yes, no, p.yes, p.no, pos);
                    }
                    LogicalOperator::Coalesce => self.nullish(v, other, keep, pos),
                }
                self.start(keep);
                let kept = match (self.cx.came_by.get(&v).copied().and_then(|p| self.current(p)), l.operator) {
                    (Some(v), _) => v,
                    (None, LogicalOperator::And) => self.emit(Op::Refine(Rk::Falsy), &[v], pos),
                    (None, LogicalOperator::Or) => self.emit(Op::Refine(Rk::Truthy), &[v], pos),
                    _ => v,
                };
                self.write(out, kept);
                self.jump(end);
                self.start(other);
                let r = self.expr(&l.right);
                self.write(out, r);
                self.jump(end);
                self.start(end);
                self.read(out)
            }
            Expression::ConditionalExpression(c) => {
                let (t, f, end, out) = (self.block(), self.block(), self.block(), self.temp());
                self.cond(&c.test, t, f);
                for (b, e) in [(t, &c.consequent), (f, &c.alternate)] {
                    self.start(b);
                    let v = self.expr(e);
                    self.write(out, v);
                    self.jump(end);
                }
                self.start(end);
                self.read(out)
            }
            Expression::StaticMemberExpression(_) | Expression::ComputedMemberExpression(_) | Expression::PrivateFieldExpression(_) => self.member(e).0,
            Expression::PrivateInExpression(p) => {
                let a = self.private(&p.left);
                let k = self.emit(Op::Str(a), &[], p.span.start);
                let o = self.expr(&p.right);
                self.emit(Op::Bin(BinOp::In), &[k, o], p.span.start)
            }
            Expression::ChainExpression(c) => {
                let (end, out) = (self.block(), self.temp());
                self.cx.chain.push((end, out));
                let v = match &c.expression {
                    ChainElement::CallExpression(c) => self.call(c),
                    ChainElement::TSNonNullExpression(t) => self.expr(&t.expression),
                    m => self.member_expr(m.to_member_expression()).0,
                };
                self.cx.chain.pop();
                self.write(out, v);
                self.jump(end);
                self.start(end);
                self.read(out)
            }
            Expression::CallExpression(c) => self.call(c),
            Expression::NewExpression(n) => {
                let f = match self.class_of_texts(&n.callee) {
                    Some(f) => f,
                    None => self.expr(&n.callee),
                };
                let mut a = vec![f];
                let spread = self.arguments(&n.arguments, &mut a, pos);
                if !spread {
                    self.over_first(f, &mut a[1..], pos);
                }
                let v = self.emit(if spread { Op::NewSpread } else { Op::New }, &a, pos);
                self.forget(None);
                self.tell(v, said::said(&n.callee))
            }
            Expression::AssignmentExpression(a) => self.assignment(a),
            Expression::UpdateExpression(u) => {
                let place = self.place(&u.argument);
                let old = self.load_place(&place, u.span);
                let old = self.emit(Op::Un(UnOp::ToNumeric), &[old], pos);
                let op = if u.operator == UpdateOperator::Increment { UnOp::Inc } else { UnOp::Dec };
                let new = self.emit(Op::Un(op), &[old], pos);
                self.store_place(&place, new, u.span);
                if u.prefix { new } else { old }
            }
            Expression::AwaitExpression(a) => {
                let v = self.expr(&a.argument);
                self.wait_for(v, pos)
            }
            Expression::TaggedTemplateExpression(t) => self.tagged(t),
            Expression::YieldExpression(y) => {
                let v = match &y.argument {
                    Some(e) => self.expr(e),
                    None => self.undef(),
                };
                if y.delegate { self.yield_all(v, pos) } else { self.yield_one(v, pos) }
            }
            _ => {
                let what = match e {
                    Expression::BigIntLiteral(_) => "a BigInt",
                    Expression::ImportExpression(_) => "`import()`",
                    Expression::ImportMeta(_) => "`import.meta`",
                    _ => "this expression",
                };
                self.unsupported(e.span(), what)
            }
        }
    }
    /// Branches on whether a value is null or undefined.
    pub(crate) fn nullish(&mut self, v: V, yes: B, no: B, pos: u32) {
        let n = self.emit(Op::Null, &[], pos);
        let c = self.emit(Op::Bin(BinOp::Eq), &[v, n], pos);
        self.branch(c, yes, no, vec![(v, Rk::Is(crate::ty::NULLISH), None)], vec![(v, Rk::Not(crate::ty::NULLISH), None)], pos);
    }
    fn unary(&mut self, u: &'a UnaryExpression<'a>) -> V {
        let pos = u.span.start;
        let op = match u.operator {
            UnaryOperator::Typeof => {
                let v = self.operand(&u.argument);
                return self.emit(Op::Un(UnOp::TypeOf), &[v], pos);
            }
            UnaryOperator::Void => {
                self.expr(&u.argument);
                return self.undef();
            }
            UnaryOperator::Delete => {
                let v = match u.argument.get_inner_expression() {
                    Expression::StaticMemberExpression(m) => {
                        let o = self.expr(&m.object);
                        let a = self.p.atoms.str(&m.property.name);
                        self.emit(Op::DelProp(a), &[o], pos)
                    }
                    Expression::ComputedMemberExpression(m) => {
                        let o = self.expr(&m.object);
                        if let Some(a) = self.symbol_key(&m.expression) {
                            self.emit(Op::DelProp(a), &[o], pos)
                        } else {
                            let k = self.expr(&m.expression);
                            self.emit(Op::DelElem, &[o, k], pos)
                        }
                    }
                    _ => return self.unsupported(u.span, "deleting this"),
                };
                self.forget(None);
                return v;
            }
            UnaryOperator::UnaryNegation => UnOp::Neg,
            UnaryOperator::UnaryPlus => UnOp::Plus,
            UnaryOperator::LogicalNot => UnOp::Not,
            UnaryOperator::BitwiseNot => UnOp::BitNot,
        };
        let v = self.expr(&u.argument);
        self.emit(Op::Un(op), &[v], pos)
    }
    fn array(&mut self, a: &'a ArrayExpression<'a>) -> V {
        let pos = a.span.start;
        let split = a.elements.iter().position(|e| matches!(e, ArrayExpressionElement::SpreadElement(_))).unwrap_or(a.elements.len());
        let mut first = vec![];
        for e in &a.elements[..split] {
            first.push(match e {
                ArrayExpressionElement::Elision(_) => self.emit(Op::Empty, &[], pos),
                e => self.expr(e.to_expression()),
            });
        }
        let arr = self.emit(Op::NewArr, &first, pos);
        for e in &a.elements[split..] {
            match e {
                ArrayExpressionElement::SpreadElement(s) => {
                    let v = self.items(&s.argument);
                    let v = self.over(v, s.span.start);
                    let v = self.emit(Op::ArrSpread, &[arr, v], s.span.start);
                    self.tell(v, said::iterated(&s.argument));
                    self.forget(None);
                }
                ArrayExpressionElement::Elision(_) => {
                    self.unsupported(a.span, "a hole after a spread");
                }
                e => {
                    let v = self.expr(e.to_expression());
                    self.emit(Op::ArrPush, &[arr, v], pos);
                }
            }
        }
        arr
    }
    fn key(&mut self, k: &'a PropertyKey<'a>, computed: bool) -> Result<Atom, V> {
        match k {
            PropertyKey::StaticIdentifier(i) if !computed => Ok(self.p.atoms.str(&i.name)),
            PropertyKey::StringLiteral(s) => Ok(self.p.atoms.add(s.value.as_bytes())),
            PropertyKey::NumericLiteral(n) => Ok(self.p.atoms.str(&crate::number_name(n.value))),
            PropertyKey::PrivateIdentifier(i) => Ok(self.private(i)),
            _ if let Some(a) = k.as_expression().and_then(|e| self.symbol_key(e)) => Ok(a),
            _ => {
                let v = self.expr(k.to_expression());
                Err(self.emit(Op::Un(UnOp::ToKey), &[v], k.span().start))
            }
        }
    }
    pub(crate) fn prop_key(&mut self, k: &'a PropertyKey<'a>, computed: bool) -> Result<Atom, V> {
        self.key(k, computed)
    }
    /// An object literal, and then everything in some other objects as well.
    /// An object without properties that inherits from this, or from nothing if it's `null`. What isn't an object
    /// doesn't count.
    fn child_of(&mut self, e: &'a Expression<'a>, pos: u32) -> V {
        let x = self.expr(e);
        if let Op::Null = self.cx.f.op(x) {
            return self.ask("Object.create", &[x], pos);
        }
        let (end, out) = (self.block(), self.temp());
        for (kind, k) in [("object", ty::OBJ | ty::NULL), ("function", ty::OBJ)] {
            let (t, f) = (self.block(), self.block());
            let (is, text) = (self.emit(Op::Un(UnOp::TypeOf), &[x], pos), self.p.atoms.str(kind));
            let text = self.emit(Op::Str(text), &[], pos);
            let is = self.emit(Op::Bin(BinOp::SEq), &[is, text], pos);
            self.branch(is, t, f, vec![], vec![], pos);
            self.start(t);
            let y = self.emit(Op::Refine(Rk::Is(k)), &[x], pos);
            let y = self.emit(Op::Refine(if kind == "object" { Rk::Object } else { Rk::Callable }), &[y], pos);
            let y = self.ask("Object.create", &[y], pos);
            self.write(out, y);
            self.jump(end);
            self.start(f);
        }
        let y = self.emit(Op::NewObj([].into()), &[], pos);
        self.write(out, y);
        self.jump(end);
        self.start(end);
        self.read(out)
    }
    pub(super) fn object(&mut self, o: &'a ObjectExpression<'a>, more: &'a [Argument<'a>]) -> V {
        let pos = o.span.start;
        let (mut names, mut values): (Vec<Atom>, Vec<V>) = (vec![], vec![]);
        let mut obj: Option<V> = None;
        let mut parts = vec![];
        let null = |p: &ObjectProperty| matches!(p.value.get_inner_expression(), Expression::NullLiteral(_));
        if o.properties.iter().any(|p| matches!(p, ObjectPropertyKind::ObjectProperty(p) if names_parent(p) && null(p))) {
            let null = self.emit(Op::Null, &[], pos);
            obj = Some(self.ask("Object.create", &[null], pos));
        }
        let (mut special, mut child) = (false, obj.is_some());
        for p in &o.properties {
            special |= matches!(p, ObjectPropertyKind::ObjectProperty(p) if p.kind != PropertyKind::Init);
            let p = match p {
                ObjectPropertyKind::ObjectProperty(p) if names_parent(p) && null(p) => continue,
                // It says what the object inherits from. Another one has what came before.
                ObjectPropertyKind::ObjectProperty(p) if names_parent(p) => {
                    if special {
                        return self.unsupported(p.span, "`__proto__` in an object literal after a getter or a setter");
                    }
                    let before = if names.is_empty() { obj } else { Some(self.emit(Op::NewObj(std::mem::take(&mut names).into()), &std::mem::take(&mut values), pos)) };
                    let new = self.child_of(&p.value, pos);
                    if let Some(v) = before {
                        self.emit(Op::CopyProps, &[new, v], pos);
                        self.forget(None);
                    }
                    (obj, child) = (Some(new), true);
                    continue;
                }
                ObjectPropertyKind::ObjectProperty(p) => p,
                ObjectPropertyKind::SpreadProperty(s) => {
                    let v = self.expr(&s.argument);
                    let o = *obj.get_or_insert_with(|| self.emit(Op::NewObj(std::mem::take(&mut names).into()), &std::mem::take(&mut values), pos));
                    self.emit(Op::CopyProps, &[o, v], s.span.start);
                    parts.push(v);
                    self.forget(None);
                    continue;
                }
            };
            let key = self.fixed_key(&p.key, p.computed);
            let label = key.ok().map(|a| self.p.atoms.label(a));
            let v = match p.value.get_inner_expression() {
                Expression::FunctionExpression(f) if p.method || p.kind != PropertyKind::Init => self.function_kind(f, label.as_deref(), FnKind::Method, None),
                _ => self.named(&p.value, label.as_deref()),
            };
            if let (None, &Op::Closure(f)) = (&label, self.cx.f.op(v)) {
                let f = &mut self.p.fns[f as usize];
                f.nameless = f.name.is_empty();
            }
            match key {
                Ok(a) if obj.is_none() && p.kind == PropertyKind::Init && !names.contains(&a) => {
                    names.push(a);
                    values.push(v);
                }
                _ => {
                    let captures = matches!(self.cx.f.op(v), Op::Closure(_)) && !self.cx.f.args(v).is_empty();
                    let beside = (p.kind != PropertyKind::Init && captures && key.is_ok()).then(|| {
                        let (n, class) = (self.p.atoms.secret("function"), self.p.atoms.str(""));
                        self.p.privates.insert(n, Private { class, method: false, is_static: false });
                        n
                    });
                    if let (Some(n), None) = (beside, obj) {
                        names.push(n);
                        values.push(v);
                    }
                    let first = obj.is_none();
                    let o = *obj.get_or_insert_with(|| self.emit(Op::NewObj(std::mem::take(&mut names).into()), &std::mem::take(&mut values), pos));
                    if let Some(n) = beside.filter(|_| !first) {
                        self.emit(Op::DefProp(n), &[o, v], p.span.start);
                    }
                    match (key, p.kind) {
                        (Ok(a), PropertyKind::Init) => self.emit(Op::DefProp(a), &[o, v], p.span.start),
                        (Ok(a), k) => self.emit(Op::DefMethod(a, if k == PropertyKind::Get { 1 } else { 2 }, beside), &[o, v], p.span.start),
                        (Err(k), PropertyKind::Init) => self.emit(Op::DefElem, &[o, k, v], p.span.start),
                        _ => self.unsupported(p.span, "a computed accessor"),
                    };
                    parts.push(v);
                    self.forget(None);
                }
            }
        }
        let more: Vec<V> = more.iter().map(|a| self.expr(a.to_expression())).collect();
        for v in more {
            let o = *obj.get_or_insert_with(|| self.emit(Op::NewObj(std::mem::take(&mut names).into()), &std::mem::take(&mut values), pos));
            self.emit(Op::CopyProps, &[o, v], pos);
            parts.push(v);
            self.forget(None);
        }
        match obj {
            Some(o) if child => o,
            Some(o) => {
                parts.insert(0, o);
                self.emit(Op::Made, &parts, pos)
            }
            None => self.emit(Op::NewObj(names.into()), &values, pos),
        }
    }

    // ----- member access -----
    /// The value of a member expression, and the object it was read from.
    fn member(&mut self, e: &'a Expression<'a>) -> (V, V) {
        self.member_expr(e.to_member_expression())
    }
    /// Leaves an optional chain when the value is null or undefined.
    fn chain_test(&mut self, v: V, pos: u32) -> V {
        let Some(&(end, out)) = self.cx.chain.last() else { return v };
        let (stop, go) = (self.block(), self.block());
        self.nullish(v, stop, go, pos);
        self.start(stop);
        let u = self.undef();
        self.write(out, u);
        self.jump(end);
        self.start(go);
        self.cx.came_by.get(&v).copied().and_then(|p| self.current(p)).unwrap_or(v)
    }
    fn chain_part(&mut self, e: &'a Expression<'a>) -> V {
        // Parts of one chain share its exit. Anything else starts afresh.
        match e {
            Expression::CallExpression(_) | Expression::StaticMemberExpression(_) | Expression::ComputedMemberExpression(_) | Expression::PrivateFieldExpression(_) => self.expr(e),
            _ => {
                let saved = std::mem::take(&mut self.cx.chain);
                let v = self.expr(e);
                self.cx.chain = saved;
                v
            }
        }
    }
    pub(super) fn member_expr(&mut self, m: &'a MemberExpression<'a>) -> (V, V) {
        let pos = m.span().start;
        if let Some(v) = self.of_arguments(m).or_else(|| self.of_prototype(m)) {
            return (v, v);
        }
        match m {
            MemberExpression::StaticMemberExpression(m) => {
                if let Expression::Identifier(i) = m.object.get_inner_expression() {
                    if self.symbol(i).is_none() {
                        let object = self.hidden(&i.name, i.span).unwrap_or(&i.name);
                        if let Some(v) = self.namespace(object, &m.property.name, m.span) {
                            return (v, v);
                        }
                    }
                }
                if matches!(m.object, Expression::Super(_)) {
                    let a = self.p.atoms.str(&m.property.name);
                    return self.super_get(a, m.span);
                }
                if let (Some([o]), "length", false) = (self.of_object(&m.object, "keys"), &*m.property.name, m.optional) {
                    let o = self.expr(o.to_expression());
                    let v = self.ask("%count", &[o], pos);
                    return (v, v);
                }
                let mut o = self.chain_part(&m.object);
                if m.optional {
                    o = self.chain_test(o, pos);
                }
                let a = self.p.atoms.str(&m.property.name);
                (self.get(o, a, m.property.span.start), o)
            }
            MemberExpression::ComputedMemberExpression(m) => {
                if matches!(m.object, Expression::Super(_)) {
                    let a = self.literal_key(&m.expression).map_or_else(|| self.held_symbol(&m.expression), |k| k.ok());
                    let Some(a) = a else {
                        let v = self.unsupported(m.span, "`super[…]` with a name that isn't written there");
                        return (v, v);
                    };
                    return self.super_get(a, m.span);
                }
                let mut o = self.chain_part(&m.object);
                if m.optional {
                    o = self.chain_test(o, pos);
                }
                if let Some(k) = self.literal_key(&m.expression) {
                    return match k {
                        Ok(a) => (self.get(o, a, pos), o),
                        Err(k) => (self.elem(o, k, pos), o),
                    };
                }
                let saved = std::mem::take(&mut self.cx.chain);
                let k = self.expr(&m.expression);
                self.cx.chain = saved;
                (self.elem(o, k, pos), o)
            }
            MemberExpression::PrivateFieldExpression(m) => {
                let mut o = self.chain_part(&m.object);
                if m.optional {
                    o = self.chain_test(o, pos);
                }
                let a = self.private(&m.field);
                (self.get(o, a, m.field.span.start), o)
            }
        }
    }
    /// A key written as a string: its name, or the number when it is an array index.
    /// `super.name`, and the object it's read for.
    fn super_get(&mut self, a: Atom, span: Span) -> (V, V) {
        if self.cx.class.is_none() {
            let v = self.unsupported(span, "`super` outside a class");
            return (v, v);
        }
        let this = self.read(Var::This);
        (self.emit(Op::SuperGet(a), &[this], span.start), this)
    }
    pub(super) fn literal_key(&mut self, e: &Expression) -> Option<Result<Atom, V>> {
        if let Some(a) = self.symbol_key(e) {
            return Some(Ok(a));
        }
        let Expression::StringLiteral(s) = e.get_inner_expression() else { return None };
        let b = s.value.as_bytes();
        if !b.is_empty() && b.len() < 10 && b.iter().all(|c| c.is_ascii_digit()) && (b[0] != b'0' || b.len() == 1) {
            let n = b.iter().fold(0.0, |n, c| n * 10.0 + (c - b'0') as f64);
            return Some(Err(self.number(n)));
        }
        Some(Ok(self.p.atoms.add(b)))
    }
    /// What a loop or the like goes over. An object of the program can have a method that says so.
    pub(crate) fn over(&mut self, v: V, pos: u32) -> V {
        if self.p.iterator.is_some() { self.ask("%iterable", &[v], pos) } else { v }
    }
    /// The same for the first argument of a built-in function that goes over it.
    fn over_first(&mut self, f: V, a: &mut [V], pos: u32) {
        let Op::Builtin(b) = *self.cx.f.op(f) else { return };
        if let (Some(x), true) = (a.first_mut(), matches!(b.name(), "Map" | "Set" | "WeakMap" | "WeakSet" | "Object.fromEntries") || b.typed().is_some()) {
            *x = self.over(*x, pos);
        }
    }
    /// `Math.PI`, `globalThis.x` and the like.
    pub(crate) fn namespace(&mut self, object: &str, name: &str, span: Span) -> Option<V> {
        if object == "globalThis" {
            let a = self.p.atoms.str(name);
            if let Some(&g) = self.global_props.get(&a) {
                return Some(self.emit(Op::GetGlobal(g), &[], span.start));
            }
            return Some(match self.free(name, span) {
                Some(v) => v,
                None if LANGUAGE.contains(&name) || HOLDERS.contains(&name) => self.unsupported(span, &format!("the global `{name}`")),
                None => self.undef(),
            });
        }
        if object == "console" && self.console.is_some() {
            return None;
        }
        if let Some(b) = Bi::find(&format!("{object}.{name}")) {
            return Some(self.emit(Op::Builtin(b), &[], span.start));
        }
        if let Some(any) = self.given("$$any").filter(|_| (object, name) == ("Promise", "any")) {
            return Some(self.load_sym(any, span));
        }
        if let Some(a) = self.known_symbol(name).filter(|_| object == "Symbol") {
            return Some(self.emit(Op::Sym(a), &[], span.start));
        }
        let n = match (object, name) {
            _ if let Some(n) = constant_of(object, name) => n,
            // Every function has these.
            _ if Bi::find(object).is_some() && (matches!(name, "name" | "length") || ibex4_abi::has_method("Function", |n| n == name)) => return None,
            _ if Bi::of_class(object, name).is_some() => return None,
            _ if Bi::find(object).is_some() || matches!(object, "Math" | "JSON" | "Object" | "console" | "performance") => {
                return Some(self.unsupported(span, &format!("`{object}.{name}`")));
            }
            _ => return None,
        };
        Some(self.number(n))
    }

    // ----- calls -----
    /// `new Array(n).fill(x)` makes an array that never lacks an element, so it's one thing. That is, if nobody can tell
    /// that `x` comes before the question whether there can be an array of that length.
    fn filled(&mut self, c: &'a CallExpression<'a>) -> Option<V> {
        let Expression::StaticMemberExpression(m) = c.callee.get_inner_expression() else { return None };
        let (callee, args) = match m.object.get_inner_expression() {
            Expression::NewExpression(n) => (&n.callee, &n.arguments),
            Expression::CallExpression(n) if !n.optional => (&n.callee, &n.arguments),
            _ => return None,
        };
        let Expression::Identifier(i) = callee.get_inner_expression() else { return None };
        if m.property.name != "fill" || i.name != "Array" || self.symbol(i).is_some() || m.optional || c.optional || args.len() != 1 || c.arguments.len() > 1 {
            return None;
        }
        let n = args[0].as_expression()?;
        let x = match c.arguments.first() {
            Some(x) => Some(x.as_expression()?),
            None => None,
        };
        let sure = matches!(n.get_inner_expression(), Expression::NumericLiteral(n) if n.value >= 0.0 && n.value.fract() == 0.0 && n.value < 1e6);
        let quiet = |e: &Expression| match e.get_inner_expression() {
            Expression::NumericLiteral(_) | Expression::StringLiteral(_) | Expression::BooleanLiteral(_) | Expression::NullLiteral(_) | Expression::Identifier(_) => true,
            Expression::UnaryExpression(u) => matches!(u.argument, Expression::NumericLiteral(_)),
            Expression::ArrayExpression(a) => a.elements.is_empty(),
            Expression::ObjectExpression(o) => o.properties.is_empty(),
            _ => false,
        };
        if !sure && !x.is_none_or(quiet) {
            return None;
        }
        let pos = c.span.start;
        let n = self.expr(n);
        let x = match x {
            Some(x) => self.expr(x),
            None => self.undef(),
        };
        let (f, this) = (self.emit(Op::Builtin(Bi::find("%filled").unwrap()), &[], pos), self.undef());
        Some(self.emit(Op::Call, &[f, this, n, x], pos))
    }
    pub(crate) fn call(&mut self, c: &'a CallExpression<'a>) -> V {
        let pos = c.span.start;
        if let Expression::Super(_) = &c.callee {
            return self.super_call(c);
        }
        if let Some(v) = self.array_test(c).or_else(|| self.symbol_call(c)).or_else(|| self.written_call(c)).or_else(|| self.missing_part(c)).or_else(|| self.date_call(c)).or_else(|| self.filled(c)).or_else(|| self.assigned(c)).or_else(|| self.over_entries(c)).or_else(|| self.apply_arguments(c)).or_else(|| self.method_of_arguments(c)) {
            return v;
        }
        let (mut f, this) = self.callee(&c.callee, c.span);
        if c.optional {
            f = self.chain_test(f, pos);
        }
        let saved = std::mem::take(&mut self.cx.chain);
        let mut a = vec![f, this];
        let v = if self.arguments(&c.arguments, &mut a, pos) {
            self.emit(Op::CallSpread, &a, pos)
        } else {
            self.over_first(f, &mut a[2..], pos);
            self.emit(Op::Call, &a, pos)
        };
        self.cx.chain = saved;
        self.forget(None);
        self.tell(v, said(&c.callee))
    }
    /// What's called, and what it's called on.
    pub(super) fn callee(&mut self, e: &'a Expression<'a>, span: Span) -> (V, V) {
        match e.get_inner_expression() {
            Expression::StaticMemberExpression(_) | Expression::ComputedMemberExpression(_) | Expression::PrivateFieldExpression(_) => {
                let m = e.get_inner_expression().to_member_expression();
                let (f, o) = self.member_expr(m);
                let this = match m.object() {
                    o if self.is_arguments(o) => self.unsupported(span, "calling an element of `arguments`"),
                    _ => o,
                };
                (f, this)
            }
            _ => {
                let f = self.chain_part(e);
                (f, self.undef())
            }
        }
    }
    /// The arguments of a call. If one of them is spread, it and those after it go into an array, which then comes last.
    pub(crate) fn arguments(&mut self, args: &'a [Argument<'a>], a: &mut Vec<V>, pos: u32) -> bool {
        let first = args.iter().position(|x| x.is_spread()).unwrap_or(args.len());
        let lists = a.first().is_some_and(|&f| matches!(self.cx.f.op(f), Op::Builtin(b) if b.name() == "Array.from"));
        for (i, x) in args[..first].iter().enumerate() {
            let x = x.to_expression();
            a.push(if lists && i == 0 { self.items(x) } else { self.expr(x) });
        }
        match &args[first..] {
            [] => return false,
            [Argument::SpreadElement(s)] => {
                let v = self.items(&s.argument);
                let v = self.over(v, pos);
                let v = self.emit(Op::Items, &[v], pos);
                a.push(self.tell(v, said(&s.argument)));
                self.forget(None);
            }
            more => {
                let arr = self.emit(Op::NewArr, &[], pos);
                for x in more {
                    if let Argument::SpreadElement(s) = x {
                        let v = self.items(&s.argument);
                        let v = self.over(v, pos);
                        self.emit(Op::ArrSpread, &[arr, v], pos);
                        self.forget(None);
                    } else {
                        let v = self.expr(x.to_expression());
                        self.emit(Op::ArrPush, &[arr, v], pos);
                    }
                }
                a.push(arr);
            }
        }
        true
    }

    // ----- assignment -----
    fn assignment(&mut self, a: &'a AssignmentExpression<'a>) -> V {
        let pos = a.span.start;
        if a.operator == AssignmentOperator::Assign {
            if matches!(a.left, AssignmentTarget::ArrayAssignmentTarget(_) | AssignmentTarget::ObjectAssignmentTarget(_)) {
                let v = self.expr(&a.right);
                self.cx.said = Some((said(&a.right), None));
                self.assign_to(&a.left, v);
                return v;
            }
            let p = self.place(a.left.to_simple_assignment_target());
            let v = self.named(&a.right, plain(&a.left));
            self.store_place(&p, v, a.span);
            return v;
        }
        let p = self.place(a.left.to_simple_assignment_target());
        let old = self.load_place(&p, a.span);
        if let Some(op) = a.operator.to_logical_operator() {
            let (rhs, end, keep, out) = (self.block(), self.block(), self.block(), self.temp());
            match op {
                LogicalOperator::And => self.branch(old, rhs, keep, vec![], vec![], pos),
                LogicalOperator::Or => self.branch(old, keep, rhs, vec![], vec![], pos),
                LogicalOperator::Coalesce => self.nullish(old, rhs, keep, pos),
            }
            self.start(keep);
            self.write(out, old);
            self.jump(end);
            self.start(rhs);
            let v = self.named(&a.right, plain(&a.left));
            self.store_place(&p, v, a.span);
            self.write(out, v);
            self.jump(end);
            self.start(end);
            return self.read(out);
        }
        let r = self.expr(&a.right);
        let op = match a.operator.to_binary_operator().unwrap() {
            BinaryOperator::Addition => BinOp::Add,
            BinaryOperator::Subtraction => BinOp::Sub,
            BinaryOperator::Multiplication => BinOp::Mul,
            BinaryOperator::Division => BinOp::Div,
            BinaryOperator::Remainder => BinOp::Mod,
            BinaryOperator::Exponential => BinOp::Exp,
            BinaryOperator::ShiftLeft => BinOp::Shl,
            BinaryOperator::ShiftRight => BinOp::Shr,
            BinaryOperator::ShiftRightZeroFill => BinOp::Ushr,
            BinaryOperator::BitwiseOR => BinOp::Or,
            BinaryOperator::BitwiseXOR => BinOp::Xor,
            _ => BinOp::And,
        };
        let v = self.emit(Op::Bin(op), &[old, r], pos);
        self.store_place(&p, v, a.span);
        v
    }
    pub(crate) fn place(&mut self, t: &'a SimpleAssignmentTarget<'a>) -> Place {
        match t {
            SimpleAssignmentTarget::AssignmentTargetIdentifier(i) => match self.symbol(i) {
                Some(s) => Place::Sym(s),
                None => {
                    self.unsupported(i.span, "assigning to an undeclared name");
                    Place::None
                }
            },
            SimpleAssignmentTarget::StaticMemberExpression(m) => {
                let a = self.p.atoms.str(&m.property.name);
                if matches!(&m.object, Expression::Identifier(i) if i.name == "globalThis" && self.symbol(i).is_none()) {
                    return Place::Global(self.global_props[&a]);
                }
                Place::Prop(self.expr(&m.object), a)
            }
            SimpleAssignmentTarget::ComputedMemberExpression(m) => {
                let o = self.expr(&m.object);
                if let Some(k) = self.literal_key(&m.expression) {
                    return match k {
                        Ok(a) => Place::Prop(o, a),
                        Err(k) => Place::Elem(o, k),
                    };
                }
                let k = self.expr(&m.expression);
                Place::Elem(o, k)
            }
            SimpleAssignmentTarget::PrivateFieldExpression(m) => {
                let o = self.expr(&m.object);
                Place::Prop(o, self.private(&m.field))
            }
            _ => {
                self.unsupported(t.span(), "assigning to this");
                Place::None
            }
        }
    }
    fn load_place(&mut self, p: &Place, span: Span) -> V {
        match *p {
            Place::Sym(s) => self.load_sym(s, span),
            Place::Global(g) => self.emit(Op::GetGlobal(g), &[], span.start),
            Place::Prop(o, a) => self.get(o, a, span.start),
            Place::Elem(o, k) => self.elem(o, k, span.start),
            Place::None => self.undef(),
        }
    }
    pub(crate) fn store_place(&mut self, p: &Place, v: V, span: Span) {
        match *p {
            Place::Sym(s) => self.store_sym(s, v, false, span),
            Place::Global(g) => {
                self.emit(Op::SetGlobal(g), &[v], span.start);
            }
            Place::Prop(o, a) => self.set(o, a, v, span.start),
            Place::Elem(o, k) => {
                self.emit(Op::SetElem, &[o, k, v], span.start);
                self.forget(None);
            }
            Place::None => {}
        }
    }
}

/// Does this part of an object literal say what the object inherits from, instead of being a property?
fn names_parent(p: &ObjectProperty) -> bool {
    let named = match &p.key {
        PropertyKey::StaticIdentifier(i) => i.name == "__proto__",
        PropertyKey::StringLiteral(s) => s.value == "__proto__",
        _ => false,
    };
    named && !p.computed && !p.shorthand && !p.method && p.kind == PropertyKind::Init
}
/// Somewhere a value can be assigned, with its object and key already evaluated.
pub(crate) enum Place {
    Sym(SymbolId),
    Global(u32),
    Prop(V, Atom),
    Elem(V, V),
    None,
}
