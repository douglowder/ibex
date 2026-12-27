//! Turns a pattern into instructions. What can only succeed one way keeps nothing to go back to.

use crate::parse::{Flags, Names, Node};
use crate::run::NONE;
use crate::scan::Scan;
use crate::set::{LINE, Set};
use crate::Regex;
use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;

/// How a repeated character gives way when what follows doesn't match.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum How {
    /// As many as possible, then fewer.
    Greedy,
    /// As few as possible, then more.
    Lazy,
    /// As many as possible, because fewer can't help.
    All,
}

/// Positions in the code are absolute. `behind` is for what looks at the text before a position, from right to left.
#[derive(Clone, Debug)]
pub enum Inst {
    One(u32),
    Set(u32),
    /// Characters that need no looking at more than one unit.
    Text(Box<[u16]>),
    Behind(u32),
    /// `past` is where what's known about it from before is kept, or `NONE`.
    Run { set: u32, min: u32, max: u32, how: How, past: u32 },
    /// Goes on, and comes back to another place if that fails.
    Split(u32),
    /// The other way around: goes elsewhere first.
    Later(u32),
    /// Goes on if the next character is in the set. The other place is only tried otherwise, or after that failed too.
    Pick { set: u32, other: u32, only: bool },
    Jump(u32),
    /// Notes the position.
    Save(u32),
    Put(u32, u32),
    /// The top of a loop that counts.
    Loop { count: u32, min: u32, max: u32, greedy: bool, exit: u32 },
    Again { count: u32, top: u32 },
    /// Fails if nothing was matched since the position was noted.
    Moved(u32),
    /// The same, but only for rounds that the loop didn't have to make.
    MovedAfter { from: u32, count: u32, min: u32 },
    /// Forgets groups.
    Clear(u32, u32),
    Start { line: bool },
    End { line: bool },
    Word { not: bool, wide: bool },
    Look { not: bool, end: u32 },
    Looked { not: bool },
    Back { groups: Box<[usize]>, fold: bool, behind: bool },
    Match,
}

/// What can follow some part of a pattern.
#[derive(Clone)]
pub enum Next {
    /// Nothing is known.
    Any,
    /// If a character follows, it's one of these.
    Set(Set),
    /// The end, which always succeeds.
    End,
}

struct Compiler {
    code: Vec<Inst>,
    sets: Vec<Set>,
    slots: u32,
    /// How many runs are remembered.
    runs: u32,
    /// Whether the rest matches depends on nothing but the position. That isn't so if something counts, or if there are
    /// references to groups.
    plain: bool,
}

pub fn compile(tree: &Node, flags: Flags, groups: usize, names: Names) -> Regex {
    let mut c = Compiler { code: vec![], sets: vec![], slots: 2 * groups as u32, runs: 0, plain: !refers(tree) };
    c.node(tree, false, &Next::End);
    c.code.push(Inst::Match);
    let (mut first, empty) = first(tree);
    // The search looks at one unit at a time.
    if first.high.last().is_some_and(|r| r.1 > 0xFFFF) {
        first.add(0xD800, 0xDFFF);
    }
    let anchored = starts(tree);
    let run = match c.code[..] {
        _ if groups > 1 => None,
        [Inst::One(_) | Inst::Set(_), Inst::Match] => Some((1, 1)),
        [Inst::Run { min, max, how: How::Greedy | How::All, .. }, Inst::Match] if min > 0 => Some((min as usize, max as usize)),
        _ => None,
    };
    let mut sure = vec![false; groups];
    sure[0] = true;
    certain(tree, &mut sure);
    let ends = ends(tree).iter().map(|s| c.set(s)).collect();
    let scans = c.sets.iter().map(Scan::new).collect();
    let first = (!empty).then(|| (first.clone(), Scan::new(&first)));
    let width = if flags.points() { None } else { width(tree) };
    Regex { flags, groups, names, sure, width, code: c.code, sets: c.sets, scans, slots: c.slots as usize, runs: c.runs as usize, first, ends, run, anchored, native: [0; 2] }
}

/// Does a pattern refer to its groups?
fn refers(n: &Node) -> bool {
    match n {
        Node::Back { .. } => true,
        Node::Seq(v) | Node::Alt(v) => v.iter().any(refers),
        Node::Group(_, x) | Node::Look { of: x, .. } | Node::Repeat { of: x, .. } => refers(x),
        _ => false,
    }
}
/// If every match ends where the text does, the characters that can be there, from the last one back.
fn ends(tree: &Node) -> Vec<Set> {
    const MOST: usize = 4;
    let Node::Seq(v) = tree else { return vec![] };
    match v.split_last() {
        Some((Node::End { line: false }, rest)) => {
            let mut out = last(&Node::Seq(rest.to_vec()), MOST).0;
            out.truncate(MOST);
            out
        }
        _ => vec![],
    }
}
/// The characters that a part can end with, from the last one back, and whether those are all it has.
fn last(n: &Node, most: usize) -> (Vec<Set>, bool) {
    match n {
        // Characters beyond this take two units.
        Node::Set(s) => if s.high.last().is_some_and(|r| r.1 > 0xFFFF) { (vec![], false) } else { (vec![s.clone()], true) },
        Node::Seq(v) => {
            let mut out = vec![];
            for x in v.iter().rev() {
                let (s, whole) = last(x, most - out.len());
                out.extend(s);
                if !whole || out.len() >= most {
                    return (out, false);
                }
            }
            (out, true)
        }
        Node::Alt(v) => {
            let all: Vec<_> = v.iter().map(|x| last(x, most)).collect();
            let n = all.iter().map(|x| x.0.len()).min().unwrap_or(0);
            let mut out = vec![Set::default(); n];
            for (s, _) in &all {
                out.iter_mut().zip(s).for_each(|(a, b)| a.join(b));
            }
            (out, all.iter().all(|x| x.1 && x.0.len() == n))
        }
        Node::Group(_, x) => last(x, most),
        Node::Repeat { of, min, max, .. } => {
            let (s, whole) = if *min > 0 { last(of, most) } else { (vec![], false) };
            (s, whole && (*min, *max) == (1, 1))
        }
        Node::Back { .. } => (vec![], false),
        _ => (vec![], true),
    }
}

/// Does every match begin where the text does?
pub fn starts(n: &Node) -> bool {
    match n {
        Node::Start { line: false } => true,
        Node::Seq(v) => v.iter().find(|x| !matches!(x, Node::Look { .. } | Node::Word { .. })).is_some_and(starts),
        Node::Alt(v) => v.iter().all(starts),
        Node::Group(_, x) => starts(x),
        _ => false,
    }
}
/// How many characters every match has, if that's always the same.
fn width(n: &Node) -> Option<usize> {
    match n {
        Node::Set(_) => Some(1),
        Node::Seq(v) => v.iter().map(width).sum(),
        Node::Alt(v) => width(&v[0]).filter(|n| v.iter().all(|x| width(x) == Some(*n))),
        Node::Group(_, x) => width(x),
        Node::Repeat { of, min, max, .. } => width(of)?.checked_mul(*min as usize).filter(|n| min == max && *n < 1 << 16),
        Node::Back { .. } => None,
        Node::Empty | Node::Start { .. } | Node::End { .. } | Node::Word { .. } | Node::Look { .. } => Some(0),
    }
}
/// Marks the groups that every match goes through.
fn certain(n: &Node, sure: &mut [bool]) {
    match n {
        Node::Group(i, x) => {
            sure[*i] = true;
            certain(x, sure);
        }
        Node::Seq(v) => v.iter().for_each(|x| certain(x, sure)),
        Node::Repeat { of, min, .. } if *min > 0 => certain(of, sure),
        Node::Look { not: false, of, .. } => certain(of, sure),
        _ => {}
    }
}
/// The characters it can start with, and whether it can match without any.
pub fn first(n: &Node) -> (Set, bool) {
    match n {
        Node::Set(s) => (s.clone(), false),
        Node::Seq(v) => {
            let mut out = Set::default();
            for x in v {
                let (s, empty) = first(x);
                out.join(&s);
                if !empty {
                    return (out, false);
                }
            }
            (out, true)
        }
        Node::Alt(v) => v.iter().map(first).fold((Set::default(), false), |(mut a, e), (s, f)| {
            a.join(&s);
            (a, e || f)
        }),
        Node::Group(_, x) => first(x),
        Node::Repeat { of, min, max, .. } => {
            let (s, empty) = first(of);
            if *max == 0 { (Set::default(), true) } else { (s, empty || *min == 0) }
        }
        Node::Back { .. } => (Set::all(), true),
        _ => (Set::default(), true),
    }
}
/// What follows the part of a pattern that comes before `rest`.
pub fn follow(rest: &[Node], next: &Next) -> Next {
    let mut out = Set::default();
    for x in rest {
        // Nothing follows the end of the text, and only a few characters that of a line.
        if let Node::End { line } = x {
            LINE.iter().filter(|_| *line).for_each(|r| out.add(r.0, r.1));
            return Next::Set(out);
        }
        let (s, empty) = first(x);
        out.join(&s);
        if !empty {
            return Next::Set(out);
        }
        // A test that can fail makes the end fail too.
        if !matches!(x, Node::Set(_) | Node::Repeat { .. } | Node::Group(..) | Node::Alt(_) | Node::Seq(_) | Node::Empty) && matches!(next, Next::End) {
            return Next::Any;
        }
    }
    match next {
        Next::Set(s) => {
            out.join(s);
            Next::Set(out)
        }
        Next::End if out == Set::default() && rest.iter().all(simple) => Next::End,
        _ => Next::Any,
    }
}
/// What follows one round of a loop that needs a number of them.
pub fn around(of: &Node, min: u32, next: &Next) -> Next {
    let (start, empty) = first(of);
    match next {
        _ if empty => Next::Any,
        Next::Set(n) => {
            let mut s = n.clone();
            s.join(&start);
            Next::Set(s)
        }
        // With enough rounds, the pattern has matched, whatever becomes of another one.
        Next::End if min <= 1 => Next::End,
        _ => Next::Any,
    }
}
/// How many instructions a part takes, roughly.
fn size(n: &Node) -> usize {
    match n {
        Node::Seq(v) | Node::Alt(v) => v.iter().map(size).sum::<usize>() + v.len(),
        Node::Group(_, x) | Node::Look { of: x, .. } => 2 + size(x),
        Node::Repeat { of, .. } => 3 + size(of),
        _ => 1,
    }
}

impl Compiler {
    fn here(&self) -> u32 {
        self.code.len() as u32
    }
    fn set(&mut self, s: &Set) -> u32 {
        let i = self.sets.iter().position(|x| x == s).unwrap_or_else(|| {
            self.sets.push(s.clone());
            self.sets.len() - 1
        });
        i as u32
    }
    fn slot(&mut self) -> u32 {
        self.slots += 1;
        self.slots - 1
    }
    fn node(&mut self, n: &Node, behind: bool, next: &Next) {
        match n {
            Node::Empty => {}
            Node::Set(s) => {
                let i = match s.single() {
                    Some(c) if !behind => Inst::One(c),
                    _ if behind => Inst::Behind(self.set(s)),
                    _ => Inst::Set(self.set(s)),
                };
                self.code.push(i);
            }
            Node::Seq(v) if behind => v.iter().rev().for_each(|x| self.node(x, true, &Next::Any)),
            Node::Seq(v) => {
                let mut i = 0;
                while i < v.len() {
                    let plain = |x: &Node| if let Node::Set(s) = x { s.single().filter(|c| !(0xD800..0xE000).contains(c)) } else { None };
                    let n = v[i..].iter().take_while(|x| plain(x).is_some()).count();
                    if n > 1 {
                        let mut t = vec![];
                        for x in &v[i..i + n] {
                            t.extend_from_slice(char::from_u32(plain(x).unwrap()).unwrap().encode_utf16(&mut [0; 2]));
                        }
                        self.code.push(Inst::Text(t.into()));
                        i += n;
                        continue;
                    }
                    self.node(&v[i], false, &follow(&v[i + 1..], next));
                    i += 1;
                }
            }
            Node::Alt(v) => self.either(v, behind, next),
            Node::Group(n, x) => {
                let n = *n as u32;
                self.code.push(Inst::Save(2 * n + behind as u32));
                self.node(x, behind, next);
                self.code.push(Inst::Save(2 * n + !behind as u32));
            }
            Node::Repeat { of, min, max, greedy, groups } => self.repeat(of, *min, *max, *greedy, *groups, behind, next),
            Node::Start { line } => self.code.push(Inst::Start { line: *line }),
            Node::End { line } => self.code.push(Inst::End { line: *line }),
            Node::Word { not, wide } => self.code.push(Inst::Word { not: *not, wide: *wide }),
            Node::Look { behind, not, of } => {
                let at = self.code.len();
                self.code.push(Inst::Look { not: *not, end: 0 });
                // Afterwards it goes on where the test began.
                let plain = core::mem::replace(&mut self.plain, false);
                self.node(of, *behind, if *behind { &Next::Any } else { &Next::End });
                self.plain = plain;
                self.code.push(Inst::Looked { not: *not });
                self.code[at] = Inst::Look { not: *not, end: self.here() };
            }
            Node::Back { groups, fold } => self.code.push(Inst::Back { groups: groups[..].into(), fold: *fold, behind }),
        }
    }
    fn either(&mut self, v: &[Node], behind: bool, next: &Next) {
        let mut ends = vec![];
        for (i, x) in v.iter().enumerate() {
            let last = i + 1 == v.len();
            let at = self.code.len();
            if !last {
                // An alternative is skipped when the next character rules it out.
                let (s, empty) = first(x);
                let other = |s: &Set| match follow(&[Node::Alt(v[i + 1..].to_vec())], next) {
                    Next::Set(o) => !o.meets(s),
                    _ => false,
                };
                let i = if behind || empty { Inst::Split(0) } else { Inst::Pick { only: other(&s), set: self.set(&s), other: 0 } };
                self.code.push(i);
            }
            self.node(x, behind, next);
            if !last {
                ends.push(self.code.len());
                self.code.push(Inst::Jump(0));
                self.aim(at);
            }
        }
        ends.into_iter().for_each(|i| self.aim(i));
    }
    /// Points an instruction to where the code is now.
    fn aim(&mut self, at: usize) {
        let to = self.here();
        match &mut self.code[at] {
            Inst::Split(x) | Inst::Later(x) | Inst::Jump(x) | Inst::Pick { other: x, .. } | Inst::Loop { exit: x, .. } => *x = to,
            _ => unreachable!(),
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn repeat(&mut self, of: &Node, min: u32, max: u32, greedy: bool, groups: (usize, usize), behind: bool, next: &Next) {
        if max == 0 {
            return;
        }
        if let (Node::Set(s), false) = (of, behind) {
            let how = match next {
                _ if min == max => How::All,
                _ if !greedy => How::Lazy,
                Next::End => How::All,
                Next::Set(n) if !n.meets(s) => How::All,
                _ => How::Greedy,
            };
            let set = self.set(s);
            let mut past = NONE;
            if self.plain && how != How::All {
                past = self.runs;
                self.runs += 1;
            }
            return self.code.push(Inst::Run { set, min, max, how, past });
        }
        let (start, empty) = first(of);
        let clear = Inst::Clear(groups.0 as u32, groups.1 as u32);
        let around = around(of, min, next);
        // Whether another round starts can often be told from the next character.
        let test = |c: &mut Self| match (behind || empty || !greedy, next) {
            (false, Next::Set(n)) => Inst::Pick { set: c.set(&start), other: 0, only: !n.meets(&start) },
            (false, _) => Inst::Pick { set: c.set(&start), other: 0, only: false },
            _ if greedy => Inst::Split(0),
            _ => Inst::Later(0),
        };
        let round = |c: &mut Self| {
            if groups.0 < groups.1 {
                c.code.push(clear.clone());
            }
            c.node(of, behind, &around);
        };
        if min <= 1 && (max == 1 || max == u32::MAX) && (min == 0 || size(of) < 40) {
            if min == 1 {
                round(self);
                if max == 1 {
                    return;
                }
            }
            let top = self.here();
            let at = self.code.len();
            let t = test(self);
            self.code.push(t);
            let from = empty.then(|| self.slot());
            let plain = self.plain;
            if let Some(s) = from {
                self.code.push(Inst::Save(s));
                self.plain = false;
            }
            round(self);
            self.plain = plain;
            if let Some(s) = from {
                self.code.push(Inst::Moved(s));
            }
            if max != 1 {
                self.code.push(Inst::Jump(top));
            }
            return self.aim(at);
        }
        let count = self.slot();
        self.code.push(Inst::Put(count, 0));
        let at = self.code.len();
        self.code.push(Inst::Loop { count, min, max, greedy, exit: 0 });
        let from = empty.then(|| self.slot());
        if let Some(s) = from {
            self.code.push(Inst::Save(s));
        }
        let plain = core::mem::replace(&mut self.plain, false);
        round(self);
        self.plain = plain;
        if let Some(from) = from {
            self.code.push(Inst::MovedAfter { from, count, min });
        }
        self.code.push(Inst::Again { count, top: at as u32 });
        self.aim(at);
    }
}
/// Can't fail when there is nothing left to match.
fn simple(n: &Node) -> bool {
    match n {
        Node::Empty => true,
        Node::Seq(v) => v.iter().all(simple),
        Node::Alt(v) => v.iter().any(simple),
        Node::Group(_, x) => simple(x),
        Node::Repeat { min, of, .. } => *min == 0 || simple(of),
        _ => false,
    }
}
