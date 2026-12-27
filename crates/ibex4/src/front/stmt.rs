//! Statements.

use super::*;
use std::sync::Arc;

/// What a loop goes over that has made an array of names itself: the names of an object, or its entries, whose values are
/// in another array.
#[derive(Clone, Copy)]
enum Over {
    Names(V),
    Pairs(V),
}

impl<'a> Front<'a> {
    /// Makes cells and initial values for a scope's variables.
    pub(crate) fn declare(&mut self, scope: u32) {
        for s in self.scopes.symbols_in.get(&scope).cloned().unwrap_or_default() {
            if self.scopes.owner_of(s) != self.cx.scope_owner {
                continue;
            }
            let lexical = self.scopes.lexical(s);
            match self.storage(s) {
                Storage::Cell if self.scopes.late(s) => {}
                Storage::Cell => {
                    let v = self.emit(if lexical { Op::Empty } else { Op::Undef }, &[], 0);
                    let c = self.emit(Op::NewCell, &[v], 0);
                    self.write(Var::Sym(s), c);
                }
                Storage::Local if self.scopes.switched(s) => {
                    let v = self.emit(Op::Empty, &[], 0);
                    self.write(Var::Sym(s), v);
                }
                Storage::Local if !lexical => {
                    let v = self.undef();
                    self.write(Var::Sym(s), v);
                }
                Storage::Global(g) if self.p.globals[g as usize].hoisted => {
                    self.emit(Op::Hoist(g), &[], 0);
                }
                _ => {}
            }
        }
    }
    /// Declared functions exist before the block's first statement.
    pub(crate) fn hoist(&mut self, stmts: &'a [Statement<'a>]) {
        for s in stmts {
            let f = match s {
                Statement::FunctionDeclaration(f) => f,
                Statement::ExportDeclaration(e) => match &e.declaration {
                    Declaration::FunctionDeclaration(f) => f,
                    _ => continue,
                },
                _ => continue,
            };
            if f.body.is_none() {
                continue;
            }
            let v = self.function_expr(f, None);
            self.store_sym(f.id.as_ref().unwrap().symbol_id(), v, true, f.span);
        }
    }
    pub(crate) fn enter_scope(&mut self, scope: oxc_syntax::scope::ScopeId, stmts: &'a [Statement<'a>]) {
        self.declare(scope.index() as u32);
        self.hoist(stmts);
    }
    pub(crate) fn block_stmt(&mut self, b: &'a BlockStatement<'a>) {
        if let Some(s) = b.scope_id.get() {
            self.enter_scope(s, &b.body);
        }
        b.body.iter().for_each(|s| self.stmt(s));
    }
    pub(crate) fn stmt(&mut self, s: &'a Statement<'a>) {
        if self.cx.dead {
            return; // Declarations were hoisted already.
        }
        self.labelled(s, vec![]);
    }
    fn labelled(&mut self, s: &'a Statement<'a>, labels: Vec<String>) {
        match s {
            Statement::ExpressionStatement(e) => {
                self.expr(&e.expression);
            }
            Statement::VariableDeclaration(d) => self.declaration(d),
            Statement::BlockStatement(b) => self.block_stmt(b),
            Statement::IfStatement(i) => {
                let (t, end) = (self.block(), self.block());
                let f = if i.alternate.is_some() { self.block() } else { end };
                self.cond(&i.test, t, f);
                self.start(t);
                self.stmt(&i.consequent);
                self.jump(end);
                if let Some(e) = &i.alternate {
                    self.start(f);
                    self.stmt(e);
                    self.jump(end);
                }
                self.start(end);
            }
            Statement::ForStatement(f) => {
                let scope = f.scope_id.get().map(|s| s.index() as u32);
                scope.into_iter().for_each(|s| self.declare(s));
                match &f.init {
                    Some(ForStatementInit::VariableDeclaration(d)) => self.declaration(d),
                    Some(e) => {
                        self.expr(e.to_expression());
                    }
                    None => {}
                }
                self.looping(f.test.as_ref(), f.update.as_ref(), &f.body, labels, false, scope);
            }
            Statement::WhileStatement(w) => self.looping(Some(&w.test), None, &w.body, labels, false, None),
            Statement::DoWhileStatement(w) => self.looping(Some(&w.test), None, &w.body, labels, true, None),
            Statement::ForOfStatement(f) => {
                if f.r#await {
                    return self.for_await(f, labels);
                }
                if let (Some([o]), false) = (self.of_object(&f.right, "entries"), self.own_getters) {
                    let (o, pos) = (self.expr(o.to_expression()), f.right.span().start);
                    let (names, vals) = (self.ask("Object.keys", &[o], pos), self.ask("Object.values", &[o], pos));
                    return self.iterate(names, &f.left, &f.body, labels, f.scope_id.get(), Some(Over::Pairs(vals)), f.span);
                }
                let v = self.items(&f.right);
                let v = self.over(v, f.right.span().start);
                let it = self.emit(Op::IterInit, &[v], f.right.span().start);
                self.tell(it, said::iterated(&f.right));
                self.forget(None);
                self.iterate(it, &f.left, &f.body, labels, f.scope_id.get(), None, f.span);
            }
            Statement::ForInStatement(f) => {
                let v = self.expr(&f.right);
                let keys = self.emit(Op::ForInKeys, &[v], f.span.start);
                self.iterate(keys, &f.left, &f.body, labels, f.scope_id.get(), Some(Over::Names(v)), f.span);
            }
            Statement::SwitchStatement(s) => self.switch(s),
            Statement::LabeledStatement(l) => {
                let mut labels = labels;
                let name = l.label.name.to_string();
                if matches!(l.body, Statement::ForStatement(_) | Statement::WhileStatement(_) | Statement::DoWhileStatement(_) | Statement::ForOfStatement(_) | Statement::ForInStatement(_) | Statement::LabeledStatement(_)) {
                    labels.push(name);
                    return self.labelled(&l.body, labels);
                }
                let brk = self.block();
                self.cx.ctl.push(Ctl::Label { label: name, brk });
                self.stmt(&l.body);
                self.cx.ctl.pop();
                self.jump(brk);
                self.start(brk);
            }
            Statement::BreakStatement(b) => self.leave(b.label.as_ref().map(|l| l.name.as_str()), false),
            Statement::ContinueStatement(c) => self.leave(c.label.as_ref().map(|l| l.name.as_str()), true),
            Statement::ReturnStatement(r) => {
                let v = match &r.argument {
                    Some(e) => {
                        let v = self.expr(e);
                        if self.answers() { self.wait_for(v, e.span().start) } else { v }
                    }
                    None => self.undef(),
                };
                self.exit(0, Term::Ret(Some(v)));
            }
            Statement::ThrowStatement(t) => {
                let v = self.expr(&t.argument);
                self.end(Term::Throw(v));
            }
            Statement::TryStatement(t) => self.try_stmt(t),
            Statement::ClassDeclaration(c) => {
                self.class(c, None);
            }
            Statement::ExportDeclaration(e) => match &e.declaration {
                Declaration::VariableDeclaration(d) => self.declaration(d),
                Declaration::ClassDeclaration(c) => {
                    self.class(c, None);
                }
                _ => {}
            },
            Statement::ExportNamedDeclaration(_) | Statement::FunctionDeclaration(_) | Statement::EmptyStatement(_) | Statement::DebuggerStatement(_) => {}
            Statement::TSTypeAliasDeclaration(_) | Statement::TSInterfaceDeclaration(_) => {}
            _ => {
                let what = match s {
                    Statement::ImportDeclaration(_) => "`import`",
                    Statement::ExportDefaultDeclaration(_) | Statement::ExportAllDeclaration(_) => "this kind of `export`",
                    Statement::LabeledStatement(_) => "a label on this statement",
                    Statement::WithStatement(_) => "`with`",
                    _ => "this statement",
                };
                self.unsupported(s.span(), what);
            }
        }
    }
    fn declaration(&mut self, d: &'a VariableDeclaration<'a>) {
        for v in &d.declarations {
            match &v.init {
                Some(e) if self.taken_from(&v.id, e) => {}
                Some(e) => {
                    let x = self.named(e, v.id.get_binding_identifier().map(|i| i.name.as_str()));
                    self.cx.said = Some((said::said(e), said::declared(e)));
                    self.bind(&v.id, x, true);
                }
                None if d.kind.is_var() => {}
                None => {
                    let u = self.undef();
                    self.bind(&v.id, u, true);
                }
            }
        }
    }
    /// `const { floor, max } = Math` is several declarations, as programs can't have such an object itself.
    fn taken_from(&mut self, p: &'a BindingPattern<'a>, e: &'a Expression<'a>) -> bool {
        let (BindingPattern::ObjectPattern(o), Expression::Identifier(i)) = (p, e.get_inner_expression()) else { return false };
        let known = |k: &PropertyKey<'a>| matches!(k, PropertyKey::StaticIdentifier(_));
        if !matches!(&*i.name, "JSON" | "Math" | "performance") || self.symbol(i).is_some() || o.rest.is_some() || !o.properties.iter().all(|p| known(&p.key)) {
            return false;
        }
        for p in &o.properties {
            let PropertyKey::StaticIdentifier(k) = &p.key else { continue };
            let x = self.namespace(&i.name, &k.name, p.span).unwrap();
            self.bind(&p.value, x, true);
        }
        true
    }

    // ----- loops -----
    /// The test is copied to the bottom of the loop when it's small, so a turn takes one branch.
    fn looping(&mut self, test: Option<&'a Expression<'a>>, update: Option<&'a Expression<'a>>, body: &'a Statement<'a>, labels: Vec<String>, first: bool, scope: Option<u32>) {
        let (head, cont, exit) = (self.block(), self.block(), self.block());
        let small = test.is_none_or(|t| {
            let s = &self.p.source[t.span().start as usize..t.span().end as usize];
            s.len() < 160 && !["=>", "function", "class"].iter().any(|w| s.contains(w))
        });
        let top = if small {
            match test {
                Some(t) if !first => self.cond(t, head, exit),
                _ => self.jump(head),
            }
            self.start_loop(head);
            head
        } else {
            let top = self.block();
            self.jump(if first { head } else { top });
            if first {
                self.start_loop(head);
                head
            } else {
                self.start_loop(top);
                self.cond(test.unwrap(), head, exit);
                self.start(head);
                top
            }
        };
        self.cx.ctl.push(Ctl::Loop { labels, brk: exit, cont, iter: None });
        self.stmt(body);
        self.cx.ctl.pop();
        self.jump(cont);
        self.start(cont);
        // Each turn has its own copy of the loop's variables, which matters only if a closure kept one.
        for s in scope.and_then(|s| self.scopes.symbols_in.get(&s)).cloned().unwrap_or_default() {
            if self.storage(s) == Storage::Cell {
                let old = self.read(Var::Sym(s));
                let v = self.emit(Op::GetCell, &[old], 0);
                let c = self.emit(Op::NewCell, &[v], 0);
                self.write(Var::Sym(s), c);
                self.cx.now.remove(&Mem::Cell(s));
            }
        }
        if let Some(u) = update {
            self.expr(u);
        }
        match test {
            Some(t) if small || first => self.cond(t, head, exit),
            _ => self.jump(top),
        }
        self.seal(top);
        self.start(exit);
    }
    fn iterate(&mut self, it: V, left: &'a ForStatementLeft<'a>, body: &'a Statement<'a>, labels: Vec<String>, scope: Option<oxc_syntax::scope::ScopeId>, over: Option<Over>, span: Span) {
        let (head, cont, exit) = (self.block(), self.block(), self.block());
        let pos = span.start;
        let index = self.temp();
        let zero = self.number(0.0);
        self.write(index, zero);
        let test = |l: &mut Self| {
            let i = l.read(index);
            let done = l.emit(Op::IterDone, &[it, i], pos);
            l.forget(None);
            let edge = l.block();
            l.end(Term::Br(done, exit, edge));
            l.start(edge);
            let i = l.emit(Op::Refine(Rk::Index), &[i], pos);
            l.write(index, i);
            l.jump(head);
        };
        test(self);
        self.start_loop(head);
        if let Some(s) = scope {
            self.declare(s.index() as u32);
        }
        let i = self.read(index);
        let mut v = self.emit(Op::IterValue, &[it, i], pos);
        match over {
            Some(Over::Names(o)) => {
                let has = self.emit(Op::ForInHas, &[o, v], pos);
                let go = self.block();
                self.end(Term::Br(has, go, cont));
                self.start(go);
            }
            Some(Over::Pairs(vals)) => {
                let x = self.emit(Op::IterValue, &[vals, i], pos);
                v = self.emit(Op::NewArr, &[v, x], pos);
            }
            None => {}
        }
        self.cx.ctl.push(Ctl::Loop { labels, brk: exit, cont, iter: over.is_none().then_some((it, None)) });
        let turn = |l: &mut Self| {
            match left {
                ForStatementLeft::VariableDeclaration(d) => l.bind(&d.declarations[0].id, v, true),
                t => l.assign_to(t.to_assignment_target(), v),
            }
            l.stmt(body);
        };
        if over.is_some() { turn(self) } else { self.closing(it, pos, turn) }
        self.cx.ctl.pop();
        self.jump(cont);
        self.start(cont);
        let i = self.read(index);
        let one = self.number(1.0);
        let next = self.emit(Op::Bin(BinOp::Add), &[i, one], pos);
        self.write(index, next);
        test(self);
        self.seal(head);
        self.start(exit);
    }

    /// Runs part of an iteration. If that throws, the iteration is over.
    pub(crate) fn closing(&mut self, it: V, pos: u32, part: impl FnOnce(&mut Self)) {
        self.guarded(pos, part, |l| {
            l.emit(Op::IterFail, &[it], pos);
        });
    }
    /// The same with something else to do about the exception, which goes on after that.
    pub(super) fn guarded(&mut self, pos: u32, part: impl FnOnce(&mut Self), failed: impl FnOnce(&mut Self)) {
        self.guard(pos, part, |l, e| {
            failed(l);
            l.end(Term::Throw(e));
        });
    }
    /// Runs part of the program, and something else if that throws.
    pub(super) fn guard(&mut self, pos: u32, part: impl FnOnce(&mut Self), failed: impl FnOnce(&mut Self, V)) {
        let (inside, landing, out) = (self.block(), self.block(), self.block());
        self.end(Term::Try(inside, landing));
        let outer = self.cx.handler.replace(landing);
        self.cx.ctl.push(Ctl::Region(outer));
        self.start(inside);
        part(self);
        self.cx.ctl.pop();
        self.cx.handler = outer;
        self.jump(out);
        self.start(landing);
        self.forget(None);
        let e = self.emit(Op::Caught, &[], pos);
        failed(self, e);
        self.jump(out);
        self.start(out);
    }

    // ----- generators -----
    /// Gives a value to whoever runs the generator, who can go on with it, or throw or return from here.
    pub(crate) fn yield_one(&mut self, v: V, pos: u32) -> V {
        if self.answers() {
            return self.give(v, pos);
        }
        // When nothing around this has to know that the generator was stopped, the way in takes care of it.
        if !self.cx.ctl.iter().any(|c| matches!(c, Ctl::Region(_) | Ctl::Finally(_))) {
            let y = self.emit(Op::Yield, &[v], pos);
            self.waited();
            return y;
        }
        let (y, raise, leave) = self.suspend(v, pos);
        let on = self.block();
        self.jump(on);
        self.start(raise);
        self.end(Term::Throw(y));
        self.start(leave);
        self.exit(0, Term::Ret(Some(y)));
        self.start(on);
        y
    }
    /// Stops, and continues where the generator goes on as usual. Returns the value it was sent, and where control
    /// goes to throw or return that instead.
    fn suspend(&mut self, v: V, pos: u32) -> (V, B, B) {
        let y = self.emit(Op::Yield, &[v], pos);
        let m = self.emit(Op::Mode, &[], pos);
        let (go, raise, leave) = (self.block(), self.block(), self.block());
        let mode = |k: f64| Const::Num(F::new(k));
        self.waited();
        self.end(Term::Cases(m, vec![(mode(split::THROW), raise), (mode(split::RETURN), leave)], go));
        self.start(go);
        (y, raise, leave)
    }
    /// `yield*`: gives everything that something else gives, and passes on whatever comes back.
    pub(crate) fn yield_all(&mut self, v: V, pos: u32) -> V {
        if self.answers() {
            return self.unsupported(Span::new(pos, pos), "`yield*` in an async generator");
        }
        let v = if self.p.iterator.is_some() {
            let all = self.emit(Op::Bool(true), &[], pos);
            self.ask("%iterable", &[v, all], pos)
        } else {
            v
        };
        let it = self.emit(Op::IterInit, &[v], pos);
        let index = self.temp();
        let (give, end) = (self.block(), self.block());
        let (zero, none) = (self.number(0.0), self.undef());
        self.write(index, zero);
        // Goes on to give the next item, or to `end` when there are none left.
        let step = |l: &mut Self, op: Op, sent: V, end: B| {
            let i = l.read(index);
            let args = if op == Op::IterDone { vec![it, i, sent] } else { vec![it, sent] };
            let done = l.emit(op, &args, pos);
            l.forget(None);
            let more = l.block();
            l.end(Term::Br(done, end, more));
            l.start(more);
            let i = l.emit(Op::Refine(Rk::Index), &[i], pos);
            l.write(index, i);
            l.jump(give);
        };
        step(self, Op::IterDone, none, end);
        self.start_loop(give);
        let i = self.read(index);
        let x = self.emit(Op::IterValue, &[it, i], pos);
        let (y, raise, leave) = self.suspend(x, pos);
        let i = self.read(index);
        let one = self.number(1.0);
        let next = self.emit(Op::Bin(BinOp::Add), &[i, one], pos);
        self.write(index, next);
        step(self, Op::IterDone, y, end);
        self.start(raise);
        step(self, Op::IterThrow, y, end);
        self.start(leave);
        let gone = self.block();
        step(self, Op::IterReturn, y, gone);
        self.seal(give);
        self.start(gone);
        let r = self.emit(Op::IterResult, &[it, y], pos);
        self.exit(0, Term::Ret(Some(r)));
        self.start(end);
        self.emit(Op::IterResult, &[it, none], pos)
    }

    // ----- leaving blocks -----
    /// Runs what must happen when control leaves everything above `depth`.
    fn unwind(&mut self, depth: usize) {
        let kept = self.cx.ctl.len();
        let mut saved = vec![];
        while self.cx.ctl.len() > depth {
            let c = self.cx.ctl.pop().unwrap();
            match &c {
                Ctl::Loop { iter: Some((it, waits)), .. } => match (*it, *waits) {
                    (it, Some(pos)) => self.stop_asking(it, pos, true),
                    (it, None) => {
                        self.emit(Op::IterClose, &[it], 0);
                    }
                },
                Ctl::Region(h) => {
                    let (h, b) = (*h, self.block());
                    self.cx.handler = h;
                    self.jump(b);
                    self.start(b);
                }
                Ctl::Finally(f) => {
                    let f = *f;
                    self.block_stmt(f);
                }
                _ => {}
            }
            saved.push(c);
        }
        saved.reverse();
        self.cx.ctl.extend(saved);
        debug_assert_eq!(kept, self.cx.ctl.len());
    }
    fn leave(&mut self, label: Option<&str>, cont: bool) {
        let found = self.cx.ctl.iter().enumerate().rev().find_map(|(i, c)| match c {
            Ctl::Loop { labels, brk, cont: k, .. } if label.is_none_or(|l| labels.iter().any(|x| x == l)) => Some((i, if cont { *k } else { *brk }, true)),
            Ctl::Switch { brk } if label.is_none() && !cont => Some((i, *brk, false)),
            Ctl::Label { label: l, brk } if label == Some(l) && !cont => Some((i, *brk, false)),
            _ => None,
        });
        let Some((i, to, is_loop)) = found else { return };
        self.exit(i + if is_loop && !cont { 0 } else { 1 }, Term::Jmp(to));
    }
    /// Leaves everything above `depth` and ends the block. What follows in the text is where this was.
    pub(super) fn exit(&mut self, depth: usize, t: Term) {
        let returned = if let Term::Ret(v) = t { v } else { None };
        let (handler, leaving) = (self.cx.handler, std::mem::replace(&mut self.cx.leaving, returned));
        self.unwind(depth);
        self.end(t);
        (self.cx.handler, self.cx.leaving) = (handler, leaving);
    }

    // ----- switch -----
    fn constant(&self, e: &Expression) -> Option<Const> {
        Some(match e.without_parentheses() {
            Expression::StringLiteral(s) => Const::Str(self.p.atoms.find_bytes(s.value.as_bytes())?),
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
    fn switch(&mut self, s: &'a SwitchStatement<'a>) {
        let v = self.expr(&s.discriminant);
        if let Some(id) = s.scope_id.get() {
            self.declare(id.index() as u32);
        }
        for c in &s.cases {
            self.hoist(&c.consequent);
            if let Some(Expression::StringLiteral(s)) = &c.test {
                self.p.atoms.add(s.value.as_bytes());
            }
        }
        let bodies: Vec<B> = s.cases.iter().map(|_| self.block()).collect();
        let exit = self.block();
        let default = s.cases.iter().position(|c| c.test.is_none()).map_or(exit, |i| bodies[i]);
        let consts: Option<Vec<(Const, usize)>> =
            s.cases.iter().enumerate().filter_map(|(i, c)| c.test.as_ref().map(|t| Some((self.constant(t)?, i)))).collect();
        if let Some(consts) = consts {
            // Labels that share a body share an edge.
            let mut groups: Vec<(usize, Vec<Const>)> = vec![];
            let mut seen = FxHashSet::default();
            for (c, i) in consts {
                if !seen.insert(c) {
                    continue;
                }
                let body = (i..s.cases.len()).find(|&k| !s.cases[k].consequent.is_empty()).unwrap_or(s.cases.len() - 1);
                match groups.last_mut() {
                    Some((b, list)) if *b == body => list.push(c),
                    _ => groups.push((body, vec![c])),
                }
            }
            let all: Arc<[Const]> = groups.iter().flat_map(|g| g.1.iter().copied()).collect();
            let edges: Vec<B> = groups.iter().map(|_| self.block()).collect();
            let other = self.block();
            let cases = groups.iter().zip(&edges).flat_map(|(g, &e)| g.1.iter().map(move |&c| (c, e))).collect();
            let pos = s.span.start;
            self.end(Term::Cases(v, cases, other));
            for ((body, list), &e) in groups.iter().zip(&edges) {
                self.start(e);
                self.narrow(v, Rk::In(list.clone().into()), None, pos);
                self.jump(bodies[*body]);
            }
            self.start(other);
            self.narrow(v, Rk::Out(all), None, pos);
            self.jump(default);
        } else {
            for (i, c) in s.cases.iter().enumerate() {
                let Some(t) = &c.test else { continue };
                let x = self.expr(t);
                let same = self.emit(Op::Bin(BinOp::SEq), &[v, x], c.span.start);
                let next = self.block();
                self.end(Term::Br(same, bodies[i], next));
                self.start(next);
            }
            self.jump(default);
        }
        self.cx.ctl.push(Ctl::Switch { brk: exit });
        for (i, c) in s.cases.iter().enumerate() {
            self.start(bodies[i]);
            c.consequent.iter().for_each(|s| self.stmt(s));
            self.jump(bodies.get(i + 1).copied().unwrap_or(exit));
        }
        self.cx.ctl.pop();
        self.start(exit);
    }

    // ----- exceptions -----
    /// Runs `body` with a handler, and returns the handler's block ready to be started.
    fn protect(&mut self, span: Span, body: impl FnOnce(&mut Self)) -> (B, FxHashMap<Var, u16>) {
        let (inside, landing) = (self.block(), self.block());
        // The handler can't know how far the body got, so variables the body assigns are also kept in memory.
        let mut vars = FxHashMap::default();
        let from = self.scopes.writes.partition_point(|w| w.0 < span.start);
        let changed: Vec<SymbolId> = self.scopes.writes[from..].iter().take_while(|w| w.0 < span.end).map(|w| w.1).collect();
        for s in changed {
            let var = Var::Sym(s);
            if self.storage(s) != Storage::Local || self.scopes.owner_of(s) != self.cx.scope_owner || vars.contains_key(&var) || self.scoping.symbol_span(s).start >= span.start && self.scoping.symbol_span(s).end <= span.end {
                continue;
            }
            let v = self.read(var);
            let n = self.cx.f.nslots;
            self.cx.f.nslots += 1;
            self.emit(Op::SlotStore(n), &[v], span.start);
            vars.insert(var, n);
        }
        self.end(Term::Try(inside, landing));
        let outer = self.cx.handler.replace(landing);
        self.cx.ctl.push(Ctl::Region(outer));
        self.cx.slots.push(Slots { vars: vars.clone() });
        self.start(inside);
        body(self);
        self.cx.slots.pop();
        self.cx.ctl.pop();
        self.cx.handler = outer;
        (landing, vars)
    }
    fn land(&mut self, landing: B, vars: FxHashMap<Var, u16>, pos: u32) -> V {
        self.start(landing);
        self.forget(None);
        let e = self.emit(Op::Caught, &[], pos);
        let mut vars: Vec<_> = vars.into_iter().collect();
        vars.sort_by_key(|x| x.1);
        for (var, slot) in vars {
            let v = self.emit(Op::SlotLoad(slot), &[], pos);
            self.assign(var, v, pos);
        }
        e
    }
    fn try_stmt(&mut self, t: &'a TryStatement<'a>) {
        let Some(f) = &t.finalizer else { return self.try_catch(t) };
        let end = self.block();
        self.cx.ctl.push(Ctl::Finally(f));
        let span = Span::new(t.span.start, f.span.start);
        let (landing, vars) = self.protect(span, |l| {
            if t.handler.is_some() { l.try_catch(t) } else { l.block_stmt(&t.block) }
            let out = l.block();
            l.jump(out);
            l.cx.handler = match l.cx.ctl.last() {
                Some(Ctl::Region(h)) => *h,
                _ => None,
            };
            l.start(out);
            let Some(Ctl::Region(_)) = l.cx.ctl.last() else { unreachable!() };
            let region = l.cx.ctl.pop().unwrap();
            let fin = l.cx.ctl.pop().unwrap();
            l.block_stmt(f);
            l.jump(end);
            l.cx.ctl.push(fin);
            l.cx.ctl.push(region);
        });
        self.cx.ctl.pop();
        let e = self.land(landing, vars, f.span.start);
        self.block_stmt(f);
        self.end(Term::Throw(e));
        self.start(end);
    }
    fn try_catch(&mut self, t: &'a TryStatement<'a>) {
        let end = self.block();
        let (landing, vars) = self.protect(t.block.span, |l| {
            l.block_stmt(&t.block);
            l.jump(end);
        });
        let c = t.handler.as_ref().unwrap();
        let e = self.land(landing, vars, c.span.start);
        for s in [c.scope_id.get(), c.body.scope_id.get()].into_iter().flatten() {
            self.declare(s.index() as u32);
        }
        if let Some(p) = &c.param {
            self.bind(&p.pattern, e, true);
        }
        self.hoist(&c.body.body);
        c.body.body.iter().for_each(|s| self.stmt(s));
        self.jump(end);
        self.start(end);
    }
}
