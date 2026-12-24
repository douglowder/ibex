//! The matcher. It keeps the places to go back to on a stack of its own, so patterns can't exhaust the real one.

use crate::code::{How, Inst};
use crate::set::{LINE, Set, WORD, canon};
use crate::Regex;
use crate::scan::Scan;
use alloc::vec::Vec;

pub const NONE: u32 = u32::MAX;

/// What a failure undoes or tries next.
#[derive(Clone, Copy)]
enum Frame {
    /// Go on at a place in the code and the text.
    Try { pc: u32, pos: u32 },
    /// Set a slot back.
    Undo { slot: u32, old: u32 },
    /// Give back one more character, down to `min`.
    Fewer { pc: u32, min: u32, pos: u32 },
    /// Take one more character, up to a number of them.
    More { pc: u32, left: u32, pos: u32 },
    /// The inside of a lookahead or lookbehind has no other way to match.
    Look { pc: u32, pos: u32 },
}

/// What is known about a run of characters from the times it was tried before, wherever that was. Without it, going back
/// can take time that grows with the square of the text's length, or worse: `.*[^/]*x` tries every end of its second part
/// again for each end of the first.
#[derive(Clone, Copy)]
struct Past {
    /// From any place between these two, the run can go on to the second.
    from: u32,
    to: u32,
    /// Nothing after the run matches at any of these places.
    low: u32,
    high: u32,
    /// The run can't go on after the last of them.
    closed: bool,
}
impl Past {
    const NEW: Past = Past { from: 1, to: 0, low: 1, high: 0, closed: false };
    #[inline(always)]
    fn has(&self, i: usize) -> bool {
        self.low as usize <= i && i <= self.high as usize
    }
    fn failed(&mut self, i: u32) {
        if i + 1 == self.low {
            self.low = i;
        } else if i > 0 && i - 1 == self.high && self.low <= self.high {
            (self.high, self.closed) = (i, false);
        } else if !self.has(i as usize) {
            (self.low, self.high, self.closed) = (i, i, false);
        }
    }
}

/// The memory for a match, to be used again.
#[derive(Default)]
pub struct Matcher {
    stack: Vec<Frame>,
    slots: Vec<u32>,
    past: Vec<Past>,
}
impl Matcher {
    /// Takes over a match that machine code found: where each group starts and ends.
    pub fn take(&mut self, spots: &[[u32; 2]]) {
        self.slots.clear();
        self.slots.extend_from_slice(spots.as_flattened());
    }
    /// Where a group's match is.
    pub fn group(&self, i: usize) -> Option<(usize, usize)> {
        let (a, b) = (self.slots[2 * i], self.slots[2 * i + 1]);
        (a != NONE && b != NONE).then_some((a as usize, b as usize))
    }
}

/// Matches that are nothing but a number of characters of a set, as many as there are.
#[derive(Clone, Copy)]
pub struct Runs<'a> {
    scan: &'a Scan,
    min: usize,
    max: usize,
}
impl Runs<'_> {
    /// The first match from a position on, in text that has 15 more bytes after it, whatever they are.
    #[inline(always)]
    pub unsafe fn next(self, t: &[u8], mut at: usize) -> Option<(usize, usize)> {
        loop {
            let a = unsafe { self.scan.find_in(t, at) }?;
            let end = if self.max >= t.len() - a { t.len() } else { a + self.max };
            let b = unsafe { self.scan.past(&t[..end], a + 1) };
            if b - a >= self.min {
                return Some((a, b));
            }
            at = b;
        }
    }
}

trait Unit: Copy {
    fn get(self) -> u32;
    /// The first place from `i` on with a character of this set.
    #[inline]
    fn find(t: &[Self], i: usize, (s, _): &(Set, Scan)) -> Option<usize> {
        t.get(i..)?.iter().position(|c| s.has(c.get())).map(|n| i + n)
    }
    /// The first place from `i` on that has another character, or the end.
    #[inline]
    fn end(t: &[Self], i: usize, s: &Set, _: &Scan) -> usize {
        t[i..].iter().position(|c| !s.has(c.get())).map_or(t.len(), |n| i + n)
    }
}
impl Unit for u8 {
    #[inline(always)]
    fn get(self) -> u32 {
        self as u32
    }
    #[inline(always)]
    fn find(t: &[u8], i: usize, (_, s): &(Set, Scan)) -> Option<usize> {
        s.find(t, i)
    }
    #[inline(always)]
    fn end(t: &[u8], i: usize, _: &Set, s: &Scan) -> usize {
        s.end(t, i)
    }
}
impl Unit for u16 {
    #[inline(always)]
    fn get(self) -> u32 {
        self as u32
    }
}
/// The character at a position, and how many units it takes.
#[inline(always)]
fn ahead<T: Unit, const POINTS: bool>(t: &[T], i: usize) -> Option<(u32, usize)> {
    let a = t.get(i)?.get();
    if POINTS && (0xD800..0xDC00).contains(&a) {
        if let Some(b) = t.get(i + 1).map(|b| b.get()).filter(|b| (0xDC00..0xE000).contains(b)) {
            return Some((0x10000 + ((a - 0xD800) << 10) + (b - 0xDC00), 2));
        }
    }
    Some((a, 1))
}
/// The character before a position.
#[inline(always)]
fn before<T: Unit, const POINTS: bool>(t: &[T], i: usize) -> Option<(u32, usize)> {
    let b = t.get(i.checked_sub(1)?)?.get();
    if POINTS && (0xDC00..0xE000).contains(&b) && i > 1 {
        let a = t[i - 2].get();
        if (0xD800..0xDC00).contains(&a) {
            return Some((0x10000 + ((a - 0xD800) << 10) + (b - 0xDC00), 2));
        }
    }
    Some((b, 1))
}
fn line_end(c: u32) -> bool {
    LINE.iter().any(|r| r.0 <= c && c <= r.1)
}
fn word(c: u32, wide: bool) -> bool {
    WORD.iter().any(|r| r.0 <= c && c <= r.1) || wide && (c == 0x17F || c == 0x212A)
}

/// What must come next for anything from some place in the code on to match, as far as that's easy to tell.
enum Need<'a> {
    Any,
    One(u32),
    Set(&'a Set),
    /// The end of the text.
    End,
}
impl Need<'_> {
    #[inline(always)]
    fn at<T: Unit>(&self, t: &[T], i: usize) -> bool {
        match self {
            Need::Any => true,
            Need::One(c) => i < t.len() && t[i].get() == *c,
            Need::Set(s) => i < t.len() && s.has(t[i].get()),
            Need::End => i == t.len(),
        }
    }
    /// The last place from `i` down to `low` where it could go on.
    #[inline]
    fn back<T: Unit>(&self, t: &[T], mut i: usize, low: usize) -> Option<usize> {
        loop {
            if self.at(t, i) {
                return Some(i);
            }
            if i <= low {
                return None;
            }
            i -= 1;
        }
    }
}

impl Regex {
    fn need(&self, mut pc: usize) -> Need<'_> {
        loop {
            return match &self.code[pc] {
                Inst::Save(_) | Inst::Clear(..) => {
                    pc += 1;
                    continue;
                }
                Inst::One(c) => Need::One(*c),
                Inst::Text(x) => Need::One(x[0] as u32),
                Inst::Set(s) | Inst::Run { set: s, min: 1.., .. } => Need::Set(&self.sets[*s as usize]),
                Inst::End { line: false } => Need::End,
                _ => Need::Any,
            };
        }
    }
    /// Looks for a match at or after a position, or only there if `here`. One byte or two per unit.
    pub fn narrow(&self, m: &mut Matcher, t: &[u8], at: usize, here: bool) -> bool {
        self.search::<u8, false>(m, t, at, here)
    }
    /// The same for text that has 15 more bytes after it, whatever they are.
    #[inline(always)]
    pub unsafe fn narrow_in(&self, m: &mut Matcher, t: &[u8], mut at: usize, here: bool) -> bool {
        if let (false, Some(r)) = (here, self.runs()) {
            let Some((a, b)) = (unsafe { r.next(t, at) }) else { return false };
            m.slots.clear();
            m.slots.extend([a as u32, b as u32]);
            return true;
        }
        if let (false, false, Some(s)) = (here, self.anchored, &self.first) {
            // Most text has no place where a match can start.
            match unsafe { s.1.find_in(t, at) } {
                Some(i) => at = i,
                None => return false,
            }
        }
        self.narrow(m, t, at, here)
    }
    /// Lists where all matches begin and end in text with one byte per character, if they are single characters of a
    /// set, or as many of them as there are. The text has 63 more bytes after it, whatever they are.
    pub unsafe fn marks(&self, t: &[u8], out: &mut Vec<u32>) -> bool {
        let (Some((1, max @ (1 | 0xFFFF_FFFF..))), Some((_, scan)), false) = (self.run, &self.first, self.flags.sticky) else {
            return false;
        };
        unsafe { scan.marks(t, max > 1, out) };
        true
    }
    /// How to find matches in text with one byte per character, if that takes no more than looking for characters of a
    /// set.
    #[inline(always)]
    pub fn runs(&self) -> Option<Runs<'_>> {
        let ((min, max), (_, scan)) = (self.run?, self.first.as_ref()?);
        Some(Runs { scan, min, max })
    }
    pub fn wide(&self, m: &mut Matcher, t: &[u16], at: usize, here: bool) -> bool {
        if self.flags.points() { self.search::<u16, true>(m, t, at, here) } else { self.search::<u16, false>(m, t, at, here) }
    }
    #[inline(never)]
    fn search<T: Unit, const POINTS: bool>(&self, m: &mut Matcher, t: &[T], at: usize, here: bool) -> bool {
        let mut i = at;
        let mut ready = false;
        // Most text can be ruled out by its end if a match has to end there.
        if t.len() < self.ends.len() || self.ends.iter().zip(t.iter().rev()).any(|(&s, c)| !self.sets[s as usize].has(c.get())) {
            return false;
        }
        // A match doesn't begin inside a character.
        if POINTS && i > 0 && before::<T, true>(t, i).is_some_and(|x| x.1 == 1) && ahead::<T, true>(t, i - 1).is_some_and(|x| x.1 == 2) {
            i -= 1;
        }
        loop {
            if let (false, Some(s)) = (here, &self.first) {
                // One that can only match at the start needs no search.
                match if self.anchored { Some(i).filter(|_| t.get(i).is_some_and(|c| s.0.has(c.get()))) } else { T::find(t, i, s) } {
                    Some(n) => i = n,
                    None => return false,
                }
            }
            if !ready {
                ready = true;
                m.slots.clear();
                m.slots.resize(self.slots, NONE);
                m.stack.clear();
                m.past.clear();
                m.past.resize(self.runs, Past::NEW);
            }
            if self.at::<T, POINTS>(m, t, i) {
                m.slots[0] = i as u32;
                return true;
            }
            if here || i >= t.len() || self.anchored {
                return false;
            }
            i += if POINTS { ahead::<T, true>(t, i).map_or(1, |x| x.1) } else { 1 };
        }
    }
    /// Matches at one position. The slots are empty again if it fails.
    fn at<T: Unit, const POINTS: bool>(&self, m: &mut Matcher, t: &[T], from: usize) -> bool {
        let (mut pc, mut pos) = (0usize, from);
        let set = |i: u32| -> &Set { &self.sets[i as usize] };
        'go: loop {
            // What succeeds goes on with the loop, and what fails breaks out of the block.
            'fail: {
                match &self.code[pc] {
                    Inst::One(c) => match ahead::<T, POINTS>(t, pos) {
                        Some((x, n)) if x == *c => pos += n,
                        _ => break 'fail,
                    },
                    Inst::Set(s) => match ahead::<T, POINTS>(t, pos) {
                        Some((x, n)) if set(*s).has(x) => pos += n,
                        _ => break 'fail,
                    },
                    Inst::Text(x) => match t.get(pos..pos + x.len()) {
                        Some(y) if y.iter().zip(x).all(|(a, b)| a.get() == *b as u32) => pos += x.len(),
                        _ => break 'fail,
                    },
                    Inst::Behind(s) => match before::<T, POINTS>(t, pos) {
                        Some((x, n)) if set(*s).has(x) => pos -= n,
                        _ => break 'fail,
                    },
                    Inst::Run { set: i, min, max, how, past } if !POINTS => {
                        let (from, low) = (pos, pos + *min as usize);
                        let (s, scan) = (set(*i), &self.scans[*i as usize]);
                        if *how == How::Lazy {
                            if low > t.len() || T::end(&t[..low], from, s, scan) < low {
                                break 'fail;
                            }
                            pos = low;
                            if *past != NONE && m.past[*past as usize].closed && m.past[*past as usize].has(pos) {
                                break 'fail;
                            }
                            if *max > *min {
                                m.stack.push(Frame::More { pc: pc as u32, left: max - min, pos: pos as u32 });
                            }
                        } else if *past == NONE || *max != NONE {
                            let most = if (*max as usize) < t.len() - pos { pos + *max as usize } else { t.len() };
                            pos = T::end(&t[..most], from, s, scan);
                        } else {
                            // Where it ends is known if it was there before, or gets there now.
                            let k = &mut m.past[*past as usize];
                            let known = k.from <= k.to;
                            if !known || from < k.from as usize || from > k.to as usize {
                                let stop = if known && from < k.from as usize { k.from as usize } else { t.len() };
                                let end = T::end(&t[..stop], from, s, scan);
                                let end = if known && end == k.from as usize { k.to } else { end as u32 };
                                (k.from, k.to) = (from as u32, end);
                            }
                            pos = k.to as usize;
                        }
                        if pos < low {
                            break 'fail;
                        }
                        if *how == How::Greedy {
                            let need = self.need(pc + 1);
                            if *past != NONE {
                                let k = &mut m.past[*past as usize];
                                if !k.has(pos) {
                                    (k.low, k.high) = (pos as u32 + 1, pos as u32);
                                }
                                if k.low as usize <= low {
                                    break 'fail;
                                }
                                let next = need.back(t, k.low as usize - 1, low);
                                k.low = next.map_or(low, |i| i + 1) as u32;
                                let Some(i) = next else { break 'fail };
                                pos = i;
                            } else {
                                let Some(i) = need.back(t, pos, low) else { break 'fail };
                                pos = i;
                            }
                            if *past != NONE || pos > low {
                                m.stack.push(Frame::Fewer { pc: pc as u32 + 1, min: low as u32, pos: pos as u32 });
                            }
                        }
                    }
                    Inst::Run { set: s, min, max, how, .. } => {
                        let (s, mut n) = (set(*s), 0);
                        let most = if *how == How::Lazy { *min } else { *max };
                        let mut low = pos;
                        while n < most {
                            match ahead::<T, POINTS>(t, pos) {
                                Some((x, w)) if s.has(x) => pos += w,
                                _ => break,
                            }
                            n += 1;
                            if n == *min {
                                low = pos;
                            }
                        }
                        if n < *min {
                            break 'fail;
                        }
                        match how {
                            How::Greedy if pos > low => m.stack.push(Frame::Fewer { pc: pc as u32 + 1, min: low as u32, pos: pos as u32 }),
                            How::Lazy if *max > *min => m.stack.push(Frame::More { pc: pc as u32, left: max - min, pos: pos as u32 }),
                            _ => {}
                        }
                    }
                    Inst::Split(other) => m.stack.push(Frame::Try { pc: *other, pos: pos as u32 }),
                    Inst::Later(other) => {
                        m.stack.push(Frame::Try { pc: pc as u32 + 1, pos: pos as u32 });
                        pc = *other as usize;
                        continue 'go;
                    }
                    Inst::Pick { set: s, other, only } => {
                        if !ahead::<T, POINTS>(t, pos).is_some_and(|x| set(*s).has(x.0)) {
                            pc = *other as usize;
                            continue 'go;
                        }
                        if !only {
                            m.stack.push(Frame::Try { pc: *other, pos: pos as u32 });
                        }
                    }
                    Inst::Jump(to) => {
                        pc = *to as usize;
                        continue 'go;
                    }
                    Inst::Save(s) => m.put(*s, pos as u32),
                    Inst::Put(s, x) => m.put(*s, *x),
                    Inst::Loop { count, min, max, greedy, exit } => {
                        let n = m.slots[*count as usize];
                        if n >= *max {
                            pc = *exit as usize;
                            continue 'go;
                        }
                        if n >= *min {
                            let (go, other) = if *greedy { (pc as u32 + 1, *exit) } else { (*exit, pc as u32 + 1) };
                            m.stack.push(Frame::Try { pc: other, pos: pos as u32 });
                            pc = go as usize;
                            continue 'go;
                        }
                    }
                    Inst::Again { count, top } => {
                        m.put(*count, m.slots[*count as usize] + 1);
                        pc = *top as usize;
                        continue 'go;
                    }
                    Inst::Moved(s) => {
                        if m.slots[*s as usize] == pos as u32 {
                            break 'fail;
                        }
                    }
                    Inst::MovedAfter { from, count, min } => {
                        if m.slots[*from as usize] == pos as u32 && m.slots[*count as usize] >= *min {
                            break 'fail;
                        }
                    }
                    Inst::Clear(a, b) => (2 * a..2 * b).for_each(|s| if m.slots[s as usize] != NONE { m.put(s, NONE) }),
                    Inst::Start { line } => {
                        if pos != 0 && !(*line && line_end(t[pos - 1].get())) {
                            break 'fail;
                        }
                    }
                    Inst::End { line } => {
                        if pos != t.len() && !(*line && line_end(t[pos].get())) {
                            break 'fail;
                        }
                    }
                    Inst::Word { not, wide } => {
                        let a = pos > 0 && word(t[pos - 1].get(), *wide);
                        let b = pos < t.len() && word(t[pos].get(), *wide);
                        if (a != b) == *not {
                            break 'fail;
                        }
                    }
                    Inst::Look { .. } => m.stack.push(Frame::Look { pc: pc as u32, pos: pos as u32 }),
                    Inst::Looked { not } => {
                        // Drops the other ways the inside could match, but not what they'd undo.
                        let i = m.stack.iter().rposition(|f| matches!(f, Frame::Look { .. })).unwrap();
                        let Frame::Look { pos: back, .. } = m.stack[i] else { unreachable!() };
                        if *not {
                            while m.stack.len() > i {
                                if let Some(Frame::Undo { slot, old }) = m.stack.pop() {
                                    m.slots[slot as usize] = old;
                                }
                            }
                            break 'fail;
                        }
                        let mut n = i;
                        for k in i + 1..m.stack.len() {
                            if matches!(m.stack[k], Frame::Undo { .. }) {
                                m.stack[n] = m.stack[k];
                                n += 1;
                            }
                        }
                        m.stack.truncate(n);
                        pos = back as usize;
                    }
                    Inst::Back { groups, fold, behind } => {
                        if let Some((a, b)) = groups.iter().find_map(|&g| m.group(g)) {
                            let n = b - a;
                            let from = if *behind {
                                if n > pos {
                                    break 'fail;
                                }
                                pos - n
                            } else {
                                pos
                            };
                            let Some(y) = t.get(from..from + n) else { break 'fail };
                            let mut both = t[a..b].iter().zip(y);
                            let same = if *fold { folded::<T, POINTS>(&t[a..b], y) } else { both.all(|(x, y)| x.get() == y.get()) };
                            if !same {
                                break 'fail;
                            }
                            pos = if *behind { from } else { from + n };
                        }
                    }
                    Inst::Match => {
                        m.stack.clear();
                        m.slots[1] = pos as u32;
                        return true;
                    }
                }
                pc += 1;
                continue 'go;
            }
            // Goes back to the last place that had another way.
            loop {
                match m.stack.pop() {
                    None => {
                        m.slots.fill(NONE);
                        return false;
                    }
                    Some(Frame::Undo { slot, old }) => {
                        m.slots[slot as usize] = old;
                        continue;
                    }
                    Some(Frame::Try { pc: p, pos: q }) => (pc, pos) = (p as usize, q as usize),
                    Some(Frame::Fewer { pc: p, min, pos: q }) if !POINTS => {
                        let Inst::Run { past, .. } = &self.code[p as usize - 1] else { unreachable!() };
                        let (low, mut q) = (min as usize, q as usize);
                        if *past != NONE {
                            let k = &mut m.past[*past as usize];
                            k.failed(q as u32);
                            q = k.low as usize;
                        }
                        if q <= low {
                            continue;
                        }
                        let next = self.need(p as usize).back(t, q - 1, low);
                        if *past != NONE {
                            m.past[*past as usize].low = next.map_or(low, |i| i + 1) as u32;
                        }
                        let Some(i) = next else { continue };
                        (pc, pos) = (p as usize, i);
                        if *past != NONE || i > low {
                            m.stack.push(Frame::Fewer { pc: p, min, pos: i as u32 });
                        }
                    }
                    Some(Frame::Fewer { pc: p, min, pos: q }) => {
                        let w = before::<T, POINTS>(t, q as usize).unwrap().1;
                        (pc, pos) = (p as usize, q as usize - w);
                        if pos > min as usize {
                            m.stack.push(Frame::Fewer { pc: p, min, pos: pos as u32 });
                        }
                    }
                    Some(Frame::More { pc: p, mut left, pos: q }) if !POINTS => {
                        let Inst::Run { set: s, past, .. } = &self.code[p as usize] else { unreachable!() };
                        let (s, need, mut q) = (set(*s), self.need(p as usize + 1), q as usize);
                        let mut k = (*past != NONE).then(|| &mut m.past[*past as usize]);
                        let next = loop {
                            if let Some(k) = &mut k {
                                k.failed(q as u32);
                                if k.closed {
                                    break false;
                                }
                            }
                            if q >= t.len() || !s.has(t[q].get()) {
                                if let Some(k) = &mut k {
                                    k.closed = k.high as usize == q;
                                }
                                break false;
                            }
                            if left == 0 {
                                break false;
                            }
                            (q, left) = (q + 1, left - 1);
                            if need.at(t, q) {
                                break true;
                            }
                        };
                        if !next {
                            continue;
                        }
                        (pc, pos) = (p as usize + 1, q);
                        m.stack.push(Frame::More { pc: p, left, pos: q as u32 });
                    }
                    Some(Frame::More { pc: p, left, pos: q }) => {
                        let Inst::Run { set: s, .. } = &self.code[p as usize] else { unreachable!() };
                        match ahead::<T, POINTS>(t, q as usize) {
                            Some((x, w)) if set(*s).has(x) => (pc, pos) = (p as usize + 1, q as usize + w),
                            _ => continue,
                        }
                        if left > 1 {
                            m.stack.push(Frame::More { pc: p, left: left.saturating_sub((left != NONE) as u32), pos: pos as u32 });
                        }
                    }
                    Some(Frame::Look { pc: p, pos: q }) => {
                        let Inst::Look { not, end } = self.code[p as usize] else { unreachable!() };
                        if !not {
                            continue;
                        }
                        (pc, pos) = (end as usize, q as usize);
                    }
                }
                break;
            }
        }
    }
}
/// Are two parts of the text the same but for case?
fn folded<T: Unit, const POINTS: bool>(x: &[T], y: &[T]) -> bool {
    let (mut i, n) = (0, x.len());
    while i < n {
        let (Some((a, w)), Some((b, v))) = (ahead::<T, POINTS>(x, i), ahead::<T, POINTS>(y, i)) else { return false };
        if w != v || canon(a, POINTS) != canon(b, POINTS) {
            return false;
        }
        i += w;
    }
    true
}
impl Matcher {
    #[inline(always)]
    fn put(&mut self, slot: u32, x: u32) {
        let old = core::mem::replace(&mut self.slots[slot as usize], x);
        // With nothing to go back to, a failure is final.
        if !self.stack.is_empty() {
            self.stack.push(Frame::Undo { slot, old });
        }
    }
}
