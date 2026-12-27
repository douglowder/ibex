//! Regular expressions as machine code. Each pattern that the program is known to use gets a function that looks for a
//! match in text with one byte per character, and one for two bytes. When something doesn't match, it jumps to the last
//! place that has another way to go on, and what that place needs to know is in variables. A pattern that would need a
//! stack of such places is left to the runtime's matcher.
//!
//! @ref LLP 0038#7-the-compiler — native code is the whole program, patterns included

use crate::image::Image;
use crate::ir::*;
use crate::rtsig::Rt;
use ibex4_abi as abi;
use ibex4_regex::tree::{LINE, Next, Node, WORD, around, first, follow, parse, starts};
use ibex4_regex::{Flags, Scan, Set, Wide};

/// The first variable is the position. Then come the places where each group starts and ends, except for the whole
/// match, and what choices have to remember.
const POS: usize = 0;
/// More variables than this are too many.
const MOST: usize = 64;
/// The last character, since pairs of them count as two.
const LAST: i64 = 0xFFFF;

/// The pattern needs a stack.
struct Stack;
type Res = Result<(), Stack>;

struct Gen<'a> {
    im: &'a mut Image,
    f: Func,
    cur: B,
    /// Each character of the text takes two bytes.
    wide: bool,
    /// Where the first character of the text is, and how many there are.
    text: V,
    len: V,
    /// What each variable is now, and how many are in use.
    vars: Vec<V>,
    used: usize,
    /// Where a group that isn't there starts and ends: at -1 and at 0. Two numbers of -1 would look like a reference.
    none: [V; 2],
    /// Where to go when something doesn't match.
    fail: B,
    /// Which places of groups the code so far can have set, by variable. The first of these is the position.
    seen: Vec<bool>,
}

/// How many variables a part needs at most.
fn needs(n: &Node) -> usize {
    match n {
        Node::Seq(v) => v.iter().map(needs).sum(),
        Node::Alt(v) => 2 + v.iter().map(needs).sum::<usize>(),
        Node::Group(_, x) => needs(x),
        Node::Look { of, .. } => 1 + needs(of),
        Node::Repeat { of, groups, .. } => 2 + 2 * (groups.1 - groups.0) + needs(of),
        _ => 0,
    }
}

/// The function for a pattern: takes a string that isn't a rope, and where to start. If there's a match, it leaves
/// where that and its groups start and end where `Rt::regex_spots` does. Also says how many groups there are.
pub fn compile(im: &mut Image, source: &str, flags: Flags, wide: bool) -> Option<(Func, usize)> {
    if wide && flags.points() {
        return None;
    }
    let units: Vec<u16> = source.encode_utf16().collect();
    let (tree, groups, _) = parse(&units, flags).ok()?;
    let places = 1 + 2 * (groups - 1);
    let n = places + needs(&tree);
    if n > MOST {
        return None;
    }
    let mut f = Func::new(format!("/{source}/"), FnKind::Plain);
    (f.params, f.ret) = (vec![Rep::Ref, Rep::I32], Rep::Bool);
    let s = f.push(0, Op::Param(0), &[], Rep::Ref, 0);
    let at = f.push(0, Op::Param(1), &[], Rep::I32, 0);
    let p = f.push(0, Op::PtrOf, &[s], Rep::Ptr, 0);
    let text = f.push(0, Op::Ld(Mt::W, abi::STR_FROM as i32, Alias::Frozen), &[p], Rep::Ref, 0);
    let text = f.push(0, Op::PtrOf, &[text], Rep::Ptr, 0);
    let len = f.push(0, Op::Ld(Mt::W, abi::STR_LEN as i32, Alias::Frozen), &[p], Rep::I32, 0);
    let none = [-1, 0].map(|n| f.push(0, Op::I(n), &[], Rep::I32, 0));
    [at, len].iter().for_each(|&v| { f.range.insert(v, (0, abi::MAX_LEN as i64)); });
    let mut g = Gen { im, f, cur: 0, wide, text, len, vars: vec![none[1]; n], used: places, none, fail: 0, seen: vec![false; places] };
    g.unset();
    (g.vars[POS], g.seen[POS]) = (at, true);
    g.search(&tree, flags.sticky || starts(&tree), s, groups).ok()?;
    let mut f = g.f;
    f.cleanup();
    f.trivial_phis();
    sweep(&mut f);
    verify(&f, "compiling a pattern");
    Some((f, groups))
}

impl Gen<'_> {
    // ----- building -----
    fn e(&mut self, op: Op, a: &[V], rep: Rep) -> V {
        self.f.push(self.cur, op, a, rep, 0)
    }
    fn k(&mut self, n: i64) -> V {
        self.e(Op::I(n), &[], Rep::I32)
    }
    fn add(&mut self, v: V, n: i64) -> V {
        if n == 0 { v } else { self.e(Op::AK(Alu::Add, n), &[v], Rep::I32) }
    }
    fn is(&mut self, c: Cc, v: V, n: i64) -> V {
        self.e(Op::CmpK(c, Rep::I32, n), &[v], Rep::Bool)
    }
    fn cmp(&mut self, c: Cc, a: V, b: V) -> V {
        self.e(Op::Cmp(c, Rep::I32), &[a, b], Rep::Bool)
    }
    fn both(&mut self, a: V, b: V) -> V {
        self.e(Op::A(Alu::And), &[a, b], Rep::Bool)
    }
    /// A place that can be reached with different values in the variables.
    fn label(&mut self) -> B {
        let b = self.f.block();
        for _ in 0..self.vars.len() {
            self.f.push(b, Op::Phi, &[], Rep::I32, 0);
        }
        b
    }
    fn edge(&mut self, b: B) {
        self.f.add_edge(self.cur, b);
        for (i, &x) in self.vars.iter().enumerate() {
            let phi = self.f.b(b).insts[i];
            self.f.insts[phi as usize].a.push(x);
        }
    }
    fn go(&mut self, b: B) {
        self.f.bm(self.cur).term = Term::Jmp(b);
        self.edge(b);
    }
    fn start(&mut self, b: B) {
        self.cur = b;
        self.vars = self.f.b(b).insts[..self.vars.len()].to_vec();
    }
    /// Goes on here if a condition holds, and at a label if it doesn't.
    fn check(&mut self, ok: V, other: B) {
        let next = self.f.block();
        self.f.bm(self.cur).term = Term::Br(ok, next, other);
        self.f.add_edge(self.cur, next);
        self.edge(other);
        self.cur = next;
    }
    /// The same if there is another reason to go on, which needs a second look.
    fn or(&mut self, ok: V, second: impl FnOnce(&mut Self) -> V, other: B) {
        let (next, again) = (self.f.block(), self.f.block());
        self.f.bm(self.cur).term = Term::Br(ok, next, again);
        self.f.add_edge(self.cur, next);
        self.f.add_edge(self.cur, again);
        self.f.bm(again).cold = true;
        self.cur = again;
        let ok = second(self);
        self.f.bm(self.cur).term = Term::Br(ok, next, other);
        self.f.add_edge(self.cur, next);
        self.edge(other);
        self.cur = next;
    }
    fn var(&mut self) -> usize {
        self.used += 1;
        self.used - 1
    }
    /// Going back to a place, the groups that come after it aren't there yet.
    fn unset(&mut self) {
        (0..self.seen.len()).filter(|&i| !self.seen[i]).for_each(|i| self.vars[i] = self.none[(i + 1) % 2]);
    }

    // ----- characters -----
    /// The character at a position, or 0 where the text ends.
    fn char(&mut self, at: V) -> V {
        self.char_of(self.text, at)
    }
    fn char_of(&mut self, p: V, at: V) -> V {
        let (m, last) = if self.wide { (Mt::U16, LAST) } else { (Mt::U8, 255) };
        let c = self.e(Op::LdX(m, Alias::Frozen), &[p, at], Rep::I32);
        self.f.range.insert(c, (0, last));
        c
    }
    /// Does a set have all characters that take two bytes?
    fn every(&self, s: &Set) -> bool {
        self.wide && s.high.first().is_some_and(|r| r.0 == 256 && r.1 as i64 >= LAST)
    }
    /// Characters of a set that `member` doesn't know, because it has some of those, but not all.
    fn rest(&self, s: &Set) -> Vec<(i64, i64)> {
        let some = self.wide && !self.every(s);
        s.high.iter().filter(|r| some && r.0 as i64 <= LAST).map(|r| (r.0 as i64, LAST.min(r.1 as i64))).collect()
    }
    /// Is it one of those?
    fn far(&mut self, c: V, s: &Set, rest: &[(i64, i64)]) -> V {
        if rest.len() > 3 {
            let rows = self.rows(s);
            return self.e(Op::CallRt(Rt::regex_far), &[rows, c], Rep::Bool);
        }
        let all: Vec<V> = rest
            .iter()
            .map(|&(a, b)| {
                let x = self.add(c, -a);
                self.is(Cc::Ls, x, b - a)
            })
            .collect();
        all.into_iter().reduce(|x, y| self.e(Op::A(Alu::Or), &[x, y], Rep::Bool)).unwrap()
    }
    /// What the runtime needs to look for a set.
    fn rows(&mut self, s: &Set) -> V {
        let rows = if self.wide { Wide::bytes(s) } else { Scan::new(s).bytes() };
        let at = self.im.raw(rows);
        self.e(Op::I(at as i64), &[], Rep::Ref)
    }
    /// Is a character in a set? The answer for 0 is always no.
    fn member(&mut self, c: V, s: &Set) -> V {
        let mut all: Vec<(i64, i64)> = vec![];
        let last = if self.wide { LAST } else { 255 };
        for x in (1..256).filter(|&x| s.has(x as u32)) {
            match all.last_mut() {
                Some(r) if r.1 + 1 == x => r.1 = x,
                _ => all.push((x, x)),
            }
        }
        let every = self.every(s);
        match all.last_mut() {
            Some(r) if every && r.1 == 255 => r.1 = LAST,
            _ if every => all.push((256, LAST)),
            _ => {}
        }
        match all[..] {
            [] => self.e(Op::I(0), &[], Rep::Bool),
            [(a, b)] if a == b => self.is(Cc::Eq, c, a),
            [(1, b)] if b == last => self.is(Cc::Ne, c, 0),
            [(a, b)] if b == last => self.is(Cc::Ge, c, a),
            [(a, b)] => {
                let x = self.add(c, -a);
                self.is(Cc::Ls, x, b - a)
            }
            // The same letter in both cases.
            [(a, x), (y, b)] if a == x && y == b && (a ^ b).count_ones() == 1 => {
                let x = self.e(Op::AK(Alu::Or, a ^ b), &[c], Rep::I32);
                self.is(Cc::Eq, x, a | b)
            }
            // All but one.
            [(1, a), (b, z)] if a + 2 == b && z == last => {
                let (x, y) = (self.is(Cc::Ne, c, a + 1), self.is(Cc::Ne, c, 0));
                self.both(x, y)
            }
            _ => {
                let (at, bit) = self.im.class(s.low);
                let r = self.e(Op::I(at as i64), &[], Rep::Ref);
                let p = self.e(Op::PtrOf, &[r], Rep::Ptr);
                let mut c = c;
                if self.wide {
                    // The table ends at 255. All beyond that are like one that's in the set, or like 0.
                    let (low, like) = (self.is(Cc::Lo, c, 256), self.k(if every { all[0].0 } else { 0 }));
                    c = self.e(Op::Sel, &[low, c, like], Rep::I32);
                    self.f.range.insert(c, (0, 255));
                }
                let x = self.e(Op::LdX(Mt::U8, Alias::Frozen), &[p, c], Rep::I32);
                let x = self.e(Op::AK(Alu::And, bit), &[x], Rep::I32);
                self.is(Cc::Ne, x, 0)
            }
        }
    }
    /// Goes on if there is a character at a position and it's in the set.
    fn is_in(&mut self, s: &Set, at: V, other: B) {
        let (rest, zero) = (self.rest(s), s.has(0));
        if s.low == [u32::MAX; 8] && (!self.wide || self.every(s)) {
            let ok = self.cmp(Cc::Lt, at, self.len);
            return self.check(ok, other);
        }
        let c = self.char(at);
        let ok = self.member(c, s);
        if !zero && rest.is_empty() {
            return self.check(ok, other);
        }
        let second = |g: &mut Self| {
            if !zero {
                let far = g.is(Cc::Hs, c, 256);
                g.check(far, other);
                g.f.bm(g.cur).cold = true;
                return g.far(c, s, &rest);
            }
            let (none, inside) = (g.is(Cc::Eq, c, 0), g.cmp(Cc::Lt, at, g.len));
            let real = g.both(none, inside);
            if rest.is_empty() {
                return real;
            }
            let far = g.far(c, s, &rest);
            g.e(Op::A(Alu::Or), &[real, far], Rep::Bool)
        };
        self.or(ok, second, other);
    }
    /// Does a line end with this character?
    fn is_line(&mut self, c: V) -> V {
        let s = Set::of(&LINE);
        let (x, rest) = (self.member(c, &s), self.rest(&s));
        if rest.is_empty() {
            return x;
        }
        let y = self.far(c, &s, &rest);
        self.e(Op::A(Alu::Or), &[x, y], Rep::Bool)
    }
    /// Several characters in a row, none of them 0.
    fn chars(&mut self, all: &[u32]) {
        let each = if self.wide { 16 } else { 8 };
        for part in all.chunks(64 / each) {
            if part.iter().any(|&c| c >> each != 0) {
                let no = self.e(Op::I(0), &[], Rep::Bool);
                return self.check(no, self.fail);
            }
            let (at, n) = (self.vars[POS], part.len());
            let mut i = self.e(Op::Conv(Conv::Zext), &[at], Rep::I64);
            if self.wide {
                i = self.e(Op::AK(Alu::Shl, 1), &[i], Rep::I64);
            }
            let p = self.e(Op::A(Alu::Add), &[self.text, i], Rep::Ptr);
            let (m, size) = match n * each {
                8 => (Mt::U8, 8),
                16 => (Mt::U16, 16),
                24 | 32 => (Mt::W, 32),
                _ => (Mt::D, 64),
            };
            let rep = if size == 64 { Rep::I64 } else { Rep::I32 };
            let mut w = self.e(Op::Ld(m, 0, Alias::Frozen), &[p], rep);
            if n * each < size {
                w = self.e(Op::AK(Alu::And, (1i64 << (n * each)) - 1), &[w], rep);
            }
            let want = part.iter().rev().fold(0u64, |x, &c| x << each | c as u64);
            let want = if size == 32 { want as i32 as i64 } else { want as i64 };
            let ok = self.e(Op::CmpK(Cc::Eq, rep, want), &[w], Rep::Bool);
            self.check(ok, self.fail);
            self.vars[POS] = self.add(at, n as i64);
        }
    }

    // ----- the search -----
    fn search(&mut self, tree: &Node, once: bool, s: V, groups: usize) -> Res {
        let nothing = self.label();
        let mut top = NO_BLOCK;
        if !once {
            top = self.label();
            self.go(top);
            self.start(top);
            if let (set, false) = first(tree) {
                self.look(&set, s, nothing);
            }
        }
        let from = self.vars[POS];
        self.fail = if once { nothing } else { self.label() };
        let next = self.fail;
        self.node(tree, &Next::End)?;
        // Where everything is, as the runtime tells it.
        let vm = self.e(Op::VmPtr(0), &[], Rep::Ptr);
        for i in 0..groups {
            let (a, b) = if i == 0 { (from, self.vars[POS]) } else { (self.vars[2 * i - 1], self.vars[2 * i]) };
            let (a, b) = (self.e(Op::Conv(Conv::Zext), &[a], Rep::I64), self.e(Op::Conv(Conv::Zext), &[b], Rep::I64));
            let b = self.e(Op::AK(Alu::Shl, 32), &[b], Rep::I64);
            let w = self.e(Op::A(Alu::Or), &[a, b], Rep::I64);
            self.e(Op::St(Mt::D, (abi::vm::ARGS + 8 * i as u32) as i32, Alias::Vm), &[vm, w], Rep::None);
        }
        let yes = self.e(Op::I(1), &[], Rep::Bool);
        self.f.bm(self.cur).term = Term::Ret(Some(yes));
        if !once {
            self.start(next);
            let more = self.cmp(Cc::Lt, from, self.len);
            self.check(more, nothing);
            self.vars.fill(self.none[1]);
            self.seen.fill(false);
            self.unset();
            self.vars[POS] = self.add(from, 1);
            self.go(top);
        }
        self.start(nothing);
        let no = self.e(Op::I(0), &[], Rep::Bool);
        self.f.bm(self.cur).term = Term::Ret(Some(no));
        Ok(())
    }
    /// Moves on to the next character that a match can start with: a few by hand, then sixteen at a time.
    fn look(&mut self, set: &Set, s: V, nothing: B) {
        let (here, maybe) = (self.label(), self.label());
        let at = self.vars[POS];
        for i in 0..4 {
            let next = self.label();
            self.vars[POS] = self.add(at, i);
            self.is_in(set, self.vars[POS], next);
            // Beyond the first, this can be past the end of the text.
            self.go(if i == 0 { here } else { maybe });
            self.start(next);
        }
        let (rows, from) = (self.rows(set), self.add(at, 4));
        let found = self.e(Op::CallRt(if self.wide { Rt::regex_scan2 } else { Rt::regex_scan }), &[rows, s, from], Rep::I32);
        let ok = self.is(Cc::Ge, found, 0);
        self.check(ok, nothing);
        self.vars[POS] = found;
        self.go(here);
        self.start(maybe);
        let ok = self.cmp(Cc::Lt, self.vars[POS], self.len);
        self.check(ok, nothing);
        self.go(here);
        self.start(here);
    }

    // ----- what patterns are made of -----
    fn node(&mut self, n: &Node, next: &Next) -> Res {
        match n {
            Node::Empty => {}
            Node::Set(s) => {
                self.is_in(s, self.vars[POS], self.fail);
                self.vars[POS] = self.add(self.vars[POS], 1);
            }
            Node::Seq(v) => {
                let plain = |x: &Node| if let Node::Set(s) = x { s.single().filter(|&c| c > 0) } else { None };
                let mut i = 0;
                while i < v.len() {
                    let all: Vec<u32> = v[i..].iter().map_while(plain).collect();
                    if all.len() > 1 {
                        self.chars(&all);
                        i += all.len();
                        continue;
                    }
                    self.node(&v[i], &follow(&v[i + 1..], next))?;
                    i += 1;
                }
            }
            Node::Alt(v) => self.either(v, false, next)?,
            Node::Group(i, x) => {
                let (from, to) = (2 * i - 1, 2 * i);
                self.vars[from] = self.vars[POS];
                self.seen[from] = true;
                self.node(x, next)?;
                self.vars[to] = self.vars[POS];
                self.seen[to] = true;
            }
            Node::Repeat { max: 0, .. } => {}
            Node::Repeat { of, min, max, greedy, groups } => match &**of {
                Node::Set(s) => self.run(s, *min as i64, *max, *greedy, next),
                _ if (*min, *max) == (0, 1) => {
                    let mut ways = [(**of).clone(), Node::Empty];
                    if !greedy {
                        ways.swap(0, 1);
                    }
                    self.either(&ways, true, next)?;
                }
                _ => self.rounds(of, *min, *max, *greedy, *groups, next)?,
            },
            Node::Start { line } => {
                let at = self.vars[POS];
                let ok = self.is(Cc::Eq, at, 0);
                if !line {
                    self.check(ok, self.fail);
                    return Ok(());
                }
                let after = |g: &mut Self| {
                    let c = g.before(at);
                    g.is_line(c)
                };
                self.or(ok, after, self.fail);
            }
            Node::End { line } => {
                let at = self.vars[POS];
                let ok = self.cmp(Cc::Eq, at, self.len);
                if !line {
                    self.check(ok, self.fail);
                    return Ok(());
                }
                let ahead = |g: &mut Self| {
                    let c = g.char(at);
                    g.is_line(c)
                };
                self.or(ok, ahead, self.fail);
            }
            Node::Word { not, .. } => {
                let (at, word) = (self.vars[POS], Set::of(&WORD));
                let (a, b) = (self.before(at), self.char(at));
                let (a, b, some) = (self.member(a, &word), self.member(b, &word), self.is(Cc::Ne, at, 0));
                let a = self.both(a, some);
                let mut ok = self.e(Op::Cmp(Cc::Ne, Rep::Bool), &[a, b], Rep::Bool);
                if *not {
                    ok = self.e(Op::Not, &[ok], Rep::Bool);
                }
                self.check(ok, self.fail);
            }
            Node::Look { behind, not, of } => self.glance(*behind, *not, of)?,
            Node::Back { .. } => return Err(Stack),
        }
        Ok(())
    }
    /// The character before a position. At the start of the text, that's something else in front of it.
    fn before(&mut self, at: V) -> V {
        let p = self.e(Op::AK(Alu::Add, -1 - self.wide as i64), &[self.text], Rep::Ptr);
        self.char_of(p, at)
    }

    /// Characters of one set, as many as there are or as few as needed.
    fn run(&mut self, s: &Set, min: i64, max: u32, greedy: bool, next: &Next) {
        let out = self.fail;
        let begin = self.vars[POS];
        // Those that have to be there.
        let first = if min <= 4 { min } else { 0 };
        for i in 0..first {
            let at = self.add(begin, i);
            self.is_in(s, at, out);
        }
        self.vars[POS] = self.add(begin, first);
        if first == max as i64 {
            return;
        }
        let low = self.add(begin, min);
        let most = (max != u32::MAX).then(|| self.add(begin, (max as i64).min(abi::MAX_LEN as i64)));
        if greedy || first < min {
            // All that must or can be there.
            let to = if greedy { most } else { Some(low) };
            let (top, done) = (self.label(), self.label());
            self.go(top);
            self.start(top);
            if let Some(to) = to {
                let ok = self.cmp(Cc::Lt, self.vars[POS], to);
                self.check(ok, done);
            }
            self.is_in(s, self.vars[POS], done);
            self.vars[POS] = self.add(self.vars[POS], 1);
            self.go(top);
            self.start(done);
            if first < min {
                let ok = self.cmp(Cc::Ge, self.vars[POS], low);
                self.check(ok, out);
            }
        }
        let same = min == max as i64;
        let (rest, back) = (self.label(), self.label());
        if greedy {
            // Fewer can't help if what follows can't start with any of these.
            if same || matches!(next, Next::End) || matches!(next, Next::Set(n) if !n.meets(s)) {
                return;
            }
            let (at, least) = (self.var(), self.var());
            (self.vars[at], self.vars[least]) = (self.vars[POS], low);
            self.go(rest);
            self.start(back);
            let ok = self.cmp(Cc::Gt, self.vars[at], self.vars[least]);
            self.check(ok, out);
            self.vars[at] = self.add(self.vars[at], -1);
            self.vars[POS] = self.vars[at];
        } else {
            if same || matches!(next, Next::End) {
                return;
            }
            let (at, limit) = (self.var(), self.var());
            self.vars[at] = self.vars[POS];
            if let Some(most) = most {
                self.vars[limit] = most;
            }
            self.go(rest);
            self.start(back);
            if most.is_some() {
                let ok = self.cmp(Cc::Lt, self.vars[at], self.vars[limit]);
                self.check(ok, out);
            }
            self.is_in(s, self.vars[at], out);
            self.vars[at] = self.add(self.vars[at], 1);
            self.vars[POS] = self.vars[at];
        }
        self.unset();
        self.go(rest);
        self.start(rest);
        self.fail = back;
    }

    /// The first of several ways that works. If `some`, only the one that is nothing at all may take no text.
    fn either(&mut self, v: &[Node], some: bool, next: &Next) -> Res {
        let out = self.fail;
        let (start, which) = (self.var(), self.var());
        self.vars[start] = self.vars[POS];
        let (seen, join) = (self.seen.clone(), self.label());
        let (mut fails, mut all) = (vec![], seen.clone());
        for (i, x) in v.iter().enumerate() {
            let last = i + 1 == v.len();
            let (s, empty) = first(x);
            let other = if last { out } else { self.label() };
            self.fail = other;
            if !last && !empty && matches!(follow(&[Node::Alt(v[i + 1..].to_vec())], next), Next::Set(n) if !n.meets(&s)) {
                // No other way starts with the same characters.
                self.is_in(&s, self.vars[POS], other);
                self.fail = out;
            }
            self.node(x, next)?;
            if some && empty && !matches!(x, Node::Empty) {
                let ok = self.cmp(Cc::Ne, self.vars[POS], self.vars[start]);
                self.check(ok, self.fail);
            }
            fails.push(self.fail);
            self.vars[which] = self.k(i as i64);
            self.go(join);
            all.iter_mut().zip(&self.seen).for_each(|(a, b)| *a |= b);
            if !last {
                self.start(other);
                self.vars[POS] = self.vars[start];
                self.seen = seen.clone();
                self.unset();
            }
        }
        self.seen = all;
        self.fail = fails[0];
        if fails.iter().any(|f| *f != fails[0]) {
            // What comes next goes back into the way that was taken.
            self.fail = self.label();
            self.start(self.fail);
            let (last, rest) = fails.split_last().unwrap();
            for (i, &f) in rest.iter().enumerate() {
                let ok = self.is(Cc::Ne, self.vars[which], i as i64);
                self.check(ok, f);
            }
            self.go(*last);
        }
        self.start(join);
        Ok(())
    }

    /// Several rounds of something larger. That takes no stack if no round has to be given back or done another way.
    fn rounds(&mut self, of: &Node, min: u32, max: u32, greedy: bool, groups: (usize, usize), next: &Next) -> Res {
        let out = self.fail;
        let (s, empty) = first(of);
        let sure = match next {
            Next::End => greedy,
            Next::Set(n) => !empty && !n.meets(&s),
            Next::Any => false,
        };
        if !sure && (min != max || empty) {
            return Err(Stack);
        }
        let counts = min > 0 || max != u32::MAX;
        let (at, count) = (self.var(), self.var());
        let kept: Vec<(usize, usize)> = (2 * groups.0..2 * groups.1).map(|i| (i - 1, self.var())).collect();
        let (top, exit, over) = (self.label(), self.label(), self.label());
        self.vars[count] = self.k(0);
        self.go(top);
        self.start(top);
        if max != u32::MAX {
            let ok = self.is(Cc::Lt, self.vars[count], max as i64);
            self.check(ok, exit);
        }
        if !empty {
            self.is_in(&s, self.vars[POS], over);
        }
        self.vars[at] = self.vars[POS];
        for &(slot, keep) in &kept {
            (self.vars[keep], self.seen[slot]) = (self.vars[slot], false);
        }
        self.unset();
        let failed = self.label();
        self.fail = failed;
        self.node(of, &around(of, min, next))?;
        // Rounds that are over are never done another way if nothing after them can fail.
        if self.fail != failed && !(matches!(next, Next::End) && min <= 1) {
            return Err(Stack);
        }
        if empty {
            // One that takes no text only counts if it's needed.
            let moved = self.cmp(Cc::Ne, self.vars[POS], self.vars[at]);
            let needed = self.is(Cc::Lt, self.vars[count], min as i64);
            let ok = self.e(Op::A(Alu::Or), &[moved, needed], Rep::Bool);
            self.check(ok, self.fail);
        }
        if counts {
            self.vars[count] = self.add(self.vars[count], 1);
        }
        self.go(top);
        self.start(failed);
        self.vars[POS] = self.vars[at];
        kept.iter().for_each(|&(slot, keep)| self.vars[slot] = self.vars[keep]);
        self.go(over);
        self.start(over);
        if min > 0 {
            let ok = self.is(Cc::Ge, self.vars[count], min as i64);
            self.check(ok, out);
        }
        self.go(exit);
        self.start(exit);
        self.fail = out;
        Ok(())
    }

    /// Looks at what comes next, or came before, without taking it.
    fn glance(&mut self, behind: bool, not: bool, of: &Node) -> Res {
        let (out, at) = (self.fail, self.var());
        self.vars[at] = self.vars[POS];
        let seen = self.seen.clone();
        let free = self.label();
        if not {
            self.fail = free;
        }
        if behind {
            // Only a fixed number of characters.
            let parts = match of {
                Node::Empty => &[],
                Node::Seq(v) => &v[..],
                x => std::slice::from_ref(x),
            };
            let sets: Vec<&Set> = parts.iter().map(|x| if let Node::Set(s) = x { Ok(s) } else { Err(Stack) }).collect::<Result<_, _>>()?;
            let n = sets.len() as i64;
            let ok = self.is(Cc::Ge, self.vars[POS], n);
            self.check(ok, self.fail);
            for (i, s) in sets.into_iter().enumerate() {
                let p = self.add(self.vars[at], i as i64 - n);
                self.is_in(s, p, self.fail);
            }
        } else {
            self.node(of, &Next::End)?;
        }
        if not {
            self.go(out);
            self.start(free);
            self.seen = seen;
            self.unset();
        }
        self.vars[POS] = self.vars[at];
        self.fail = out;
        Ok(())
    }
}
