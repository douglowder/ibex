//! What was worked out has to hold when the whole program is looked at once more. An instruction is looked at again when
//! something it has read changes. One that didn't say what it read would keep an answer that is no longer true.

use super::*;
use std::hash::{Hash, Hasher};

impl Infer {
    /// Looks at everything again, and tells whether that changed anything. If so, a rule above is wrong: tests stop here,
    /// and other builds go on until nothing changes, so what they compile is right all the same.
    pub(super) fn look_again(&mut self) -> bool {
        let before = self.digest();
        self.changed = None;
        for f in 0..self.fns.len() {
            for b in (0..self.fns[f].live.len()).filter(|&b| self.fns[f].live[b]).collect::<Vec<_>>() {
                self.queue(Work::Block(f as FnId, b as B));
            }
        }
        self.settle();
        if let Some((f, v)) = self.changed {
            debug_assert!(!self.errors.is_empty(), "nothing told {:?} in `{}` of a change", self.p.fns[f as usize].insts[v as usize], self.p.fns[f as usize].name);
        }
        let same = self.changed.is_none() && self.digest() == before;
        debug_assert!(same || !self.errors.is_empty(), "looking at objects again changed what is known of them");
        !same
    }
    /// Everything about objects and functions that isn't a type.
    fn digest(&self) -> u64 {
        let mut h = rustc_hash::FxHasher::default();
        for x in &self.objs {
            [x.dict, x.error, x.bare, x.rootless, x.holes, x.gaps, x.shrinks, x.beside, x.frozen, x.cloned, x.generic, x.tuple.is_some()].hash(&mut h);
            (x.props.len(), x.over.len(), x.proto).hash(&mut h);
            for (n, p) in &x.props {
                [p.always, p.born, p.lost, p.behind, p.exists, p.get.is_some(), p.set.is_some(), p.assigned, p.stored, p.guarded, p.hidden, p.lent, p.late].hash(&mut h);
                (n, p.beside).hash(&mut h);
            }
        }
        self.fns.iter().for_each(|x| (x.reached, x.escapes, x.once, x.rest).hash(&mut h));
        h.finish()
    }
}
