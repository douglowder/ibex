//! The optimizer: passes over machine-level code, from the functions that call nothing up to `main`. Each pass can be
//! switched off, and the graph is checked after each.
//!
//! @ref LLP 0038#72-rules-for-the-optimizer — off switches, checks, and no special cases for benchmarks

mod asides;
mod bounds;
mod branch;
mod carry;
mod catch;
mod copy;
mod divide;
pub mod effect;
mod entries;
mod first;
mod fold;
mod forms;
mod hoist;
mod inline;
pub mod joins;
mod intphi;
mod lanes;
mod later;
mod loops;
mod meet;
mod nans;
mod same;
mod scalar;
mod simplify;
mod subscripts;
mod sums;
mod texts;
mod thread;
mod twins;
mod unroll;
mod value;
mod wholes;
mod words;

use crate::image::Image;
use crate::infer::Infer;
use crate::ir::*;
use effect::Facts;

/// What `--off` can name: the passes here, `estimate` (checked remainder using a reciprocal),
/// `patterns`, which makes machine code of regular expressions, and `reach`,
/// which lets the back end write branches as short as they can be.
pub const PASSES: [&str; 45] = ["cases", "places", "csinc", "addresses", "bitrem", "testbit", "intphi", "wide", "intrem", "subscripts", "storage", "estimate", "values", "inline", "catches", "scalars", "threads", "forms", "conditions", "choices", "polls", "hoist", "joins", "asides", "entries", "ranges", "texts", "words", "sums", "wholes", "first", "nans", "bounds", "versions", "lanes", "unroll", "carry", "divide", "rare", "ladders", "tails", "later", "twins", "patterns", "reach"];

/// Does a character take one byte for sure?
pub fn narrow(f: &Func, c: V) -> bool {
    let r = sums::range(f, c, &mut 24);
    r.0 >= 0 && r.1 < 256
}

pub struct Opt {
    off: Vec<String>,
    /// The function to print after each pass that changes it.
    pub trace: Option<String>,
}
impl Opt {
    /// `off` lists passes to skip, separated by commas, or is `all`.
    pub fn new(off: &str) -> Result<Opt, String> {
        let list: Vec<String> = if off == "all" { PASSES.iter().map(|s| s.to_string()).collect() } else { off.split(',').filter(|s| !s.is_empty()).map(|s| s.to_string()).collect() };
        match list.iter().find(|s| !PASSES.contains(&s.as_str())) {
            Some(s) => Err(format!("there is no pass called {s}: the passes are {}", PASSES.join(", "))),
            None => Ok(Opt { off: list, trace: None }),
        }
    }
    pub fn on(&self, pass: &str) -> bool {
        !self.off.iter().any(|s| s == pass)
    }
    fn pass(&self, name: &str, f: &mut Func, run: impl FnOnce(&mut Func)) {
        if self.on(name) {
            let text = |f: &Func| self.trace.as_ref().is_some_and(|t| *t == f.name).then(|| f.dump(&|a| a.to_string()));
            let old = text(f);
            run(f);
            if let Some(new) = text(f).filter(|t| old.as_ref() != Some(t)) {
                println!("after {name}: {new}");
            }
            verify(f, name);
        }
    }

    pub fn run(&self, a: &Infer, im: &Image, fns: &mut [Option<Func>]) {
        let mut facts = Facts::new(a, im, fns);
        let resume = |g: FnId| a.p.fns.get(g as usize)?.halves.as_ref().map(|h| h.resume);
        for group in facts.order.clone() {
            for &g in &group {
                let f = fns[g as usize].as_mut().unwrap();
                self.pass("values", f, |f| value::run(f, &facts));
                self.pass("inline", f, |f| {
                    branch::tidy(f);
                    inline::gather(f, |g| resume(g) == Some(g));
                });
            }
            // Functions that call each other get copies of each other as they are now.
            let sites = inline::sites(fns);
            let calls = |f: &Func, g: FnId| f.blocks.iter().any(|b| b.insts.iter().any(|&v| f.op(v) == &Op::CallFn(g)));
            let old: Vec<Option<Func>> = group.iter().map(|&g| fns[g as usize].clone().filter(|f| group.len() > 1 && !calls(f, g))).collect();
            for &g in &group {
                let mut f = fns[g as usize].take().unwrap();
                self.pass("inline", &mut f, |f| {
                    let body = |h| {
                        if let Some(i) = group.iter().position(|&x| x == h) {
                            return old[i].as_ref().filter(|_| h != g).map(|f| (f, false));
                        }
                        fns[h as usize].as_ref().map(|f| (f, sites[h as usize] == 1 && a.fns.get(h as usize).is_some_and(|x| !x.escapes) && !im.back.contains(&h)))
                    };
                    inline::run(f, body, resume);
                });
                self.function(&facts, &mut f);
                // One copy of itself in a small function saves more than half of its calls.
                if calls(&f, g) && inline::cost(&f) <= inline::TWICE {
                    let old = f.clone();
                    self.pass("inline", &mut f, |f| { inline::run(f, |h| (h == g).then_some((&old, false)), resume); });
                    self.function(&facts, &mut f);
                }
                fns[g as usize] = Some(f);
            }
            facts.learn(&group, fns);
        }
        self.drop_unused(a, im, fns);
        for f in fns.iter_mut().flatten() {
            self.last(&facts, f);
        }
    }
    fn function(&self, facts: &Facts, f: &mut Func) {
        self.pass("values", f, |f| value::run(f, facts));
        // Each of these can make room for the others.
        for _ in 0..4 {
            let mut more = false;
            self.pass("catches", f, |f| more |= catch::run(f, facts));
            self.pass("scalars", f, |f| more |= scalar::run(f));
            self.pass("values", f, |f| value::run(f, facts));
            self.pass("threads", f, |f| more |= thread::run(f));
            self.pass("forms", f, |f| more |= forms::run(f));
            if !more {
                break;
            }
            self.pass("values", f, |f| value::run(f, facts));
        }
        self.tests(facts, f, true);
        self.pass("polls", f, loops::polls);
        self.pass("hoist", f, |f| hoist::run(f, facts));
        self.pass("joins", f, joins::run);
        self.pass("values", f, |f| value::run(f, facts));
        branch::tidy(f);
        verify(f, "joining blocks");
    }
    /// Makes one test of several, and choices of tests that only choose.
    fn tests(&self, facts: &Facts, f: &mut Func, wait: bool) {
        // Joining two tests can bring two others together.
        for _ in 0..4 {
            let mut more = false;
            self.pass("conditions", f, |f| more = branch::fold(f));
            if !more {
                break;
            }
            self.pass("values", f, |f| value::run(f, facts));
        }
        self.pass("choices", f, |f| { branch::select(f, wait); });
        self.pass("values", f, |f| value::run(f, facts));
    }
    /// Has a loop for each answer to what a small one keeps asking, or only to how wide a string's characters are.
    fn versions(&self, facts: &Facts, f: &mut Func, text: bool, mut split: bool) -> bool {
        self.pass("versions", f, |f| split |= loops::unswitch(f, text));
        if split {
            self.pass("values", f, |f| value::run(f, facts));
            self.pass("hoist", f, |f| hoist::run(f, facts));
            // Without the tests in between, one can decide the next.
            self.pass("threads", f, |f| { thread::run(f); });
            self.pass("values", f, |f| value::run(f, facts));
        }
        split
    }
    /// What makes code longer waits until it is where it will stay.
    fn last(&self, facts: &Facts, f: &mut Func) {
        let (mut apart, mut straight) = (false, false);
        self.pass("asides", f, |f| apart = asides::run(f, facts));
        self.pass("entries", f, |f| straight = entries::run(f));
        if apart || straight {
            self.function(facts, f);
        }
        self.pass("ranges", f, sums::ranges);
        self.versions(facts, f, true, false);
        self.tests(facts, f, false);
        self.pass("hoist", f, |f| hoist::run(f, facts));
        let mut grown = false;
        self.pass("texts", f, |f| grown = texts::run(f, facts));
        if grown {
            self.pass("values", f, |f| value::run(f, facts));
            self.pass("hoist", f, |f| hoist::run(f, facts));
        }
        let mut short = false;
        self.pass("words", f, |f| short = words::run(f, facts));
        if short {
            self.pass("values", f, |f| value::run(f, facts));
            self.pass("asides", f, |f| { asides::run(f, facts); });
            self.function(facts, f);
            self.pass("hoist", f, |f| hoist::run(f, facts));
        }
        let mut whole = false;
        self.pass("sums", f, |f| whole = sums::run(f));
        self.pass("wholes", f, |f| whole |= wholes::run(f));
        if whole {
            self.pass("values", f, |f| value::run(f, facts));
            // Choosing between two integers is quicker than jumping.
            self.pass("choices", f, |f| { branch::select(f, false); });
            self.pass("values", f, |f| value::run(f, facts));
            self.pass("hoist", f, |f| hoist::run(f, facts));
        }
        let mut known = false;
        self.pass("first", f, |f| known = first::run(f, facts));
        if known {
            self.pass("values", f, |f| value::run(f, facts));
            self.pass("hoist", f, |f| hoist::run(f, facts));
        }
        self.pass("nans", f, nans::run);
        let mut split = false;
        self.pass("forms", f, |f| split = forms::doubles(f));
        if split {
            self.pass("values", f, |f| value::run(f, facts));
        }
        self.pass("bounds", f, |f| split |= bounds::run(f));
        self.versions(facts, f, false, split);
        branch::tidy(f);
        let mut wide = false;
        self.pass("lanes", f, |f| wide = lanes::run(f));
        if wide {
            self.pass("values", f, |f| value::run(f, facts));
            self.pass("hoist", f, |f| hoist::run(f, facts));
            self.pass("values", f, |f| value::run(f, facts));
            branch::tidy(f);
        }
        let mut longer = false;
        self.pass("unroll", f, |f| longer = unroll::run(f));
        if longer {
            self.pass("values", f, |f| value::run(f, facts));
            branch::tidy(f);
        }
        self.pass("carry", f, |f| { carry::run(f, facts); });
        self.pass("divide", f, |f| divide::run(f, self.on("bitrem")));
        self.pass("rare", f, branch::rare);
        self.pass("ladders", f, |f| { branch::ladders(f); });
        self.pass("tails", f, |f| { branch::tails(f); });
        self.pass("values", f, |f| value::run(f, facts));
        branch::tidy(f);
        let mut indexed = false;
        self.pass("subscripts", f, |f| indexed = subscripts::run(f));
        if indexed {
            self.pass("storage", f, |f| { subscripts::storage(f); });
            self.pass("values", f, |f| value::run(f, facts));
        }
        self.pass("wide", f, subscripts::wide);
        let mut integers = false;
        self.pass("intphi", f, |f| integers = intphi::merge(f));
        if integers {
            self.pass("values", f, |f| value::simplify(f, facts, true));
            branch::tidy(f);
        }
        self.pass("later", f, |f| { later::run(f); });
        self.pass("twins", f, twins::run);
        self.pass("addresses", f, subscripts::addresses);
        verify(f, "the last changes");
    }
    /// Functions whose every call was replaced are left out of the program.
    fn drop_unused(&self, a: &Infer, im: &Image, fns: &mut [Option<Func>]) {
        let mut used = vec![false; fns.len()];
        let mut work: Vec<usize> = (0..fns.len()).filter(|&f| f == 0 || a.fns.get(f).is_none_or(|x| x.escapes) || im.back.contains(&(f as FnId))).collect();
        while let Some(f) = work.pop() {
            if std::mem::replace(&mut used[f], true) {
                continue;
            }
            let Some(g) = &fns[f] else { continue };
            work.extend(g.blocks.iter().flat_map(|b| &b.insts).filter_map(|&v| if let Op::CallFn(h) = g.op(v) { Some(*h as usize) } else { None }));
        }
        fns.iter_mut().zip(used).for_each(|(f, u)| if !u { *f = None });
    }
}
