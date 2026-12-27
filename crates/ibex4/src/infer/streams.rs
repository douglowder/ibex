//! Async generators and `for await`: who asks for something, what they send, and what they get.

use super::*;
use ibex4_abi::{GO, RETURN, THROW};
use std::sync::Arc;

impl Infer {
    /// Is this always an async generator's object? A loop needs no promise for what one of those gives.
    pub fn streams(&self, t: &Ty) -> bool {
        t.only(OBJ) && !t.objs.any() && !t.objs.list().is_empty() && t.objs.list().iter().all(|&o| matches!(self.obj(o).kind, OKind::Stream(_)))
    }
    fn halves(&self, o: Obj) -> Option<Arc<Gen>> {
        if let OKind::Stream(g) = self.obj(o).kind { self.p.fns[g as usize].halves.clone() } else { None }
    }
    /// Adds to what a name stands for that nothing is stored under.
    fn label(&mut self, o: Obj, name: Atom, t: &Ty) {
        let mut c = std::mem::take(&mut self.objs[o as usize].props.entry(name).or_default().cell);
        self.grow(&mut c, t);
        self.objs[o as usize].props[&name].cell = c;
    }
    /// The runtime goes on with a function once it has what the function waits for. `Sent` knows better than the
    /// parameter what that is.
    pub(super) fn park(&mut self, f: FnId, frame: &Ty, n: Atom, t: &Ty) {
        for &o in frame.objs.list() {
            self.label(o, n, t);
        }
        self.fns[f as usize].escapes = true;
        self.give(f, 1, &Ty::any().join(&t.keep(EMPTY)), &Ty::none());
        self.give(f, 2, &Ty::num(Num::ints(1.0, 2.0)), &Ty::none());
    }
    /// Somebody asks async generators to go on. A loop sends nothing with that.
    fn ask(&mut self, t: &Ty, how: i32, sent: Option<&Ty>, r: Reader) {
        for &o in t.objs.list() {
            let OKind::Stream(g) = self.obj(o).kind else { continue };
            self.fns[g as usize].escapes = true;
            self.call_fn(g, &Ty::kinds(UNDEF), &[Ty::obj(o), Ty::any(), Ty::num(Num::constant(how as f64))], r);
            if let Some(t) = sent {
                self.label(o, self.halves(o).unwrap().names[3], t);
            }
        }
    }
    /// The rules for the instructions that the two halves of such functions are made of.
    pub(super) fn stream(&mut self, op: &Op, a: &[Ty], r: Reader) -> Ty {
        let (f, v, _) = r;
        match *op {
            Op::Ask(n, ends) => {
                let got = if self.streams(&a[1]) {
                    self.ask(&a[1], if ends { RETURN } else { GO }, None, r);
                    // Being over is told by a value that no program has.
                    a[1].objs.list().iter().fold(Ty::kinds(EMPTY), |t, &o| t.join(&self.take(o, self.halves(o).unwrap().value(), r)))
                } else {
                    let p = self.ask_library(if ends { "$asyncLeave" } else { "$asyncAsk" }, &a[1..], r);
                    self.settled(&p, r)
                };
                self.park(f, &a[0], n, &got);
                Ty::none()
            }
            Op::Answer(over) => {
                for &o in a[0].objs.list() {
                    let h = self.halves(o).unwrap();
                    if !over {
                        self.label(o, h.value(), &a[1]);
                    }
                    // Only those who called a method get an object with it.
                    if self.take(o, h.names[3], r).is_none() {
                        continue;
                    }
                    let made = self.at(f, v, 0, OKind::Literal);
                    for (n, t) in [("value", a[1].clone()), ("done", Ty::boolean(over))] {
                        let n = self.atom(n);
                        self.born(made, n);
                        self.put(made, n, &t);
                    }
                    self.label(o, h.result(), &Ty::obj(made));
                }
                Ty::none()
            }
            Op::Refuse => {
                self.raise(&a[1]);
                Ty::none()
            }
            Op::Asked => Ty::kinds(BOOL),
            Op::FirstMode => {
                let mut c = std::mem::take(&mut self.fns[f as usize].params[2]);
                Self::note(&mut c, r);
                let n = c.ty.num.clone();
                self.fns[f as usize].params[2] = c;
                Ty::num(Num { hi: n.hi.min(0.0), ..n })
            }
            Op::First(n) | Op::Got(n) => a[0].objs.list().iter().fold(Ty::kinds(UNDEF), |t, &o| t.join(&self.take(o, n, r))),
            _ => unreachable!(),
        }
    }
    fn ask_library(&mut self, name: &str, a: &[Ty], r: Reader) -> Ty {
        if a.iter().any(|t| t.is_none()) {
            return Ty::none();
        }
        let g = self.library(r, name);
        self.call_fn(g, &Ty::kinds(UNDEF), a, r)
    }
    /// The rules for the built-ins that `for await` uses, and for an async generator's methods.
    pub(super) fn stream_builtin(&mut self, name: &str, this: &Ty, a: &[Ty], r: Reader) -> Option<Ty> {
        let given = if name.starts_with("%async") { self.in_any_case(a, r) } else { a.to_vec() };
        let a = &given[..];
        let first = a.first().cloned().unwrap_or(Ty::kinds(UNDEF));
        Some(match name {
            "AsyncGenerator#next" | "AsyncGenerator#throw" | "AsyncGenerator#return" => {
                let (m, how) = match name.rsplit('#').next().unwrap() {
                    "next" => ("next", GO),
                    "throw" => ("throw", THROW),
                    _ => ("return", RETURN),
                };
                if this.objs.any() {
                    return Some(self.unsupported(r.0, r.1, &format!("`{m}` of an async generator, on something else")));
                }
                self.ask(this, how, Some(&first), r);
                let p = self.at(r.0, r.1, 0, OKind::Promise);
                for &o in this.objs.list() {
                    let Some(h) = self.halves(o) else { continue };
                    let t = self.take(o, h.result(), r);
                    self.elem_write(p, &t);
                }
                Ty::obj(p)
            }
            "%asyncItself" => self.only_objs(this, |a, o| matches!(a.obj(o).kind, OKind::Stream(_))).keep(OBJ),
            "%asyncIterator" => {
                let mut t = if first.only(OBJ) { Ty::none() } else { Ty::kinds(UNDEF) };
                for &o in first.objs.list() {
                    t = t.join(&match self.obj(o).kind {
                        OKind::Stream(_) => Ty::obj(self.single(OKind::Builtin(Bi::find("%asyncItself").unwrap()))),
                        _ if self.is_ours(o) => self.obj_prop(o, self.p.async_iterator.unwrap(), o, r),
                        _ => Ty::kinds(UNDEF),
                    });
                }
                t
            }
            "%async" if self.streams(&first) => first,
            "%async" => self.ask_library("$async", &a[..1], r),
            "%asyncOver" if self.streams(&first) => Ty::kinds(BOOL),
            "%asyncItem" if self.streams(&first) => a[1].drop(EMPTY),
            "%asyncChecked" if self.streams(&first) => Ty::kinds(UNDEF),
            "%asyncOver" | "%asyncItem" | "%asyncChecked" => self.ask_library(&format!("${}", &name[1..]), &a[1..2], r),
            "%asyncCloses" if self.streams(&first) => Ty::boolean(true),
            "%asyncCloses" => self.ask_library("$asyncCloses", &a[..1], r),
            // An iterator for a value of the language's own.
            "%walk" => {
                let mut out = Ty::none();
                for &o in first.objs.list() {
                    out = out.join(&match self.obj(o).kind {
                        OKind::Iter | OKind::Generator(_) => Ty::obj(o),
                        k @ (OKind::Array | OKind::Typed(_) | OKind::Set | OKind::Map) => self.iterator(o, if k == OKind::Map { 2 } else { 0 }, r),
                        _ => continue,
                    });
                }
                if first.may(STR) {
                    let it = self.at(r.0, r.1, 8, OKind::Iter);
                    if self.obj(it).over.is_empty() {
                        self.objs[it as usize].over.push((NO_OBJ, 0));
                    }
                    self.elem_write(it, &Ty::string());
                    out = out.join(&Ty::obj(it));
                }
                out
            }
            // Ends an iteration. Only a generator has something to say about that.
            "%stop" => {
                let mut out = Ty::none();
                for &o in first.objs.list() {
                    let OKind::Generator(g) = self.obj(o).kind else {
                        out = out.join(&Ty::kinds(NULL));
                        continue;
                    };
                    let t = Ty::obj(o);
                    self.enter_from_runtime(&t, 2);
                    let done = self.advance(&t, &Ty::kinds(UNDEF), 2, r);
                    let h = self.p.fns[g as usize].halves.clone().unwrap();
                    let x = self.take(o, h.value(), r).join(&self.take(o, h.result(), r));
                    let made = self.at(r.0, r.1, 0, OKind::Literal);
                    for (n, t) in [("value", x), ("done", done)] {
                        let n = self.atom(n);
                        self.born(made, n);
                        self.put(made, n, &t);
                    }
                    out = out.join(&Ty::obj(made));
                }
                out
            }
            _ => return None,
        })
    }
}
