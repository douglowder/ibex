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
                self.queue(Work::Block(f as FnId, b as B, ALL));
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
            [x.dict, x.sheds, x.numbered, x.filled, x.symbolic, x.error, x.bare, x.rootless, x.holes, x.gaps, x.shrinks, x.beside, x.frozen, x.cloned, x.generic, x.tuple.is_some()].hash(&mut h);
            (x.over.len(), x.proto, x.names.out()).hash(&mut h);
            for (n, p) in &x.props {
                let flags = [p.always, p.born, p.lost, p.behind, p.removed, p.exists, p.get.is_some(), p.set.is_some(), p.assigned, p.stored, p.guarded, p.hidden, p.lent, p.late];
                // If nothing is said of a name, somebody only asked for it.
                if flags.contains(&true) || p.beside != [None; 2] {
                    (flags, n, p.beside).hash(&mut h);
                }
            }
        }
        self.adopt.digest().hash(&mut h);
        self.fns.iter().for_each(|x| (x.reached, x.escapes, x.once, x.rest).hash(&mut h));
        (self.makers.len(), self.valued.len(), self.views.len(), self.buffers.values().filter(|b| b.is_some()).count(), self.buffers.len()).hash(&mut h);
        self.in_all.values().map(|x| x.len()).sum::<usize>().hash(&mut h);
        (self.askers.len(), self.traps.len(), self.asked_for.values().map(|x| x.len()).sum::<usize>()).hash(&mut h);
        h.finish()
    }
}
