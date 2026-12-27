//! What turning an object into a text or a number does. `x + y` may run any `toString` or `valueOf` of what both can be,
//! and there can be a great many of such places. So it's worked out once for each object, by an instruction of a function
//! that nobody calls. Everything that turns the object into something reads what's found there.

use super::*;

/// What's known of one object.
pub(super) struct Turn {
    of: Obj,
    /// The symbols that it can turn into, which name a property.
    ty: Ty,
    /// It runs some of the program.
    runs: bool,
    readers: Vec<Reader>,
}

impl Infer {
    /// Runs the methods that turn an object into a primitive.
    pub(super) fn coerce(&mut self, t: &Ty, r: Reader) {
        self.convert(t, r);
    }
    /// The same for a property's name. What it can be then also has the symbols that an object can turn into.
    pub(super) fn key(&mut self, k: &Ty, r: Reader) -> Ty {
        k.join(&self.convert(k, r))
    }
    /// Gives only the symbols.
    fn convert(&mut self, t: &Ty, r: Reader) -> Ty {
        if !self.p.coercions && !self.p.conversions {
            return Ty::none();
        }
        let mut out = Ty::none();
        for &o in t.objs.list() {
            let v = match self.turns.get(&o) {
                Some(&v) => v,
                None => self.new_turn(o, r),
            };
            let x = &mut self.turned[v as usize];
            if let Err(at) = x.readers.binary_search(&r) {
                x.readers.insert(at, r);
            }
            if x.runs {
                self.ran = true;
                self.calls_back.extend(&self.within);
            }
            if !x.ty.is_none() {
                out = out.join(&x.ty);
            }
            if let Some(all) = self.stops.get(&(self.turner, v)).cloned() {
                all.iter().for_each(|x| drop(self.unsupported(r.0, r.1, &x.1)));
            }
        }
        out
    }
    fn new_turn(&mut self, of: Obj, r: Reader) -> V {
        let pos = self.p.fns[r.0 as usize].insts[r.1 as usize].pos;
        let g = &mut self.p.fns[self.turner as usize];
        let v = g.push(0, Op::Undef, &[], Rep::None, pos);
        let x = &mut self.fns[self.turner as usize];
        x.vals.push(Ty::none());
        x.block_of.push(0);
        self.turned.push(Turn { of, ty: Ty::none(), runs: false, readers: vec![] });
        self.turns.insert(of, v);
        self.queue(Work::Inst(self.turner, v, ALL));
        v
    }
    /// Adds the function that has an instruction for each object.
    pub(super) fn start_turns(&mut self) {
        let x = &mut self.fns[self.turner as usize];
        (x.live, x.pending, x.part_of) = (vec![true], vec![1], vec![ALL]);
    }
    /// Works out what turning one object into something does.
    pub(super) fn turn(&mut self, v: V) {
        let (o, r, stops) = (self.turned[v as usize].of, (self.turner, v, ALL), self.stops.len());
        self.ran = false;
        // The text of a list is made from those of its elements, and the text of an error from these.
        let mut parts = if self.obj(o).kind == OKind::Array { self.elems(o, r) } else { Ty::none() };
        if self.obj(o).error {
            for name in ["name", "message"].map(|n| self.p.atoms.find(n)).into_iter().flatten() {
                parts = parts.join(&self.given(o, name, r));
            }
        }
        let mut out = self.convert(&parts, r);
        for name in ["valueOf", "toString"].map(|n| self.p.atoms.find(n)).into_iter().flatten() {
            let f = self.given(o, name, r);
            out = out.join(&self.call_from_runtime(&f, &Ty::obj(o), &[], r).keep(SYM));
        }
        self.read_tags(&Ty::obj(o), r);
        let (runs, x) = (self.ran, &mut self.turned[v as usize]);
        let new = x.ty.join(&out);
        if new != x.ty || runs && !x.runs || self.stops.len() != stops {
            (x.ty, x.runs) = (new, runs || x.runs);
            let all = x.readers.clone();
            self.changed.get_or_insert((r.0, v));
            self.wake(all);
        }
    }
    /// Notes for each instruction which functions it can run by turning something into a text or a number.
    pub(super) fn note_turns(&mut self) {
        for v in 0..self.turned.len() as V {
            let Some(calls) = self.callees.get(&(self.turner, v)).cloned() else { continue };
            let (mut seen, mut work): (FxHashSet<V>, _) = (Default::default(), vec![v]);
            while let Some(t) = work.pop() {
                if !seen.insert(t) {
                    continue;
                }
                for &(f, w, _) in &self.turned[t as usize].readers {
                    if f == self.turner {
                        work.push(w);
                        continue;
                    }
                    for &g in &calls {
                        if self.met.insert((g, (f, w))) {
                            self.callees.entry((f, w)).or_default().push(g);
                        }
                    }
                }
            }
        }
    }
}
