//! The runtime functions compiled code can call, from the list shared with the runtime.

use crate::ir::Rep;

pub struct RtSig {
    pub name: &'static str,
    pub args: &'static [Rep],
    pub ret: Rep,
    pub flags: &'static str,
}

macro_rules! table {
    ($($name:ident($($a:ident),*) -> $r:ident $flags:literal,)*) => {
        #[allow(non_camel_case_types)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        #[repr(u16)]
        pub enum Rt { $($name,)* }
        const TABLE: &[RtSig] = &[$(RtSig { name: stringify!($name), args: &[$(Rep::$a,)*], ret: Rep::$r, flags: $flags },)*];
    };
}
ibex4_abi::runtime!(table);

impl Rt {
    pub fn sig(self) -> &'static RtSig {
        &TABLE[self as usize]
    }
    pub fn has(self, flag: char) -> bool {
        self.sig().flags.contains(flag)
    }
}
