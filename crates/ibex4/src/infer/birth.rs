//! The properties that all objects of a class have from the start.

use super::*;
use crate::front::{Birth, Event};

/// A method that a constructor has called on an object that nothing else could see yet, and what the object got from then
/// on. If the class turns out to have another method there, nothing is certain about that.
pub struct Relied {
    o: Obj,
    name: Atom,
    /// The class whose own method was passed over with `super`.
    above: Option<u32>,
    method: FnId,
    from: Vec<Atom>,
}
#[derive(Default)]
struct Life {
    /// Properties of every object, each with whether it comes after some that only some objects have.
    given: Vec<(Atom, bool)>,
    /// What is read before it has a value.
    early: Vec<Atom>,
    /// Fields that take the place of what an error has. Only the runtime can tell where those are.
    replaced: Vec<Atom>,
    varies: bool,
    /// Methods that have been called, with how many properties there were, and those that are running.
    calls: Vec<(Atom, Option<u32>, FnId, usize)>,
    within: Vec<FnId>,
}

impl Infer {
    /// The abstract object for a class's instances, with the properties they're born with.
    pub(crate) fn instance(&mut self, c: u32, r: Reader) -> Obj {
        let new = self.find_single(OKind::Instance(c)).is_none();
        let o = self.single(OKind::Instance(c));
        if !new {
            return o;
        }
        self.objs[o as usize].site = (r.0, r.1);
        if self.p.classes[c as usize].plain {
            let above = self.p.above;
            self.born(o, above);
        } else {
            let proto = self.single(OKind::Proto(c));
            self.objs[o as usize].proto = Some(proto);
        }
        // A parent runs first. If it lets anything see the object, only its own properties are sure to be there.
        let mut chain = vec![c];
        while self.p.classes[*chain.last().unwrap() as usize].has_parent {
            let p = &self.parents[*chain.last().unwrap() as usize].ty;
            match p.objs.list() {
                &[p] => match self.obj(p).kind {
                    OKind::Class(p) => chain.push(p),
                    OKind::Builtin(b) => {
                        self.objs[o as usize].error = error_kind(b).is_some();
                        break;
                    }
                    _ => break,
                },
                _ => break,
            }
        }
        let [message, _, stack] = ERROR_PROPS.map(|n| self.atom(n));
        let error = self.obj(o).error;
        let fields = |n: Atom| error && chain.iter().any(|&c| self.p.classes[c as usize].fields.contains(&n));
        let mut life = Life { replaced: [message, stack].into_iter().filter(|&n| fields(n)).collect(), ..Life::default() };
        for c in chain.into_iter().rev() {
            let birth = self.p.classes[c as usize].birth.clone();
            if !self.live(o, &birth, c, &mut life) {
                break;
            }
        }
        // What the built-in class gives an error comes first, except what the program's own classes always assign.
        for n in ERROR_PROPS.iter().rev().filter(|_| error).collect::<Vec<_>>() {
            let a = self.atom(n);
            if *n == "stack" || !life.given.iter().any(|p| p.0 == a) {
                self.mark(o, a, false, false);
            }
        }
        for (name, above, method, at) in life.calls {
            self.relied.push(Relied { o, name, above, method, from: life.given[at..].iter().map(|p| p.0).collect() });
        }
        let mut after = false;
        for (n, late) in life.given {
            if late && !self.is_private(n) {
                self.late.push((o, n));
            }
            if after {
                self.after.push((o, n));
            }
            after |= error && n == message;
            self.born(o, n);
            self.objs[o as usize].props[&n].assigned = true;
        }
        o
    }
    /// Tells whether nothing else sees the object in the meantime. `c` is the class that the code belongs to.
    fn live(&self, o: Obj, birth: &Birth, c: u32, l: &mut Life) -> bool {
        for e in &birth.events {
            match *e {
                Event::Reads(n) => {
                    if !l.given.iter().any(|p| p.0 == n) {
                        l.early.push(n);
                    }
                }
                Event::Gives(n) => {
                    // What's read by then isn't there yet.
                    if l.early.contains(&n) || l.replaced.contains(&n) {
                        l.varies = true;
                    } else if !l.given.iter().any(|p| p.0 == n) {
                        l.given.push((n, l.varies));
                    }
                }
                Event::Varies => l.varies = true,
                Event::Calls { name, above, used } => {
                    let above = above.then_some(c);
                    // Another part of the object's life may have put a function there.
                    let own = l.given.iter().any(|p| p.0 == name) || l.varies;
                    let Some(g) = self.method_called(o, name, above).filter(|g| !own && !l.within.contains(g)) else { return false };
                    let Some(m) = self.p.births.get(&g).filter(|m| !(used && m.itself)).cloned() else { return false };
                    l.calls.push((name, above, g, l.given.len()));
                    l.within.push(g);
                    let clean = self.live(o, &m, self.class_of(g).0, l);
                    l.within.pop();
                    if !clean {
                        return false;
                    }
                }
            }
        }
        birth.clean
    }
    /// The method that an object inherits under a name, if it can only be one.
    fn method_called(&self, o: Obj, name: Atom, above: Option<u32>) -> Option<FnId> {
        let all = self.chain(o);
        let from = above.map_or(Some(0), |c| all.iter().position(|&p| self.obj(p).kind == OKind::Proto(c)))?;
        for &p in &all[from + 1..] {
            if self.is_open(p, name) {
                return None;
            }
            let Some(q) = self.obj(p).props.get(&name).filter(|q| q.exists || q.get.is_some() || q.set.is_some()) else { continue };
            return match q.cell.ty.objs.list() {
                &[f] if q.always && q.get.is_none() && q.set.is_none() && q.cell.ty.only(OBJ) => if let OKind::Function(g) = self.obj(f).kind { Some(g) } else { None },
                _ => None,
            };
        }
        None
    }
    /// Takes back what depended on a method that a class has no longer. Tells whether there was any.
    pub(super) fn keep_methods(&mut self) -> bool {
        let gone = |x: &Relied| self.method_called(x.o, x.name, x.above) != Some(x.method);
        let lost: Vec<(Obj, Atom)> = self.relied.iter().filter(|x| gone(x)).flat_map(|x| x.from.iter().map(|&n| (x.o, n))).filter(|(o, n)| self.obj(*o).props[n].born).collect();
        for &(o, n) in &lost {
            self.lose(o, n);
            let p = &mut self.objs[o as usize].props[&n];
            (p.born, p.behind) = (false, true);
        }
        !lost.is_empty()
    }
}
