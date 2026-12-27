//! Objects that exist before the program starts: strings, functions, classes and prototypes. They are written
//! into the executable at the offsets they will have in the cage.

use crate::builtins::{Bi, NAMES};
use crate::front::Atoms;
use crate::ir::*;
use crate::layout::Layout;
use ibex4_abi as abi;
use ibex4_regex::Flags;
use rustc_hash::{FxHashMap, FxHashSet};

#[derive(Default)]
pub struct Image {
    pub data: Vec<u8>,
    atoms: FxHashMap<Atom, u32>,
    /// Strings that only the compiler mentions.
    others: Vec<(String, u32)>,
    /// The homes of names that are one byte, which the runtime makes the strings for.
    pub homes: Vec<u32>,
    pub order: Vec<Atom>,
    pub symbols: Vec<u32>,
    /// Built-in functions called by name.
    pub called: Vec<Bi>,
    /// Functions that the runtime may call because a built-in that it runs is given them.
    pub back: FxHashSet<FnId>,
    objects: FxHashMap<Fixed, u32>,
    raw: FxHashMap<Box<[u8]>, u32>,
    /// Sets of characters, and the table each is in.
    classes: Vec<([u32; 8], u32)>,
    pub patterns: Vec<Native>,
    /// Where the program stops, because something isn't supported yet.
    pub stops: Vec<(u32, String)>,
    /// Where it does if a JSON text has something that the program doesn't put there, and the types that say what it does.
    pub checks: Vec<u32>,
    pub adopts: u32,
}
/// A pattern that has machine code: its source and flags, how many groups it has, its function, and the one for text with
/// two bytes per character.
pub struct Native {
    pub source: Atom,
    pub flags: Flags,
    pub groups: usize,
    pub f: FnId,
    pub wide: Option<FnId>,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Fixed {
    Func(FnId),
    Class(u32),
    Proto(u32),
    Builtin(Bi),
    /// A regular expression that only built-in functions get to see, by its source and flags.
    Regex(Atom, Atom),
}

/// A string's contents as the runtime stores them: one byte per character when every character fits.
pub fn encode(utf8: &[u8]) -> (Vec<u8>, bool, usize) {
    let mut units: Vec<u16> = vec![];
    let mut i = 0;
    while i < utf8.len() {
        let b = utf8[i] as u32;
        let (n, mut c) = if b < 0x80 { (1, b) } else if b < 0xE0 { (2, b & 31) } else if b < 0xF0 { (3, b & 15) } else { (4, b & 7) };
        for &x in &utf8[i + 1..(i + n).min(utf8.len())] {
            c = c << 6 | (x as u32 & 63);
        }
        i += n;
        if c >= 0x10000 {
            units.extend([0xD800 + ((c - 0x10000) >> 10) as u16, 0xDC00 + ((c - 0x10000) & 0x3FF) as u16]);
        } else {
            units.push(c as u16);
        }
    }
    let n = units.len();
    if units.iter().all(|&u| u < 256) {
        (units.iter().map(|&u| u as u8).collect(), false, n)
    } else {
        (units.iter().flat_map(|u| u.to_le_bytes()).collect(), true, n)
    }
}

/// The character that the string at a fixed address consists of, if that takes one byte.
pub fn code(at: i64) -> Option<i64> {
    let c = (at - abi::CHARS as i64) >> abi::CHAR_SHIFT;
    (0..256).contains(&c).then_some(c)
}
impl Image {
    /// The strings, in the order they were added.
    pub fn strings(&self) -> Vec<u32> {
        self.order.iter().map(|a| self.atoms[a]).chain(self.others.iter().map(|x| x.1)).filter(|&r| r >= abi::IMAGE).collect()
    }
    fn put(&mut self, bytes: &[u8]) -> u32 {
        let at = abi::IMAGE + self.data.len() as u32;
        self.data.extend_from_slice(bytes);
        self.data.resize(self.data.len().next_multiple_of(8), 0);
        at
    }
    fn write(&mut self, at: u32, word: u32) {
        let i = (at - abi::IMAGE) as usize;
        self.data[i..i + 4].copy_from_slice(&word.to_le_bytes());
    }
    pub fn atom(&mut self, atoms: &Atoms, l: &Layout, a: Atom) -> u32 {
        if let Some(&r) = self.atoms.get(&a) {
            return r;
        }
        let home = l.homes.get(&a).map_or(abi::IS_ATOM | abi::NO_HOME, |h| h.word());
        if let Some(s) = atoms.symbol(a) {
            let about = s.about.as_ref().map_or(abi::EMPTY, |t| self.text(atoms, l, t));
            let r = self.put(&[0; abi::SYM_SIZE as usize]);
            let hash = abi::hash_key(abi::reference(r));
            for (at, x) in [(abi::H_SHAPE, abi::shape::SYMBOL), (abi::H_META, abi::META_OLD), (abi::SYM_ABOUT, about), (abi::STR_HASH, hash), (abi::STR_HOME, home | abi::ASKED | abi::ORDINARY), (abi::SYM_SHARED, s.shared as u32)] {
                self.write(r + at, x);
            }
            self.symbols.push(r);
            self.atoms.insert(a, r);
            return r;
        }
        let private = l.privates.get(&a).copied();
        let r = self.string(atoms.bytes(a), home | private.unwrap_or(0));
        self.atoms.insert(a, r);
        if private.is_some() {
            // The runtime isn't told of it, so no text will ever be taken for it. It isn't equal to that text either, for
            // which its hash has to be another.
            let at = (r + abi::STR_HASH - abi::IMAGE) as usize;
            let hash = u32::from_le_bytes(self.data[at..at + 4].try_into().unwrap()) ^ (a + 1);
            self.write(r + abi::STR_HASH, if hash == 0 { u32::MAX } else { hash });
        } else {
            self.order.push(a);
        }
        r
    }
    pub fn mentions(&self, a: Atom) -> bool {
        self.atoms.contains_key(&a)
    }
    pub fn text(&mut self, atoms: &Atoms, l: &Layout, s: &str) -> u32 {
        if let Some(a) = atoms.find(s) {
            return self.atom(atoms, l, a);
        }
        if let Some(x) = self.others.iter().find(|x| x.0 == s) {
            return x.1;
        }
        let r = self.string(s.as_bytes(), abi::IS_ATOM | abi::NO_HOME);
        self.others.push((s.into(), r));
        r
    }
    fn string(&mut self, utf8: &[u8], home: u32) -> u32 {
        let (bytes, wide, n) = encode(utf8);
        if bytes.len() < 2 && !wide {
            let c = bytes.first().map_or(256, |&c| c as u32);
            if home != abi::IS_ATOM | abi::NO_HOME {
                debug_assert_eq!(home >> abi::CHAR_HOME & 511, 0);
                self.homes.push(home | c << abi::CHAR_HOME);
            }
            return abi::CHARS + (c << abi::CHAR_SHIFT);
        }
        let mut o = vec![0u8; abi::STR_DATA as usize];
        let mut word = |at: u32, w: u32| o[at as usize..at as usize + 4].copy_from_slice(&w.to_le_bytes());
        word(abi::H_SHAPE, if wide { abi::shape::STR2 } else { abi::shape::STR1 });
        word(abi::H_META, abi::META_OLD);
        word(abi::STR_LEN, n as u32);
        word(abi::STR_HASH, abi::hash(&bytes, wide));
        word(abi::STR_HOME, home);
        let size = abi::str_size(bytes.len() as u32);
        o.extend(bytes);
        o.resize(size as usize, 0);
        let r = self.put(&o);
        self.write(r + abi::STR_FROM, r + abi::STR_DATA);
        r
    }
    /// The characters of the string at an address, if it has one byte for each.
    pub fn narrow(&self, at: i64) -> Option<&[u8]> {
        static ALL: [u8; 256] = {
            let (mut a, mut i) = ([0; 256], 0);
            while i < 256 {
                a[i] = i as u8;
                i += 1;
            }
            a
        };
        if let Some(c) = code(at) {
            return Some(&ALL[c as usize..=c as usize]);
        }
        if at == abi::BLANK as i64 {
            return Some(&[]);
        }
        let i = usize::try_from(at - abi::IMAGE as i64).ok()?;
        let word = |k: usize| Some(u32::from_le_bytes(self.data.get(i + k..i + k + 4)?.try_into().ok()?));
        let n = word(abi::STR_LEN as usize)? as usize;
        (word(0)? == abi::shape::STR1).then(|| &self.data[i + abi::STR_DATA as usize..][..n])
    }
    /// The object for a function, class, prototype or built-in, made when first mentioned.
    pub fn object(&mut self, x: Fixed, shape: u32, size: u32) -> u32 {
        if let Some(&r) = self.objects.get(&x) {
            return r;
        }
        let r = self.put(&vec![0; size as usize]);
        self.write(r + abi::H_SHAPE, shape);
        self.write(r + abi::H_META, abi::META_OLD | abi::META_NEEDS_BARRIER);
        if let Fixed::Builtin(b) = x {
            self.write(r + 8, b.0 as u32);
        }
        self.objects.insert(x, r);
        r
    }
    pub fn objects(&self) -> impl Iterator<Item = (Fixed, u32)> {
        let mut v: Vec<_> = self.objects.iter().map(|(&k, &r)| (k, r)).collect();
        v.sort_by_key(|x| x.1);
        v.into_iter()
    }
    pub fn regex(&mut self, atoms: &Atoms, l: &Layout, source: Atom, flags: Atom) -> u32 {
        let (s, f) = (self.atom(atoms, l, source), self.atom(atoms, l, flags));
        let r = self.object(Fixed::Regex(source, flags), abi::shape::REGEX, abi::REGEX_SIZE);
        self.write(r + abi::REGEX_SOURCE, s);
        self.write(r + abi::REGEX_FLAGS, f);
        self.write(r + abi::REGEX_LAST + 4, (abi::TAG_INT >> 32) as u32);
        self.write(r + abi::REGEX_PROGRAM, u32::MAX);
        self.write(r + abi::REGEX_PROGRAM + 4, u32::MAX);
        r
    }
    /// Data that nothing changes. The same data is there only once.
    pub fn raw(&mut self, bytes: Vec<u8>) -> u32 {
        if let Some(&r) = self.raw.get(&bytes[..]) {
            return r;
        }
        let r = self.store(&bytes);
        self.raw.insert(bytes.into(), r);
        r
    }
    /// Room for what a place in the program remembers.
    pub fn place(&mut self) -> u32 {
        self.store(&[0; 8 * abi::STEPS as usize])
    }
    /// The same for a place that reads a property.
    pub fn reader(&mut self) -> u32 {
        let mut all = [0; abi::place::SIZE as usize];
        all[abi::place::NOTHING as usize..][..8].copy_from_slice(&(abi::TAG_REF | abi::UNDEF as u64).to_le_bytes());
        self.store(&all)
    }
    /// It's there as the storage of numbers: the collector goes over all objects here one after the other, but has
    /// nothing to find in this one.
    fn store(&mut self, bytes: &[u8]) -> u32 {
        let head = [abi::shape::ELEM_RAW8, abi::META_OLD, bytes.len().div_ceil(8) as u32, 0];
        let all: Vec<u8> = head.iter().flat_map(|w| w.to_le_bytes()).chain(bytes.iter().copied()).collect();
        self.put(&all) + abi::ELEM_DATA
    }
    /// A table with a byte for each character that takes one, and the bit that says whether it's in a set and not 0.
    /// Eight sets share a table.
    pub fn class(&mut self, set: [u32; 8]) -> (u32, i64) {
        let old = self.classes.iter().position(|x| x.0 == set);
        let i = old.unwrap_or(self.classes.len());
        if old.is_none() {
            let at = if i % 8 == 0 { self.store(&[0; 256]) } else { self.classes[i - 1].1 };
            self.classes.push((set, at));
            for c in (1..256).filter(|c| set[c / 32] >> (c % 32) & 1 != 0) {
                self.data[(at - abi::IMAGE) as usize + c] |= 1 << (i % 8);
            }
        }
        (self.classes[i].1, 1 << (i % 8))
    }
    /// An array of names that never changes.
    pub fn list(&mut self, refs: &[u32]) -> u32 {
        let n = refs.len() as u32;
        let head: Vec<u32> = vec![abi::shape::ELEM_REF, abi::META_OLD, n, 0];
        let bytes: Vec<u8> = head.iter().chain(refs).flat_map(|w| w.to_le_bytes()).collect();
        let store = self.put(&bytes);
        let bytes: Vec<u8> = [abi::shape::ARR_REF, abi::META_OLD, n, store + abi::ELEM_DATA].iter().flat_map(|w| w.to_le_bytes()).collect();
        self.put(&bytes)
    }
    pub fn builtin(&mut self, b: Bi) -> u32 {
        debug_assert!((b.0 as usize) < NAMES.len());
        self.object(Fixed::Builtin(b), if b.standard().is_some() { abi::shape::STANDARD } else { abi::shape::BUILTIN }, 16)
    }
}
