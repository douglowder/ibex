//! What regular expressions match, as far as their patterns tell.

use super::*;
use ibex4_regex::{Flags, Problem, Regex};

/// What is known of a regular expression from its source.
#[derive(Clone, Debug, PartialEq)]
pub struct Pattern {
    pub source: Atom,
    pub flags: Flags,
    /// Which groups take part in every match.
    sure: Vec<bool>,
    /// How many characters every match has, if that's always the same.
    pub width: Option<usize>,
    names: Vec<(Atom, Vec<usize>)>,
}
/// Names of the properties that all regular expressions have and nothing can change.
const FIXED: [&str; 10] = ["source", "flags", "global", "ignoreCase", "multiline", "dotAll", "unicode", "unicodeSets", "sticky", "hasIndices"];

pub(super) fn fixed(name: &[u8]) -> bool {
    FIXED.iter().any(|n| n.as_bytes() == name)
}

impl Program {
    /// Reads a pattern. The error tells what's wrong with it.
    pub fn pattern(&mut self, source: Atom, flags: Atom) -> Result<Pattern, Problem> {
        let units = |s: &str| -> Vec<u16> { s.encode_utf16().collect() };
        let bad = || Problem::Wrong("Invalid regular expression flags".into());
        let flags = Flags::new(&units(&self.atoms.get(flags))).ok_or_else(bad)?;
        let text = self.atoms.get(source).to_string();
        let mut re = Regex::new(&units(&text), flags);
        if let (Err(Problem::Missing(_)), Some((short, long))) = (&re, crate::unicode::spell(&text, flags)) {
            Regex::new(&units(&short), flags)?;
            re = Regex::new(&units(&long), flags);
            let long = self.atoms.str(&long);
            self.spelled.insert((source, flags.bits()), long);
        }
        let re = re?;
        let names = re.names.iter().map(|(n, g)| (self.atoms.str(&String::from_utf16_lossy(n)), g.clone())).collect();
        Ok(Pattern { source, flags: re.flags, sure: re.sure, width: re.width, names })
    }
}

impl Program {
    /// The pattern without names of properties.
    pub fn spelled(&self, source: Atom, flags: Flags) -> Atom {
        self.spelled.get(&(source, flags.bits())).copied().unwrap_or(source)
    }
}

impl Infer {
    /// The regular expression that a literal or `new RegExp` gives. Without a pattern, it can be any.
    pub(super) fn regex(&mut self, r: Reader, p: Option<Pattern>) -> Ty {
        let o = self.at(r.0, r.1, 0, OKind::Regex);
        let new = match self.patterns.get(&o) {
            None => p,
            Some(old) if *old == p || old.is_none() => return Ty::obj(o),
            Some(_) => None,
        };
        self.patterns.insert(o, new);
        let readers = self.obj(o).elem.readers.clone();
        self.wake(readers);
        Ty::obj(o)
    }
    pub(super) fn new_regex(&mut self, args: &[Ty], r: Reader) -> Ty {
        let one = |t: Option<&Ty>, or: Atom| match t {
            Some(t) if t.only(STR) && !t.strs.any() && t.strs.list().len() == 1 => Some(t.strs.list()[0]),
            Some(t) if t.only(UNDEF) => Some(or),
            None => Some(or),
            _ => None,
        };
        let empty = self.atom("");
        // A copy has the same pattern as the original.
        let old = match args.first().map(|t| (t.only(OBJ), t.objs.list())) {
            Some((true, &[o])) if self.obj(o).kind == OKind::Regex => self.pattern_of(o, r),
            _ => None,
        };
        let source = old.as_ref().map(|p| p.source).or_else(|| one(args.first(), empty));
        let flags = match &old {
            Some(p) if args.get(1).is_none_or(|t| t.only(UNDEF)) => Some(self.flags_text(p.flags)),
            _ => one(args.get(1), empty),
        };
        let p = source.zip(flags).and_then(|(s, f)| self.p.pattern(s, f).ok());
        self.regex(r, p)
    }
    /// Can a value be nothing but a regular expression?
    pub fn only_regexes(&self, t: &Ty) -> bool {
        t.only(OBJ) && !t.objs.any() && t.objs.list().iter().all(|&o| self.obj(o).kind == OKind::Regex)
    }
    /// Does a pattern go on from match to match? `None` if that isn't known.
    pub fn is_global(&self, o: Obj) -> Option<bool> {
        Some(self.patterns.get(&o)?.as_ref()?.flags.global)
    }
    /// The source and the flags of a regular expression, if they're known.
    pub fn known_pattern(&self, o: Obj) -> Option<(Atom, Flags)> {
        self.patterns.get(&o)?.as_ref().map(|p| (p.source, p.flags))
    }
    /// How many characters every match of one of these has, if that's known.
    pub fn width(&self, t: &Ty) -> Option<usize> {
        let one = |&o: &Obj| self.patterns.get(&o)?.as_ref()?.width;
        let all: Vec<Option<usize>> = t.objs.list().iter().map(one).collect();
        all.first().copied().flatten().filter(|n| t.only(OBJ) && !t.objs.any() && all.iter().all(|x| *x == Some(*n)))
    }
    /// Is this group in every match?
    pub(super) fn takes_part(&mut self, o: Obj, group: usize, r: Reader) -> bool {
        self.pattern_of(o, r).is_some_and(|p| p.sure.get(group) == Some(&true))
    }
    /// The same for all of them, each once.
    pub fn known_patterns(&self) -> Vec<(Atom, Flags)> {
        let mut all: Vec<(Atom, Flags)> = self.patterns.keys().filter_map(|&o| self.known_pattern(o)).collect();
        all.sort_by_key(|p| (p.0, p.1.bits()));
        all.dedup();
        all
    }
    fn flags_text(&mut self, f: Flags) -> Atom {
        let all = [(f.indices, 'd'), (f.global, 'g'), (f.ignore_case, 'i'), (f.multiline, 'm'), (f.dot_all, 's'), (f.unicode, 'u'), (f.sets, 'v'), (f.sticky, 'y')];
        let s: String = all.iter().filter(|x| x.0).map(|x| x.1).collect();
        self.atom(&s)
    }
    fn pattern_of(&mut self, o: Obj, r: Reader) -> Option<Pattern> {
        Self::note(&mut self.objs[o as usize].elem, r);
        self.patterns.get(&o).cloned().flatten()
    }
    /// What a property that every regular expression has gives.
    pub(super) fn regex_prop(&mut self, o: Obj, name: Atom, r: Reader) -> Option<Ty> {
        let n = self.p.atoms.get(name).to_string();
        if n == "lastIndex" {
            let c = &mut self.objs[o as usize].props.entry(name).or_default().cell;
            Self::note(c, r);
            return Some(c.ty.join(&Ty::num(Num::ints(0.0, ibex4_abi::MAX_LEN as f64))));
        }
        if !fixed(n.as_bytes()) {
            return None;
        }
        let p = self.pattern_of(o, r);
        let Some(p) = p else { return Some(if matches!(&*n, "source" | "flags") { Ty::string() } else { Ty::kinds(BOOL) }) };
        let f = p.flags;
        Some(Ty::boolean(match &*n {
            "source" => return Some(Ty::string()),
            "flags" => return Some(Ty::str(self.flags_text(f))),
            "global" => f.global,
            "ignoreCase" => f.ignore_case,
            "multiline" => f.multiline,
            "dotAll" => f.dot_all,
            "unicode" => f.unicode,
            "unicodeSets" => f.sets,
            "sticky" => f.sticky,
            _ => f.indices,
        }))
    }
    /// The names of a regular expression's groups, each with the groups that have it, if the pattern is known.
    pub fn group_names(&self, o: Obj) -> Option<&[(Atom, Vec<usize>)]> {
        self.patterns.get(&o)?.as_ref().map(|p| &p.names[..])
    }
    /// What `exec` gives for any of these regular expressions. Without any, the pattern comes from something else.
    pub(super) fn exec(&mut self, t: &Ty, r: Reader) -> Ty {
        let (o, some) = (self.at(r.0, r.1, 0, OKind::Array), Ty::kinds(STR | UNDEF));
        let res: Vec<Obj> = t.objs.list().iter().copied().filter(|&o| self.obj(o).kind == OKind::Regex).collect();
        let all: Vec<Option<Pattern>> = if res.is_empty() { vec![None] } else { res.iter().map(|&o| self.pattern_of(o, r)).collect() };
        for p in &all {
            match p {
                Some(p) if self.obj(o).len.ty.is_none() || self.obj(o).tuple.as_ref().is_some_and(|t| t.len() == p.sure.len()) => {
                    let items: Vec<Ty> = p.sure.iter().map(|&s| if s { Ty::string() } else { some.clone() }).collect();
                    self.array_of(o, &items);
                }
                _ => {
                    self.resize(o);
                    self.elem_write(o, &some);
                }
            }
        }
        let g = self.groups(&all, &Ty::string(), 10, r);
        for (n, t) in [("index", Ty::num(Num::ints(0.0, ibex4_abi::MAX_LEN as f64))), ("input", Ty::string()), ("groups", g)] {
            let n = self.atom(n);
            self.born(o, n);
            self.put(o, n, &t);
        }
        if all.iter().any(|p| p.as_ref().is_none_or(|p| p.flags.indices)) {
            // The runtime stores these like any array it knows nothing about.
            let (list, pair) = (self.at(r.0, r.1, 11, OKind::Array), self.at(r.0, r.1, 12, OKind::Array));
            for (x, t) in [(pair, Ty::kinds(UNDEF)), (list, Ty::obj(pair).join(&Ty::kinds(UNDEF)))] {
                self.resize(x);
                self.elem_write(x, &t.join(&Ty::number()));
            }
            let (names, g) = (self.atom("groups"), self.groups(&all, &Ty::obj(pair), 13, r));
            self.born(list, names);
            self.put(list, names, &g);
            let names = self.atom("indices");
            self.put(o, names, &Ty::obj(list));
        }
        Ty::obj(o).join(&Ty::kinds(NULL))
    }
    /// The object with the groups that have names, which the runtime makes, or undefined. Each is `one` if it took part.
    fn groups(&mut self, all: &[Option<Pattern>], one: &Ty, nth: u8, r: Reader) -> Ty {
        let none = Ty::kinds(if all.iter().any(|p| p.as_ref().is_none_or(|p| p.names.is_empty())) { UNDEF } else { 0 });
        if all.iter().all(|p| p.as_ref().is_some_and(|p| p.names.is_empty())) {
            return none;
        }
        let (x, some) = (self.at(r.0, r.1, nth, OKind::Json), one.join(&Ty::kinds(UNDEF)));
        self.objs[x as usize].rootless = true;
        if let [Some(p)] = all {
            for (n, which) in &p.names {
                self.born(x, *n);
                let sure = which.iter().any(|&i| p.sure[i]);
                self.put(x, *n, if sure { one } else { &some });
            }
        } else {
            self.elem_write(x, &some);
            for n in self.obj(x).props.iter().filter(|p| p.1.exists).map(|p| *p.0).collect::<Vec<_>>() {
                self.put(x, n, &some);
                self.lose(x, n);
            }
        }
        none.join(&Ty::obj(x))
    }
    /// `match` gives all matches if the pattern is global, and otherwise what `exec` does.
    pub(super) fn matches(&mut self, by: &Ty, r: Reader) -> Ty {
        let mut out = Ty::none();
        if by.may(!OBJ) || by.objs.list().iter().any(|&o| self.pattern_of(o, r).is_none_or(|p| !p.flags.global)) {
            // Whether or not it's global, the same array has to do.
            let t = if by.may(!OBJ) { Ty::none() } else { by.clone() };
            out = self.exec(&t, r);
        }
        if by.objs.list().iter().any(|&o| self.pattern_of(o, r).is_none_or(|p| p.flags.global)) {
            // The list of all matches has none of the properties that one match has.
            for o in out.objs.list().to_vec() {
                for name in ["index", "input", "groups", "indices"] {
                    let name = self.atom(name);
                    self.lose(o, name);
                }
            }
            out = out.join(&self.made(r, &Ty::string())).join(&Ty::kinds(NULL));
        }
        out
    }
    /// The function in the library that does this replacement, if one of them can.
    pub fn replacer(&self, all: bool, by: &Ty, with: &Ty) -> Option<String> {
        let called = with.only(OBJ) && with.objs.list().iter().all(|&o| matches!(self.obj(o).kind, OKind::Function(_)));
        if !called || by.is_none() {
            return None;
        }
        if by.only(STR) {
            return (!all).then(|| "$replaceText".into());
        }
        let mut n = None;
        for o in by.objs.list() {
            let p = self.patterns.get(o)?.as_ref().filter(|p| p.names.is_empty() && p.sure.len() <= 10 && (!all || p.flags.global))?;
            if n.is_some_and(|n| n != p.sure.len()) {
                return None;
            }
            n = Some(p.sure.len());
        }
        n.filter(|_| by.only(OBJ)).map(|n| format!("$replace{}", n - 1))
    }
    pub(super) fn replace(&mut self, all: bool, this: &Ty, by: &Ty, with: &Ty, r: Reader) -> Ty {
        if by.is_none() || with.is_none() {
            return Ty::none();
        }
        let all_cases = self.in_any_case(&[this.clone(), by.clone(), with.clone()], r);
        let [this, by, with] = &all_cases[..] else { unreachable!() };
        by.objs.list().iter().for_each(|&o| Self::note(&mut self.objs[o as usize].elem, r));
        if let Some(name) = self.replacer(all, by, with) {
            let g = self.library(r, &name);
            self.call_fn(g, &Ty::kinds(UNDEF), &[this.keep(STR), by.clone(), with.clone()], r);
        } else if with.may(OBJ) {
            let mut t = Ty::kinds(STR | NUM | UNDEF);
            if by.may(OBJ) {
                let x = self.at(r.0, r.1, 10, OKind::Json);
            self.objs[x as usize].rootless = true;
                self.elem_write(x, &Ty::kinds(STR | UNDEF));
                t = t.join(&Ty::obj(x));
            }
            self.call_from_runtime(with, &Ty::kinds(UNDEF), &vec![t; 12], r);
        }
        Ty::string()
    }
}
