//! Which variables something may read before they have a value. A `let` is checked then, and a `var` is `undefined`,
//! which costs its readers something. So a variable counts as one of these only if there is a way to such a read.

use super::*;
use std::rc::Rc;

type Vars = FxHashSet<u32>;

/// A set of variables, one bit for each.
#[derive(Clone, Default)]
struct Bits(Vec<u64>);
impl Bits {
    fn add(&mut self, g: u32) -> bool {
        let (i, bit) = (g as usize / 64, 1 << (g % 64));
        if self.0.len() <= i {
            self.0.resize(i + 1, 0);
        }
        let new = self.0[i] & bit == 0;
        self.0[i] |= bit;
        new
    }
    fn has(&self, g: u32) -> bool {
        self.0.get(g as usize / 64).is_some_and(|x| x >> (g % 64) & 1 != 0)
    }
    /// Adds what another set has, except these.
    fn take(&mut self, from: &Bits, except: &Vars) -> bool {
        let mut new = false;
        for (i, &x) in from.0.iter().enumerate() {
            let mut x = x & !self.0.get(i).copied().unwrap_or(0);
            while x != 0 {
                let g = i as u32 * 64 + x.trailing_zeros();
                x &= x - 1;
                new |= !except.contains(&g) && self.add(g);
            }
        }
        new
    }
}

/// What a function does that matters here, each with the variables that surely have a value by then.
enum Does {
    Reads(u32),
    Calls(FnId),
}
struct Look<'a> {
    a: &'a Infer,
    main: FnId,
    graph: Vec<Vec<FnId>>,
    callers: Vec<Vec<FnId>>,
    /// Functions that the program may go on after when they throw.
    caught: Vec<bool>,
    /// Variables that surely have a value once a function has returned.
    sure: Vec<Rc<Vars>>,
    /// The function that has run once another one returns, unless it's still running.
    after: FxHashMap<FnId, FnId>,
    /// All functions that can run while one of those does.
    under: FxHashMap<FnId, FxHashSet<FnId>>,
}

impl Infer {
    /// The variables that something may read before their declarations have run.
    pub(super) fn find_early(&self) -> Vars {
        let (main, _) = self.main();
        let graph = self.call_graph();
        let mut callers = vec![vec![]; graph.len()];
        graph.iter().enumerate().for_each(|(f, to)| to.iter().for_each(|&g| callers[g as usize].push(f as FnId)));
        let mut l = Look { a: self, main, caught: vec![], sure: vec![Default::default(); graph.len()], after: Default::default(), under: Default::default(), graph, callers };
        l.caught = l.find_caught();
        l.find_sure();
        l.early()
    }
    /// Notes which there are now. A `var` that's new among them can be `undefined`.
    pub(super) fn note_early(&mut self) -> bool {
        self.note_turns();
        self.early = self.find_early();
        let new: Vec<u32> = self.early.iter().copied().filter(|&g| self.p.globals[g as usize].hoisted && !self.globals[g as usize].ty.may(UNDEF)).collect();
        for &g in &new {
            let mut c = std::mem::take(&mut self.globals[g as usize]);
            self.grow(&mut c, &Ty::kinds(UNDEF));
            self.globals[g as usize] = c;
        }
        !new.is_empty()
    }
}

impl Look<'_> {
    fn code(&self, f: FnId) -> &Func {
        if f == self.main { self.a.main().1 } else { &self.a.p.fns[f as usize] }
    }
    fn blocks(&self, f: FnId) -> Vec<B> {
        self.code(f).rpo().into_iter().filter(|&b| self.a.fns[f as usize].live.get(b as usize) == Some(&true)).collect()
    }
    fn reached(&self) -> impl Iterator<Item = FnId> + use<'_> {
        (0..self.graph.len() as FnId).filter(|&f| self.a.fns[f as usize].reached)
    }
    /// Does the program go on after an exception that this handler gets?
    fn catches(&self, f: &Func, h: B) -> bool {
        if f.b(h).insts.iter().any(|&v| f.op(v) == &Op::Caught && self.a.p.again.contains(&f.insts[v as usize].pos) && !f.ours) {
            return false;
        }
        let (mut seen, mut work) = (FxHashSet::default(), vec![h]);
        while let Some(b) = work.pop() {
            if seen.insert(b) {
                match &f.b(b).term {
                    Term::Ret(_) => return true,
                    t => work.extend(t.succs()),
                }
            }
        }
        false
    }
    fn find_caught(&self) -> Vec<bool> {
        let mut work: Vec<FnId> = self.reached().filter(|&f| self.a.fns[f as usize].escapes).collect();
        for f in self.reached() {
            let g = self.code(f);
            let mut known: FxHashMap<B, bool> = Default::default();
            for b in self.blocks(f) {
                if g.b(b).handler.is_some_and(|h| *known.entry(h).or_insert_with(|| self.catches(g, h))) {
                    work.extend(g.b(b).insts.iter().flat_map(|&v| self.a.calls_at(f, v)));
                }
            }
        }
        let mut out = vec![false; self.graph.len()];
        while let Some(f) = work.pop() {
            if !std::mem::replace(&mut out[f as usize], true) {
                work.extend(&self.graph[f as usize]);
            }
        }
        out
    }
    /// The functions of which a call surely runs one to its end, if it comes back.
    fn runs(&self, f: FnId, v: V) -> Vec<FnId> {
        let g = self.code(f);
        if g.op(v) != &Op::Call {
            return vec![];
        }
        let t = self.a.ty(f, g.args(v)[0]);
        let one = |&o: &Obj| if let OKind::Function(g) = self.a.obj(o).kind { Some(g).filter(|&g| self.a.p.fns[g as usize].sort == ibex4_abi::FN_PLAIN) } else { None };
        if t.objs.any() { vec![] } else { t.objs.list().iter().map(one).collect::<Option<_>>().unwrap_or_default() }
    }
    /// What has a value after `f` has called `g`.
    fn given(&self, f: FnId, g: FnId) -> Vars {
        let mut out = (*self.sure[g as usize]).clone();
        if let Some(h) = self.after.get(&g).filter(|h| !self.under[h].contains(&f)) {
            out.extend(self.sure[*h as usize].iter());
        }
        out
    }
    /// Goes through a function. Gives what surely has a value when it returns.
    fn walk(&self, f: FnId, mut each: impl FnMut(Does, &Rc<Vars>)) -> Vars {
        let (g, order) = (self.code(f), self.blocks(f));
        let after = |now: &mut Rc<Vars>, v: V| {
            if let Op::InitGlobal(x) | Op::SetGlobal(x) = *g.op(v) {
                Rc::make_mut(now).insert(x);
            }
            let to = self.runs(f, v);
            if let Some((&first, rest)) = to.split_first() {
                let mut all = self.given(f, first);
                rest.iter().for_each(|&h| {
                    let other = self.given(f, h);
                    all.retain(|x| other.contains(x));
                });
                if !all.is_empty() {
                    Rc::make_mut(now).extend(all);
                }
            }
        };
        let meet = |out: &FxHashMap<B, Rc<Vars>>, b: B| {
            let mut all = g.b(b).preds.iter().filter_map(|p| out.get(p));
            let Some(first) = all.next().filter(|_| b != 0) else { return Rc::default() };
            let mut now = first.clone();
            for x in all {
                if !Rc::ptr_eq(x, &now) && !now.iter().all(|v| x.contains(v)) {
                    Rc::make_mut(&mut now).retain(|v| x.contains(v));
                }
            }
            now
        };
        // What a loop's first block has can only become less.
        let mut out: FxHashMap<B, Rc<Vars>> = Default::default();
        loop {
            let mut same = true;
            for &b in &order {
                let mut now = meet(&out, b);
                g.b(b).insts.iter().for_each(|&v| after(&mut now, v));
                same &= out.insert(b, now.clone()).is_some_and(|old| old.len() == now.len());
            }
            if same {
                break;
            }
        }
        for &b in &order {
            let mut now = meet(&out, b);
            for &v in &g.b(b).insts {
                if let Op::GetGlobal(x) = *g.op(v) {
                    each(Does::Reads(x), &now);
                }
                self.a.calls_at(f, v).into_iter().for_each(|h| each(Does::Calls(h), &now));
                after(&mut now, v);
            }
        }
        let mut ends = order.iter().filter(|&&b| matches!(g.b(b).term, Term::Ret(_))).map(|b| &out[b]);
        let Some(first) = ends.next() else { return Default::default() };
        let mut all = (**first).clone();
        ends.for_each(|x| all.retain(|v| x.contains(v)));
        all
    }
    fn writes(&self, f: FnId) -> bool {
        let g = self.code(f);
        g.insts.iter().any(|i| matches!(i.op, Op::InitGlobal(_) | Op::SetGlobal(_)))
    }
    fn find_sure(&mut self) {
        let all: Vec<FnId> = self.reached().collect();
        for &f in &all {
            let Some(scope) = self.a.p.fns[f as usize].after else { continue };
            let to: Vec<FnId> = self.graph[f as usize].iter().copied().filter(|&g| self.a.p.fns[g as usize].scope == scope).collect();
            let &[to] = &to[..] else { continue };
            if self.caught[to as usize] {
                continue;
            }
            self.after.insert(f, to);
            let (mut seen, mut work) = (FxHashSet::default(), vec![to]);
            while let Some(g) = work.pop() {
                if seen.insert(g) {
                    work.extend(&self.graph[g as usize]);
                }
            }
            self.under.insert(to, seen);
        }
        let mut work: Vec<FnId> = all.into_iter().filter(|&f| self.writes(f)).collect();
        while let Some(f) = work.pop() {
            let now = self.walk(f, |_, _| {});
            if now.len() > self.sure[f as usize].len() {
                self.sure[f as usize] = Rc::new(now);
                let through: Vec<FnId> = self.after.iter().filter(|x| *x.1 == f).map(|x| *x.0).collect();
                for g in [f].into_iter().chain(through) {
                    work.extend(self.callers[g as usize].iter().filter(|g| !work.contains(g)).copied().collect::<Vec<_>>());
                }
            }
        }
    }
    fn early(&self) -> Vars {
        // Each function's own reads and calls, with what has a value by then.
        let all: Vec<FnId> = self.reached().collect();
        let mut does: Vec<Vec<(FnId, Rc<Vars>)>> = vec![vec![]; self.graph.len()];
        let mut open: Vec<Bits> = vec![Bits::default(); self.graph.len()];
        for &f in &all {
            let (calls, reads) = (&mut does[f as usize], &mut open[f as usize]);
            let mut last: FxHashMap<FnId, Rc<Vars>> = Default::default();
            self.walk(f, |x, now| match x {
                Does::Reads(g) => {
                    if !now.contains(&g) {
                        reads.add(g);
                    }
                }
                // Another call where at least as much has a value adds nothing.
                Does::Calls(g) => {
                    if !last.get(&g).is_some_and(|x| x.iter().all(|v| now.contains(v))) {
                        last.insert(g, now.clone());
                        calls.push((g, now.clone()));
                    }
                }
            });
        }
        let mut waits = vec![true; self.graph.len()];
        let mut work: std::collections::VecDeque<FnId> = all.iter().copied().collect();
        while let Some(f) = work.pop_front() {
            waits[f as usize] = false;
            let mut mine = std::mem::take(&mut open[f as usize]);
            let mut grew = false;
            for (g, now) in &does[f as usize] {
                grew |= *g != f && mine.take(&open[*g as usize], now);
            }
            open[f as usize] = mine;
            if grew {
                for &g in &self.callers[f as usize] {
                    if !std::mem::replace(&mut waits[g as usize], true) {
                        work.push_back(g);
                    }
                }
            }
        }
        let info = &self.a.p.globals;
        let mut out = Vars::default();
        let roots = all.iter().copied().filter(|&f| f == self.main || self.a.p.fns[f as usize].once);
        for f in roots {
            let scope = self.code(f).scope;
            out.extend((0..info.len() as u32).filter(|&g| info[g as usize].declared && info[g as usize].scope == scope && open[f as usize].has(g)));
            if f == self.main {
                continue;
            }
            // What it has given away may run later, with whatever has no value once it returns, or throws.
            let mut ready = (*self.sure[f as usize]).clone();
            if self.caught[f as usize] {
                ready.clear();
                for &v in &self.code(f).b(0).insts {
                    match *self.code(f).op(v) {
                        Op::InitGlobal(g) => drop(ready.insert(g)),
                        Op::Closure(_) | Op::Hoist(_) | Op::Param(_) | Op::This | Op::Capture(_) | Op::Undef | Op::Num(_) | Op::Str(_) | Op::Sym(_) | Op::Null | Op::Bool(_) | Op::Builtin(_) => {}
                        _ => break,
                    }
                }
            }
            for &h in all.iter().filter(|&&h| h != f) {
                let reads = self.code(h).insts.iter().filter_map(|i| if let Op::GetGlobal(g) = i.op { Some(g) } else { None });
                out.extend(reads.filter(|g| info[*g as usize].declared && info[*g as usize].scope == scope && !ready.contains(g)));
            }
        }
        out
    }
}
