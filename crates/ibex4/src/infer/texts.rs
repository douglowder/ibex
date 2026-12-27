//! Texts that are put together from one of a few known ones, such as `"on" + name[0].toUpperCase() + name.slice(1)`.
//! Each part of that can be several texts, but only the parts of one name go together. So it's worked out once for each.
//!
//! The rest of the compiler takes it that a text which can only be one of a few is that name itself, of which there's just
//! one. So compiled code picks the result by the name it was made from (`Low::few_texts`).

use super::known::Answer;
use super::*;

/// How an instruction makes a text.
enum Made<'f> {
    Sum(V, V),
    Char(V, f64),
    /// By a method of the value it's called on, given nothing but constants.
    Call(V, V, &'f [V]),
    Text(V),
}
#[derive(Clone, PartialEq)]
enum Val {
    Text(Vec<u8>),
    Num(f64),
    /// Undefined, null, true or false.
    Odd(u16),
}
/// What stands in for an instruction that throws for these values.
type Maybe = Option<Val>;

fn made(g: &Func, v: V) -> Option<Made<'_>> {
    let fixed = |x: &V| matches!(g.op(*x), Op::Num(_) | Op::Str(_));
    match (g.op(v), g.args(v)) {
        (Op::Bin(BinOp::Add), &[x, y]) => Some(Made::Sum(x, y)),
        (Op::Un(UnOp::ToStr), &[x]) => Some(Made::Text(x)),
        (Op::GetElem, &[x, k]) => if let Op::Num(n) = g.op(k) { Some(Made::Char(x, n.get())) } else { None },
        (Op::Call, [f, this, args @ ..]) => (matches!(g.op(*f), Op::GetProp(_)) && g.args(*f)[0] == *this && args.iter().all(fixed)).then_some(Made::Call(*f, *this, args)),
        _ => None,
    }
}
/// The values that a text is made from in the end, and the methods that are called on the way.
fn sources(g: &Func, v: V, from: &mut Vec<V>, calls: &mut Vec<V>) {
    let more = match made(g, v) {
        Some(_) if from.len() + calls.len() > 12 => vec![],
        Some(Made::Sum(x, y)) => vec![x, y],
        Some(Made::Char(x, _) | Made::Text(x)) => vec![x],
        Some(Made::Call(f, x, _)) => {
            calls.push(f);
            vec![x]
        }
        None => vec![],
    };
    if more.is_empty() && !from.contains(&v) {
        from.push(v);
    }
    more.into_iter().for_each(|x| sources(g, x, from, calls));
}
/// What an instruction that makes a text has to look at again, apart from its own arguments.
pub(super) fn seen_by(g: &Func, v: V) -> Vec<V> {
    if made(g, v).is_none() {
        return vec![];
    }
    let (mut from, mut calls) = (vec![], vec![]);
    sources(g, v, &mut from, &mut calls);
    from.append(&mut calls);
    from.retain(|x| !g.args(v).contains(x) && !matches!(g.op(*x), Op::Num(_) | Op::Str(_)));
    from
}

/// The values that a text is made from, and what it is for each set of things that they can be.
type Table = (Vec<V>, Vec<(Vec<Val>, Maybe)>);

impl Infer {
    fn table(&self, f: FnId, v: V) -> Option<Table> {
        let g = &self.p.fns[f as usize];
        made(g, v)?;
        let (mut from, mut calls) = (vec![], vec![]);
        sources(g, v, &mut from, &mut calls);
        let mut all: Vec<Vec<Val>> = vec![vec![]];
        for &x in &from {
            let can = self.candidates(f, x)?;
            if all.len() * can.len() > MAX_STRS {
                return None;
            }
            all = all.iter().flat_map(|a| can.iter().map(|c| [&a[..], std::slice::from_ref(c)].concat())).collect();
        }
        let out: Option<Vec<_>> = all.into_iter().map(|x| self.text(f, v, &from, &x).map(|y| (x, y))).collect();
        Some((from, out?))
    }
    /// What this gives, if everything it's made from can only be a few things.
    pub(super) fn few_texts(&mut self, f: FnId, v: V) -> Option<Ty> {
        let mut out = Ty::none();
        for (_, x) in self.table(f, v)?.1 {
            out = out.join(&match x {
                Some(Val::Text(t)) => Ty::str(self.p.atoms.add(&t)),
                Some(Val::Odd(k)) => Ty::kinds(k),
                Some(Val::Num(_)) => return None,
                None => continue,
            });
        }
        Some(out)
    }
    /// Does an instruction make a text that can only be one of a few, more than one character long?
    pub fn makes_name(&self, f: FnId, v: V) -> bool {
        let t = self.ty(f, v);
        let few = t.may(STR) && !t.strs.any() && t.strs.list().iter().any(|&a| self.p.atoms.bytes(a).len() > 1);
        few && (made(&self.p.fns[f as usize], v).is_some() || self.makes_text(f, v))
    }
    /// The value that such a text depends on, if that's always one of a few names, and the text for each of those.
    pub fn text_for(&self, f: FnId, v: V) -> Option<(V, Vec<(Atom, Atom)>)> {
        let (from, table) = self.table(f, v)?;
        let mut open = (0..from.len()).filter(|&i| !table.windows(2).all(|w| w[0].0[i] == w[1].0[i]));
        let (i, None) = (open.next()?, open.next()) else { return None };
        let name = |x: &Val| if let Val::Text(t) = x { self.p.atoms.find_bytes(t) } else { None };
        let all: Option<Vec<_>> = table.iter().map(|(x, y)| Some((name(&x[i])?, name(y.as_ref()?)?))).collect();
        Some((from[i], all?))
    }
    fn candidates(&self, f: FnId, x: V) -> Option<Vec<Val>> {
        let t = self.ty(f, x);
        if t.is_none() || !t.only(STR | NUM | NULLISH | BOOL) || t.strs.any() {
            return None;
        }
        let mut out: Vec<Val> = [UNDEF, NULL, TRUE, FALSE].into_iter().filter(|&k| t.may(k)).map(Val::Odd).collect();
        if t.may(NUM) {
            out.push(Val::Num(t.num.single()?));
        }
        for &a in t.strs.list() {
            let b = self.p.atoms.bytes(a);
            out.push(Val::Text(b.is_ascii().then(|| b.to_vec())?));
        }
        Some(out)
    }
    /// The same for one set of values. The outer option says whether it could be worked out.
    fn text(&self, f: FnId, v: V, from: &[V], vals: &[Val]) -> Option<Maybe> {
        if let Some(i) = from.iter().position(|&x| x == v) {
            return Some(Some(vals[i].clone()));
        }
        let written = |x: Val| {
            Some(match x {
                Val::Text(t) => t,
                Val::Num(n) => (n.fract() == 0.0 && n.abs() < 1e15).then(|| (n as i64).to_string().into_bytes())?,
                Val::Odd(k) => [(UNDEF, "undefined"), (NULL, "null"), (TRUE, "true"), (FALSE, "false")].iter().find(|x| x.0 == k)?.1.into(),
            })
        };
        let find = |x: V| self.text(f, x, from, vals);
        Some(match made(&self.p.fns[f as usize], v)? {
            Made::Sum(x, y) => {
                let (Some(x), Some(y)) = (find(x)?, find(y)?) else { return Some(None) };
                if !matches!((&x, &y), (Val::Text(_), _) | (_, Val::Text(_))) {
                    return None;
                }
                let both = [written(x)?, written(y)?].concat();
                Some(Val::Text((both.len() <= super::known::LONGEST).then_some(both)?))
            }
            Made::Text(x) => match find(x)? {
                Some(x) => Some(Val::Text(written(x)?)),
                None => None,
            },
            Made::Char(x, n) => match find(x)? {
                Some(Val::Text(t)) if n >= 0.0 && n.fract() == 0.0 => Some(t.get(n as usize).map_or(Val::Odd(UNDEF), |&c| Val::Text(vec![c]))),
                Some(Val::Odd(UNDEF | NULL)) | None => None,
                _ => return None,
            },
            Made::Call(callee, x, args) => {
                let (callee, args): (&Ty, Vec<Ty>) = (self.ty(f, callee), args.iter().map(|&x| self.ty(f, x).clone()).collect());
                let (&[o], true) = (callee.objs.list(), callee.only(OBJ) && !callee.objs.any()) else { return None };
                let OKind::Builtin(m) = self.obj(o).kind else { return None };
                match find(x)? {
                    Some(Val::Text(t)) => match self.answer_for(m, &t, &args)? {
                        Answer::Text(t) => Some(Val::Text(t)),
                        _ => return None,
                    },
                    Some(Val::Odd(UNDEF | NULL)) | None => None,
                    _ => return None,
                }
            }
        })
    }
}
