//! What the runtime compares parsed JSON with before the program puts it into its own objects: see `infer/adopt.rs`.

use super::*;
use crate::layout::Root;
use abi::adopt as how;

/// Types go into the image once each, and refer to roles by number, since those can be part of each other.
struct Types<'a> {
    a: &'a Infer,
    l: &'a Layout,
    im: &'a mut Image,
}
/// Puts all types into the image, if anything is checked.
pub(super) fn types(a: &Infer, l: &Layout, im: &mut Image) -> Result<u32, String> {
    let mut out = Types { a, l, im };
    let mut words = vec![];
    for (c, others, props) in a.checked_types() {
        // The runtime knows an object's class by what it inherits from.
        if a.all_made(c).iter().any(|&o| l.root(a, o) != Root::Class(c)) {
            return Err(format!("{}: making objects of such a class from parsed JSON isn't supported yet", a.p.at(out.im.checks[0])));
        }
        let above = out.im.object(Fixed::Proto(c), shape::PLAIN, 16);
        words.extend([above, out.fields(&others, &props)]);
    }
    if words.is_empty() {
        return Ok(0);
    }
    words.insert(0, words.len() as u32 / 2);
    for x in &a.adopt.roles {
        let o = a.obj(x.o);
        let props: Vec<(Atom, Ty)> = o.props.iter().filter(|(_, p)| p.exists).map(|(&n, p)| (n, p.cell.ty.clone())).collect();
        words.push(if x.list { out.one(&o.elem.ty) } else { out.fields(&o.elem.ty, &props) });
    }
    Ok(out.put(words))
}
impl Types<'_> {
    fn put(&mut self, words: Vec<u32>) -> u32 {
        self.im.raw(words.iter().flat_map(|w| w.to_le_bytes()).collect())
    }
    fn fields(&mut self, others: &Ty, props: &[(Atom, Ty)]) -> u32 {
        // Symbols and private names are never in a text.
        let props = props.iter().filter(|p| !self.a.is_unlisted(p.0));
        let mut list: Vec<(u32, u32)> = props.map(|(n, t)| (self.im.atom(&self.a.p.atoms, self.l, *n), self.one(t))).collect();
        list.sort();
        let head = [self.one(others), list.len() as u32];
        self.put(head.into_iter().chain(list.into_iter().flat_map(|x| [x.0, x.1])).collect())
    }
    fn one(&mut self, t: &Ty) -> u32 {
        let a = self.a;
        let list = |o: Obj| a.obj(o).kind == OKind::Array;
        let role = |of: bool| a.adopt.roles.iter().position(|x| x.list == of && t.objs.list().contains(&x.o)).map_or(0, |i| i as u32 + 1);
        let any = |f: &dyn Fn(Obj) -> bool| t.objs.list().iter().any(|&o| f(o));
        let texts = if t.may(STR) && !t.strs.any() { t.strs.list() } else { &[] };
        let kinds = t.k as u32
            | if any(&|o| !a.is_parsed(o) && !list(o)) { how::OWN } else { 0 }
            | if any(&|o| a.is_data(o) && !list(o)) { how::DATA } else { 0 }
            | if any(&|o| a.is_data(o) && list(o)) { how::LISTS } else { 0 }
            | (texts.len() as u32) << how::TEXTS;
        let texts: Vec<u32> = texts.iter().map(|&n| self.im.atom(&a.p.atoms, self.l, n)).collect();
        self.put([kinds, role(false), role(true)].into_iter().chain(texts).collect())
    }
}
impl Low<'_> {
    /// Runs `store`, which puts a value into an object, after the runtime has checked it. If the value comes from a JSON
    /// text, it may have to be replaced: the program knows some texts by their addresses.
    pub(super) fn checked(&mut self, v: V, [base, key, val]: [V; 3], store: impl FnOnce(&mut Self)) {
        let at = (self.f, v);
        if !self.a.adopt.stores.contains(&at) {
            self.stay(v, base, val);
            return store(self);
        }
        self.im.checks.push(self.pos);
        let list = [base, key, val].map(|x| self.raw(x));
        let old = self.val[val as usize];
        let x = self.rt(Rt::adopt, &list);
        if old != NONE {
            self.val[val as usize] = self.conv(x, self.out.rep(old));
        }
        store(self);
        self.val[val as usize] = old;
    }
    /// Has the runtime check that one parsed object doesn't get into another, if it could.
    pub(super) fn stay(&mut self, v: V, base: V, val: V) {
        if self.a.adopt.moves.contains(&(self.f, v)) {
            let lists = self.objs(val).iter().any(|&o| self.a.is_parsed(o) && self.a.obj(o).kind == OKind::Array);
            let (to, x, lists) = (self.raw(base), self.raw(val), self.i(lists as i64));
            self.rt(Rt::stay, &[to, x, lists]);
        }
    }
}
