//! What the instances of built-in classes inherit from, such as `Object.prototype`. No program can change any of it, so
//! what's there is known.
//!
//! @ref LLP 0038#4-values-and-objects — a prototype is an object like any other

use super::*;
use ibex4_abi as abi;

impl Infer {
    pub(super) fn standard(&mut self, class: &str) -> Ty {
        self.builtin(Bi::prototype(class).unwrap())
    }
    /// This is an array too.
    pub fn is_array_prototype(&self, o: Obj) -> bool {
        matches!(self.obj(o).kind, OKind::Standard(b) if b.standard() == Some("Array"))
    }
    /// What it has under a name.
    pub(super) fn of_standard(&mut self, b: Bi, name: Atom, r: Reader) -> Ty {
        let (class, n) = (b.standard().unwrap(), self.p.atoms.get(name).to_string());
        let family = abi::family(class);
        if Some(name) == self.p.tag {
            return if family == "Typed" { Ty::kinds(UNDEF) } else { self.tag_of(family) };
        }
        if self.is_symbol(name) {
            return self.method(family, name).unwrap_or(Ty::kinds(UNDEF));
        }
        match &*n {
            "constructor" => self.builtin(Bi::find(class).unwrap()),
            "name" if family == "Error" => Ty::str(self.atom(class)),
            "message" if family == "Error" => Ty::str(self.atom("")),
            "length" if matches!(class, "Array" | "String") => Ty::num(Num::constant(0.0)),
            "BYTES_PER_ELEMENT" if family == "Typed" => Ty::num(Num::constant(constant_of(class, &n).unwrap())),
            _ if let Some(t) = self.method(family, name) => t,
            _ if abi::VALUES.contains(&&*n) && !abi::OWN.iter().any(|(c, all)| *c == family && all.split(' ').any(|x| x == n)) => Ty::kinds(UNDEF),
            _ if abi::VALUES.contains(&&*n) || abi::ABOUT_BYTES.contains(&&*n) && family == "ArrayBuffer" => self.doubt(r, format!("`{class}.prototype.{n}`")),
            _ => self.member(family, name, r),
        }
    }
    /// `Object.getPrototypeOf`.
    pub(super) fn prototype_of(&mut self, t: &Ty, r: Reader) -> Ty {
        if t.objs.any() {
            return self.unsupported(r.0, r.1, "the prototype of something that can be anything");
        }
        let mut out = Ty::none();
        for (kind, class) in [(STR, "String"), (NUM, "Number"), (SYM, "Symbol"), (BOOL, "Boolean")] {
            if t.may(kind) {
                out = out.join(&self.standard(class));
            }
        }
        for &o in t.objs.list() {
            let up = self.climb(o, r);
            for p in up.objs {
                out = out.join(&self.shown(p));
            }
            if up.ends {
                out = out.join(&Ty::kinds(NULL));
            }
            if up.usual {
                out = out.join(&self.usual(o));
            }
        }
        out
    }
    /// What the program gets for something that an object inherits from. A class that takes the place of a built-in one for
    /// others to extend isn't to be seen.
    fn shown(&mut self, p: Obj) -> Ty {
        let base = |a: &Self, c: u32| Some(a.p.classes[c as usize].native as usize).filter(|&n| n > 0).map(|n| abi::NATIVE[n - 1]).filter(|n| abi::is_base(n));
        match self.obj(p).kind {
            OKind::Class(c) if let Some(n) = base(self, c) => self.builtin(Bi::find(n).unwrap()),
            OKind::Proto(c) if let Some(n) = base(self, c) => self.standard(n),
            OKind::Proto(c) => {
                self.value(c);
                Ty::obj(p)
            }
            _ => Ty::obj(p),
        }
    }
    /// What an object inherits from that has nothing from the program there. The runtime stops the program where this is
    /// nothing.
    fn usual(&mut self, o: Obj) -> Ty {
        let class = match self.obj(o).kind {
            OKind::Function(f) if self.p.fns[f as usize].sort != abi::FN_PLAIN && !self.is_bound(o) => return Ty::none(),
            OKind::Class(c) if let &[p] = self.parents[c as usize].ty.objs.list() => return self.shown(p),
            OKind::Builtin(b) if b.typed().is_some() => return Ty::none(),
            OKind::Builtin(b) if error_kind(b).is_some_and(|k| k > 0) => return self.builtin(Bi::find("Error").unwrap()),
            OKind::Function(_) | OKind::Class(_) | OKind::Builtin(_) => "Function",
            OKind::Proto(c) => self.error_of(c).map_or("Object", |k| abi::ERRORS[k as usize]),
            OKind::Error => return abi::ERRORS.iter().fold(Ty::none(), |t, n| t.join(&self.standard(n))),
            OKind::Standard(b) => match b.standard().unwrap() {
                "Object" => return Ty::kinds(NULL),
                n if abi::family(n) == "Typed" => return Ty::none(),
                n if n != "Error" && abi::family(n) == "Error" => "Error",
                _ => "Object",
            },
            OKind::Typed(k) => abi::TYPED_NAMES[k as usize],
            OKind::Buffer => "ArrayBuffer",
            OKind::Array => "Array",
            OKind::Map => "Map",
            OKind::Set => "Set",
            OKind::WeakMap => "WeakMap",
            OKind::WeakSet => "WeakSet",
            OKind::Promise => "Promise",
            OKind::Regex => "RegExp",
            OKind::Iter | OKind::Generator(_) | OKind::Stream(_) => return Ty::none(),
            _ => "Object",
        };
        self.standard(class)
    }
}
