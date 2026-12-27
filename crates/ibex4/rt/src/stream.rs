//! Who waits for async generators, in the order in which they asked.
//!
//! A generator's object says who waits for what it gives next. One that asks while nobody waits is all there is in the
//! queue, since the generator runs right away. If more come before they have their answer, each gets a record with what
//! it sent, linked to the one that came after it, and the last one to the first.
//!
//! @ref LLP 0038#6-running-code — jobs run in the order the language gives

use crate::builtin::{arg, builtins, object_for, undefined};
use crate::fail::{self, Say::{Text, Value}, TYPE};
use crate::promise::{self, DERIVED, DONE, FAILED, NEXT};
use crate::vm::*;
use crate::{map, object, sys, unwind};
use ibex4_abi::{self as abi, GO, Kind, REJECTED, RETURN, STREAM_QUEUE as QUEUE, THROW};

fn put(vm: Vm, r: R, at: u32, x: R) {
    vm.set_w(r + at, x);
    vm.barrier(r);
}
/// Puts somebody in the queue, a function's object or a promise, and runs the generator if nobody was there.
pub fn ask(vm: Vm, it: R, who: R, sent: V, how: i32) -> Res<()> {
    let last = vm.w(it + QUEUE);
    if last == 0 {
        put(vm, it, QUEUE, who);
        let code = crate::code(vm, vm.shape(it), 0);
        return unwind::run(vm, code, 0, UNDEF, &[abi::reference(it), sent, abi::int(how)]).map(|_| ());
    }
    let new = promise::reaction(vm, who, sent, abi::int(how));
    let last = if vm.kind(last) == Kind::Reaction {
        last
    } else {
        // Its request is being worked on, so nobody will ask what it was.
        let first = promise::reaction(vm, last, UNDEF, abi::int(GO));
        put(vm, first, NEXT, first);
        first
    };
    put(vm, new, NEXT, vm.w(last + NEXT));
    put(vm, last, NEXT, new);
    put(vm, it, QUEUE, new);
    Ok(())
}
/// What the first of them sent, and how it wants the generator to go on. That one had to wait, so it has a record.
pub fn first(vm: Vm, it: R) -> (V, i32) {
    let r = vm.w(vm.w(it + QUEUE) + NEXT);
    (vm.d(r + DONE), number(vm.d(r + FAILED)) as i32)
}
/// Takes out the first, who has the answer now.
pub fn take(vm: Vm, it: R) -> R {
    let last = vm.w(it + QUEUE);
    if vm.kind(last) != Kind::Reaction {
        vm.set_w(it + QUEUE, 0);
        return last;
    }
    let r = vm.w(last + NEXT);
    if r == last {
        vm.set_w(it + QUEUE, 0);
    } else {
        put(vm, last, NEXT, vm.w(r + NEXT));
    }
    vm.w(r + DERIVED)
}
/// `next`, `throw` and `return`. They don't throw, whatever they are called on.
fn method(vm: Vm, name: &'static str, this: V, sent: V, how: i32) -> Res<V> {
    let p = promise::new(vm);
    if is_ref(this) && vm.kind(this as R) == Kind::Stream {
        ask(vm, this as R, p, sent, how)?;
    } else {
        let what = [Text("Method [AsyncGenerator].prototype."), Text(name), Text(" called on incompatible receiver "), Value(this)];
        let _ = fail::fail::<()>(vm, TYPE, &what);
        promise::settle(vm, p, REJECTED, vm.d(abi::vm::EXC));
    }
    Ok(abi::reference(p))
}
/// Gives an answer or an error to whoever waits for it.
pub fn wake(vm: Vm, who: R, v: V, state: u32) {
    if vm.kind(who) == Kind::Promise { promise::settle(vm, who, state, v) } else { promise::enqueue(vm, who, state, v) }
}
/// Can `for await` go over this? `name` is what the program calls it, or 0.
pub fn check(vm: Vm, v: V, name: R) -> Res<()> {
    if is_ref(v) && nullish(v) {
        return fail::fail(vm, TYPE, &[Text("Cannot read properties of "), Value(v), Text(" (reading 'Symbol(Symbol.asyncIterator)')")]);
    }
    let n = &vm.s().names;
    let has = |name: R| name != 0 && is_ref(v) && object::is_object(vm, v as R) && object::given(vm, v, name);
    if map::iterable(vm, v) || is_ref(v) && vm.kind(v as R) == Kind::Stream || has(n.async_iterator) || has(n.iterator) {
        return Ok(());
    }
    fail::fail(vm, TYPE, &[if name != 0 { Value(abi::reference(name)) } else { Value(v) }, Text(" is not async iterable")])
}

builtins! {
    fn stream_next(vm, this, a, made) { method(vm, "next", this, arg(a, 0), GO) }
    fn stream_throw(vm, this, a, made) { method(vm, "throw", this, arg(a, 0), THROW) }
    fn stream_return(vm, this, a, made) { method(vm, "return", this, arg(a, 0), RETURN) }
    fn stream_itself(vm, this, a, made) { Ok(this) }
    fn async_iterator(vm, this, a, made) {
        let (x, name) = (arg(a, 0), vm.s().names.async_iterator);
        match if is_ref(x) { vm.kind(x as R) } else { Kind::Free } {
            Kind::Stream => Ok(abi::reference(object_for(vm, crate::builtin::number_of("%asyncItself")))),
            _ if name != 0 && is_ref(x) && object::is_plain(vm, x as R) => object::get(vm, x, name),
            _ => undefined(),
        }
    }
    fn async_walk(vm, this, a, made) { map::iterate(vm, arg(a, 0), 3, 0).map(abi::reference) }
    fn async_stop(vm, this, a, made) { sys::unsupported("stopping this in a `for await`") }
    fn async_items(vm, this, a, made) { sys::unsupported("going over this with `for await`") }
    fn async_over(vm, this, a, made) { sys::unsupported("going over this with `for await`") }
    fn async_item(vm, this, a, made) { sys::unsupported("going over this with `for await`") }
    fn async_closes(vm, this, a, made) { sys::unsupported("going over this with `for await`") }
    fn async_checked(vm, this, a, made) { sys::unsupported("going over this with `for await`") }
}
