//! Promises, the queue of jobs that they lead to, and timers.
//!
//! An async function that waits is itself what waits in a promise's list, and then in the queue. So stopping and
//! going on again allocates nothing.
//!
//! @ref LLP 0038#6-running-code — jobs run in the order the language gives, and timers when no job is left

use crate::vm::*;
use crate::{fail, gc, object, sys, unwind};
use alloc::collections::VecDeque;
use alloc::vec::Vec;
use ibex4_abi::{self as abi, FULFILLED, Kind, PROMISE_STATE as STATE, PROMISE_VALUE as VALUE, REJECTED, shape, vm as at};

pub const NEXT: u32 = abi::PROMISE_NEXT;
/// Beside its state: something will see it if the promise fails.
const HANDLED: u32 = 4;
/// Its `resolve` or `reject` was called, so calling either again does nothing.
const LOCKED: u32 = 8;

// What `then` adds to a promise's list: the one that came before it, the promise that `then` gave, and the functions for
// an answer and for an error. Anything but a function there passes on what came.
pub const DERIVED: u32 = 12;
pub const DONE: u32 = 16;
pub const FAILED: u32 = 24;
pub const REACTION_SIZE: u32 = 32;

struct Job {
    what: R,
    how: u32,
    value: V,
}
/// In place of a promise's state: `what` starts to wait for another promise.
const FOLLOW: u32 = 3;

struct Timer {
    id: u32,
    due: f64,
    every: Option<f64>,
    f: V,
    args: Vec<V>,
}

#[derive(Default)]
pub struct Tasks {
    jobs: VecDeque<Job>,
    /// Promises that failed while nothing was waiting for them.
    failed: Vec<R>,
    timers: Vec<Timer>,
    /// The time, in whole milliseconds, as of the last time timers were looked at.
    now: f64,
    ids: u32,
    /// The timer that is being run, unless it was cleared since.
    current: u32,
}
impl Tasks {
    pub fn each(&self, mut f: impl FnMut(V)) {
        for j in &self.jobs {
            f(abi::reference(j.what));
            f(j.value);
        }
        self.failed.iter().for_each(|&p| f(abi::reference(p)));
        for t in &self.timers {
            f(t.f);
            t.args.iter().for_each(|&v| f(v));
        }
    }
}

// ----- promises -----
pub fn new(vm: Vm) -> R {
    gc::object(vm, shape::PROMISE, abi::PROMISE_SIZE)
}
fn is_promise(vm: Vm, v: V) -> bool {
    is_ref(v) && vm.shape(v as R) == shape::PROMISE
}
fn callable(vm: Vm, v: V) -> bool {
    is_ref(v) && matches!(vm.kind(v as R), Kind::Function | Kind::Builtin)
}
/// An object with a method called `then` stands for a promise of its own. The compiler deals with those it can see.
fn check(vm: Vm, v: V) {
    if is_ref(v) && vm.kind(v as R) == Kind::Object {
        if let Some(s) = object::lookup(vm, v as R, vm.s().names.then) {
            if s.attrs & object::ACCESSOR != 0 || callable(vm, s.get(vm)) {
                sys::unsupported("waiting for an object with a method called `then`");
            }
        }
    }
}
pub fn reaction(vm: Vm, derived: R, done: V, failed: V) -> R {
    let r = gc::object(vm, shape::REACTION, REACTION_SIZE);
    vm.set_w(r + DERIVED, derived);
    vm.set_d(r + DONE, done);
    vm.set_d(r + FAILED, failed);
    r
}
pub fn enqueue(vm: Vm, what: R, how: u32, value: V) {
    let q = &mut vm.s().tasks.jobs;
    q.push_back(Job { what, how, value });
    vm.set_w(at::JOBS, q.len() as u32);
}
/// Runs `who` with what a promise has, as soon as it has anything.
fn wait(vm: Vm, p: R, who: R) {
    let s = vm.w(p + STATE);
    vm.set_w(p + STATE, s | HANDLED);
    if s & (FULFILLED | REJECTED) != 0 {
        return enqueue(vm, who, s & (FULFILLED | REJECTED), vm.d(p + VALUE));
    }
    let before = vm.w(p + NEXT);
    let mut who = who;
    if before != 0 {
        // Only the first can do without a record that links it to the others.
        if vm.kind(who) != Kind::Reaction {
            who = reaction(vm, who, EMPTY, EMPTY);
        }
        vm.set_w(who + NEXT, before);
        vm.barrier(who);
    }
    vm.set_w(p + NEXT, who);
    vm.barrier(p);
}
/// Gives a promise its answer or its error, and a turn to everything that waits for it.
pub fn settle(vm: Vm, p: R, state: u32, v: V) {
    let (last, old) = (vm.w(p + NEXT), vm.w(p + STATE));
    vm.set_w(p + NEXT, 0);
    vm.set_w(p + STATE, old | state);
    vm.set_d(p + VALUE, v);
    vm.barrier(p);
    if last == 0 {
        if state == REJECTED && old & HANDLED == 0 {
            vm.s().tasks.failed.push(p);
        }
        return;
    }
    let before = |r: R| if vm.kind(r) == Kind::Reaction { vm.w(r + NEXT) } else { 0 };
    if before(last) == 0 {
        return enqueue(vm, last, state, v);
    }
    let mut all: Vec<R> = Vec::new();
    let mut at = last;
    while at != 0 {
        all.push(at);
        at = before(at);
    }
    all.into_iter().rev().for_each(|r| enqueue(vm, r, state, v));
}
/// The same for a value that may be another promise, whose outcome this one then takes over.
pub fn resolve(vm: Vm, p: R, v: V) {
    if !is_promise(vm, v) {
        check(vm, v);
        settle(vm, p, FULFILLED, v);
    } else if v as R == p {
        let _ = vm.type_error::<()>("Chaining cycle detected for promise #<Promise>");
        settle(vm, p, REJECTED, vm.d(at::EXC));
    } else {
        enqueue(vm, p, FOLLOW, v);
    }
}
/// Whether something else has decided about this promise before. From now on it has.
pub fn lock(vm: Vm, p: R) -> bool {
    let s = vm.w(p + STATE);
    vm.set_w(p + STATE, s | LOCKED);
    s & LOCKED == 0
}
/// What `new Promise` hands to its function. Only the first call counts.
pub fn decide(vm: Vm, p: R, state: u32, v: V) {
    if lock(vm, p) {
        if state == FULFILLED { resolve(vm, p, v) } else { settle(vm, p, state, v) }
    }
}
/// The answer of a promise that is known to have no `then` of its own.
pub fn finish_with(vm: Vm, p: R, v: V) {
    if is_promise(vm, v) { resolve(vm, p, v) } else { settle(vm, p, FULFILLED, v) }
}
/// Makes an async function's object wait.
pub fn park(vm: Vm, frame: R, v: V) {
    if is_promise(vm, v) {
        return wait(vm, v as R, frame);
    }
    check(vm, v);
    enqueue(vm, frame, FULFILLED, v);
}
pub fn is_ready(vm: Vm, v: V) -> bool {
    if !is_promise(vm, v) {
        check(vm, v);
        return true;
    }
    vm.w(v as R + STATE) & FULFILLED != 0
}
/// A promise's answer, or the value itself for anything else.
pub fn settled(vm: Vm, v: V) -> V {
    if is_promise(vm, v) { vm.d(v as R + VALUE) } else { v }
}
/// Whether a promise has an answer, and what it has. An error comes second, and both are missing at first.
pub fn outcome(vm: Vm, p: R) -> (bool, Option<V>) {
    let s = vm.w(p + STATE);
    (s & FULFILLED != 0, (s & (FULFILLED | REJECTED) != 0).then(|| vm.d(p + VALUE)))
}
pub fn then(vm: Vm, this: V, done: V, failed: V) -> Res<V> {
    if !is_promise(vm, this) {
        return crate::fail::not_receiver(vm, this, crate::text::new(vm, "Promise.prototype.then"));
    }
    let to = new(vm);
    let r = reaction(vm, to, done, failed);
    wait(vm, this as R, r);
    Ok(abi::reference(to))
}
/// `Promise.resolve`.
pub fn of(vm: Vm, v: V) -> V {
    if is_promise(vm, v) {
        return v;
    }
    let p = new(vm);
    resolve(vm, p, v);
    abi::reference(p)
}

// ----- jobs and timers -----
pub fn microtask(vm: Vm, f: V) -> Res<V> {
    if !callable(vm, f) {
        return fail::not_callback(vm, f);
    }
    enqueue(vm, f as R, 0, UNDEF);
    Ok(UNDEF)
}
/// Runs a job. Gives what the program's own code returned, if that is what went on.
fn run(vm: Vm, j: Job) -> Res<V> {
    let pass = |f: V| if j.how == 0 { crate::call(vm, f, UNDEF, &[]) } else { crate::call(vm, f, UNDEF, &[j.value]) };
    match vm.kind(j.what) {
        Kind::Generator | Kind::Stream => {
            let code = crate::code(vm, vm.shape(j.what), 0);
            return unwind::run(vm, code, 0, UNDEF, &[abi::reference(j.what), j.value, abi::int(j.how as i32)]);
        }
        Kind::Promise if j.how == FOLLOW => wait(vm, j.value as R, j.what),
        Kind::Promise => settle(vm, j.what, j.how, j.value),
        Kind::Reaction => {
            let (to, f) = (vm.w(j.what + DERIVED), vm.d(j.what + if j.how == FULFILLED { DONE } else { FAILED }));
            if !callable(vm, f) {
                return run(vm, Job { what: to, ..j });
            }
            match pass(f) {
                Ok(v) => resolve(vm, to, v),
                Err(Thrown) => settle(vm, to, REJECTED, vm.d(at::EXC)),
            }
        }
        _ => drop(pass(abi::reference(j.what))?),
    }
    Ok(UNDEF)
}
/// Runs everything that the program has left to do, and gives its exit status. `waiting` says whether its own code
/// still waits for something.
pub fn finish(vm: Vm, mut waiting: bool) -> Res<i32> {
    let tasks = || &mut vm.s().tasks;
    loop {
        while let Some(j) = tasks().jobs.pop_front() {
            vm.set_w(at::JOBS, tasks().jobs.len() as u32);
            waiting &= run(vm, j)? != TRUE;
        }
        for p in core::mem::take(&mut tasks().failed) {
            if vm.w(p + STATE) & HANDLED == 0 {
                return vm.throw(vm.d(p + VALUE));
            }
        }
        let Some(k) = first(&tasks().timers) else { break };
        // The time stands still while there are timers to run, so none can keep the others from their turn.
        while tasks().timers[k].due > tasks().now {
            let left = tasks().timers[k].due - crate::elapsed(vm);
            if left > 0.0 {
                unsafe { sys::usleep((left * 1000.0) as u32 + 1) };
            }
            tasks().now = crate::elapsed(vm) as u64 as f64;
        }
        let t = tasks().timers.remove(k);
        tasks().current = t.id;
        // The timer is no longer in the list, so nothing else keeps these alive.
        let held = vm.s().temps.len();
        vm.s().temps.push(t.f);
        vm.s().temps.extend(&t.args);
        let done = crate::call(vm, t.f, UNDEF, &t.args);
        vm.s().temps.truncate(held);
        done?;
        if let (Some(ms), true) = (t.every, tasks().current == t.id) {
            let due = tasks().now + ms;
            tasks().timers.push(Timer { due, ..t });
        }
        tasks().current = 0;
    }
    if waiting {
        sys::print(2, b"Warning: Detected unsettled top-level await\n");
        return Ok(13);
    }
    Ok(0)
}
/// The timer whose turn is next: among those due at the same time, the one that was set first.
fn first(all: &[Timer]) -> Option<usize> {
    (0..all.len()).min_by(|&a, &b| all[a].due.total_cmp(&all[b].due))
}
/// `setTimeout` and `setInterval`.
pub fn timer(vm: Vm, a: &[V], again: bool) -> Res<V> {
    let f = a.first().copied().unwrap_or(UNDEF);
    if !callable(vm, f) {
        return fail::not_callback(vm, f);
    }
    let ms = if a.len() > 1 { crate::ops::to_number(vm, a[1])? } else { 0.0 };
    let ms = if (1.0..=2147483647.0).contains(&ms) { ms as u64 as f64 } else { 1.0 };
    let s = &mut vm.s().tasks;
    s.ids += 1;
    s.timers.push(Timer { id: s.ids, due: s.now + ms, every: again.then_some(ms), f, args: a.get(2..).unwrap_or(&[]).to_vec() });
    Ok(abi::int(s.ids as i32))
}
pub fn clear(vm: Vm, id: V) {
    let s = &mut vm.s().tasks;
    if !is_ref(id) {
        let id = number(id) as u32;
        s.timers.retain(|t| t.id != id);
        if s.current == id {
            s.current = 0;
        }
    }
}
