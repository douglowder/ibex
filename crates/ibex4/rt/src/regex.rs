//! Regular expression objects, and what strings do with them.

use crate::object;
use crate::ops::to_str;
use crate::text::{self, Out, Text};
use crate::vm::*;
use crate::{array, num, sys};
use alloc::vec::Vec;
use ibex4_abi::{self as abi, Kind, REGEX_FLAGS as FLAGS, REGEX_LAST as LAST, REGEX_PROGRAM as PROGRAM, REGEX_SIZE as SIZE, REGEX_SOURCE as SOURCE, shape};
use ibex4_regex::{Flags, Matcher, Problem, Regex};

/// The programs of patterns, shared by all objects with the same source and flags.
#[derive(Default)]
pub struct Programs {
    list: Vec<Program>,
    hashes: Vec<u32>,
    made: u64,
    /// The programs of literals, by where their source and their flags are.
    literals: Vec<(R, R, u64)>,
    /// The last match.
    found: Matcher,
    /// Where it and its groups are, while text is being replaced and nothing else does the same.
    spots: Vec<Option<(usize, usize)>>,
    /// The same for all matches of simple patterns.
    pub cuts: Vec<u32>,
    /// The shape of objects that inherit nothing.
    bare: u32,
}
struct Program {
    id: u64,
    source: Vec<u16>,
    re: Regex,
}
/// When there are more than this, new ones take the places of old ones, which are made again if they're needed.
const MANY: u64 = 1024;

/// The number of the program for a literal, whose source and flags are atoms.
fn known(vm: Vm, source: R, flags: R) -> Res<u64> {
    let i = (source >> 3 ^ flags) as usize & 63;
    let p = &mut vm.s().regexes;
    p.literals.resize(64, (0, 0, 0));
    let (s, f, id) = p.literals[i];
    if (s, f) == (source, flags) && p.list[(id % MANY) as usize].id == id {
        return Ok(id);
    }
    let id = program(vm, source, flags)?;
    vm.s().regexes.literals[i] = (source, flags, id);
    Ok(id)
}
fn program(vm: Vm, source: R, flags: R) -> Res<u64> {
    let f: Vec<u16> = text::text(vm, flags).iter().collect();
    let Some(f) = Flags::new(&f) else {
        let m = text::new(vm, "Invalid flags supplied to RegExp constructor.");
        return object::syntax_error(vm, m);
    };
    let (s, p) = (text::text(vm, source), &mut vm.s().regexes);
    let h = text::hash_text(s);
    for (i, _) in p.hashes.iter().enumerate().filter(|x| *x.1 == h) {
        let x = &p.list[i];
        if x.re.flags == f && s.len() == x.source.len() && s.iter().eq(x.source.iter().copied()) {
            return Ok(x.id);
        }
    }
    let source: Vec<u16> = s.iter().collect();
    let all = unsafe { core::slice::from_raw_parts(vm.s().p.patterns, vm.s().p.npatterns as usize) };
    let told = all.iter().find(|x| x[1] == f.bits() && text::text(vm, x[0]).same(s));
    let long: Option<Vec<u16>> = told.filter(|x| x[4] != 0).map(|x| text::text(vm, x[4]).iter().collect());
    let re = match Regex::new(long.as_ref().unwrap_or(&source), f) {
        Ok(mut re) => {
            if let Some(x) = told {
                re.native = [x[2], x[3]].map(|at| if at == abi::NO_CODE { 0 } else { vm.s().p.code as usize + at as usize });
            }
            re
        }
        Err(Problem::Missing(m)) => sys::unsupported(m),
        Err(Problem::Wrong(m)) => {
            let m = text::new(vm, &m);
            return object::syntax_error(vm, m);
        }
    };
    let (id, i) = (p.made, (p.made % MANY) as usize);
    p.made += 1;
    if i == p.list.len() {
        p.list.push(Program { id, source, re });
        p.hashes.push(h);
    } else {
        p.list[i] = Program { id, source, re };
        p.hashes[i] = h;
    }
    Ok(id)
}
fn code(vm: Vm, r: R) -> &'static Regex {
    let mut id = vm.d(r + PROGRAM);
    let p = &vm.s().regexes.list;
    if p.get((id % MANY) as usize).is_none_or(|p| p.id != id) {
        id = program(vm, vm.w(r + SOURCE), vm.w(r + FLAGS)).unwrap_or_else(|_| sys::die("a pattern went bad"));
        vm.set_d(r + PROGRAM, id);
    }
    &vm.s().regexes.list[(id % MANY) as usize].re
}

pub fn new(vm: Vm, source: R, flags: R) -> Res<R> {
    let (source, flags) = (text::flat(vm, source), text::flat(vm, flags));
    let atoms = text::is_atom(vm, source) && text::is_atom(vm, flags);
    let id = if atoms { known(vm, source, flags)? } else { program(vm, source, flags)? };
    let r = crate::gc::object(vm, shape::REGEX, SIZE);
    vm.set_w(r + SOURCE, source);
    vm.set_w(r + FLAGS, flags);
    vm.set_d(r + LAST, abi::int(0));
    vm.set_d(r + PROGRAM, id);
    Ok(r)
}
/// `new RegExp(pattern, flags)`.
pub fn construct(vm: Vm, a: &[V]) -> Res<V> {
    let given = |i: usize| a.get(i).copied().filter(|&v| v != UNDEF);
    let old = given(0).and_then(|v| of(vm, v));
    let empty = vm.s().names.empty;
    let source = match (old, given(0)) {
        (Some(r), _) => vm.w(r + SOURCE),
        (_, Some(v)) => to_str(vm, v)?,
        _ => empty,
    };
    let flags = match (given(1), old) {
        (Some(v), _) => to_str(vm, v)?,
        (_, Some(r)) => vm.w(r + FLAGS),
        _ => empty,
    };
    new(vm, source, flags).map(abi::reference)
}
/// The regular expression that a value is.
pub fn of(vm: Vm, v: V) -> Option<R> {
    (is_ref(v) && vm.kind(v as R) == Kind::Regex).then_some(v as R)
}
fn this(vm: Vm, v: V) -> Res<R> {
    match of(vm, v) {
        Some(r) => Ok(r),
        None => crate::fail::not_receiver(vm, v, text::new(vm, "RegExp.prototype.exec")),
    }
}

// ----- properties -----
pub fn get(vm: Vm, r: R, name: R) -> Option<V> {
    let (n, f) = (&vm.s().names, code(vm, r).flags);
    let all = [
        (n.has_indices, f.indices),
        (n.global, f.global),
        (n.ignore_case, f.ignore_case),
        (n.multiline, f.multiline),
        (n.dot_all, f.dot_all),
        (n.unicode, f.unicode),
        (n.unicode_sets, f.sets),
        (n.sticky, f.sticky),
    ];
    if name == n.last_index {
        return Some(vm.d(r + LAST));
    }
    if name == n.source {
        let mut o = Out::default();
        source(vm, r, &mut o);
        return Some(abi::reference(o.done(vm)));
    }
    if name == n.flags {
        let mut o = Out::default();
        flags(f, &mut o);
        return Some(abi::reference(o.done(vm)));
    }
    all.iter().find(|x| x.0 == name).map(|x| boolean(x.1))
}
/// Returns false if the property isn't one that every regular expression has.
pub fn set(vm: Vm, r: R, name: R, v: V) -> Res<bool> {
    if name == vm.s().names.last_index {
        if crate::frozen::is(vm, r) {
            return crate::fail::fixed(vm, abi::reference(r), name, false);
        }
        vm.set_d(r + LAST, v);
        vm.barrier(r);
        return Ok(true);
    }
    if get(vm, r, name).is_some() {
        return crate::fail::fixed(vm, abi::reference(r), name, true);
    }
    Ok(false)
}
/// Does matching write where to go on?
pub fn moves(vm: Vm, r: R) -> bool {
    let f = text::text(vm, vm.w(r + FLAGS));
    (0..f.len()).any(|i| matches!(f.at(i), 103 | 121))
}
fn flags(f: Flags, o: &mut Out) {
    let all = [(f.indices, b"d"), (f.global, b"g"), (f.ignore_case, b"i"), (f.multiline, b"m"), (f.dot_all, b"s"), (f.unicode, b"u"), (f.sets, b"v"), (f.sticky, b"y")];
    all.iter().filter(|x| x.0).for_each(|x| o.ascii(x.1));
}
/// The pattern as it would be written between slashes.
fn source(vm: Vm, r: R, o: &mut Out) {
    let s = text::text(vm, vm.w(r + SOURCE));
    if s.len() == 0 {
        return o.ascii(b"(?:)");
    }
    let (mut class, mut escaped) = (false, false);
    for c in s.iter() {
        let was = core::mem::replace(&mut escaped, false);
        match c {
            47 if !was && !class => o.ascii(b"\\/"),
            10 | 13 => o.ascii(match (was, c) {
                (true, 10) => b"n",
                (true, _) => b"r",
                (_, 10) => b"\\n",
                _ => b"\\r",
            }),
            _ => {
                match c {
                    92 => escaped = !was,
                    91 if !was => class = true,
                    93 if !was => class = false,
                    _ => {}
                }
                o.push(c);
            }
        }
    }
}
pub fn written(vm: Vm, r: R) -> Out {
    let mut o = Out::default();
    o.ascii(b"/");
    source(vm, r, &mut o);
    o.ascii(b"/");
    flags(code(vm, r).flags, &mut o);
    o
}

// ----- matching -----
/// Looks for a match in a flat string, or only at the position if `here`.
fn find(vm: Vm, re: &Regex, s: R, at: usize, here: bool) -> bool {
    let (m, t) = (&mut vm.s().regexes.found, text::view(vm, s));
    // The machine code looks where the flags say.
    let code = if here == re.flags.sticky || t.len() == 0 { re.native } else { [0; 2] };
    let run = |m: &mut ibex4_regex::Matcher, code: usize| {
        let yes = at <= t.len() && crate::unwind::matches(vm, code, s, at as u32);
        if yes {
            m.take(unsafe { core::slice::from_raw_parts(vm.at(abi::vm::ARGS) as *const [u32; 2], re.groups) });
        }
        yes
    };
    match t {
        Text::One(_) if code[0] != 0 && (here || re.runs().is_none()) => run(m, code[0]),
        Text::Two(_) if code[1] != 0 => run(m, code[1]),
        // Strings end inside the cage, where everything can be read.
        Text::One(t) => unsafe { re.narrow_in(m, t, at, here) },
        Text::Two(t) => re.wide(m, t, at, here),
    }
}
/// The first place from a position on with a character of a set, whose table is in the image.
pub fn scan(vm: Vm, rows: R, s: R, at: usize) -> Option<usize> {
    let Text::One(t) = text::view(vm, s) else { return None };
    unsafe { (*(vm.at(rows) as *const ibex4_regex::Scan)).find_in(t, at) }
}
/// The same for text with two bytes per character.
pub fn scan2(vm: Vm, rows: R, s: R, at: usize) -> Option<usize> {
    let Text::Two(t) = text::view(vm, s) else { return None };
    unsafe { ibex4_regex::Wide::at(vm.at(rows)).find_in(t, at) }
}
/// Is it a character above 255 in such a set?
pub fn far(vm: Vm, rows: R, c: u16) -> bool {
    unsafe { ibex4_regex::Wide::at(vm.at(rows)) }.far(c)
}
fn found(vm: Vm, i: usize) -> Option<(usize, usize)> {
    vm.s().regexes.found.group(i)
}
/// Where to look for the next match. After an empty one, that's one character further on.
fn after(re: &Regex, s: Text, (from, to): (usize, usize)) -> usize {
    match to {
        _ if from != to => to,
        _ if re.flags.points() && to < s.len() => to + s.point(to).1,
        _ => to + 1,
    }
}
/// Where all matches begin and end, if that's easy to tell. The list has to be given back.
fn marks(vm: Vm, re: &Regex, t: Text) -> Option<Vec<u32>> {
    let Text::One(t) = t else { return None };
    let mut list = core::mem::take(&mut vm.s().regexes.cuts);
    list.clear();
    if unsafe { re.marks(t, &mut list) } {
        return Some(list);
    }
    vm.s().regexes.cuts = list;
    None
}
/// Appends the pieces of a string with one byte per character that lie between marks.
fn cut_at(vm: Vm, s: R, cuts: Vec<u32>, limit: u32, out: R) {
    let Text::One(t) = text::view(vm, s) else { return };
    let mut from = 0;
    if limit == u32::MAX && vm.shape(out) == abi::shape::ARR_REF {
        // Of the usual kind there are as many as marks, and one more.
        let n = cuts.len() as u32 / 2 + 1;
        let p = array::grow(vm, out, n);
        for i in 0..n {
            let (to, next) = if i + 1 < n { (cuts[2 * i as usize] as usize, cuts[2 * i as usize + 1] as usize) } else { (t.len(), 0) };
            let x = text::cut(vm, s, t, from, to);
            vm.set_w(p + 4 * i, x);
            vm.set_w(out + abi::ARR_LEN, i + 1);
            vm.barrier(p - abi::ELEM_DATA);
            from = next;
        }
        vm.s().regexes.cuts = cuts;
        return;
    }
    array::grow(vm, out, (cuts.len() as u32 / 2 + 1).min(limit));
    for x in cuts.chunks_exact(2).chain([&[t.len() as u32, 0][..]]).take(limit as usize) {
        array::push(vm, out, abi::reference(text::cut(vm, s, t, from, x[0] as usize)));
        from = x[1] as usize;
    }
    vm.s().regexes.cuts = cuts;
}
/// Splits a flat string with one byte per character at every one that is this.
pub fn split_byte(vm: Vm, s: R, t: &[u8], c: u8, limit: u32, out: R) {
    let mut list = core::mem::take(&mut vm.s().regexes.cuts);
    list.clear();
    unsafe { ibex4_regex::marks_of(c, t, &mut list) };
    cut_at(vm, s, list, limit, out);
}
/// Matches as `exec` does: from `lastIndex` if the flags say so, which then moves.
fn run(vm: Vm, r: R, s: R) -> Res<bool> {
    let re = code(vm, r);
    if !re.flags.global && !re.flags.sticky {
        if vm.d(r + LAST) != abi::int(0) {
            crate::ops::to_number(vm, vm.d(r + LAST))?;
        }
        return Ok(find(vm, re, s, 0, false));
    }
    let from = num::integer(crate::ops::to_number(vm, vm.d(r + LAST))?).max(0) as usize;
    let yes = from <= text::len(vm, s) && find(vm, re, s, from, re.flags.sticky);
    vm.set_d(r + LAST, abi::int(if yes { found(vm, 0).unwrap().1 as i32 } else { 0 }));
    Ok(yes)
}
pub fn test(vm: Vm, r: V, s: R) -> Res<V> {
    let r = this(vm, r)?;
    run(vm, r, s).map(boolean)
}
/// The same for something that is one for sure, and any string.
pub fn is_in(vm: Vm, r: R, s: R) -> Res<bool> {
    run(vm, r, text::flat(vm, s))
}
/// Matches as `exec` does, and leaves where the first groups are in the list of arguments: where each starts and ends,
/// as 32-bit numbers. One that isn't there starts at -1.
pub fn spots(vm: Vm, r: R, s: R, n: u32) -> Res<bool> {
    let yes = run(vm, r, s)?;
    if yes {
        leave(vm, code(vm, r), n as usize);
    }
    Ok(yes)
}
fn leave(vm: Vm, re: &Regex, n: usize) {
    for i in 0..n {
        let (a, b) = if i < re.groups { found(vm, i) } else { None }.map_or((u32::MAX, 0), |(a, b)| (a as u32, b as u64));
        vm.set_d(abi::vm::ARGS + 8 * i as u32, a as u64 | b << 32);
    }
}
pub fn exec(vm: Vm, r: V, s: R, made: u32) -> Res<V> {
    let r = this(vm, r)?;
    Ok(if run(vm, r, s)? { abi::reference(result(vm, code(vm, r), s, made)) } else { NULL })
}
fn piece(vm: Vm, s: R, at: Option<(usize, usize)>) -> V {
    at.map_or(UNDEF, |(a, b)| abi::reference(text::part(vm, s, a, b)))
}
/// The array that describes the last match. `made` says how the array stores what's in it.
fn result(vm: Vm, re: &Regex, s: R, made: u32) -> R {
    let a = array::new(vm, made & 255, 0, re.groups as u32);
    for i in 0..re.groups {
        let x = piece(vm, s, found(vm, i));
        array::push(vm, a, x);
    }
    let n = &vm.s().names;
    let g = groups(vm, re, |i| array::raw(vm, a, i as u32));
    let base = vm.s().temps.len();
    vm.s().temps.extend([(found(vm, 0).unwrap().0 as f64).to_bits(), abi::reference(s), g]);
    let x = object::build(vm, &[n.index, n.input, n.groups], base, false);
    vm.s().temps.truncate(base);
    vm.set_extra(a, x);
    if re.flags.indices {
        let b = array::new(vm, 0, 0, re.groups as u32);
        for i in 0..re.groups {
            let mut y = UNDEF;
            if let Some((from, to)) = found(vm, i) {
                let p = array::new(vm, 0, 0, 2);
                array::push(vm, p, abi::int(from as i32));
                array::push(vm, p, abi::int(to as i32));
                y = abi::reference(p);
            }
            array::push(vm, b, y);
        }
        let g = groups(vm, re, |i| array::raw(vm, b, i as u32));
        let y = object::adding(vm, b);
        object::add(vm, y, n.groups, g, 0);
        object::add(vm, x, n.indices, abi::reference(b), 0);
    }
    a
}
/// An object that inherits nothing.
pub fn bare(vm: Vm) -> R {
    if vm.s().regexes.bare == 0 {
        vm.s().regexes.bare = object::add_shape(vm, Kind::Object, 16, 0, object::Shape::under(abi::EMPTY));
    }
    crate::gc::object(vm, vm.s().regexes.bare, 16)
}
/// The object with the groups that have names, or undefined if there are none.
fn groups(vm: Vm, re: &Regex, of: impl Fn(usize) -> V) -> V {
    if re.names.is_empty() {
        return UNDEF;
    }
    let g = bare(vm);
    for (name, which) in &re.names {
        let k = text::new2(vm, name);
        let k = text::atom(vm, k);
        let x = which.iter().map(|&i| of(i)).find(|&x| x != UNDEF).unwrap_or(UNDEF);
        object::add(vm, g, k, x, 0);
    }
    abi::reference(g)
}

/// What the library written in JavaScript uses, so that replacing with a function makes no arrays: looks for a match from
/// a position in the text on, and leaves where its first groups are.
pub fn look(vm: Vm, r: V, s: V, at: V, n: V) -> Res<V> {
    let (r, s) = (this(vm, r)?, text::flat(vm, s as R));
    let re = code(vm, r);
    let yes = find(vm, re, s, number(at) as usize, re.flags.sticky);
    if yes {
        leave(vm, re, number(n) as usize);
    }
    Ok(boolean(yes))
}

// ----- strings -----
fn pattern(vm: Vm, v: V) -> Res<R> {
    match of(vm, v) {
        Some(r) => Ok(r),
        None => Ok(construct(vm, &[v])? as R),
    }
}
pub fn matches(vm: Vm, s: R, by: V, made: u32) -> Res<V> {
    let r = pattern(vm, by)?;
    let re = code(vm, r);
    if !re.flags.global {
        return exec(vm, abi::reference(r), s, made);
    }
    vm.set_d(r + LAST, abi::int(0));
    let out = array::new(vm, made & 255, 0, 0);
    if let (Text::One(t), Some(list)) = (text::view(vm, s), marks(vm, re, text::view(vm, s))) {
        array::grow(vm, out, list.len() as u32 / 2);
        for x in list.chunks_exact(2) {
            array::push(vm, out, abi::reference(text::cut(vm, s, t, x[0] as usize, x[1] as usize)));
        }
        vm.s().regexes.cuts = list;
        return Ok(if array::len(vm, out) == 0 { NULL } else { abi::reference(out) });
    }
    let mut at = 0;
    while at <= text::len(vm, s) && find(vm, re, s, at, re.flags.sticky) {
        let m = found(vm, 0);
        let x = piece(vm, s, m);
        array::push(vm, out, x);
        at = after(re, text::view(vm, s), m.unwrap());
    }
    Ok(if array::len(vm, out) == 0 { NULL } else { abi::reference(out) })
}
pub fn search(vm: Vm, s: R, by: V) -> Res<V> {
    let r = pattern(vm, by)?;
    Ok(abi::int(first(vm, r, s)))
}
/// Where the first match in a string begins, or -1.
pub fn first(vm: Vm, r: R, s: R) -> i32 {
    let re = code(vm, r);
    if find(vm, re, s, 0, re.flags.sticky) { found(vm, 0).unwrap().0 as i32 } else { -1 }
}
pub fn split(vm: Vm, r: R, s: R, limit: u32, out: R) {
    let (re, t) = (code(vm, r), text::view(vm, s));
    let add = |x: V| {
        array::push(vm, out, x);
        array::len(vm, out) >= limit
    };
    if limit == 0 || t.len() == 0 && find(vm, re, s, 0, true) {
        return;
    }
    if let Some(cuts) = marks(vm, re, t) {
        return cut_at(vm, s, cuts, limit, out);
    }
    let (mut from, mut at) = (0, 0);
    while at < t.len() && find(vm, re, s, at, false) {
        let (a, b) = found(vm, 0).unwrap();
        if a >= t.len() {
            break;
        }
        if b == from {
            at = after(re, t, (a, a));
            continue;
        }
        if add(piece(vm, s, Some((from, a)))) || (1..re.groups).any(|i| add(piece(vm, s, found(vm, i)))) {
            return;
        }
        (from, at) = (b, after(re, t, (a, b)).min(b));
    }
    add(piece(vm, s, Some((from, t.len()))));
}

/// `replace` and `replaceAll`.
pub fn replace(vm: Vm, s: R, by: V, with: V, all: bool) -> Res<V> {
    let call = is_ref(with) && matches!(vm.kind(with as R), Kind::Function | Kind::Builtin);
    let text_of = |v: V| to_str(vm, v).map(|r| text::flat(vm, r));
    let r = of(vm, by);
    // Both are made into text before anything is looked for.
    let x = if r.is_none() { text_of(by)? } else { 0 };
    let how = if call { 0 } else { text_of(with)? };
    let re = r.map(|r| code(vm, r));
    let mut all = all;
    if let (Some(r), Some(re)) = (r, re) {
        if all && !re.flags.global {
            return vm.type_error("String.prototype.replaceAll called with a non-global RegExp argument");
        }
        all = re.flags.global;
        if all {
            vm.set_d(r + LAST, abi::int(0));
        }
    }
    if let Some(re) = re.filter(|re| !call && !re.flags.sticky) {
        return Ok(abi::reference(put_text(vm, re, s, how, all)));
    }
    let t = text::view(vm, s);
    let mut o = Out::new(vm);
    let (mut from, mut at) = (0, 0);
    let mut spots = core::mem::take(&mut vm.s().regexes.spots);
    loop {
        spots.clear();
        match (r, re) {
            (Some(r), Some(re)) => {
                if !(if all { at <= t.len() && find(vm, re, s, at, re.flags.sticky) } else { run(vm, r, s)? }) {
                    break;
                }
                spots.extend((0..re.groups).map(|i| found(vm, i)));
            }
            _ => match t.find(text::view(vm, x), at) {
                Some(i) => spots.push(Some((i, i + text::len(vm, x)))),
                None => break,
            },
        }
        let (a, b) = spots[0].unwrap();
        o.text(t.part(from, a));
        if call {
            // On the stack, where the collector sees them.
            let mut args = [UNDEF; abi::vm::NARGS as usize];
            let n = spots.len();
            if n + 3 > args.len() {
                sys::unsupported("a pattern with this many groups");
            }
            spots.iter().enumerate().for_each(|(i, m)| args[i] = piece(vm, s, *m));
            args[n] = abi::int(a as i32);
            args[n + 1] = abi::reference(s);
            let named = re.is_some_and(|re| !re.names.is_empty());
            if let (true, Some(re)) = (named, re) {
                args[n + 2] = groups(vm, re, |i| args[i]);
            }
            let y = crate::call(vm, with, UNDEF, &args[..n + 2 + named as usize])?;
            let y = to_str(vm, y)?;
            o.text(text::text(vm, y));
        } else {
            expand(&mut o, text::view(vm, how), t, &spots, re);
        }
        from = b;
        at = match re {
            Some(re) => after(re, t, (a, b)),
            None => b + (a == b) as usize,
        };
        if !all {
            break;
        }
    }
    vm.s().regexes.spots = spots;
    if from == 0 && at == 0 {
        vm.s().scratch.0 = o.one;
        return Ok(abi::reference(s));
    }
    o.text(t.part(from, t.len()));
    Ok(abi::reference(o.done(vm)))
}
/// The same for a regular expression and text in one piece.
pub fn put(vm: Vm, s: R, r: R, how: R, all: bool) -> Res<R> {
    let re = code(vm, r);
    if re.flags.sticky || all && !re.flags.global {
        return replace(vm, abi::reference(s) as R, abi::reference(r), abi::reference(how), all).map(|v| v as R);
    }
    if re.flags.global {
        vm.set_d(r + LAST, abi::int(0));
    }
    Ok(put_text(vm, re, s, how, re.flags.global))
}
/// Replaces matches by text.
fn put_text(vm: Vm, re: &Regex, s: R, how: R, all: bool) -> R {
    let (t, how) = (text::view(vm, s), text::view(vm, how));
    let plain = how.len() == 0 || how.find(Text::One(b"$"), 0).is_none();
    if let Some(list) = if all && plain && re.runs().is_some() { marks(vm, re, t) } else { None } {
        let mut r = s;
        if !list.is_empty() {
            let (mut o, mut from) = (Out::new(vm), 0);
            for x in list.chunks_exact(2) {
                o.text(t.part(from, x[0] as usize));
                o.text(how);
                from = x[1] as usize;
            }
            o.text(t.part(from, t.len()));
            r = o.done(vm);
        }
        vm.s().regexes.cuts = list;
        return r;
    }
    if !find(vm, re, s, 0, false) {
        return s;
    }
    let (mut o, mut from) = (Out::new(vm), 0);
    loop {
        let (a, b) = found(vm, 0).unwrap();
        o.text(t.part(from, a));
        if plain {
            o.text(how);
        } else {
            let spots: Vec<_> = (0..re.groups).map(|i| found(vm, i)).collect();
            expand(&mut o, how, t, &spots, Some(re));
        }
        from = b;
        let at = after(re, t, (a, b));
        if !all || at > t.len() || !find(vm, re, s, at, false) {
            break;
        }
    }
    o.text(t.part(from, t.len()));
    o.done(vm)
}
/// Writes a replacement, in which `$1` and the like stand for parts of the match.
fn expand(o: &mut Out, how: Text, t: Text, spots: &[Option<(usize, usize)>], re: Option<&Regex>) {
    let (a, b) = spots[0].unwrap();
    let mut i = 0;
    let digit = |i: usize| (i < how.len() && (48..58).contains(&how.at(i))).then(|| how.at(i) as usize - 48);
    while i < how.len() {
        let c = how.at(i);
        i += 1;
        if c != 36 || i == how.len() {
            o.push(c);
            continue;
        }
        let piece = |o: &mut Out, m: Option<(usize, usize)>| if let Some((a, b)) = m { o.text(t.part(a, b)) };
        i += 1;
        match how.at(i - 1) {
            36 => o.push(36),
            38 => o.text(t.part(a, b)),
            96 => o.text(t.part(0, a)),
            39 => o.text(t.part(b, t.len())),
            60 if re.is_some_and(|re| !re.names.is_empty()) && (i..how.len()).any(|k| how.at(k) == 62) => {
                let end = (i..how.len()).find(|&k| how.at(k) == 62).unwrap();
                let which = re.unwrap().names.iter().find(|n| how.part(i, end).iter().eq(n.0.iter().copied()));
                piece(o, which.and_then(|n| n.1.iter().find_map(|&g| spots[g])));
                i = end + 1;
            }
            _ => {
                let one = digit(i - 1);
                let two = one.and_then(|x| digit(i).map(|y| 10 * x + y)).filter(|n| (1..spots.len()).contains(n));
                match (two, one.filter(|n| (1..spots.len()).contains(n))) {
                    (Some(n), _) => {
                        i += 1;
                        piece(o, spots[n]);
                    }
                    (_, Some(n)) => piece(o, spots[n]),
                    _ => {
                        o.push(36);
                        i -= 1;
                    }
                }
            }
        }
    }
}
