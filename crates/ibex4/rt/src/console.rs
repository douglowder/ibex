//! `console`: what programs print.

use crate::builtin::{arg, builtins, undefined};
use crate::ops::{self, truthy};
use crate::text::{self, Text};
use crate::vm::*;
use crate::{show, sys};
use alloc::vec::Vec;
use ibex4_abi as abi;

#[derive(Default)]
pub struct Console {
    /// How far to the right things are printed.
    indent: usize,
    /// How often each label was counted.
    counts: Vec<(Vec<u8>, u32)>,
}

fn say(vm: Vm, fd: i32, a: &[V]) -> Res<V> {
    show::log(vm, fd, a, vm.s().console.indent)?;
    undefined()
}
/// The text of a label, by which things are counted.
fn label(vm: Vm, a: &[V]) -> Res<Vec<u8>> {
    let mut out = Vec::new();
    match arg(a, 0) {
        UNDEF => out.extend_from_slice(b"default"),
        x => text::text(vm, ops::to_str(vm, x)?).utf8(&mut out),
    }
    Ok(out)
}
fn missing(name: &str) -> ! {
    sys::unsupported(name)
}

builtins! {
    fn console_log(vm, this, a, made) { say(vm, 1, a) }
    fn console_info(vm, this, a, made) { say(vm, 1, a) }
    fn console_debug(vm, this, a, made) { say(vm, 1, a) }
    fn console_error(vm, this, a, made) { say(vm, 2, a) }
    fn console_warn(vm, this, a, made) { say(vm, 2, a) }
    fn console_dir(vm, this, a, made) {
        if arg(a, 1) != UNDEF {
            missing("`console.dir` with options");
        }
        let mut o = text::Out::default();
        show::inspect(vm, &mut o, arg(a, 0))?;
        let s = o.done(vm);
        say(vm, 1, &[abi::reference(s)])
    }
    fn console_assert(vm, this, a, made) {
        if truthy(vm, arg(a, 0)) {
            return undefined();
        }
        let rest = a.get(1..).unwrap_or(&[]);
        let failed = b"Assertion failed";
        let first = match rest.first() {
            Some(&x) if ops::is_str(vm, x) => text::joined(vm, &[Text::One(failed), Text::One(b": "), text::text(vm, x as R)]),
            _ => text::new(vm, "Assertion failed"),
        };
        let skip = rest.first().is_some_and(|&x| ops::is_str(vm, x)) as usize;
        let all: Vec<V> = [abi::reference(first)].into_iter().chain(rest[skip..].iter().copied()).collect();
        vm.s().temps.push(all[0]);
        let r = say(vm, 2, &all);
        vm.s().temps.pop();
        r
    }
    fn console_count(vm, this, a, made) {
        let name = label(vm, a)?;
        let list = &mut vm.s().console.counts;
        let at = list.iter().position(|x| x.0 == name).unwrap_or_else(|| {
            list.push((name.clone(), 0));
            list.len() - 1
        });
        list[at].1 += 1;
        let mut line = name;
        line.extend_from_slice(alloc::format!(": {}", list[at].1).as_bytes());
        show::print(1, line, vm.s().console.indent);
        undefined()
    }
    fn console_count_reset(vm, this, a, made) {
        let name = label(vm, a)?;
        let list = &mut vm.s().console.counts;
        if !list.iter().any(|x| x.0 == name) {
            missing("`console.countReset` for something that wasn't counted");
        }
        list.retain(|x| x.0 != name);
        undefined()
    }
    fn console_group(vm, this, a, made) {
        if !a.is_empty() {
            say(vm, 1, a)?;
        }
        vm.s().console.indent += 2;
        undefined()
    }
    fn console_group_collapsed(vm, this, a, made) { console_group(vm, this, a, made) }
    fn console_group_end(vm, this, a, made) {
        vm.s().console.indent = vm.s().console.indent.saturating_sub(2);
        undefined()
    }
    fn console_time(vm, this, a, made) { missing("`console.time`") }
    fn console_time_end(vm, this, a, made) { missing("`console.timeEnd`") }
    fn console_time_log(vm, this, a, made) { missing("`console.timeLog`") }
    fn console_trace(vm, this, a, made) { missing("`console.trace`") }
    fn console_clear(vm, this, a, made) { missing("`console.clear`") }
    fn console_table(vm, this, a, made) { missing("`console.table`") }
    fn console_dirxml(vm, this, a, made) { missing("`console.dirxml`") }
    fn console_class(vm, this, a, made) { missing("`console.Console`") }
    fn console_profile(vm, this, a, made) { missing("`console.profile`") }
    fn console_profile_end(vm, this, a, made) { missing("`console.profileEnd`") }
    fn console_time_stamp(vm, this, a, made) { missing("`console.timeStamp`") }
    fn console_context(vm, this, a, made) { missing("`console.context`") }
    fn console_create_task(vm, this, a, made) { missing("`console.createTask`") }
}
