//! What built-in functions give when everything they go by is known while compiling.

use super::regex::Pattern;
use super::*;
use ibex4_regex::{Matcher, Regex};

/// The most characters that are worked out, and the most pieces of text.
pub(super) const LONGEST: usize = 4096;
const MOST: usize = 1024;

pub enum Answer {
    Text(Vec<u8>),
    Num(f64),
    Bool(bool),
    /// A new array of strings.
    List(Vec<Vec<u8>>),
}

impl Infer {
    /// Is this a function that looks at the object it's called on?
    pub fn looks(&self, o: Obj) -> bool {
        match self.obj(o).kind {
            OKind::Function(f) => self.p.fns[f as usize].insts.iter().any(|i| i.op == Op::This),
            OKind::Builtin(b) => b.name().contains('#'),
            _ => false,
        }
    }
    /// Is it one whatever it is, or can't that be told from the function itself?
    pub(super) fn surely_looks(&self, t: &Ty) -> bool {
        let all = t.objs.list();
        t.objs.any() || t.only(OBJ) && !all.is_empty() && all.iter().all(|&o| self.looks(o)) || all.iter().any(|&o| matches!(self.obj(o).kind, OKind::Builtin(_)) && self.looks(o))
    }
    /// The text of a value that can only be one string, if all of it is ASCII.
    fn ascii(&self, t: &Ty) -> Option<&[u8]> {
        let &[a] = t.strs.list() else { return None };
        Some(self.p.atoms.bytes(a)).filter(|b| t.only(STR) && !t.strs.any() && b.is_ascii())
    }
    /// What a method of strings gives here, always.
    pub fn answer(&self, b: Bi, this: &Ty, args: &[Ty]) -> Option<Answer> {
        self.answer_for(b, self.ascii(this)?, args)
    }
    /// The same for a text of ASCII characters.
    pub(super) fn answer_for(&self, b: Bi, s: &[u8], args: &[Ty]) -> Option<Answer> {
        use Answer::*;
        let len = s.len() as f64;
        let missing = |i: usize| args.get(i).is_none_or(|t| t.only(UNDEF));
        let text = |i: usize| self.ascii(args.get(i)?);
        // A whole number, or what stands for one that's missing.
        let num = |i: usize, or: f64| match args.get(i) {
            Some(t) if !t.only(UNDEF) => t.num.single().filter(|n| t.only(NUM) && n.fract() == 0.0),
            _ => Some(or),
        };
        let place = |n: f64| if n < 0.0 { (len + n).max(0.0) as usize } else { n.min(len) as usize };
        let within = |n: f64| n.clamp(0.0, len) as usize;
        let piece = |a: usize, b: usize| Text(s[a..b.max(a)].to_vec());
        let blank = |c: &u8| matches!(c, b'\t'..=b'\r' | b' ');
        let name = b.name().strip_prefix("String#")?;
        Some(match name {
            "toLowerCase" => Text(s.to_ascii_lowercase()),
            "toUpperCase" => Text(s.to_ascii_uppercase()),
            "trim" | "trimStart" | "trimEnd" => {
                let a = if name == "trimEnd" { 0 } else { s.iter().position(|c| !blank(c)).unwrap_or(s.len()) };
                let b = if name == "trimStart" { s.len() } else { s.iter().rposition(|c| !blank(c)).map_or(0, |i| i + 1) };
                piece(a, b)
            }
            "slice" => piece(place(num(0, 0.0)?), place(num(1, len)?)),
            "substring" => {
                let (a, b) = (within(num(0, 0.0)?), within(num(1, len)?));
                piece(a.min(b), a.max(b))
            }
            "charAt" => Text(Some(num(0, 0.0)?).filter(|&i| i >= 0.0 && i < len).map_or(vec![], |i| vec![s[i as usize]])),
            "charCodeAt" | "codePointAt" => Num(Some(num(0, 0.0)?).filter(|&i| i >= 0.0 && i < len).map(|i| s[i as usize] as f64)?),
            "repeat" => Text(Some(num(0, 0.0)?).filter(|&n| n >= 0.0 && n * len <= LONGEST as f64).map(|n| s.repeat(n as usize))?),
            "padStart" | "padEnd" => {
                let n = Some(num(0, 0.0)?).filter(|&n| n <= LONGEST as f64)?;
                let by = if missing(1) { b" " } else { text(1)? };
                let pad: Vec<u8> = by.iter().copied().cycle().take((n - len).max(0.0) as usize).collect();
                Text(if name == "padStart" { [&pad, s].concat() } else { [s, &pad].concat() })
            }
            "concat" => Text((0..args.len()).try_fold(s.to_vec(), |all, i| Some([&all, text(i)?].concat()))?),
            "indexOf" | "includes" | "startsWith" | "endsWith" if args.len() == 1 => {
                let x = text(0)?;
                let at = (0..=s.len()).find(|&i| s[i..].starts_with(x));
                match name {
                    "indexOf" => Num(at.map_or(-1.0, |i| i as f64)),
                    "includes" => Bool(at.is_some()),
                    "startsWith" => Bool(s.starts_with(x)),
                    _ => Bool(s.ends_with(x)),
                }
            }
            "split" if missing(1) => {
                let t = args.first()?;
                let list = match (text(0), t.objs.list()) {
                    (Some(&[]), _) => s.iter().map(|&c| vec![c]).collect(),
                    (Some(by), _) => cut(s, |at| (at..=s.len()).find(|&i| s[i..].starts_with(by)).map(|i| (i, i + by.len()))),
                    (_, &[o]) if self.only_regexes(t) => split_at(s, self.patterns.get(&o)?.as_ref()?, &self.p)?,
                    _ => return None,
                };
                List(Some(list).filter(|l| l.len() <= MOST)?)
            }
            _ => return None,
        })
        .filter(|a| !matches!(a, Text(t) if t.len() > LONGEST))
    }
    /// The type of a call of a built-in function that always gives the same.
    pub(super) fn known_call(&mut self, callee: &Ty, this: &Ty, args: &[Ty], r: Reader) -> Option<Ty> {
        let &[f] = callee.objs.list() else { return None };
        let OKind::Builtin(b) = self.obj(f).kind else { return None };
        if !callee.only(OBJ) || callee.objs.any() {
            return None;
        }
        for &o in args.iter().flat_map(|t| t.objs.list()) {
            if self.obj(o).kind == OKind::Regex {
                Self::note(&mut self.objs[o as usize].elem, r);
            }
        }
        Some(match self.answer(b, this, args)? {
            Answer::Text(t) => Ty::str(self.p.atoms.add(&t)),
            Answer::Num(n) => Ty::num(Num::constant(n)),
            Answer::Bool(b) => Ty::boolean(b),
            // Which list a call makes has to be the same in every case.
            Answer::List(_) if self.in_cases(r.0, r.1) => return None,
            Answer::List(l) => {
                let items: Vec<Ty> = l.iter().map(|t| Ty::str(self.p.atoms.add(t))).collect();
                let o = self.calling(b, r, |a| a.at(r.0, r.1, 0, OKind::Array));
                self.array_of(o, &items);
                Ty::obj(o)
            }
        })
    }
    /// Two strings that are known, or one and a whole number, as one.
    pub(super) fn known_sum(&mut self, x: &Ty, y: &Ty) -> Option<Ty> {
        let text = |t: &Ty| match (t.strs.list(), t.num.single()) {
            (&[a], _) if t.only(STR) && !t.strs.any() => std::str::from_utf8(self.p.atoms.bytes(a)).ok().map(String::from),
            (_, Some(n)) if t.only(NUM) && n.fract() == 0.0 && n.abs() < 1e15 => Some((n as i64).to_string()),
            _ => None,
        };
        let both = (x.only(STR) || y.only(STR)).then(|| Some(text(x)? + &text(y)?)).flatten()?;
        (both.len() <= LONGEST).then(|| Ty::str(self.atom(&both)))
    }
}

/// The pieces of text between what `next` finds from each place on, which is never empty.
fn cut(s: &[u8], mut next: impl FnMut(usize) -> Option<(usize, usize)>) -> Vec<Vec<u8>> {
    let (mut out, mut from) = (vec![], 0);
    while let Some((a, b)) = next(from) {
        out.push(s[from..a].to_vec());
        from = b;
    }
    out.push(s[from..].to_vec());
    out
}
/// The same for a pattern, if it's so simple that it can't take long.
fn split_at(s: &[u8], p: &Pattern, program: &crate::front::Program) -> Option<Vec<Vec<u8>>> {
    let source: Vec<u16> = program.atoms.get(program.spelled(p.source, p.flags)).encode_utf16().collect();
    let re = Regex::new(&source, p.flags).ok()?;
    re.runs()?;
    let mut m = Matcher::default();
    (!p.flags.sticky && re.groups == 1).then(|| cut(s, |at| re.narrow(&mut m, s, at, false).then(|| m.group(0)).flatten()))
}
