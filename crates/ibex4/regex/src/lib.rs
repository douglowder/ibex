//! Regular expressions as JavaScript defines them: a parser, a small instruction set, and a backtracking matcher.
//! The compiler checks patterns with it, and programs that use them contain it.
#![no_std]
extern crate alloc;

mod code;
mod parse;
mod run;
mod scan;
mod set;

pub use parse::{Flags, Names};
pub use run::Matcher;
pub use scan::{Scan, Wide, marks_of};
pub use set::Set;
/// What the compiler needs to turn a pattern into machine code.
pub mod tree {
    pub use crate::code::{Next, around, first, follow, starts};
    pub use crate::parse::{Node, parse};
    pub use crate::set::{LINE, WORD};
}

use alloc::string::String;
use alloc::vec::Vec;

/// Why a pattern can't be used.
#[derive(Debug)]
pub enum Problem {
    /// It isn't a regular expression.
    Wrong(String),
    /// It is, but it uses something that doesn't work yet.
    Missing(&'static str),
}

/// A pattern, ready to run.
pub struct Regex {
    pub flags: Flags,
    /// How many groups there are, with the whole match as the first.
    pub groups: usize,
    /// The names of groups, in order, each with the groups that have it.
    pub names: Names,
    /// Which groups take part in every match.
    pub sure: Vec<bool>,
    /// How many characters every match has, if that's always the same.
    pub width: Option<usize>,
    pub(crate) code: Vec<code::Inst>,
    pub(crate) sets: Vec<Set>,
    /// The same sets, for text with one byte per character.
    pub(crate) scans: Vec<Scan>,
    /// How many numbers a match keeps: where each group starts and ends, then what loops count.
    pub(crate) slots: usize,
    /// How many runs of characters remember where they failed.
    pub(crate) runs: usize,
    /// What a match can start with, unless it can be empty.
    pub(crate) first: Option<(Set, scan::Scan)>,
    /// The sets that the last characters of the text must be in, from the last one back, if a match has to end there.
    pub(crate) ends: Vec<u32>,
    /// It matches this many of these characters, at least one, and as many as it can.
    pub(crate) run: Option<(usize, usize)>,
    /// It can only match at the very start.
    pub(crate) anchored: bool,
    /// Where the program has machine code for it, or 0.
    pub native: [usize; 2],
}

impl Regex {
    /// `pattern` is in UTF-16.
    pub fn new(pattern: &[u16], flags: Flags) -> Result<Regex, Problem> {
        match parse::parse(pattern, flags) {
            Ok((tree, groups, names)) => Ok(code::compile(&tree, flags, groups, names)),
            Err(e) if parse::MISSING.contains(&e) => Err(Problem::Missing(e)),
            Err(e) => Err(Problem::Wrong(alloc::format!("Invalid regular expression: {e}"))),
        }
    }
}
