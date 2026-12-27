//! Encodes arm64 instructions. Registers are numbered 0 to 31; whether 31 is the stack pointer or zero depends on
//! the instruction, as it does in the machine.

pub type Reg = u8;
pub const ZR: Reg = 31;
pub const SP: Reg = 31;
pub const LR: Reg = 30;
/// Base of the cage, where the VM's fields are.
pub const VM: Reg = 28;
/// Next free byte of the nursery.
pub const ALLOC: Reg = 27;
pub const T0: Reg = 16;
pub const T1: Reg = 17;
pub const FT: Reg = 31;

pub type Label = u32;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum C {
    Eq, Ne, Hs, Lo, Mi, Pl, Vs, Vc, Hi, Ls, Ge, Lt, Gt, Le,
}
impl C {
    pub fn not(self) -> C {
        use C::*;
        [Ne, Eq, Lo, Hs, Pl, Mi, Vc, Vs, Ls, Hi, Lt, Ge, Le, Gt][self as usize]
    }
    /// Flags for which this condition holds, or doesn't.
    pub fn flags(self, yes: bool) -> u32 {
        let holds = |x: u32| {
            let (n, z, c, v) = (x & 8 != 0, x & 4 != 0, x & 2 != 0, x & 1 != 0);
            let y = match self as u32 >> 1 {
                0 => z,
                1 => c,
                2 => n,
                3 => v,
                4 => c && !z,
                5 => n == v,
                _ => !z && n == v,
            };
            y != (self as u32 & 1 != 0)
        };
        (0..16).find(|&x| holds(x) == yes).unwrap()
    }
}

/// What a memory instruction moves. Sizes narrower than a register are extended.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sz {
    I8, U8, I16, U16, W, X, S, D, Q,
}
impl Sz {
    pub fn log2(self) -> u32 {
        match self {
            Sz::I8 | Sz::U8 => 0,
            Sz::I16 | Sz::U16 => 1,
            Sz::W | Sz::S => 2,
            Sz::X | Sz::D => 3,
            Sz::Q => 4,
        }
    }
    /// Base opcode of the load and the store, for the unsigned-offset form.
    fn ops(self) -> (u32, u32) {
        match self {
            Sz::I8 => (0x39C00000, 0x39000000),
            Sz::U8 => (0x39400000, 0x39000000),
            Sz::I16 => (0x79C00000, 0x79000000),
            Sz::U16 => (0x79400000, 0x79000000),
            Sz::W => (0xB9400000, 0xB9000000),
            Sz::X => (0xF9400000, 0xF9000000),
            Sz::S => (0xBD400000, 0xBD000000),
            Sz::D => (0xFD400000, 0xFD000000),
            Sz::Q => (0x3DC00000, 0x3D800000),
        }
    }
    fn pair(self) -> Option<u32> {
        match self {
            Sz::W => Some(0x29000000),
            Sz::X => Some(0xA9000000),
            Sz::S => Some(0x2D000000),
            Sz::D => Some(0x6D000000),
            Sz::Q => Some(0xAD000000),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fix {
    B26, B19, B14,
    /// An address, this many bytes past the label.
    Adr(i32),
    /// A table entry: distance from the table's start.
    Entry(Label),
}
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Sym {
    /// A compiled function.
    Fn(u32),
    /// The helper that calls a runtime function from compiled code.
    Stub(crate::rtsig::Rt),
    Extern(&'static str),
}

/// What the branches of a function can reach decides how they are written: testing a bit and branching reaches 32 KB,
/// branching on a condition 1 MB. Beyond that it takes a branch around a branch.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd)]
pub enum Reach {
    #[default]
    Bits,
    Conditions,
    Anywhere,
}

#[derive(Default)]
pub struct Asm {
    pub code: Vec<u32>,
    labels: Vec<u32>,
    fixes: Vec<(u32, Label, Fix)>,
    pub calls: Vec<(u32, Sym)>,
    /// How far branches have to reach.
    pub reach: Reach,
    /// The last memory access, if the next one could be joined to it: index, load, size, register, base, offset.
    last: Option<(usize, bool, Sz, Reg, Reg, i32)>,
}

const UNBOUND: u32 = u32::MAX;

/// Encodes a bit pattern as a logical immediate, if it is one.
pub fn logical(v: u64, wide: bool) -> Option<u32> {
    let v = if wide { v } else { (v & 0xFFFF_FFFF) | v << 32 };
    if v == 0 || v == u64::MAX {
        return None;
    }
    let mut size = 64;
    while size > 2 {
        let half = size / 2;
        let mask = (1u64 << half) - 1;
        if v & mask != v >> half & mask {
            break;
        }
        size = half;
    }
    let mask = if size == 64 { u64::MAX } else { (1 << size) - 1 };
    let e = v & mask;
    let ones = e.count_ones();
    // Rotate the run of ones down to the bottom.
    let rot = (0..size).find(|&r| {
        let x = if r == 0 { e } else { (e >> r | e << (size - r)) & mask };
        x == if ones == 64 { u64::MAX } else { (1 << ones) - 1 }
    })?;
    let immr = (size - rot) % size;
    let n = (size == 64) as u32;
    let imms = (!(size * 2 - 1) & 0x3F) | (ones - 1);
    Some(n << 22 | immr << 16 | (imms & 0x3F) << 10)
}
/// Encodes a double as an 8-bit floating-point immediate, if it is one.
pub fn fp_imm(x: f64) -> Option<u32> {
    let b = x.to_bits();
    let (sign, exp, frac) = (b >> 63, (b >> 52 & 0x7FF) as i64 - 1023, b & ((1 << 52) - 1));
    if frac & ((1 << 48) - 1) != 0 || !(-3..=4).contains(&exp) {
        return None;
    }
    let e = ((exp + 3) & 7) as u32 ^ 4;
    Some((sign as u32) << 7 | e << 4 | (frac >> 48) as u32)
}
fn sf(wide: bool) -> u32 {
    (wide as u32) << 31
}

impl Asm {
    pub fn i(&mut self, w: u32) {
        self.code.push(w);
    }
    pub fn here(&self) -> u32 {
        self.code.len() as u32
    }
    pub fn label(&mut self) -> Label {
        self.labels.push(UNBOUND);
        self.labels.len() as Label - 1
    }
    pub fn bind(&mut self, l: Label) {
        debug_assert_eq!(self.labels[l as usize], UNBOUND);
        self.labels[l as usize] = self.here();
        self.last = None;
    }
    pub fn at(&self, l: Label) -> u32 {
        self.labels[l as usize]
    }
    /// Fills in branches within the function. Returns false if one doesn't reach.
    pub fn resolve(&mut self) -> bool {
        for (at, l, f) in std::mem::take(&mut self.fixes) {
            let to = self.labels[l as usize];
            assert!(to != UNBOUND, "a branch to nowhere");
            let d = to as i64 - at as i64;
            let fits = |bits: u32| d >= -(1 << (bits - 1)) && d < 1 << (bits - 1);
            let w = &mut self.code[at as usize];
            match f {
                Fix::B26 => *w |= d as u32 & 0x3FF_FFFF,
                Fix::B19 if fits(19) => *w |= (d as u32 & 0x7_FFFF) << 5,
                Fix::B14 if fits(14) => *w |= (d as u32 & 0x3FFF) << 5,
                Fix::Adr(off) if fits(18) => {
                    let d = (d * 4 + off as i64) as u32;
                    *w |= (d & 3) << 29 | (d >> 2 & 0x7_FFFF) << 5;
                }
                Fix::Entry(t) => *w = ((to as i64 - self.labels[t as usize] as i64) * 4) as u32,
                _ => return false,
            }
        }
        true
    }

    // ----- branches -----
    pub fn b(&mut self, l: Label) {
        self.fixes.push((self.here(), l, Fix::B26));
        self.i(0x14000000);
    }
    pub fn bc(&mut self, c: C, l: Label) {
        if self.reach == Reach::Anywhere {
            // Not taken: past the next instruction.
            self.i(0x54000000 | 2 << 5 | c.not() as u32);
            return self.b(l);
        }
        self.fixes.push((self.here(), l, Fix::B19));
        self.i(0x54000000 | c as u32);
    }
    pub fn cbz(&mut self, wide: bool, zero: bool, r: Reg, l: Label) {
        if self.reach == Reach::Anywhere {
            self.i(sf(wide) | if zero { 0x35000000 } else { 0x34000000 } | 2 << 5 | r as u32);
            return self.b(l);
        }
        self.fixes.push((self.here(), l, Fix::B19));
        self.i(sf(wide) | if zero { 0x34000000 } else { 0x35000000 } | r as u32);
    }
    pub fn tbz(&mut self, zero: bool, r: Reg, bit: u32, l: Label) {
        self.fixes.push((self.here(), l, Fix::B14));
        self.i((bit >> 5) << 31 | if zero { 0x36000000 } else { 0x37000000 } | (bit & 31) << 19 | r as u32);
    }
    pub fn call(&mut self, s: Sym) {
        self.calls.push((self.here(), s));
        self.i(0x94000000);
        self.last = None;
    }
    pub fn br(&mut self, r: Reg) {
        self.i(0xD61F0000 | (r as u32) << 5);
    }
    pub fn ret(&mut self) {
        self.i(0xD65F03C0);
    }
    pub fn brk(&mut self) {
        self.i(0xD4200000);
    }
    pub fn adr(&mut self, d: Reg, l: Label, off: i32) {
        self.fixes.push((self.here(), l, Fix::Adr(off)));
        self.i(0x10000000 | d as u32);
    }
    pub fn entry(&mut self, table: Label, l: Label) {
        self.fixes.push((self.here(), l, Fix::Entry(table)));
        self.i(0);
    }

    // ----- integers -----
    fn r3(&mut self, op: u32, wide: bool, d: Reg, n: Reg, m: Reg) {
        self.i(sf(wide) | op | (m as u32) << 16 | (n as u32) << 5 | d as u32);
    }
    pub fn add(&mut self, wide: bool, d: Reg, n: Reg, m: Reg, lsl: u8) {
        self.r3(0x0B000000 | (lsl as u32) << 10, wide, d, n, m);
    }
    pub fn sub(&mut self, wide: bool, d: Reg, n: Reg, m: Reg, lsl: u8) {
        self.r3(0x4B000000 | (lsl as u32) << 10, wide, d, n, m);
    }
    pub fn cmp(&mut self, wide: bool, n: Reg, m: Reg) {
        self.r3(0x6B000000, wide, ZR, n, m);
    }
    /// Compares the stack pointer with a register.
    pub fn cmp_sp(&mut self, m: Reg) {
        self.r3(0x6B206000, true, ZR, SP, m);
    }
    /// Can this be added or subtracted without a register?
    pub fn small(k: i64) -> bool {
        let k = k.unsigned_abs();
        k < 4096 || (k < 1 << 24 && k & 0xFFF == 0)
    }
    /// `op` 0 adds, 1 subtracts, 2 adds and compares, 3 subtracts and compares.
    fn imm(&mut self, op: u32, wide: bool, d: Reg, n: Reg, k: u64) {
        let (sh, k) = if k < 4096 { (0, k as u32) } else { (1, (k >> 12) as u32) };
        let base = [0x11000000, 0x51000000, 0x31000000, 0x71000000][op as usize];
        self.i(sf(wide) | base | sh << 22 | k << 10 | (n as u32) << 5 | d as u32);
    }
    /// `d = n + k`. Here 31 is the stack pointer.
    pub fn addk(&mut self, wide: bool, d: Reg, n: Reg, k: i64) {
        if k == 0 && d == n {
            return;
        }
        if Self::small(k) {
            return self.imm((k < 0) as u32, wide, d, n, k.unsigned_abs());
        }
        if k.unsigned_abs() < 1 << 24 {
            let (op, k) = ((k < 0) as u32, k.unsigned_abs());
            self.imm(op, wide, d, n, k & !0xFFF);
            return self.imm(op, wide, d, d, k & 0xFFF);
        }
        let t = if d == n || d == SP { T1 } else { d };
        self.mov(t, k as u64, wide);
        self.add(wide, d, n, t, 0);
    }
    /// Compares with a constant, using a scratch register if it doesn't fit.
    pub fn cmpk(&mut self, wide: bool, n: Reg, k: i64) {
        let k = if wide { k } else { k as i32 as i64 };
        if Self::small(k) {
            return self.imm(if k < 0 { 2 } else { 3 }, wide, ZR, n, k.unsigned_abs());
        }
        self.mov(T1, k as u64, wide);
        self.cmp(wide, n, T1);
    }
    /// Compares if a condition holds, and otherwise sets the flags as given.
    pub fn ccmp(&mut self, wide: bool, n: Reg, m: Reg, flags: u32, c: C) {
        self.r3(0x7A400000 | (c as u32) << 12 | flags, wide, 0, n, m);
    }
    /// The same with a constant from -31 to 31.
    pub fn ccmpk(&mut self, wide: bool, n: Reg, k: i64, flags: u32, c: C) {
        let op = if k < 0 { 0x3A400800 } else { 0x7A400800 };
        self.r3(op | (c as u32) << 12 | flags, wide, 0, n, k.unsigned_abs() as Reg);
    }
    pub fn fccmp(&mut self, n: Reg, m: Reg, flags: u32, c: C) {
        self.f3(0x1E600400 | (c as u32) << 12 | flags, 0, n, m);
    }
    pub fn logic(&mut self, op: Logic, wide: bool, d: Reg, n: Reg, m: Reg, lsl: u8) {
        self.r3([0x0A000000, 0x2A000000, 0x4A000000, 0x6A000000, 0x0A200000, 0x2A200000][op as usize] | (lsl as u32) << 10, wide, d, n, m);
    }
    /// Returns false if the constant can't be encoded.
    pub fn logick(&mut self, op: Logic, wide: bool, d: Reg, n: Reg, k: u64) -> bool {
        let Some(e) = logical(k, wide) else { return false };
        self.i(sf(wide) | [0x12000000, 0x32000000, 0x52000000, 0x72000000][op as usize] | e | (n as u32) << 5 | d as u32);
        true
    }
    pub fn movr(&mut self, wide: bool, d: Reg, n: Reg) {
        if d != n {
            self.logic(Logic::Or, wide, d, ZR, n, 0);
        }
    }
    pub fn mov(&mut self, d: Reg, v: u64, wide: bool) {
        let v = if wide { v } else { v & 0xFFFF_FFFF };
        let n = if wide { 4 } else { 2 };
        let part = |i: u32| (v >> (16 * i)) as u32 & 0xFFFF;
        let zeros = (0..n).filter(|&i| part(i) == 0).count();
        let ones = (0..n).filter(|&i| part(i) == 0xFFFF).count();
        let many = n as usize - zeros.max(ones) > 1;
        if many && logical(v, wide).is_some() {
            self.logick(Logic::Or, wide, d, ZR, v);
            return;
        }
        let neg = ones > zeros;
        let skip = if neg { 0xFFFF } else { 0 };
        let start = (0..n).find(|&i| part(i) != skip).unwrap_or(0);
        let mut first = true;
        for i in start..n {
            if part(i) == skip && !first {
                continue;
            }
            if first {
                let (op, x) = if neg { (0x12800000, !part(i) & 0xFFFF) } else { (0x52800000, part(i)) };
                self.i(sf(wide) | op | i << 21 | x << 5 | d as u32);
                first = false;
            } else {
                self.i(sf(wide) | 0x72800000 | i << 21 | part(i) << 5 | d as u32);
            }
        }
    }
    pub fn mul(&mut self, wide: bool, d: Reg, n: Reg, m: Reg) {
        self.madd(wide, d, n, m, ZR);
    }
    pub fn madd(&mut self, wide: bool, d: Reg, n: Reg, m: Reg, a: Reg) {
        self.r3(0x1B000000 | (a as u32) << 10, wide, d, n, m);
    }
    /// `d = a - n * m`.
    pub fn msub(&mut self, wide: bool, d: Reg, n: Reg, m: Reg, a: Reg) {
        self.r3(0x1B008000 | (a as u32) << 10, wide, d, n, m);
    }
    pub fn umull(&mut self, d: Reg, n: Reg, m: Reg) {
        self.r3(0x1BA00000 | (ZR as u32) << 10, true, d, n, m);
    }
    /// The upper half of 64 by 64 without signs.
    pub fn umulh(&mut self, d: Reg, n: Reg, m: Reg) {
        self.r3(0x1BC00000 | (ZR as u32) << 10, true, d, n, m);
    }
    pub fn sdiv(&mut self, wide: bool, d: Reg, n: Reg, m: Reg) {
        self.r3(0x1AC00C00, wide, d, n, m);
    }
    /// `op` 0 shifts left, 1 right without sign, 2 right with sign.
    pub fn shift(&mut self, op: u32, wide: bool, d: Reg, n: Reg, m: Reg) {
        self.r3(0x1AC02000 | op << 10, wide, d, n, m);
    }
    pub fn shiftk(&mut self, op: u32, wide: bool, d: Reg, n: Reg, k: u32) {
        let top = if wide { 63 } else { 31 };
        let (signed, immr, imms) = match op {
            0 => (false, (top + 1 - k) & top, top - k),
            1 => (false, k, top),
            _ => (true, k, top),
        };
        self.bitfield(signed, wide, d, n, immr, imms);
    }
    pub fn bitfield(&mut self, signed: bool, wide: bool, d: Reg, n: Reg, immr: u32, imms: u32) {
        let base = if signed { 0x13000000 } else { 0x53000000 } | if wide { 0x80400000 } else { 0 };
        self.i(base | immr << 16 | imms << 10 | (n as u32) << 5 | d as u32);
    }
    pub fn rork(&mut self, wide: bool, d: Reg, n: Reg, k: u32) {
        self.r3(0x13800000 | if wide { 1 << 22 } else { 0 } | k << 10, wide, d, n, n);
    }
    pub fn clz(&mut self, d: Reg, n: Reg) {
        self.i(0x5AC01000 | (n as u32) << 5 | d as u32);
    }
    /// All eight bytes in the opposite order.
    pub fn rev(&mut self, d: Reg, n: Reg) {
        self.i(0xDAC00C00 | (n as u32) << 5 | d as u32);
    }
    pub fn sxtw(&mut self, d: Reg, n: Reg) {
        self.bitfield(true, true, d, n, 0, 31);
    }
    pub fn csel(&mut self, wide: bool, d: Reg, n: Reg, m: Reg, c: C) {
        self.r3(0x1A800000 | (c as u32) << 12, wide, d, n, m);
    }
    pub fn csinc(&mut self, wide: bool, d: Reg, n: Reg, m: Reg, c: C) {
        self.r3(0x1A800400 | (c as u32) << 12, wide, d, n, m);
    }
    pub fn cset(&mut self, d: Reg, c: C) {
        self.csinc(false, d, ZR, ZR, c.not());
    }

    // ----- floating point -----
    fn f3(&mut self, op: u32, d: Reg, n: Reg, m: Reg) {
        self.i(op | (m as u32) << 16 | (n as u32) << 5 | d as u32);
    }
    pub fn fpu(&mut self, op: crate::ir::Fpu, d: Reg, n: Reg, m: Reg) {
        use crate::ir::Fpu::*;
        let o = match op { Add => 0x1E602800, Sub => 0x1E603800, Mul => 0x1E600800, Div => 0x1E601800, Min => 0x1E605800, Max => 0x1E604800 };
        self.f3(o, d, n, m);
    }
    /// `a - n * m`, rounded once.
    pub fn fmsub(&mut self, d: Reg, n: Reg, m: Reg, a: Reg) {
        self.f3(0x1F408000 | (a as u32) << 10, d, n, m);
    }
    /// The same on pairs of doubles.
    pub fn vfpu(&mut self, op: crate::ir::Fpu, d: Reg, n: Reg, m: Reg) {
        use crate::ir::Fpu::*;
        let o = match op { Add => 0x4E60D400, Sub => 0x4EE0D400, Mul => 0x6E60DC00, Div => 0x6E60FC00, Min => 0x4EE0F400, Max => 0x4E60F400 };
        self.f3(o, d, n, m);
    }
    /// Both doubles in a register times the first in another.
    pub fn vmul1(&mut self, d: Reg, n: Reg, m: Reg) {
        self.f3(0x4FC09000, d, n, m);
    }
    pub fn dup(&mut self, d: Reg, n: Reg) {
        self.f3(0x4E080400, d, n, 0);
    }
    pub fn vf1(&mut self, op: crate::ir::Fun, d: Reg, n: Reg) {
        use crate::ir::Fun::*;
        let o = match op {
            Neg => 0x6EE0F800, Abs => 0x4EE0F800, Sqrt => 0x6EE1F800, Floor => 0x4E619800, Ceil => 0x4EE18800, Trunc => 0x4EE19800, Even => 0x4E618800,
            Canon => return self.f3(0x4E60C400, d, n, n),
        };
        self.f3(o, d, n, 0);
    }
    pub fn f1(&mut self, op: crate::ir::Fun, d: Reg, n: Reg) {
        use crate::ir::Fun::*;
        let o = match op {
            Neg => 0x1E614000, Abs => 0x1E60C000, Sqrt => 0x1E61C000, Floor => 0x1E654000, Ceil => 0x1E64C000, Trunc => 0x1E65C000, Even => 0x1E644000,
            // The larger of a number and itself: the number, or the default NaN.
            Canon => return self.f3(0x1E606800, d, n, n),
        };
        self.f3(o, d, n, 0);
    }
    /// Copies a whole vector register, also for a single double: unlike `fmov`, which takes two cycles, that's free.
    pub fn vmov(&mut self, d: Reg, n: Reg) {
        if d != n {
            self.f3(0x4EA01C00, d, n, n);
        }
    }
    pub fn fcmp(&mut self, n: Reg, m: Reg) {
        self.f3(0x1E602000, 0, n, m);
    }
    pub fn fcmp0(&mut self, n: Reg) {
        self.f3(0x1E602008, 0, n, 0);
    }
    pub fn fcsel(&mut self, d: Reg, n: Reg, m: Reg, c: C) {
        self.f3(0x1E600C00 | (c as u32) << 12, d, n, m);
    }
    /// One-operand moves and conversions between the register files.
    pub fn conv(&mut self, op: u32, d: Reg, n: Reg) {
        self.i(op | (n as u32) << 5 | d as u32);
    }
    pub fn fconst(&mut self, d: Reg, x: f64) {
        if x.to_bits() == 0 {
            return self.i(0x2F00E400 | d as u32);
        }
        if let Some(e) = fp_imm(x) {
            return self.i(0x1E601000 | e << 13 | d as u32);
        }
        self.mov(T0, x.to_bits(), true);
        self.conv(FMOV_DX, d, T0);
    }

    // ----- memory -----
    pub fn fits(s: Sz, off: i32) -> bool {
        (off >= 0 && off % (1 << s.log2()) == 0 && off >> s.log2() < 4096) || (-256..256).contains(&off)
    }
    pub fn mem(&mut self, load: bool, s: Sz, t: Reg, base: Reg, off: i32) {
        // Two neighbours make a pair.
        if let (Some((at, l0, s0, t0, b0, o0)), Some(p)) = (self.last, s.pair()) {
            let n = 1i32 << s.log2();
            let lo = o0.min(off);
            if at + 1 == self.code.len() && l0 == load && s0 == s && b0 == base && (off - o0).abs() == n && lo % n == 0 && (-64..64).contains(&(lo / n)) && (!load || (t0 != t && (t0 != base || s.float()))) {
                let (a, b) = if o0 < off { (t0, t) } else { (t, t0) };
                self.code[at] = p | (load as u32) << 22 | ((lo / n) as u32 & 0x7F) << 15 | (b as u32) << 10 | (base as u32) << 5 | a as u32;
                self.last = None;
                return;
            }
        }
        if !Self::fits(s, off) {
            let r = T1;
            self.addk(true, r, base, off as i64);
            return self.mem(load, s, t, r, 0);
        }
        self.last = Some((self.code.len(), load, s, t, base, off));
        let (l, st) = s.ops();
        let op = if load { l } else { st };
        let regs = (base as u32) << 5 | t as u32;
        if off >= 0 && off % (1 << s.log2()) == 0 && off >> s.log2() < 4096 {
            self.i(op | ((off >> s.log2()) as u32) << 10 | regs);
        } else {
            self.i(op & !0x01000000 | (off as u32 & 0x1FF) << 12 | regs);
        }
    }
    /// Base plus index, the index scaled by the size or not at all.
    pub fn memx(&mut self, load: bool, s: Sz, t: Reg, base: Reg, idx: Reg, scale: bool) {
        let (l, st) = s.ops();
        let op = (if load { l } else { st }) & !0x01000000 | 0x00206800;
        self.i(op | (scale as u32) << 12 | (idx as u32) << 16 | (base as u32) << 5 | t as u32);
    }
    /// Loads a jump table's entry.
    pub fn ldrsw(&mut self, t: Reg, base: Reg, idx: Reg) {
        self.i(0xB8A07800 | (idx as u32) << 16 | (base as u32) << 5 | t as u32);
    }
    pub fn pair(&mut self, load: bool, s: Sz, a: Reg, b: Reg, base: Reg, off: i32) {
        let n = 1 << s.log2();
        self.i(s.pair().unwrap() | (load as u32) << 22 | ((off / n) as u32 & 0x7F) << 15 | (b as u32) << 10 | (base as u32) << 5 | a as u32);
        self.last = None;
    }
    /// Store a pair and lower the base first, or load one and raise it after.
    pub fn push(&mut self, a: Reg, b: Reg, size: i32) {
        self.i(0xA9800000 | ((-size / 8) as u32 & 0x7F) << 15 | (b as u32) << 10 | (SP as u32) << 5 | a as u32);
        self.last = None;
    }
    pub fn pop(&mut self, a: Reg, b: Reg, size: i32) {
        self.i(0xA8C00000 | ((size / 8) as u32 & 0x7F) << 15 | (b as u32) << 10 | (SP as u32) << 5 | a as u32);
        self.last = None;
    }
}
impl Sz {
    pub fn float(self) -> bool {
        matches!(self, Sz::S | Sz::D | Sz::Q)
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Logic {
    And, Or, Xor, Tst,
    /// Not with constants.
    AndNot, OrNot,
}
pub const FMOV_DX: u32 = 0x9E670000;
pub const FMOV_XD: u32 = 0x9E660000;
pub const FMOV_SW: u32 = 0x1E270000;
pub const FMOV_WS: u32 = 0x1E260000;
pub const SCVTF_W: u32 = 0x1E620000;
pub const SCVTF_X: u32 = 0x9E620000;
pub const FCVTZS_W: u32 = 0x1E780000;
pub const FCVTZS_X: u32 = 0x9E780000;
pub const FJCVTZS: u32 = 0x1E7E0000;
pub const FCVT_SD: u32 = 0x1E624000;
pub const FCVT_DS: u32 = 0x1E22C000;

#[cfg(test)]
mod tests {
    use super::*;

    /// Assembles the same text with the system assembler and compares every word.
    #[test]
    fn agrees_with_the_system_assembler() {
        let mut a = Asm::default();
        let mut text = String::new();
        let mut t = |a: &mut Asm, s: &str, f: &dyn Fn(&mut Asm)| {
            a.last = None;
            f(a);
            text.push_str(s);
            text.push('\n');
        };
        use crate::ir::{Fpu, Fun};
        t(&mut a, "add x1,x2,x3\nadd w1,w2,w3,lsl #4", &|a| { a.add(true, 1, 2, 3, 0); a.add(false, 1, 2, 3, 4) });
        t(&mut a, "sub x1,x2,x3\ncmp w4,w5", &|a| { a.sub(true, 1, 2, 3, 0); a.cmp(false, 4, 5) });
        t(&mut a, "add x1,x2,#7\nsub w1,w2,#9\nadd x1,sp,#1,lsl #12\nsub sp,sp,#32", &|a| { a.addk(true, 1, 2, 7); a.addk(false, 1, 2, -9); a.addk(true, 1, SP, 4096); a.addk(true, SP, SP, -32) });
        t(&mut a, "add x1,x2,#2,lsl #12\nadd x1,x1,#5", &|a| a.addk(true, 1, 2, 8197));
        t(&mut a, "cmp x3,#12\ncmn w3,#1", &|a| { a.cmpk(true, 3, 12); a.cmpk(false, 3, -1) });
        t(&mut a, "and x1,x2,#0xff\norr x1,x2,#0xfffffffe00000000\norr x1,x2,#0xffffffff00000000\neor w1,w2,#1\ntst w1,#0x80\nand w3,w4,#0x7fffffff", &|a| {
            assert!(a.logick(Logic::And, true, 1, 2, 0xFF) && a.logick(Logic::Or, true, 1, 2, 0xFFFF_FFFE_0000_0000) && a.logick(Logic::Or, true, 1, 2, 0xFFFF_FFFF_0000_0000));
            assert!(a.logick(Logic::Xor, false, 1, 2, 1) && a.logick(Logic::Tst, false, ZR, 1, 0x80) && a.logick(Logic::And, false, 3, 4, 0x7FFF_FFFF));
        });
        t(&mut a, "mov x1,x2\nmov w1,w2\nmov x1,#5\nmov w1,#-1\nmovz x1,#0x1234\nmovk x1,#0x5678,lsl #16\nmovn x2,#0,lsl #0\nmov w3,#0\nmovz x4,#0x4059,lsl #48", &|a| {
            a.movr(true, 1, 2); a.movr(false, 1, 2); a.mov(1, 5, true); a.mov(1, u64::MAX, false); a.mov(1, 0x5678_1234, true); a.mov(2, u64::MAX, true); a.mov(3, 0, false); a.mov(4, 0x4059 << 48, true)
        });
        t(&mut a, "mul x1,x2,x3\nmadd w1,w2,w3,w4\nmsub x1,x2,x3,x4\numull x1,w2,w3\numulh x1,x2,x3\nsdiv w1,w2,w3", &|a| {
            a.mul(true, 1, 2, 3); a.madd(false, 1, 2, 3, 4); a.msub(true, 1, 2, 3, 4); a.umull(1, 2, 3); a.umulh(1, 2, 3); a.sdiv(false, 1, 2, 3)
        });
        t(&mut a, "lsl w1,w2,w3\nlsr x1,x2,x3\nasr w1,w2,w3\nlsl x1,x2,#3\nlsr w1,w2,#4\nasr x1,x2,#33\nsxtw x1,w2", &|a| {
            a.shift(0, false, 1, 2, 3); a.shift(1, true, 1, 2, 3); a.shift(2, false, 1, 2, 3); a.shiftk(0, true, 1, 2, 3); a.shiftk(1, false, 1, 2, 4); a.shiftk(2, true, 1, 2, 33); a.sxtw(1, 2)
        });
        t(&mut a, "ccmp x1,x2,#4,lt\nccmp w1,#9,#0,hi\nccmn x3,#2,#8,eq\nfccmp d1,d2,#2,mi", &|a| { a.ccmp(true, 1, 2, 4, C::Lt); a.ccmpk(false, 1, 9, 0, C::Hi); a.ccmpk(true, 3, -2, 8, C::Eq); a.fccmp(1, 2, 2, C::Mi) });
        t(&mut a, "csel x1,x2,x3,lt\ncset w1,hs", &|a| { a.csel(true, 1, 2, 3, C::Lt); a.cset(1, C::Hs) });
        t(&mut a, "csinc x9,x14,x9,ne\ncsinc w4,wzr,w5,eq", &|a| { a.csinc(true, 9, 14, 9, C::Ne); a.csinc(false, 4, ZR, 5, C::Eq) });
        t(&mut a, "fadd d1,d2,d3\nfsub d1,d2,d3\nfmul d1,d2,d3\nfdiv d1,d2,d3\nfmin d1,d2,d3\nfmax d1,d2,d3", &|a| {
            for o in [Fpu::Add, Fpu::Sub, Fpu::Mul, Fpu::Div, Fpu::Min, Fpu::Max] { a.fpu(o, 1, 2, 3) }
        });
        t(&mut a, "fadd v1.2d,v2.2d,v3.2d\nfsub v1.2d,v2.2d,v3.2d\nfmul v1.2d,v2.2d,v3.2d\nfdiv v1.2d,v2.2d,v3.2d\nfmin v1.2d,v2.2d,v3.2d\nfmax v1.2d,v2.2d,v3.2d\ndup v1.2d,v2.d[0]\nmov v1.16b,v2.16b\nfmul v1.2d,v2.2d,v29.d[0]", &|a| {
            for o in [Fpu::Add, Fpu::Sub, Fpu::Mul, Fpu::Div, Fpu::Min, Fpu::Max] { a.vfpu(o, 1, 2, 3) }
            a.dup(1, 2); a.vmov(1, 2); a.vmul1(1, 2, 29)
        });
        t(&mut a, "fneg v1.2d,v2.2d\nfabs v1.2d,v2.2d\nfsqrt v1.2d,v2.2d\nfrintm v1.2d,v2.2d\nfrintp v1.2d,v2.2d\nfrintz v1.2d,v2.2d\nfrintn v1.2d,v2.2d\nfmaxnm v1.2d,v2.2d,v2.2d", &|a| {
            for o in [Fun::Neg, Fun::Abs, Fun::Sqrt, Fun::Floor, Fun::Ceil, Fun::Trunc, Fun::Even, Fun::Canon] { a.vf1(o, 1, 2) }
        });
        t(&mut a, "ldp q1,q2,[x3,#32]\nstp q1,q2,[x3,#-32]", &|a| { a.mem(true, Sz::Q, 1, 3, 32); a.mem(true, Sz::Q, 2, 3, 48); a.mem(false, Sz::Q, 1, 3, -32); a.mem(false, Sz::Q, 2, 3, -16) });
        t(&mut a, "fneg d1,d2\nfabs d1,d2\nfsqrt d1,d2\nfrintm d1,d2\nfrintp d1,d2\nfrintz d1,d2\nfrintn d1,d2\nfmaxnm d1,d2,d2", &|a| {
            for o in [Fun::Neg, Fun::Abs, Fun::Sqrt, Fun::Floor, Fun::Ceil, Fun::Trunc, Fun::Even, Fun::Canon] { a.f1(o, 1, 2) }
        });
        t(&mut a, "fcmp d1,d2\nfcmp d1,#0.0\nfcsel d1,d2,d3,mi\nmovi d1,#0\nfmov d1,#0.5\nfmov d1,#-31.0\nfmov d2,#1.0", &|a| {
            a.fcmp(1, 2); a.fcmp0(1); a.fcsel(1, 2, 3, C::Mi); a.fconst(1, 0.0); a.fconst(1, 0.5); a.fconst(1, -31.0); a.fconst(2, 1.0)
        });
        t(&mut a, "fmov d1,x2\nfmov x1,d2\nscvtf d1,w2\nscvtf d1,x2\nfcvtzs w1,d2\nfcvtzs x1,d2\nfjcvtzs w1,d2\nfcvt s1,d2\nfcvt d1,s2\nfmov s1,w2\nfmov w1,s2", &|a| {
            for o in [FMOV_DX, FMOV_XD, SCVTF_W, SCVTF_X, FCVTZS_W, FCVTZS_X, FJCVTZS, FCVT_SD, FCVT_DS, FMOV_SW, FMOV_WS] { a.conv(o, 1, 2) }
        });
        for (s, n, r) in [(Sz::I8, "sb", "w"), (Sz::U8, "b", "w"), (Sz::I16, "sh", "w"), (Sz::U16, "h", "w"), (Sz::W, "", "w"), (Sz::X, "", "x"), (Sz::S, "", "s"), (Sz::D, "", "d"), (Sz::Q, "", "q")] {
            let k = 1 << s.log2();
            t(&mut a, &format!("ldr{n} {r}1,[x2,#{}]\nldur{n} {r}1,[x2,#-3]\nldr{n} {r}1,[x2,x3]", 5 * k), &|a| { a.mem(true, s, 1, 2, 5 * k); a.mem(true, s, 1, 2, -3); a.memx(true, s, 1, 2, 3, false) });
            let m = n.trim_start_matches('s');
            t(&mut a, &format!("str{m} {r}1,[x2,#{}]\nstur{m} {r}1,[x2,#-3]", 5 * k), &|a| { a.mem(false, s, 1, 2, 5 * k); a.mem(false, s, 1, 2, -3) });
        }
        t(&mut a, "ldr x1,[x2,x3,lsl #3]\nstr w1,[x2,x3,lsl #2]\nldrh w1,[x2,x3,lsl #1]", &|a| { a.memx(true, Sz::X, 1, 2, 3, true); a.memx(false, Sz::W, 1, 2, 3, true); a.memx(true, Sz::U16, 1, 2, 3, true) });
        t(&mut a, "ldp x1,x4,[x2,#8]\nstp w4,w1,[x2,#8]\nldp d1,d2,[sp,#-16]", &|a| {
            a.mem(true, Sz::X, 1, 2, 8); a.mem(true, Sz::X, 4, 2, 16);
            a.mem(false, Sz::W, 1, 2, 12); a.mem(false, Sz::W, 4, 2, 8);
            a.mem(true, Sz::D, 2, SP, -8); a.mem(true, Sz::D, 1, SP, -16)
        });
        t(&mut a, "ldrsw x1,[x2,x3,lsl #2]\ncmp sp,x3", &|a| { a.ldrsw(1, 2, 3); a.cmp_sp(3) });
        t(&mut a, "stp x30,x19,[sp,#-48]!\nldp x30,x19,[sp],#48\nstp d8,d9,[sp,#16]\nret\nbr x3", &|a| { a.push(30, 19, 48); a.pop(30, 19, 48); a.pair(false, Sz::D, 8, 9, SP, 16); a.ret(); a.br(3) });
        let dir = std::env::temp_dir().join(format!("ibex4-asm-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (s, o) = (dir.join("t.s"), dir.join("t.o"));
        std::fs::write(&s, text.clone()).unwrap();
        assert!(std::process::Command::new("cc").args(["-arch", "arm64", "-c"]).arg(&s).arg("-o").arg(&o).status().unwrap().success());
        let bytes = std::fs::read(&o).unwrap();
        use object::{Object, ObjectSection};
        let f = object::File::parse(&*bytes).unwrap();
        let want = f.section_by_name("__text").unwrap().data().unwrap().to_vec();
        std::fs::remove_dir_all(&dir).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        for (i, w) in want.chunks(4).enumerate() {
            let w = u32::from_le_bytes(w.try_into().unwrap());
            assert_eq!(a.code[i], w, "{}: {:08x}, not {w:08x}", lines[i], a.code[i]);
        }
        assert_eq!(a.code.len(), want.len() / 4);
    }
}
