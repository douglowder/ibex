//! What the compiler knows about a value: which kinds it can be, its numeric range, which constant strings, and
//! which abstract objects.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

pub const UNDEF: u16 = 1;
pub const NULL: u16 = 2;
pub const TRUE: u16 = 4;
pub const FALSE: u16 = 8;
pub const NUM: u16 = 16;
pub const STR: u16 = 32;
pub const SYM: u16 = 64;
pub const BIG: u16 = 128;
pub const OBJ: u16 = 256;
/// A hole, or a variable read before its declaration.
pub const EMPTY: u16 = 512;
pub const BOOL: u16 = TRUE | FALSE;
pub const NULLISH: u16 = UNDEF | NULL;
pub const ALL: u16 = 1023 & !EMPTY;

/// A numeric range. The values are `lo..=hi`, plus NaN and minus zero when flagged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Num {
    pub lo: f64,
    pub hi: f64,
    pub int: bool,
    pub nan: bool,
    pub nz: bool,
}

const INF: f64 = f64::INFINITY;
pub const I32_MIN: f64 = i32::MIN as f64;
pub const I32_MAX: f64 = i32::MAX as f64;
/// Doubles hold every integer up to here. They round the next one back to this, so the range of a sum can end here
/// though the integer goes one further. Lowering brings that one back too.
pub const EXACT: f64 = 9007199254740992.0;

/// Keeps no number as an integer. In programs that check themselves, a number that leaves its range then shows it,
/// where an integer would wrap around.
pub static DOUBLES: AtomicBool = AtomicBool::new(false);

impl Num {
    pub const NONE: Num = Num { lo: INF, hi: -INF, int: true, nan: false, nz: false };
    pub const ANY: Num = Num { lo: -INF, hi: INF, int: false, nan: true, nz: true };
    pub const I32: Num = Num::ints(I32_MIN, I32_MAX);
    pub const fn ints(lo: f64, hi: f64) -> Num {
        Num { lo, hi, int: true, nan: false, nz: false }
    }
    pub fn constant(n: f64) -> Num {
        if n.is_nan() {
            return Num { nan: true, ..Num::NONE };
        }
        let nz = n == 0.0 && n.is_sign_negative();
        Num { lo: n + 0.0, hi: n + 0.0, int: n.fract() == 0.0, nan: false, nz }
    }
    pub fn empty(&self) -> bool {
        self.lo > self.hi && !self.nan
    }
    /// Is this surely the position of something in an array, rather than the name of a property?
    pub fn position(&self) -> bool {
        self.int && !self.nan && self.lo >= 0.0 && self.hi < u32::MAX as f64
    }
    pub fn fits_i32(&self) -> bool {
        !DOUBLES.load(Relaxed) && self.int && !self.nan && !self.nz && self.lo >= I32_MIN && self.hi <= I32_MAX
    }
    /// Every value is an integer that a double holds exactly.
    pub fn exact_int(&self) -> bool {
        !DOUBLES.load(Relaxed) && self.int && !self.nan && self.lo >= -EXACT && self.hi <= EXACT
    }
    pub fn single(&self) -> Option<f64> {
        if self.lo == self.hi && !self.nan && !self.nz {
            Some(self.lo)
        } else if self.lo > self.hi && self.nan {
            Some(f64::NAN)
        } else {
            None
        }
    }
    pub fn has(&self, n: f64) -> bool {
        self.lo <= n && n <= self.hi
    }
    pub fn join(&self, o: &Num) -> Num {
        if self.empty() {
            return *o;
        }
        if o.empty() {
            return *self;
        }
        let (a, b) = (self, o);
        Num {
            lo: a.lo.min(b.lo),
            hi: a.hi.max(b.hi),
            int: (a.int || a.lo > a.hi) && (b.int || b.lo > b.hi),
            nan: a.nan || b.nan,
            nz: a.nz || b.nz,
        }
    }
    pub fn meet(&self, lo: f64, hi: f64) -> Num {
        let mut n = Num { lo: self.lo.max(lo), hi: self.hi.min(hi), ..*self };
        if !n.has(0.0) {
            n.nz = false;
        }
        n
    }
    /// Moves a growing bound to the next landmark, so that loops settle.
    pub fn widen(&self, old: &Num, near: &[f64]) -> Num {
        const UP: [f64; 12] =
            [0.0, 1.0, 15.0, 255.0, 65535.0, 1048576.0, 268435456.0, I32_MAX, 4294967295.0, EXACT, 1.8e19, f64::MAX];
        let mut n = *self;
        if old.lo <= old.hi {
            if n.hi > old.hi {
                n.hi = UP.iter().chain(near).copied().filter(|&u| u >= n.hi).fold(INF, f64::min);
            }
            if n.lo < old.lo {
                n.lo = UP.iter().map(|u| if *u == I32_MAX { I32_MIN } else { -u }).chain(near.iter().copied()).filter(|&u| u <= n.lo).fold(-INF, f64::max);
            }
        }
        n
    }
}

fn corners(a: &Num, b: &Num, f: impl Fn(f64, f64) -> f64) -> (f64, f64, bool) {
    let c = [f(a.lo, b.lo), f(a.lo, b.hi), f(a.hi, b.lo), f(a.hi, b.hi)];
    let nan = c.iter().any(|x| x.is_nan());
    if nan {
        return (-INF, INF, true);
    }
    (c.iter().copied().fold(INF, f64::min), c.iter().copied().fold(-INF, f64::max), false)
}

pub fn add(a: &Num, b: &Num) -> Num {
    if a.lo > a.hi || b.lo > b.hi {
        return Num { nan: a.nan || b.nan, ..Num::NONE };
    }
    let nan = a.nan || b.nan || (a.hi == INF && b.lo == -INF) || (a.lo == -INF && b.hi == INF);
    let fix = |x: f64, d: f64| if x.is_nan() { d } else { x };
    Num { lo: fix(a.lo + b.lo, -INF), hi: fix(a.hi + b.hi, INF), int: a.int && b.int, nan, nz: a.nz && b.nz }
}
pub fn neg(a: &Num) -> Num {
    if a.lo > a.hi {
        return *a;
    }
    Num { lo: 0.0 - a.hi, hi: 0.0 - a.lo, int: a.int, nan: a.nan, nz: a.has(0.0) }
}
pub fn sub(a: &Num, b: &Num) -> Num {
    let mut n = add(a, &neg(b));
    n.nz = a.nz && b.has(0.0);
    n
}
pub fn mul(a: &Num, b: &Num) -> Num {
    if a.lo > a.hi || b.lo > b.hi {
        return Num { nan: a.nan || b.nan, ..Num::NONE };
    }
    let (lo, hi, bad) = corners(a, b, |x, y| x * y);
    let inf = |n: &Num| n.lo == -INF || n.hi == INF;
    let nan = a.nan || b.nan || bad || (a.has(0.0) && inf(b)) || (b.has(0.0) && inf(a));
    let sign = |x: &Num, y: &Num| x.has(0.0) && (y.lo < 0.0 || y.nz) || x.nz;
    let tiny = !(a.int && b.int) && (a.lo < 0.0 || b.lo < 0.0);
    Num { lo, hi, int: a.int && b.int, nan, nz: sign(a, b) || sign(b, a) || tiny }
}
pub fn div(a: &Num, b: &Num) -> Num {
    if a.lo > a.hi || b.lo > b.hi {
        return Num { nan: a.nan || b.nan, ..Num::NONE };
    }
    let nan = a.nan || b.nan || (a.has(0.0) && b.has(0.0)) || ((a.lo == -INF || a.hi == INF) && (b.lo == -INF || b.hi == INF));
    let nz = a.nz || a.lo < 0.0 || b.lo < 0.0 || b.nz;
    if b.has(0.0) {
        return Num { lo: if a.lo >= 0.0 && b.lo >= 0.0 && !b.nz { 0.0 } else { -INF }, hi: INF, int: false, nan, nz };
    }
    let (lo, hi, bad) = corners(a, b, |x, y| x / y);
    Num { lo, hi, int: a.int && b.single().is_some_and(|d| d.abs() == 1.0), nan: nan || bad, nz }
}
pub fn rem(a: &Num, b: &Num) -> Num {
    if a.lo > a.hi || b.lo > b.hi {
        return Num { nan: a.nan || b.nan, ..Num::NONE };
    }
    let int = a.int && b.int;
    let m = b.lo.abs().max(b.hi.abs()) - if int { 1.0 } else { 0.0 };
    let m = m.max(0.0);
    Num {
        lo: if a.lo >= 0.0 { 0.0 } else { (-m).max(a.lo) },
        hi: if a.hi <= 0.0 { 0.0 } else { m.min(a.hi) },
        int,
        nan: a.nan || b.nan || b.has(0.0) || a.lo == -INF || a.hi == INF,
        nz: a.lo < 0.0 || a.nz,
    }
}
/// Powers of known whole numbers are worked out here if doubles hold them exactly.
pub fn pow(a: &Num, b: &Num) -> Num {
    match (a.single(), b.single()) {
        (Some(x), Some(y)) if a.int && b.int && (0.0..=64.0).contains(&y) => {
            let n = (0..y as u32).fold(1.0, |n, _| n * x);
            if n.abs() <= EXACT { Num::constant(n) } else { Num::ANY }
        }
        _ => Num::ANY,
    }
}
/// The range after `ToInt32`.
pub fn to_i32(a: &Num) -> Num {
    if a.lo > a.hi {
        return if a.nan { Num::constant(0.0) } else { Num::NONE };
    }
    if a.lo >= I32_MIN && a.hi <= I32_MAX {
        let mut n = Num::ints(a.lo.trunc() + 0.0, a.hi.trunc() + 0.0);
        if a.nan {
            n = n.join(&Num::constant(0.0));
        }
        return n;
    }
    Num::I32
}
fn ones_above(n: f64) -> f64 {
    let mut m = 1.0;
    while m <= n {
        m *= 2.0;
    }
    m - 1.0
}
pub fn bits(op: char, a: &Num, b: &Num) -> Num {
    let (a, b) = (to_i32(a), to_i32(b));
    if a.empty() || b.empty() {
        return Num::NONE;
    }
    if let (Some(x), Some(y)) = (a.single(), b.single()) {
        let (x, y) = (x as i32, y as i32);
        return Num::constant(match op {
            '&' => x & y,
            '|' => x | y,
            _ => x ^ y,
        } as f64);
    }
    match op {
        '&' if a.lo >= 0.0 && b.lo >= 0.0 => Num::ints(0.0, a.hi.min(b.hi)),
        '&' if a.lo >= 0.0 => Num::ints(0.0, a.hi),
        '&' if b.lo >= 0.0 => Num::ints(0.0, b.hi),
        '|' if a.lo >= 0.0 && b.lo >= 0.0 => Num::ints(a.lo.max(b.lo), ones_above(a.hi.max(b.hi))),
        '^' if a.lo >= 0.0 && b.lo >= 0.0 => Num::ints(0.0, ones_above(a.hi.max(b.hi))),
        '|' if a.single() == Some(0.0) => b,
        '|' if b.single() == Some(0.0) => a,
        _ => Num::I32,
    }
}
pub fn shift(op: char, a: &Num, b: &Num) -> Num {
    let (x, k) = (to_i32(a), to_i32(b));
    if x.empty() || k.empty() {
        return Num::NONE;
    }
    let k = k.single().map(|k| k as i32 & 31);
    match (op, k) {
        ('<', Some(k)) => {
            let m = (1u64 << k) as f64;
            if x.lo * m >= I32_MIN && x.hi * m <= I32_MAX { Num::ints(x.lo * m, x.hi * m) } else { Num::I32 }
        }
        ('>', Some(k)) => Num::ints(((x.lo as i32) >> k) as f64, ((x.hi as i32) >> k) as f64),
        ('>', None) => Num::ints(x.lo.min(0.0), x.hi.max(-1.0).max(0.0)),
        ('u', Some(k)) if x.lo >= 0.0 => Num::ints(((x.lo as i32) >> k) as f64, ((x.hi as i32) >> k) as f64),
        ('u', Some(k)) => Num::ints(0.0, (u32::MAX >> k) as f64),
        ('u', None) if x.lo >= 0.0 => Num::ints(0.0, x.hi),
        ('u', None) => Num::ints(0.0, u32::MAX as f64),
        _ => Num::I32,
    }
}

/// Joins of large sets, by the addresses of both. Holding on to them keeps the addresses theirs.
#[derive(Default)]
struct Memo {
    joins: rustc_hash::FxHashMap<(usize, usize), (Arc<[u32]>, Arc<[u32]>, Arc<[u32]>)>,
    sets: rustc_hash::FxHashSet<Arc<[u32]>>,
}
thread_local!(static MEMO: std::cell::RefCell<Memo> = Default::default());
impl Memo {
    fn one(&mut self, a: &Arc<[u32]>) -> Arc<[u32]> {
        if let Some(x) = self.sets.get(a) {
            return x.clone();
        }
        self.sets.insert(a.clone());
        a.clone()
    }
    fn join(&mut self, a: &Arc<[u32]>, b: &Arc<[u32]>) -> Set {
        let k = (a.as_ptr() as usize, b.as_ptr() as usize);
        if let Some(x) = self.joins.get(&k) {
            return Set::Of(x.2.clone());
        }
        let mut v: Vec<u32> = Vec::with_capacity(a.len() + b.len());
        let (mut i, mut j) = (0, 0);
        while i < a.len() && j < b.len() {
            let (x, y) = (a[i], b[j]);
            v.push(x.min(y));
            i += (x <= y) as usize;
            j += (y <= x) as usize;
        }
        v.extend_from_slice(&a[i..]);
        v.extend_from_slice(&b[j..]);
        let out = if v.len() == a.len() { a.clone() } else if v.len() == b.len() { b.clone() } else { self.one(&v.into()) };
        if self.joins.len() > 4_000_000 {
            self.joins.clear();
        }
        self.joins.insert(k, (a.clone(), b.clone(), out.clone()));
        Set::Of(out)
    }
}

/// A small set of strings or abstract objects, or anything at all.
#[derive(Clone, Debug, PartialEq)]
pub enum Set {
    Any,
    /// Of strings: any that is a number written out, such as the name of a position in a list.
    Numbers,
    /// Of strings: any but these, in order. None of them is a number written out.
    But(Arc<[u32]>),
    Of(Arc<[u32]>),
}
impl Set {
    pub fn none() -> Set {
        thread_local!(static NONE: Arc<[u32]> = Arc::from([]));
        Set::Of(NONE.with(|n| n.clone()))
    }
    pub fn one(n: u32) -> Set {
        Set::Of(Arc::from([n]))
    }
    pub fn list(&self) -> &[u32] {
        match self {
            Set::Any | Set::Numbers | Set::But(_) => &[],
            Set::Of(s) => s,
        }
    }
    /// All strings but these.
    pub fn but(mut names: Vec<u32>) -> Set {
        names.sort();
        names.dedup();
        if names.is_empty() { Set::Any } else { Set::But(names.into()) }
    }
    /// Those that a large set leaves out.
    pub fn out(&self) -> &[u32] {
        if let Set::But(s) = self { s } else { &[] }
    }
    /// The same without some that aren't numbers, if it's a large one.
    pub fn without(&self, names: &[u32]) -> Set {
        match self {
            Set::Any | Set::But(_) => Set::but([self.out(), names].concat()),
            _ => self.clone(),
        }
    }
    /// Can this be more than a few known ones?
    pub fn any(&self) -> bool {
        !matches!(self, Set::Of(_))
    }
    pub fn has(&self, n: u32) -> bool {
        match self {
            Set::Any | Set::Numbers => true,
            Set::But(s) => s.binary_search(&n).is_err(),
            Set::Of(s) => s.binary_search(&n).is_ok(),
        }
    }
    pub fn join(&self, o: &Set, cap: usize) -> Set {
        let (Set::Of(a), Set::Of(b)) = (self, o) else {
            let numbers = |s: &Set| matches!(s, Set::Numbers) || !s.any() && s.list().is_empty();
            if numbers(self) && numbers(o) {
                return Set::Numbers;
            }
            let (a, b) = match (self, o) {
                (Set::But(_), _) => (self, o),
                (_, Set::But(_)) => (o, self),
                _ => return Set::Any,
            };
            // What neither can be.
            let same = b == &Set::Numbers || !a.out().iter().any(|&n| b.has(n));
            return if same { a.clone() } else { Set::but(a.out().iter().copied().filter(|&n| !b.has(n)).collect()) };
        };
        if Arc::ptr_eq(a, b) || b.is_empty() || a.len() + b.len() < 24 && b.iter().all(|x| a.binary_search(x).is_ok()) {
            return self.clone();
        }
        if a.is_empty() {
            return o.clone();
        }
        // Large sets meet again and again: whoever asks for the same two gets the same answer, in the same memory.
        if a.len() + b.len() >= 24 && cap == usize::MAX {
            return MEMO.with_borrow_mut(|m| m.join(a, b));
        }
        // Both are in order.
        let mut v: Vec<u32> = Vec::with_capacity(a.len() + b.len());
        let mut b = b.iter().copied().peekable();
        for &x in a.iter() {
            while let Some(y) = b.next_if(|&y| y <= x) {
                if y < x {
                    v.push(y);
                }
            }
            v.push(x);
        }
        v.extend(b);
        if v.len() > cap { Set::Any } else { Set::Of(v.into()) }
    }
    pub fn filter(&self, f: impl Fn(u32) -> bool) -> Set {
        match self {
            Set::Of(s) => Set::Of(s.iter().copied().filter(|&x| f(x)).collect()),
            all => all.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ty {
    pub k: u16,
    pub num: Num,
    pub strs: Set,
    /// Which symbols, by the names that they are.
    pub syms: Set,
    pub objs: Set,
}

/// Constant strings tracked per value before it becomes "any string".
pub const MAX_STRS: usize = 64;

impl Ty {
    pub fn none() -> Ty {
        Ty { k: 0, num: Num::NONE, strs: Set::none(), syms: Set::none(), objs: Set::none() }
    }
    pub fn kinds(k: u16) -> Ty {
        let mut t = Ty { k, ..Ty::none() };
        if k & NUM != 0 {
            t.num = Num::ANY;
        }
        if k & STR != 0 {
            t.strs = Set::Any;
        }
        if k & SYM != 0 {
            t.syms = Set::Any;
        }
        if k & OBJ != 0 {
            t.objs = Set::Any;
        }
        t
    }
    pub fn any() -> Ty {
        Ty::kinds(ALL)
    }
    pub fn num(n: Num) -> Ty {
        if n.empty() {
            return Ty::none();
        }
        // Only NaN has no bounds, whatever they were worked out to be.
        let num = if n.lo > n.hi { Num::constant(f64::NAN) } else { n };
        Ty { k: NUM, num, ..Ty::none() }
    }
    pub fn number() -> Ty {
        Ty::num(Num::ANY)
    }
    pub fn str(atom: u32) -> Ty {
        Ty { k: STR, strs: Set::one(atom), ..Ty::none() }
    }
    pub fn string() -> Ty {
        Ty::kinds(STR)
    }
    /// Texts that are numbers written out.
    pub fn numeral() -> Ty {
        Ty { k: STR, strs: Set::Numbers, ..Ty::none() }
    }
    pub fn sym(atom: u32) -> Ty {
        Ty { k: SYM, syms: Set::one(atom), ..Ty::none() }
    }
    pub fn obj(o: u32) -> Ty {
        Ty { k: OBJ, objs: Set::one(o), ..Ty::none() }
    }
    pub fn boolean(b: bool) -> Ty {
        Ty::kinds(if b { TRUE } else { FALSE })
    }
    pub fn is_none(&self) -> bool {
        self.k == 0
    }
    pub fn only(&self, k: u16) -> bool {
        self.k != 0 && self.k & !k == 0
    }
    pub fn may(&self, k: u16) -> bool {
        self.k & k != 0
    }
    /// Is this, as the name of a property, a number or one of a few names?
    pub fn few_names(&self) -> bool {
        self.only(NUM | STR | SYM | BOOL | NULLISH) && !self.strs.any() && !self.syms.any()
    }
    /// Is this, as the name of a property, always a number, whether written out or not?
    pub fn numeric(&self) -> bool {
        self.only(NUM | STR) && (!self.may(STR) || self.strs == Set::Numbers)
    }
    pub fn join(&self, o: &Ty) -> Ty {
        if self.k == 0 {
            return o.clone();
        }
        if o.k == 0 {
            return self.clone();
        }
        Ty {
            k: self.k | o.k,
            num: self.num.join(&o.num),
            strs: self.strs.join(&o.strs, MAX_STRS),
            syms: self.syms.join(&o.syms, MAX_STRS),
            objs: self.objs.join(&o.objs, usize::MAX),
        }
    }
    /// Keeps only these kinds.
    pub fn keep(&self, k: u16) -> Ty {
        let mut t = self.clone();
        t.k &= k;
        if t.k & NUM == 0 {
            t.num = Num::NONE;
        }
        if t.k & STR == 0 {
            t.strs = Set::none();
        }
        if t.k & SYM == 0 {
            t.syms = Set::none();
        }
        if t.k & OBJ == 0 {
            t.objs = Set::none();
        }
        t
    }
    pub fn drop(&self, k: u16) -> Ty {
        self.keep(!k)
    }
    pub fn with_num(&self, n: Num) -> Ty {
        let mut t = self.keep(!NUM);
        if !n.empty() {
            t.k |= NUM;
            t.num = n;
        }
        t
    }
    /// `Some(true)` when every value is truthy.
    pub fn truth(&self) -> Option<bool> {
        let mut yes = self.may(TRUE | SYM | OBJ);
        let mut no = self.may(UNDEF | NULL | FALSE);
        if self.may(NUM) {
            no |= self.num.nan || self.num.has(0.0);
            yes |= self.num.lo <= self.num.hi && self.num.single() != Some(0.0);
        }
        if self.may(STR | BIG) {
            yes = true;
            no = true;
        }
        match (yes, no) {
            (true, false) => Some(true),
            (false, true) => Some(false),
            _ => None,
        }
    }
}
