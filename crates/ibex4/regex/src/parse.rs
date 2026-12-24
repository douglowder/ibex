//! Patterns, including the old forms that every engine accepts without the `u` flag.

use crate::set::{DIGIT, LAST, LINE, SPACE, Set, WORD};
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Flags {
    pub indices: bool,
    pub global: bool,
    pub ignore_case: bool,
    pub multiline: bool,
    pub dot_all: bool,
    pub unicode: bool,
    pub sets: bool,
    pub sticky: bool,
}
impl Flags {
    pub fn new(s: &[u16]) -> Option<Flags> {
        let mut f = Flags::default();
        for &c in s {
            let x = match char::from_u32(c as u32)? {
                'd' => &mut f.indices,
                'g' => &mut f.global,
                'i' => &mut f.ignore_case,
                'm' => &mut f.multiline,
                's' => &mut f.dot_all,
                'u' => &mut f.unicode,
                'v' => &mut f.sets,
                'y' => &mut f.sticky,
                _ => return None,
            };
            if core::mem::replace(x, true) {
                return None;
            }
        }
        (!(f.unicode && f.sets)).then_some(f)
    }
    /// One bit for each.
    pub fn bits(self) -> u32 {
        let all = [self.indices, self.global, self.ignore_case, self.multiline, self.dot_all, self.unicode, self.sets, self.sticky];
        all.iter().rev().fold(0, |n, &b| n << 1 | b as u32)
    }
    /// Characters are code points, and the syntax is strict.
    pub fn points(self) -> bool {
        self.unicode || self.sets
    }
}

pub type Names = Vec<(Vec<u16>, Vec<usize>)>;

#[derive(Clone, Debug)]
pub enum Node {
    Empty,
    /// One character.
    Set(Set),
    Seq(Vec<Node>),
    Alt(Vec<Node>),
    Group(usize, Box<Node>),
    Repeat { of: Box<Node>, min: u32, max: u32, greedy: bool, groups: (usize, usize) },
    Start { line: bool },
    End { line: bool },
    Word { not: bool, wide: bool },
    Look { behind: bool, not: bool, of: Box<Node> },
    /// Whatever one of these groups matched.
    Back { groups: Vec<usize>, fold: bool },
}

type Res<T> = Result<T, &'static str>;

pub const MISSING: [&str; 2] = ["a character class inside another", "this Unicode property"];

struct Parser {
    s: Vec<u32>,
    at: usize,
    flags: Flags,
    /// `u` or `v`.
    strict: bool,
    /// How many groups the pattern has, and how many have started.
    total: usize,
    seen: usize,
    names: Names,
    /// `\k` refers to a group, rather than being a letter.
    named: bool,
    depth: u32,
}

pub fn parse(pattern: &[u16], flags: Flags) -> Res<(Node, usize, Names)> {
    let strict = flags.points();
    let s: Vec<u32> = if strict { char::decode_utf16(pattern.iter().copied()).map(|c| c.map_or_else(|e| e.unpaired_surrogate() as u32, |c| c as u32)).collect() } else { pattern.iter().map(|&c| c as u32).collect() };
    let mut p = Parser { s, at: 0, flags, strict, total: 1, seen: 1, names: vec![], named: strict, depth: 0 };
    p.count()?;
    let t = p.either()?;
    if p.at < p.s.len() {
        return Err("unmatched parentheses");
    }
    Ok((t, p.total, p.names))
}

/// The characters with a Unicode property.
fn property(name: &str) -> Res<Vec<(u32, u32)>> {
    let has: fn(char) -> bool = match name {
        "Any" => |_| true,
        "ASCII" => |c| c.is_ascii(),
        "ASCII_Hex_Digit" | "AHex" => |c| c.is_ascii_hexdigit(),
        "Alphabetic" | "Alpha" => char::is_alphabetic,
        "Lowercase" | "Lower" => char::is_lowercase,
        "Uppercase" | "Upper" => char::is_uppercase,
        "White_Space" | "space" => char::is_whitespace,
        "N" | "Number" | "General_Category=N" | "General_Category=Number" | "gc=N" | "gc=Number" => char::is_numeric,
        "Cc" | "Control" | "General_Category=Cc" | "General_Category=Control" | "gc=Cc" | "gc=Control" => char::is_control,
        _ if !name.is_empty() && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'=') => return Err(MISSING[1]),
        _ => return Err("invalid property expression"),
    };
    if name == "Any" {
        return Ok(vec![(0, LAST)]);
    }
    let mut out: Vec<(u32, u32)> = vec![];
    // None of these has characters beyond this.
    for c in (0..0x40000).filter(|&c| char::from_u32(c).is_some_and(has)) {
        match out.last_mut() {
            Some(r) if r.1 + 1 == c => r.1 = c,
            _ => out.push((c, c)),
        }
    }
    Ok(out)
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.s.get(self.at).map(|&c| char::from_u32(c).unwrap_or('\u{FFFD}'))
    }
    fn eat(&mut self, c: char) -> bool {
        let yes = self.s.get(self.at) == Some(&(c as u32));
        self.at += yes as usize;
        yes
    }
    fn looking(&self, text: &str) -> bool {
        text.chars().enumerate().all(|(i, c)| self.s.get(self.at + i) == Some(&(c as u32)))
    }
    fn eat_all(&mut self, text: &str) -> bool {
        let yes = self.looking(text);
        self.at += if yes { text.chars().count() } else { 0 };
        yes
    }
    /// Finds the groups before anything else, because what `\2` and `\k` mean depends on them.
    fn count(&mut self) -> Res<()> {
        let (mut class, mut names) = (false, 0);
        while let Some(c) = self.peek() {
            self.at += 1;
            match c {
                '\\' => self.at += 1,
                '[' => class = true,
                ']' => class = false,
                '(' if !class => {
                    if self.peek() != Some('?') {
                        self.total += 1;
                    } else if self.looking("?<") && !self.looking("?<=") && !self.looking("?<!") {
                        self.total += 1;
                        names += 1;
                    }
                }
                _ => {}
            }
        }
        self.named |= names > 0;
        self.at = 0;
        Ok(())
    }

    fn either(&mut self) -> Res<Node> {
        self.depth += 1;
        if self.depth > 500 {
            return Err("too much nesting");
        }
        let mut all = vec![];
        // Two groups can share a name when only one of them can take part in a match.
        let before = self.names.clone();
        let mut names = before.clone();
        loop {
            all.push(self.sequence()?);
            for (n, g) in core::mem::replace(&mut self.names, before.clone()) {
                match names.iter_mut().find(|x| x.0 == n) {
                    Some(x) => g.into_iter().for_each(|g| if !x.1.contains(&g) { x.1.push(g) }),
                    None => names.push((n, g)),
                }
            }
            if !self.eat('|') {
                break;
            }
        }
        self.names = names;
        self.depth -= 1;
        Ok(if all.len() == 1 { all.pop().unwrap() } else { Node::Alt(all) })
    }
    fn sequence(&mut self) -> Res<Node> {
        let mut all = vec![];
        while let Some(c) = self.peek() {
            if c == '|' || c == ')' {
                break;
            }
            let from = self.seen;
            let (x, repeats) = self.term(c)?;
            all.push(self.quantified(x, repeats, from)?);
        }
        Ok(match all.len() {
            0 => Node::Empty,
            1 => all.pop().unwrap(),
            _ => Node::Seq(all),
        })
    }
    /// One part of a sequence, and whether a quantifier may follow.
    fn term(&mut self, c: char) -> Res<(Node, bool)> {
        self.at += 1;
        let line = self.flags.multiline;
        Ok(match c {
            '^' => (Node::Start { line }, false),
            '$' => (Node::End { line }, false),
            '(' => return self.group(),
            '.' => {
                let mut s = if self.flags.dot_all { Set::default() } else { Set::of(&LINE) };
                s.invert();
                (Node::Set(s), true)
            }
            '[' => (Node::Set(self.class()?), true),
            '\\' => return self.escape(),
            '*' | '+' | '?' => return Err("nothing to repeat"),
            '{' if self.strict => return Err("nothing to repeat"),
            '{' => {
                self.at -= 1;
                if self.braces()?.is_some() {
                    return Err("nothing to repeat");
                }
                self.at += 1;
                (self.one('{' as u32), true)
            }
            '}' | ']' if self.strict => return Err("unmatched bracket"),
            _ => (self.one(self.s[self.at - 1]), true),
        })
    }
    /// One character, or whatever differs from it only by case.
    fn one(&self, c: u32) -> Node {
        let mut s = Set::of(&[(c, c)]);
        if self.flags.ignore_case {
            s.fold(self.strict);
        }
        Node::Set(s)
    }
    fn quantified(&mut self, x: Node, repeats: bool, from: usize) -> Res<Node> {
        let (min, max) = match self.peek() {
            Some(c @ ('*' | '+' | '?')) => {
                self.at += 1;
                ((c == '+') as u32, if c == '?' { 1 } else { u32::MAX })
            }
            Some('{') => match self.braces()? {
                Some(r) => r,
                None if self.strict => return Err("incomplete quantifier"),
                None => return Ok(x),
            },
            _ => return Ok(x),
        };
        if !repeats {
            return Err("nothing to repeat");
        }
        if min > max {
            return Err("numbers out of order in {} quantifier");
        }
        let greedy = !self.eat('?');
        Ok(Node::Repeat { of: Box::new(x), min, max, greedy, groups: (from, self.seen) })
    }
    /// `{n}`, `{n,}` or `{n,m}`. Anything else is left alone.
    fn braces(&mut self) -> Res<Option<(u32, u32)>> {
        let start = self.at;
        self.at += 1;
        let done = (|| {
            let min = self.number()?;
            let max = if !self.eat(',') { min } else { self.number().unwrap_or(u32::MAX) };
            self.eat('}').then_some((min, max))
        })();
        if done.is_none() {
            self.at = start;
            return Ok(None);
        }
        Ok(done)
    }
    fn number(&mut self) -> Option<u32> {
        let mut n = None;
        while let Some(d) = self.peek().and_then(|c| c.to_digit(10)) {
            n = Some(n.unwrap_or(0u32).saturating_mul(10).saturating_add(d));
            self.at += 1;
        }
        n
    }
    fn group(&mut self) -> Res<(Node, bool)> {
        let close = |p: &mut Self| if p.eat(')') { Ok(()) } else { Err("missing )") };
        if !self.eat('?') {
            return self.capture(None);
        }
        let looks = [("=", false, false), ("!", false, true), ("<=", true, false), ("<!", true, true)];
        if let Some(&(_, behind, not)) = looks.iter().find(|x| self.eat_all(x.0)) {
            let of = Box::new(self.either()?);
            close(self)?;
            return Ok((Node::Look { behind, not, of }, !behind && !self.strict));
        }
        if self.eat('<') {
            let name = self.name()?;
            return self.capture(Some(name));
        }
        // `(?:` or `(?i-m:`
        let saved = self.flags;
        let (mut on, mut any) = (true, 0);
        let mut seen = vec![];
        while !self.eat(':') {
            let Some(c) = self.peek() else { return Err("missing )") };
            self.at += 1;
            any += 1;
            if c == '-' && on {
                on = false;
                continue;
            }
            if seen.contains(&c) {
                return Err("invalid group specifier");
            }
            seen.push(c);
            *match c {
                'i' => &mut self.flags.ignore_case,
                'm' => &mut self.flags.multiline,
                's' => &mut self.flags.dot_all,
                _ => return Err("invalid group specifier"),
            } = on;
        }
        if any == 1 && !on {
            return Err("invalid group specifier");
        }
        let x = self.either()?;
        self.flags = saved;
        close(self)?;
        Ok((x, true))
    }
    fn capture(&mut self, name: Option<Vec<u16>>) -> Res<(Node, bool)> {
        let n = self.seen;
        self.seen += 1;
        if let Some(name) = name {
            if self.names.iter().any(|x| x.0 == name) {
                return Err("duplicate group specifier name");
            }
            self.names.push((name, vec![n]));
        }
        let x = self.either()?;
        if !self.eat(')') {
            return Err("missing )");
        }
        Ok((Node::Group(n, Box::new(x)), true))
    }
    /// The rest of `<name>`.
    fn name(&mut self) -> Res<Vec<u16>> {
        const BAD: &str = "invalid group specifier name";
        let mut out = vec![];
        loop {
            let mut c = *self.s.get(self.at).ok_or(BAD)?;
            self.at += 1;
            if c == '>' as u32 {
                break;
            }
            if c == '\\' as u32 {
                if !self.eat('u') {
                    return Err(BAD);
                }
                c = self.unicode(true).ok_or(BAD)?;
            }
            if (0xD800..0xDC00).contains(&c) && self.s.get(self.at).is_some_and(|d| (0xDC00..0xE000).contains(d)) {
                c = 0x10000 + ((c - 0xD800) << 10) + (self.s[self.at] - 0xDC00);
                self.at += 1;
            }
            let ch = char::from_u32(c).ok_or(BAD)?;
            let ok = ch == '$' || ch == '_' || ch.is_alphabetic() || !out.is_empty() && (ch.is_alphanumeric() || ch == '\u{200C}' || ch == '\u{200D}');
            if !ok {
                return Err(BAD);
            }
            out.extend_from_slice(ch.encode_utf16(&mut [0; 2]));
        }
        if out.is_empty() { Err(BAD) } else { Ok(out) }
    }

    // ----- escapes -----
    fn escape(&mut self) -> Res<(Node, bool)> {
        let Some(c) = self.peek() else { return Err("\\ at end of pattern") };
        let fold = self.flags.ignore_case;
        match c {
            'b' | 'B' => {
                self.at += 1;
                return Ok((Node::Word { not: c == 'B', wide: fold && self.strict }, false));
            }
            '1'..='9' => {
                let start = self.at;
                let n = self.number().unwrap() as usize;
                if n < self.total {
                    return Ok((Node::Back { groups: vec![n], fold }, true));
                }
                if self.strict {
                    return Err("invalid backreference");
                }
                self.at = start;
            }
            'k' if self.named => {
                self.at += 1;
                if !self.eat('<') {
                    return Err("invalid named reference");
                }
                let name = self.name()?;
                let groups = self.find(&name)?;
                return Ok((Node::Back { groups, fold }, true));
            }
            _ => {}
        }
        if let Some(s) = self.several()? {
            return Ok((Node::Set(s), true));
        }
        let c = self.single(false)?;
        Ok((self.one(c), true))
    }
    /// The groups with a name, wherever they are.
    fn find(&mut self, name: &[u16]) -> Res<Vec<usize>> {
        let (at, names) = (self.at, core::mem::take(&mut self.names));
        (self.at, self.names) = (0, vec![]);
        let (mut class, mut n, mut out) = (false, 1, vec![]);
        while let Some(c) = self.peek() {
            self.at += 1;
            match c {
                '\\' => self.at += 1,
                '[' => class = true,
                ']' => class = false,
                '(' if !class && self.peek() != Some('?') => n += 1,
                '(' if !class && self.looking("?<") && !self.looking("?<=") && !self.looking("?<!") => {
                    self.at += 2;
                    if self.name()? == name {
                        out.push(n);
                    }
                    n += 1;
                }
                _ => {}
            }
        }
        (self.at, self.names) = (at, names);
        if out.is_empty() { Err("invalid named capture referenced") } else { Ok(out) }
    }
    /// `\d` and the like, which stand for many characters.
    fn several(&mut self) -> Res<Option<Set>> {
        let Some(c) = self.peek() else { return Ok(None) };
        let mut s = match c {
            'd' | 'D' => Set::of(&DIGIT),
            's' | 'S' => Set::of(&SPACE),
            'w' | 'W' => {
                let mut s = Set::of(&WORD);
                if self.strict && self.flags.ignore_case {
                    s.fold(true);
                }
                s
            }
            'p' | 'P' if self.strict => {
                self.at += 1;
                let end = self.s[self.at..].iter().position(|&c| c == '}' as u32);
                let (true, Some(end)) = (self.eat('{'), end) else { return Err("invalid property expression") };
                let name: String = self.s[self.at..self.at + end - 1].iter().filter_map(|&c| char::from_u32(c)).collect();
                self.at += end - 1;
                let mut s = Set::of(&property(&name)?);
                if self.flags.ignore_case {
                    s.fold(true);
                }
                s
            }
            _ => return Ok(None),
        };
        self.at += 1;
        if c.is_ascii_uppercase() {
            s.invert();
        }
        Ok(Some(s))
    }
    /// An escape that stands for one character.
    fn single(&mut self, class: bool) -> Res<u32> {
        let c = *self.s.get(self.at).ok_or("\\ at end of pattern")?;
        self.at += 1;
        let ch = char::from_u32(c).unwrap_or('\u{FFFD}');
        Ok(match ch {
            't' => 9,
            'n' => 10,
            'v' => 11,
            'f' => 12,
            'r' => 13,
            'b' if class => 8,
            '-' if class && self.strict => c,
            'c' => match self.peek() {
                Some(l) if l.is_ascii_alphabetic() || class && !self.strict && (l.is_ascii_digit() || l == '_') => {
                    self.at += 1;
                    l as u32 % 32
                }
                _ if self.strict => return Err("invalid unicode escape"),
                // The backslash stands for itself.
                _ => {
                    self.at -= 1;
                    '\\' as u32
                }
            },
            '0' if !self.peek().is_some_and(|c| c.is_ascii_digit()) => 0,
            '0'..='9' if self.strict => return Err("invalid decimal escape"),
            '0'..='7' => {
                let mut n = c - 48;
                for _ in 0..if c < 52 { 2 } else { 1 } {
                    match self.peek().and_then(|c| c.to_digit(8)) {
                        Some(d) => n = n * 8 + d,
                        None => break,
                    }
                    self.at += 1;
                }
                n
            }
            'x' => match self.hex(2) {
                Some(n) => n,
                None if self.strict => return Err("invalid escape"),
                None => c,
            },
            'u' => match self.unicode(self.strict) {
                Some(n) => n,
                None if self.strict => return Err("invalid unicode escape"),
                None => c,
            },
            '^' | '$' | '\\' | '.' | '*' | '+' | '?' | '(' | ')' | '[' | ']' | '{' | '}' | '|' | '/' => c,
            _ if self.strict => return Err("invalid escaped character for Unicode pattern"),
            'k' if self.named => return Err("invalid named reference"),
            _ => c,
        })
    }
    fn hex(&mut self, n: usize) -> Option<u32> {
        let d = self.s.get(self.at..self.at + n)?;
        let x = d.iter().try_fold(0, |x, &c| Some(x * 16 + char::from_u32(c)?.to_digit(16)?))?;
        self.at += n;
        Some(x)
    }
    /// What follows `\u`.
    fn unicode(&mut self, strict: bool) -> Option<u32> {
        if strict && self.eat('{') {
            let (mut n, start) = (0u32, self.at);
            while let Some(d) = self.peek().and_then(|c| c.to_digit(16)) {
                n = n.saturating_mul(16).saturating_add(d);
                self.at += 1;
            }
            return (self.at > start && n <= LAST && self.eat('}')).then_some(n);
        }
        let a = self.hex(4)?;
        if strict && (0xD800..0xDC00).contains(&a) && self.looking("\\u") {
            let back = self.at;
            self.at += 2;
            if let Some(b) = self.hex(4).filter(|b| (0xDC00..0xE000).contains(b)) {
                return Some(0x10000 + ((a - 0xD800) << 10) + (b - 0xDC00));
            }
            self.at = back;
        }
        Some(a)
    }

    // ----- classes -----
    fn class(&mut self) -> Res<Set> {
        let not = self.eat('^');
        // Those written one by one get their other cases, and the rest have them already.
        let (mut own, mut all) = (Set::default(), Set::default());
        while !self.eat(']') {
            if self.flags.sets && (self.peek() == Some('[') || self.looking("&&") || self.looking("--") || self.looking("\\q")) {
                return Err(MISSING[0]);
            }
            let a = self.member()?;
            if self.looking("-") && !self.looking("-]") && self.s.len() > self.at + 1 {
                self.at += 1;
                let b = self.member()?;
                match (&a, &b) {
                    (Ok(a), Ok(b)) if a > b => return Err("range out of order in character class"),
                    (Ok(a), Ok(b)) => own.add(*a, *b),
                    _ if self.strict => return Err("invalid range in character class"),
                    _ => {
                        own.add('-' as u32, '-' as u32);
                        for x in [a, b] {
                            match x {
                                Ok(c) => own.add(c, c),
                                Err(s) => all.join(&s),
                            }
                        }
                    }
                }
                continue;
            }
            match a {
                Ok(c) => own.add(c, c),
                Err(s) => all.join(&s),
            }
        }
        if self.flags.ignore_case {
            own.fold(self.strict);
        }
        all.join(&own);
        if not {
            all.invert();
        }
        Ok(all)
    }
    fn member(&mut self) -> Res<Result<u32, Set>> {
        let c = *self.s.get(self.at).ok_or("missing terminating ] for character class")?;
        if c != '\\' as u32 {
            self.at += 1;
            return Ok(Ok(c));
        }
        self.at += 1;
        if let Some(s) = self.several()? {
            return Ok(Err(s));
        }
        self.single(true).map(Ok)
    }
}
