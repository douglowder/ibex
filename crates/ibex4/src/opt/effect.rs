//! What running an instruction can change, as far as compiled code can tell.

use crate::builtins::Bi;
use crate::image::Image;
use crate::infer::Infer;
use crate::ir::*;
use crate::rtsig::Rt;
use rustc_hash::FxHashSet;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Effect {
    /// Any memory at all.
    pub all: bool,
    /// The lengths, storage and elements of any array.
    pub arrays: bool,
    pub some: FxHashSet<Alias>,
    /// Can the collector run?
    pub collects: bool,
}
impl Effect {
    pub fn changes(&self, a: Alias) -> bool {
        a != Alias::Frozen && (self.all || self.arrays && matches!(a, Alias::ArrLen(_) | Alias::ArrStore(_) | Alias::Elem(_)) || self.some.contains(&a) || self.fields(a))
    }
    fn fields(&self, a: Alias) -> bool {
        match a {
            Alias::Field(_) => self.some.contains(&Alias::Fields),
            Alias::Fields => self.some.iter().any(|&x| x.meets(a)),
            _ => false,
        }
    }
    pub fn nothing(&self) -> bool {
        !self.all && !self.arrays && self.some.is_empty()
    }
    pub fn add(&mut self, o: &Effect) {
        self.all |= o.all;
        self.arrays |= o.arrays;
        self.collects |= o.collects;
        self.some.extend(o.some.iter().copied());
    }
}

/// What the optimizer knows about the whole program.
pub struct Facts<'a> {
    pub im: &'a Image,
    /// Functions in the order to work on them: callees first. Functions that call each other are together.
    pub order: Vec<Vec<FnId>>,
    /// What calling each function can change.
    pub effects: Vec<Effect>,
    /// Can turning an object into a string or a number run the program's code?
    coercions: bool,
    /// Can reading a property?
    accessors: bool,
    /// Can stepping an iterator?
    generators: bool,
    /// Built-ins that call functions of the program.
    calls_back: FxHashSet<Bi>,
}
impl Facts<'_> {
    pub fn new<'a>(a: &Infer, im: &'a Image, fns: &[Option<Func>]) -> Facts<'a> {
        let everything = Effect { all: true, collects: true, ..Default::default() };
        Facts {
            im,
            order: groups(fns),
            effects: vec![everything; fns.len()],
            coercions: a.p.coercions,
            accessors: a.has_accessors(),
            generators: a.p.fns.iter().any(|f| f.halves.is_some()),
            calls_back: a.calls_back.clone(),
        }
    }
    /// Works out what a finished group of functions can change.
    pub fn learn(&mut self, group: &[FnId], fns: &[Option<Func>]) {
        group.iter().for_each(|&g| self.effects[g as usize] = Effect::default());
        loop {
            let mut same = true;
            for &g in group {
                let f = fns[g as usize].as_ref().unwrap();
                let mut e = Effect::default();
                if f.recursive {
                    // It can run out of stack.
                    e.some.insert(Alias::Vm);
                }
                for b in f.rpo() {
                    for &v in &f.b(b).insts {
                        // Nothing outside knows of an object that this function made.
                        if matches!(f.op(v), Op::St(..) | Op::StX(..)) && matches!(f.op(root(f, f.args(v)[0])), Op::Alloc(_)) {
                            continue;
                        }
                        e.add(&self.of(f, v));
                    }
                }
                same &= e == self.effects[g as usize];
                self.effects[g as usize] = e;
            }
            if same {
                return;
            }
        }
    }

    pub fn of(&self, f: &Func, v: V) -> Effect {
        let mut e = Effect::default();
        match f.op(v) {
            Op::St(m, _, a) => {
                e.some.insert(*a);
                // The length and the storage of an array are written together.
                if let (Mt::D, Alias::ArrLen(c)) = (m, a) {
                    e.some.insert(Alias::ArrStore(*c));
                }
            }
            Op::StX(_, a) => drop(e.some.insert(*a)),
            Op::Alloc(_) | Op::Short(_) => e.collects = true,
            Op::Char => e.collects = !super::narrow(f, f.args(v)[0]),
            Op::Join => {
                // Text can become too long.
                e.collects = true;
                e.some.insert(Alias::Vm);
            }
            Op::Poll => return self.of_rt(Rt::interrupt, f, &[]),
            Op::CallFn(g) => return self.effects[*g as usize].clone(),
            Op::CallRt(r) => return self.of_rt(*r, f, f.args(v)),
            _ => {}
        }
        e
    }
    fn of_rt(&self, r: Rt, f: &Func, a: &[V]) -> Effect {
        let mut e = Effect { collects: r.has('g'), ..Default::default() };
        if r.has('t') {
            // The exception is left there for whoever catches it.
            e.some.insert(Alias::Vm);
        }
        match r {
            Rt::to_number | Rt::to_str | Rt::plus_str | Rt::add | Rt::compare | Rt::loose_eq => e.all = self.coercions,
            Rt::get_prop | Rt::get_elem | Rt::get_any => e.all = self.accessors || self.coercions,
            Rt::get_here | Rt::elem_here | Rt::any_here => {
                e.all = self.accessors || self.coercions;
                // What the place remembers.
                e.some.insert(Alias::Meta);
            }
            Rt::get_private => e.all = self.accessors,
            Rt::has | Rt::count | Rt::instance_of | Rt::arr_join => e.all = self.coercions,
            Rt::keys => {
                e.all = self.coercions;
                e.some.insert(Alias::Vm);
            }
            // Only the values ask getters, not the names.
            Rt::list => e.all = self.accessors && f.int(a[1]) != Some(0),
            // `lastIndex` can be an object.
            Rt::regex_test | Rt::regex_spots | Rt::regex_put => {
                e.all = self.coercions;
                e.some.insert(Alias::Last);
            }
            Rt::iter_step => {
                e.all = self.generators;
                e.some.insert(Alias::Iter);
            }
            Rt::arr_grow | Rt::arr_shift | Rt::arr_splice | Rt::arr_add | Rt::arr_append | Rt::arr_reverse | Rt::arr_trim | Rt::arr_sort | Rt::typed_move => e.arrays = true,
            Rt::typed_set => (e.arrays, e.all) = (true, self.coercions || self.accessors),
            Rt::arr_push_all => {
                (e.arrays, e.all) = (true, self.generators);
                e.some.insert(Alias::Iter);
            }
            Rt::map_add | Rt::dict_put => e.some.extend([Alias::Keys, Alias::Entry]),
            Rt::park | Rt::settle | Rt::resolve | Rt::wake | Rt::stream_take => e.some.extend([Alias::Promise, Alias::Jobs]),
            Rt::now | Rt::interrupt => {}
            Rt::builtin => {
                e.all = !f.int(a[0]).is_some_and(|b| self.quiet(Bi(b as u16)));
                // Methods of texts also take regular expressions.
                e.some.insert(Alias::Last);
            }
            r => e.all = r.has('w') && !r.has('x'),
        }
        e
    }
    /// Is this a built-in that only computes something new from its arguments?
    fn quiet(&self, b: Bi) -> bool {
        let n = b.name();
        // Compiled code never looks into weak tables itself.
        if n.starts_with("WeakMap#") || n.starts_with("WeakSet#") {
            return true;
        }
        !self.coercions && !self.calls_back.contains(&b) && (["String", "Number", "Math.", "Date.", "performance."].iter().any(|p| n.starts_with(p)) || matches!(n, "isNaN" | "isFinite" | "parseInt" | "parseFloat"))
    }
}

/// In a program that checks itself: tells the runtime which calls run none of the program, as far as is known here. It
/// stops if one does.
pub fn mark(a: &Infer, im: &Image, fns: &mut [Option<Func>]) {
    let mut facts = Facts::new(a, im, fns);
    // Methods of the language's own classes run then, but nobody notices.
    facts.coercions |= a.p.conversions;
    for f in fns.iter_mut().flatten() {
        for b in f.rpo() {
            for v in std::mem::take(&mut f.bm(b).insts) {
                let quiet = if let Op::CallRt(r) = f.op(v) { Some(*r).filter(|r| r.has('g') && !facts.of(f, v).all) } else { None };
                let note = |f: &mut Func, n: i64| {
                    let pos = f.insts[v as usize].pos;
                    let (vm, n) = (f.push(b, Op::VmPtr(0), &[], Rep::Ptr, pos), f.push(b, Op::I(n), &[], Rep::I32, pos));
                    f.push(b, Op::St(Mt::W, ibex4_abi::vm::QUIET as i32, Alias::Vm), &[vm, n], Rep::None, pos);
                };
                if let Some(r) = quiet {
                    note(f, r as i64 + 1);
                }
                f.bm(b).insts.push(v);
                if quiet.is_some() {
                    note(f, 0);
                }
            }
        }
    }
}

/// The value an address was computed from.
pub fn root(f: &Func, mut p: V) -> V {
    while let Op::AK(Alu::Add, _) | Op::PtrOf | Op::RefOf = f.op(p) {
        p = f.args(p)[0];
    }
    p
}

/// Splits the functions into groups that call each other, callees first.
fn groups(fns: &[Option<Func>]) -> Vec<Vec<FnId>> {
    let n = fns.len();
    let calls: Vec<Vec<FnId>> = fns
        .iter()
        .map(|f| match f {
            Some(f) => {
                let mut c: Vec<FnId> = f.blocks.iter().flat_map(|b| &b.insts).filter_map(|&v| if let Op::CallFn(g) = f.op(v) { Some(*g) } else { None }).collect();
                c.sort();
                c.dedup();
                c
            }
            None => vec![],
        })
        .collect();
    // Tarjan's algorithm, without recursion.
    let (mut index, mut low, mut on) = (vec![u32::MAX; n], vec![0; n], vec![false; n]);
    let (mut stack, mut out, mut t) = (vec![], vec![], 0);
    for s in 0..n {
        if fns[s].is_none() || index[s] != u32::MAX {
            continue;
        }
        let mut work = vec![(s, 0)];
        while let Some(&mut (v, ref mut i)) = work.last_mut() {
            if *i == 0 && index[v] == u32::MAX {
                index[v] = t;
                low[v] = t;
                t += 1;
                stack.push(v);
                on[v] = true;
            }
            if let Some(&w) = calls[v].get(*i) {
                *i += 1;
                let w = w as usize;
                if index[w] == u32::MAX {
                    work.push((w, 0));
                } else if on[w] {
                    low[v] = low[v].min(index[w]);
                }
                continue;
            }
            work.pop();
            if let Some(&(p, _)) = work.last() {
                low[p] = low[p].min(low[v]);
            }
            if low[v] == index[v] {
                let mut group = vec![];
                loop {
                    let w = stack.pop().unwrap();
                    on[w] = false;
                    group.push(w as FnId);
                    if w == v {
                        break;
                    }
                }
                group.sort();
                out.push(group);
            }
        }
    }
    out
}
