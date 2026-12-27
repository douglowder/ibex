// Breaks the compiler or the runtime in one place at a time, and says which of the tests that `cargo test` runs notices
// first. When none does, a test is missing, or the code does nothing. A run takes a while: it builds the compiler once
// for each fault.
//   node tests/faults.mjs [parts of names]
// @ref LLP 0038#12-correctness — every planted fault has to make a test fail

import { spawn } from 'node:child_process';
import { cpSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

// What each fault is, its file, the code, what takes its place, and the program that should notice, or one of `PARTS`.
const FAULTS = [
  ['arrays may overlap', 'src/opt/lanes.rs', 'any = self.put(b, Op::A(Alu::And), &[any, clear], Rep::Bool);', 'let _ = clear;', 'loops'],
  ['ends that depend on the turn', 'src/opt/lanes.rs', '(op, _) if same && pure(op) => SAME', '(op, _) if (same || matches!(op, Op::Cmp(..))) && pure(op) => SAME', 'loops'],
  ['any step counts as the next element', 'src/opt/lanes.rs', '(Op::LdX(Mt::Raw | Mt::F64 | Mt::D, _), [SAME, Step(1)]) => Each', '(Op::LdX(Mt::Raw | Mt::F64 | Mt::D, _), [SAME, Step(_)]) => Each', 'loops'],
  ['two leftover turns dropped', 'src/opt/lanes.rs', 'Op::CmpK(Cc::Lt, Rep::I32, k)', 'Op::CmpK(Cc::Lt, Rep::I32, k - 2)', 'loops'],
  ['values used afterwards forgotten', 'src/opt/lanes.rs', '    (!used).then_some(p)', `    { let _ = used; }
    Some(p)`, 'loops'],
  ['a view is its own memory', 'src/layout.rs', 'a.views.iter().for_each(|&(v, o)| self.group(v, o));', '', 'views'],
  ['adding a key changes nothing', 'src/opt/effect.rs', 'Rt::map_add | Rt::dict_put => e.some.extend([Alias::Keys, Alias::Entry]),', 'Rt::map_add | Rt::dict_put => {}', 'maps'],
  ['adding a key moves no values', 'src/opt/effect.rs', 'e.some.extend([Alias::Keys, Alias::Entry])', 'e.some.extend([Alias::Entry])', 'maps'],
  ['a key writes out a rope without saying so', 'abi/src/lib.rs', 'map_key(Loose) -> Loose "gp"', 'map_key(Loose) -> Loose "p"', 'mapkeys'],
  ['a key can be a rope', 'src/lower/tables.rs', 'let r = self.flat(r);\n            let p = self.ptr(r);\n            // This is 0 until something needs it.', 'let p = self.ptr(r);', 'ropes'],
  ['an unusual NaN is negated and kept', 'src/opt/nans.rs', '| Op::F1(Fun::Neg | Fun::Abs) |', '|', 'units'],
  ['sixteen characters without the final zero', 'src/opt/words.rs', 'const MOST: i64 = 15;', 'const MOST: i64 = 16;', 'textparts'],
  ['a wide string is copied as a plain one', 'src/opt/texts.rs', 'let tests = [(Op::CmpK(Cc::Eq, Rep::I32, abi::shape::STR1 as i64), smallvec![shape]),', 'let tests = [(Op::CmpK(Cc::Ge, Rep::I32, 0), smallvec![shape]),', 'textparts'],
  ['negative positions are not noticed', 'src/opt/texts.rs', '(Op::CmpK(Cc::Ge, Rep::I32, 0), smallvec![from])', '(Op::CmpK(Cc::Ge, Rep::I32, i32::MIN as i64), smallvec![from])', 'textparts'],
  ['reads past the end of the string', 'src/opt/texts.rs', '(Op::Cmp(Cc::Ls, Rep::I32), smallvec![to, len])', '(Op::Cmp(Cc::Ls, Rep::I32), smallvec![len, len])', 'textparts'],
  ['characters after the slice are left in', 'src/opt/words.rs', 'self.a(Alu::AndNot, x, over)', '{ let _ = over; x }', 'textparts'],
  ['one character becomes a new string', 'src/opt/words.rs', 'let few = self.e(Op::CmpK(Cc::Lt, Rep::I64, 2), &[n], Rep::Bool);', 'let few = self.e(Op::CmpK(Cc::Lt, Rep::I64, 1), &[n], Rep::Bool);', 'textparts'],
  ['any two pieces of the same length', 'src/opt/twins.rs', 's.a.len() != t.a.len() || plain(&s.op) != plain(&t.op) ||', 's.a.len() != t.a.len() ||', 'twins'],
  ['operands are not compared', 'src/opt/twins.rs', 'if s.op != Op::Phi && !s.a.iter().zip(&t.a).all(|(&a, &b)| p.val(f, b) == p.val(f, a)) {', 'if false {', 'twins'],
  ['what a loop carries round is not compared', 'src/opt/twins.rs', 'if !phis(y).all(|w| p.val(f, f.args(w)[j]) == p.val(f, f.args(p.vals[&w])[i])) {', 'if false {', 'swapped'],
  ['what comes out at the end is not compared', 'src/opt/twins.rs', 'if p.blocks.contains_key(&m) || !phis(m).all(|v| p.val(f, f.args(v)[j]) == p.val(f, f.args(v)[i])) {', 'if false {', 'twins'],
  ['the ends of blocks are not compared', 'src/opt/twins.rs', 'if s.len() != t.len() || end != j.term || matches!(end, Term::Try(..)) {', 'if s.len() != t.len() || matches!(end, Term::Try(..)) {', 'twins'],
  ['errors are caught wherever', 'src/opt/twins.rs', 'j.insts.len() != k.insts.len() || j.handler != k.handler ||', 'j.insts.len() != k.insts.len() ||', 'twins'],
  ['half of a value that is needed whole', 'src/opt/twins.rs', 'if let (&Op::Ld(Mt::D, off, al), 1) = (f.op(x), n[x as usize]) {', 'if let (&Op::Ld(Mt::D, off, al), 0..) = (f.op(x), n[x as usize]) {', 'twins'],
  ['constants are not compared', 'src/opt/twins.rs', 'if f.op(v).constant() { Err(f.op(v).clone()) }', 'if f.op(v).constant() { Err(Op::Phi) }', 'twins'],
  ['changed values are not written back', 'src/front/split.rs', 'if !map.contains_key(&v) && !s.again(v) && changed(', 'if !map.contains_key(&v) && !s.again(v) && false && changed(', 'generators'],
  ['handlers see old values', 'src/front/split.rs', 'Term::Try(_, x) if caught.contains(&x) => {', 'Term::Try(_, x) if false && caught.contains(&x) => {', 'generators'],
  ['running is not noted', 'src/lower/iterate.rs', 'h.done + self.l.recursive[self.f as usize] as u32', 'h.done', 'generators'],
  ['failing leaves it running', 'src/lower/iterate.rs', 'Op::Fail => !self.l.recursive[self.f as usize],', 'Op::Fail => true,', 'generators'],
  ['slots are not cleared', 'src/lower/iterate.rs', 'Some(s) if s.slot.store == abi::Store::Ref => {', 'Some(s) if false && s.slot.store == abi::Store::Ref => {', 'generators'],
  ['no barrier for kept values', 'src/lower/iterate.rs', 'self.barrier(p, 0, t);', 'let _ = t;', 'generators'],
  ['closing never runs anything', 'src/infer/mod.rs', '!h.careful || g.rpo()', 'true || g.rpo()', 'generators'],
  ['throwing changes nothing', 'src/opt/effect.rs', `if r.has('t') {`, `if false && r.has('t') {`, 'control'],
  ['edges to handlers are split', 'src/back/prep.rs', 'f.b(t).preds.len() > 1 && !(k == 1 && matches!(f.b(b).term, Term::Try(..)))', 'f.b(t).preds.len() > 1', 'generators'],
  ['phis of handlers stay', 'src/back/prep.rs', '        if !f.catches(h) {', '        if true || !f.catches(h) {', 'handlers'],
  ['any exception will do', 'src/opt/catch.rs', 'return caught.contains(&f.args(v)[0]),', 'return true,', 'generators'],
  ['nothing throws', 'src/opt/catch.rs', 'rethrows(f, h) || !order', 'rethrows(f, h) || true || !order', 'generators'],
  ['handlers can not see writes', 'src/opt/scalar.rs', 'if out.iter().any(|u| u.write.is_none() && u.at != i64::MIN && block[u.v as usize] == b) {', 'if false && out.iter().any(|u| u.write.is_none() && u.at != i64::MIN && block[u.v as usize] == b) {', 'memory'],
  ['the first way in wins', 'src/opt/inline.rs', 'if a.iter().all(|&x| x == a[0]) {', 'if true || a.iter().all(|&x| x == a[0]) {', 'generators'],
  ['stopping goes on', 'rt/src/map.rs', 'crate::code(vm, vm.shape(it), (mode != 0) as u32)', 'crate::code(vm, vm.shape(it), 0)', 'generators'],
  ['the runtime has no way in', 'src/infer/builtins.rs', 'self.enter_from_runtime(t, mode);', '', 'generators'],
  ['return keeps the wrong handler', 'src/front/stmt.rs', '(self.cx.handler, self.cx.leaving) = (handler, leaving);', '(_, self.cx.leaving) = (handler, leaving);', 'control'],
  ['assigning to a pattern leaves it open', 'src/front/pattern.rs', `                    self.assign_at(&r.target, to, x);
                } else {
                    self.emit(Op::IterClose, &[it], pos);
                }`, `                    self.assign_at(&r.target, to, x);
                }`, 'generators'],
  ['objects that change can meet', 'src/opt/meet.rs', 'bad.push(s.0);', '', 'meeting'],
  ['any place will do', 'src/opt/meet.rs', 'if !fits {', 'if false && !fits {', 'generators'],
  ['awaits jump the queue', 'src/lower/promises.rs', 'let idle = self.cmpk(Cc::Eq, n, 0);', 'let idle = self.cmpk(Cc::Ne, n, -1);', 'async'],
  ['errors arrive as answers', 'src/lower/promises.rs', 'let ok = self.cmpk(Cc::Ne, how, REJECTED as i64);', 'let ok = self.cmpk(Cc::Ne, how, 9);', 'async'],
  ['promises are answered without telling anyone', 'src/lower/promises.rs', 'self.cmpk(Cc::Eq, first, 0)', 'self.cmpk(Cc::Ne, first, 1)', 'async'],
  ['no barrier for answers', 'src/lower/promises.rs', 'l.barrier(q, 0, l.ty(a[1]));', 'let _ = q;', 'async'],
  ['the last to wait comes first', 'rt/src/promise.rs', 'all.into_iter().rev().for_each', 'all.into_iter().for_each', 'async'],
  ['followers are settled at once', 'rt/src/promise.rs', '        enqueue(vm, p, FOLLOW, v);', '        wait(vm, v as R, p);', 'async'],
  ["resolving twice counts", "rt/src/promise.rs", "    s & LOCKED == 0", "    let _ = s;\n    true", "async"],
  ['jobs are not roots', 'rt/src/gc.rs', `    s.tasks.each(|v| mark_value(vm, g, v));
`, '', 'async'],
  ['reactions hide what they hold', 'rt/src/lib.rs', 'words(shape::REACTION, 1 << 2 | 1 << 3, 1 << 4 | 1 << 6);', 'words(shape::REACTION, 1 << 2 | 1 << 3, 0);', 'reactions'],
  ['promises hide what waits', 'rt/src/lib.rs', 'words(shape::PROMISE, 1 << 2, 1 << 4);', 'words(shape::PROMISE, 0, 1 << 4);', 'async'],
  ['timers in the order they were set', 'rt/src/promise.rs', 'all[a].due.total_cmp(&all[b].due)', 'all[a].id.cmp(&all[b].id)', 'async'],
  ['cleared intervals go on', 'rt/src/promise.rs', 'if let (Some(ms), true) = (t.every, tasks().current == t.id) {', 'if let (Some(ms), true) = (t.every, true) {', 'async'],
  ["top-level code after a wait runs once per loop", "src/infer/mod.rs", "self.repeats.get(&f).is_some_and(|x| x.get(self.fns[f as usize].block_of[v as usize] as usize) == Some(&false))", "self.repeats.get(&f).is_some()", "async"],
  ['the upper half stays', 'rt/src/unwind.rs', 'mov w0, w2\n    mov x1, x3', 'mov x0, x2\n    mov x1, x3', 'async'],
  ['a short array may be read beyond its end', 'src/infer/eval.rs', 'None if inside => Ty::none(),', 'None => Ty::none(),', 'arrays'],
  ['totals: an unknown start counts as whole', 'src/opt/sums.rs', 'Some(a.max(n?))', 'Some(a.max(n.unwrap_or(0)))', 'limits'],
  ['totals: -0 counts as whole', 'src/opt/sums.rs', 'if x.fract() != 0.0 || x == 0.0 && x.is_sign_negative() || x.abs() > EXACT as f64 {', 'if x.fract() != 0.0 || x.abs() > EXACT as f64 {', 'minuszero'],
  ['totals: the start is not tested', 'src/opt/sums.rs', 'tests.push(f.push(p, Op::Cmp(Cc::Eq, Rep::I64), &[a, b], Rep::Bool, 0));', 'let _ = (a, b);', 'sums'],
  ['totals: the number of turns is not tested', 'src/opt/sums.rs', 'Op::CmpK(Cc::Le, Rep::I64, turns as i64 - 2)', 'Op::CmpK(Cc::Le, Rep::I64, i64::MAX)', 'sums'],
  ['unroll: one group too many', 'src/opt/unroll.rs', 'let last = p.step * (TURNS - 1);', 'let last = p.step * (TURNS - 2);', 'turns'],
  ['unroll: loops that end at or below a number', 'src/opt/unroll.rs', '(Cc::Le, Err(n)) => Err(n.checked_add(1)', '(Cc::Le, Err(n)) => Err(n.checked_add(2)', 'turns'],
  ['same: one look is enough', 'src/opt/same.rs', 'if next == like {', 'if next == like || true {', 'turns'],
  ['ladders: the lowest instead of the highest', 'src/opt/branch.rs', '(on, high.max(k), n + 1, next)', '(on, high.min(k), n + 1, next)', 'turns'],
  ['rare: the wrong way round', 'src/opt/branch.rs', 'f.insts[v as usize].a = smallvec![x, n];', 'f.insts[v as usize].a = smallvec![n, x];', 'limits'],
  ['rare: one bit also for negative numbers', 'src/opt/branch.rs', 'range(f, x, &mut 8).0 >= 0', 'range(f, x, &mut 8).0 >= i64::MIN', 'limits'],
  ['simplify: every integer is exact as a double', 'src/opt/simplify.rs', 'r.0 >= -(EXACT as i64) && r.1 <= EXACT as i64', 'r.0 <= r.1', 'limits'],
  ['sums past 2^53 stay as they are', 'src/lower/ops.rs', '(hi > end as i128, Cc::Gt, end)', '(false, Cc::Gt, end)', 'limits'],
  ['differences past -2^53 stay as they are', 'src/lower/ops.rs', '(lo < -end as i128, Cc::Lt, -end)', '(false, Cc::Lt, -end)', 'limits'],
  ['lowering: a loop whose first way in is impossible', 'src/lower/mod.rs', 'if self.src.b(b).preds.iter().any(|&p| p != b && !done.contains(&p) && self.taken(p, b)) {', 'if false {', 'resumed'],
  ['values: the same', 'src/opt/value.rs', 'if s.live[b as usize] || hoped(&s) {', 'let _ = &hoped; if s.live[b as usize] {', 'resumed'],
  ['awaits: always allowed to go on', 'src/lower/promises.rs', 'let ok = self.cmpk(Cc::Lo, before, abi::vm::DEEPEST as i64 - 1);', 'let ok = self.cmpk(Cc::Ne, before, 1 << 20);', 'awaits'],
  ['awaits: the permission stays', 'src/lower/promises.rs', 'self.st(Mt::W, vm, abi::vm::MAY, Alias::Vm, zero);', 'let _ = zero;', 'awaits'],
  ['classes that nothing is made from have no prototype', 'src/back/mod.rs', 'if !held.contains(&q) {', 'if false && !held.contains(&q) {', 'parents'],
  ['texts: made into a string on every turn', 'src/opt/texts.rs', 'while again(At::In(b, i)) {', 'while false && again(At::In(b, i)) {', 'resumed'],
  ['texts: two texts share a buffer', 'rt/src/grow.rs', `                vm.set_w(t + END, 0);
                return`, '                return', 'growing'],
  ['ropes: two share a buffer', 'rt/src/join.rs', 'vm.shape(t) != shape::ELEM_RAW8 || vm.w(t + END) as usize != n ||', 'vm.shape(t) != shape::ELEM_RAW8 ||', 'ropes'],
  ['texts: the last string grows though something came after it', 'rt/src/grow.rs', 'vm.d(at::ALLOC) == address(vm, r + size(vm, r)) && ', '', 'growing'],
  ['texts: wide text into a buffer', 'rt/src/grow.rs', 'if !fits || wide || to == 0', 'if !fits || to == 0', 'growing'],
  ['joins: pieces in the wrong order', 'src/opt/joins.rs', `if part {
                    new.extend_from_slice(&f.insts[x as usize].a);`, `if part {
                    new.extend(f.insts[x as usize].a.iter().rev().copied());`, 'strings'],
  ['forms: only the first input counts', 'src/opt/forms.rs', 'f.args(v).iter().any(|&x| lost(x))', 'f.args(v).iter().take(1).any(|&x| lost(x))', 'turns'],
  ['callbacks are not checked', 'src/lower/builtins.rs', `            self.need_function(a.get(i).copied(), what);
            if self.dead {
                return;
            }
        }
        if let Some(m)`, `            let _ = (i, what);
        }
        if let Some(m)`, 'failures'],
  ['missing elements are forgotten', 'src/infer/builtins.rs', `                if gaps {
                    self.gap(m);
                }`, '', 'gaps'],
  ['what a closure captured is not seen', 'rt/src/gc.rs', '(0..refs).for_each(|i| see(vm, g, vm.w(r + abi::FN_CAPS + 4 * i)));', '', 'roots'],
  ["+ asks toString first", "rt/src/ops.rs", "    let v = usual(vm, v)?;\n    to_str(vm, v)", "    let v = primitive(vm, v, true)?;\n    to_str(vm, v)", "convert"],
  ['conversions of search values are not expected', 'src/infer/builtins.rs', '"fill" | "indexOf" | "lastIndexOf" | "includes" => i > 0,', '"fill" | "indexOf" | "lastIndexOf" | "includes" => i > 9,', 'convert'],
  ["listing order is not kept", "src/infer/mod.rs", "a.keep_order() || a.note_early()", "a.note_early()", "maybekeys"],
  ['a function says it expects nothing', 'src/back/mod.rs', 'g.expects as u32 | g.sort << 16', 'g.sort << 16', 'functions'],
  ['scan: characters from 128 on', 'regex/src/scan.rs', 'let row = vbslq_u8(vcgeq_u8(x, vdupq_n_u8(128)), vqtbl1q_u8(b, low), vqtbl1q_u8(a, low));\n                vtstq', 'let row = vqtbl1q_u8(a, low);\n                vtstq', 'regex'],
  ['scan: the last few characters', 'regex/src/scan.rs', '.map(|n| whole + n)', '.map(|n| whole + n + 1)', 'regex'],
  ['an object made in one go keeps what is skipped', 'src/lower/objects.rs', 'filter(|(n, p)| p.exists && !skip.contains(n))', 'filter(|(n, p)| p.exists && (true || !skip.contains(n)))', 'spreads'],
  ['a built-in under a computed name is just undefined', 'rt/src/ops.rs', 'if is_ref(x) && vm.kind(x as R) == Kind::Builtin {', 'if false && is_ref(x) {', 'refused'],
  ["sort expects that nothing is missing", "src/infer/builtins.rs", "let some = !inner && (e.may(UNDEF) || self.library_at(r.0, r.1, \"$sortSome\").is_some());", "let some = false && inner;", "gaps"],
  ["methods are listed", "rt/src/object.rs", "if how & abi::NAME_HIDDEN != 0 { HIDDEN } else { 0 }", "0", "statics"],
  ["frozen objects keep the shape they were born with", "src/layout.rs", "!x.table() && !x.frozen && !x.cloned &&", "!x.table() && !x.cloned &&", "changing"],
  ["copies have the shape of the original", "src/layout.rs", "!x.table() && !x.frozen && !x.cloned &&", "!x.table() && !x.frozen &&", "changing"],
  ["properties that come later leave the shape as it is", "src/layout.rs", " && born.contains(n)) || still(*n, p))", ") || still(*n, p) || born.is_empty())", "unlisted"],
  ['what a built-in makes when the runtime calls it is typed as usual', 'src/infer/mod.rs', 'let k = if self.nested > 0 { k | 64 } else { k };', '', 'callees'],
  ['a changed object still has the shape it was born with', 'src/lower/objects.rs', '.filter(|_| if exact { objs.iter().all(sure) } else { born.iter().all(has) })', '.filter(|_| born.iter().all(has))', 'changing'],
  ['fields are not given their values after super', 'src/front/class.rs', `        self.init_fields(self.cx.fields);
`, '', 'fields'],
  ['methods that are only asked for are missing', 'src/back/mod.rs', 'let (asked, tells) = (asked(a), ', 'let (asked, tells): (FxHashMap<u32, Set>, _) = (Default::default(), ', 'puttogether'],
  ['a built-in has two objects', 'rt/src/builtin.rs', '[1] as R;', '[1] as R & 0;', 'names'],
  ['copies of what refers to itself', 'rt/src/builtin.rs', 'if let Some(x) = map::get(vm, seen, v) {', 'if let Some(x) = map::get(vm, seen, v).filter(|_| false) {', 'cycles'],
  ['arrays inside themselves', 'rt/src/ops.rs', 'if vm.s().joining.contains(&a) {', 'if false {', 'cycles'],
  ['the rest of a pattern keeps what is missing', 'src/lower/iterate.rs', 'let holes = matches!(e, Some(Elems::Array { holes: true, .. }));', 'let holes = false;', 'gaps'],
  ['capitals count as other letters', 'rt/src/locale.rs', 'n += !capital as u8;', 'n += 1;', 'methodargs'],
  ['spread calls read one element too many', 'src/lower/calls.rs', '(self.i(i), self.cmpk(Cc::Gt, m.n, i))', '(self.i(i), self.cmpk(Cc::Ge, m.n, i))', 'spreadcalls'],
  ['two registers are swapped', 'src/back/emit.rs', 'Alu::Sub => self.a.sub(w, d, n, m, lsl),', 'Alu::Sub => self.a.sub(w, d, m, n, lsl),', 'limits'],
  ['values that change places overwrite each other', 'src/back/emit.rs', 'left.iter_mut().filter(|m| m.1 == d).for_each(|m| m.1 = t);', 'left.retain(|m| m.1 != d);', 'control'],
  ["the types come from the library, and the answer from the runtime", "src/lower/builtins.rs", "self.stream_builtin(v, name, a).or_else(|| self.in_library(v, b, Arg::Src(this), &args))", "self.stream_builtin(v, name, a).or_else(|| if name.starts_with(\"Array#\") { None } else { self.in_library(v, b, Arg::Src(this), &args) })", "bykey"],
  ['functions without a frame use its slots', 'src/back/alloc.rs', '|| f.b(b).insts.iter().any(|&v| f.op(v).calls() || matches!(f.op(v), Op::SlotLoad(_) | Op::SlotStore(_)));', '|| f.b(b).insts.iter().any(|&v| f.op(v).calls());', 'found'],
  ['globals are not roots', 'rt/src/gc.rs', `            Store::Any => mark_value(vm, g, vm.d(off)),
`, '', 'anyroot'],
  ['values the runtime holds are not roots', 'rt/src/gc.rs', `    s.temps.iter().for_each(|&v| mark_value(vm, g, v));
`, '', 'json'],
  ['the stack is not looked at', 'rt/src/gc.rs', `    found.into_iter().for_each(|r| mark(vm, g, r));
`, '', 'roots'],
  ['old objects that point to young ones are forgotten', 'rt/src/gc.rs', `        if !full {
            scan(vm, g, r);
        }
`, '', 'memory'],
  ['no write barrier', 'src/lower/mod.rs', `            self.e(Op::Barrier(off), &[p], Rep::None);
`, '', 'memory'],
  ['one field and all fields never meet', 'src/ir.rs', ' || matches!((self, o), (Alias::Field(_), Alias::Fields) | (Alias::Fields, Alias::Field(_)))', '', 'objects'],
  ['writes to arrays change nothing for callers', 'src/opt/effect.rs', 'self.arrays |= o.arrays;', '', 'arrays'],
  ['halfway numbers round up', 'rt/src/decimal.rs', 'v > mid || v == mid && s & 1 != 0', 'v >= mid', 'numbers'],
  ['reading a number that lies halfway', 'rt/src/decimal.rs', 'core::cmp::Ordering::Equal if m & 1 == 0 => return x,', 'core::cmp::Ordering::Equal if m & 1 != 0 => return x,', 'numbers'],
  ['looking behind goes from left to right', 'regex/src/code.rs', 'Node::Seq(v) if behind => v.iter().rev().for_each(|x| self.node(x, true, &Next::Any)),', 'Node::Seq(v) if behind => v.iter().for_each(|x| self.node(x, true, &Next::Any)),', 'regex'],
  ['as few as possible is as many as possible', 'regex/src/code.rs', '_ if !greedy => How::Lazy,', '_ if !greedy && false => How::Lazy,', 'regex'],
  ["keys are not converted", "src/infer/turns.rs", "k.join(&self.convert(k, r))", "{\n            let _ = r;\n            k.clone()\n        }", "conversions"],
  ['missing elements can not be read', 'src/infer/eval.rs', 'if self.obj(o).holes { t.join(&Ty::kinds(UNDEF)) } else { t }', 't', 'gaps'],
  ['callbacks that make their array shorter', 'src/infer/builtins.rs', `                        each[0] = each[0].join(&undef);
`, '', 'gaps'],
  ['the end of an array is inside it', 'src/lower/arrays.rs', 'let ok = self.cmp(Cc::Lo, i, n);', 'let ok = self.cmp(Cc::Ls, i, n);', 'arrays'],
  ['growing loses the last element', 'rt/src/array.rs', `(len(vm, a) * store.size()) as usize) };
    vm.set_w(a + ARR_STORE, q);
    vm.barrier(a);`, `(len(vm, a).saturating_sub(1) * store.size()) as usize) };
    vm.set_w(a + ARR_STORE, q);
    vm.barrier(a);`, 'arrays'],
  ['sums have the size of their first part', 'src/ty.rs', 'hi: fix(a.hi + b.hi, INF)', 'hi: fix(a.hi, INF)', 'sums'],
  ['objects of a known form take any value', 'rt/src/parse.rs', '.all(|(&v, p)| p.place.put(vm, r, v))', '.all(|(&v, p)| p.place.put(vm, r, v) || true)', 'jsonrandom'],
  ["errors list what they inherit", "rt/src/object.rs", "let lent = if how & abi::NAME_LENT != 0 { LENT } else { 0 };", "let lent = 0;", "message"],
  ['a frozen array is not looked at', 'src/lower/frozen.rs', 'let ok = self.cmpk(Cc::Eq, m, 0);', 'let ok = self.cmpk(Cc::Ne, m, 0);', 'frozen'],
  ['a frozen array may lose its only element', 'rt/src/frozen.rs', '"shift" if n == 1 => remove(vm, r, 0),', '"shift" if n == 1 => Ok(()),', 'smallthings'],
  ['copying within a frozen array names another position', 'rt/src/frozen.rs', 'locked(vm, r, (to + k - 1) as u32)', 'locked(vm, r, (to + k) as u32)', 'smallthings'],
  ['a frozen array takes elements behind its end', 'rt/src/frozen.rs', '_ if i < array::len(vm, r) => locked(vm, r, i),\n        _ => added(vm, i),', '_ if i < array::len(vm, r) => locked(vm, r, i),\n        _ => Ok(()),', 'frozen'],
  ['an object that changed counts as one without the property', 'src/lower/objects.rs', 'let (ok, p, shape) = self.at_home(x, objs, name, h, true);', 'let (ok, p, shape) = self.at_home(x, objs, name, h, false);', 'changed'],
  ['a number is asked for its shape', 'src/lower/objects.rs', '(p, self.sel(is, s, none), Some(is))', '{ let _ = none; (p, s, Some(is)) }', 'found'],
  ['what is not at home is nowhere', 'src/lower/objects.rs', 'let whole = self.cmpk(Cc::Ne, whole, 0);', 'let whole = self.cmpk(Cc::Ge, whole, 0);', 'changed'],
  ['a load counted from anything runs ahead of its test', 'src/ir.rs', 'matches!(self.op(p), Op::AShl(..))\n    }\n    /// Moves', 'false && matches!(self.op(p), Op::AShl(..))\n    }\n    /// Moves', 'lookedinto'],
  ["private fields are inherited", "rt/src/private.rs", "if vm.w(name + STR_HOME) & (PRIVATE_METHOD | PRIVATE_STATIC) == PRIVATE_METHOD {", "if vm.w(name + STR_HOME) & (PRIVATE_METHOD | PRIVATE_STATIC) != u32::MAX {", "private"],
  ['a private field is there before it is made', 'src/lower/private.rs', 'return (x != o || p.always || p.get.is_some() || p.set.is_some()).then_some(true);', 'return Some(true);', 'private'],
  ['private names are listed', 'rt/src/private.rs', 'object::define(vm, v as R, name, x, HIDDEN);', 'object::define(vm, v as R, name, x, HIDDEN & 0);', 'manyfields'],
  ['starting again: missing arguments stay as they were', 'src/front/tails.rs', 'map_or(none, |&x| is(x))', 'map_or(now[&p], |&x| is(x))', 'recursion'],
  ['starting again: `this` stays the same', 'src/front/tails.rs', 'Op::Rest(_) | Op::This => return,', 'Op::Rest(_) => return,\n            Op::This => given.push(v),', 'recursion'],
  ['making objects in one go: what others saw in between', 'src/front/gather.rs', 'let quiet = kept.last().is_none_or(', 'let quiet = true || kept.last().is_none_or(', 'stepbystep'],
  ['making objects in one go: one for all turns of a loop', 'src/front/gather.rs', 'let again = loops.of[at.0 as usize].is_some_and(|l| !within(&loops, born.0, l));', 'let again = loops.of[at.0 as usize].is_some_and(|l| !within(&loops, born.0, l)) && false;', 'stepbystep'],
  ['making objects in one go: an object is read before it is made', 'src/front/gather.rs', '.filter(|&i| !news.contains(&vals[i])) else { break };', ' else { break };', 'throughothers'],
  ["the remainder of something negative is never minus zero", "src/lower/ops.rs", "        self.sel(c, minus, f)\n", "        let _ = (c, minus);\n        f\n", "remainders"],
  ['any quotient of doubles is the right one', 'src/lower/ops.rs', 'let ok = self.e(Op::A(Alu::And), &[more, less], Rep::Bool);\n        self.either(ok, Rep::F64, done,', 'let ok = { let _ = less; self.cmp(Cc::Eq, more, more) };\n        self.either(ok, Rep::F64, done,', 'remainders'],
  ['powers of two too small to have all digits', 'src/lower/ops.rs', 'let up = self.aluk(Alu::Add, i, 1022 / n);', 'let up = self.aluk(Alu::Add, i, 1023 / n);', 'remainders'],
  ['cubes are rounded twice', 'src/lower/ops.rs', 'let r = s.e(Op::MSub, &[square, x, d], Rep::F64);', 'let r = { let _ = d; let z = s.f(0.0); s.e(Op::MSub, &[square, x, z], Rep::F64) };', 'powers'],
  ['fractions are whole as keys', 'src/lower/tables.rs', 'let whole = self.cmp(Cc::Eq, f, g);\n', 'let whole = self.cmp(Cc::Eq, f, f); let _ = g;\n', 'mapkeys'],
  ['names below zero are positions', 'src/lower/tables.rs', '(whole, up) = (self.cmp(Cc::Eq, f, g), self.cmpk(Cc::Ge, i, 0))', '(whole, up) = (self.cmp(Cc::Eq, f, g), self.cmp(Cc::Eq, i, i))', 'dictionaries'],
  ['tables do not inherit', 'src/lower/tables.rs', 'if let Some(b) = Bi::find(&format!("Object#{n}")) {', 'if let Some(b) = Bi::find(&format!("Object#{n}")).filter(|_| false) {', 'codes'],
  ['a plan for copying serves objects of any shape', 'rt/src/listing.rs', 'if p.to != a || p.from != b || p.skip != skip {', 'if p.to != a || p.from != b && b & 3 != 0 || p.skip != skip {', 'manyshapes'],
  ['copying forgets what the other object has in extra storage', 'rt/src/listing.rs', 'p.rest.push((Place::of(vm, x), Place::of(vm, &y)));', '', 'copying'],
  ['assigning by a plan does not see setters', 'rt/src/listing.rs', 'is_some_and(|s| s.attrs & (READ_ONLY | ACCESSOR) != 0)', 'is_some_and(|s| s.attrs & READ_ONLY != 0)', 'plans'],
  ['a copied object holds young values without a record', 'rt/src/listing.rs', '    vm.set_w(to, p.new);\n    vm.barrier(to);', '    vm.set_w(to, p.new);', 'plans'],
  ['a copied table takes the place of what was there', 'rt/src/listing.rs', 'let fresh = dict::is(vm, to) && vm.extra(to) == abi::NO_TABLE &&', 'let fresh = dict::is(vm, to) &&', 'tabled'],
  ['the iterator is not copied', 'rt/src/listing.rs', 'object::own(vm, r, name).is_some_and(|s| object::given_as(vm, name, s.attrs) & HIDDEN == 0)', 'object::own(vm, r, name).is_some_and(|s| object::given_as(vm, name, s.attrs) & HIDDEN == 0) && !symbol::is(vm, name)', 'iterables'],
  ['large whole numbers are listed as text', 'rt/src/listing.rs', 'else if large { object::index(vm, k as R) } else { None }', 'else if large && false { object::index(vm, k as R) } else { None }', 'bignames'],
  ['`indexOf` finds NaN', 'rt/src/lists.rs', 'return if nan { found(first8(p, n, i, |v| vceqq_u64(v, x))) } else { -1 };', 'let _ = nan; return found(first8(p, n, i, |v| vceqq_u64(v, x)));', 'lists'],
  ['texts are the same only at the same place', 'rt/src/lists.rs', 'r == x || vm.w(r + STR_LEN) == m &&', 'r == x || vm.w(r + STR_LEN) == m && false &&', 'lists'],
  ['moving elements down reads what was written', 'rt/src/lists.rs', 'vst1q_u8(to.add(n - 16), last);', 'let _ = last; vst1q_u8(to.add(n - 16), vld1q_u8(from.add(n - 16)));', 'moving'],
  ['moving elements up reads what was written', 'rt/src/lists.rs', '        vst1q_u8(to, first);\n', '        let _ = first; vst1q_u8(to, vld1q_u8(from));\n', 'overlapping'],
  ['`substring` keeps its positions in order of writing', 'src/lower/letters.rs', '(self.sel(back, to, from), self.sel(back, from, to))', '(self.sel(back, to, from), to)', 'textmethods'],
  ['`substr` goes past the end', 'src/lower/letters.rs', 'let n = self.least(n, rest);', 'let _ = rest;', 'textmethods'],
  ['codes of characters keep their upper half', 'src/lower/letters.rs', '{ c } else { s.aluk(Alu::And, c, 0xFFFF) }', '{ c } else { s.aluk(Alu::And, c, 0xF_FFFF) }', 'codes'],
  ['`parseInt` of numbers that are written with an exponent', 'src/lower/letters.rs', 'let ok = self.alu(Alu::And, below, some);', 'let ok = self.alu(Alu::Or, below, some);', 'textmethods'],
  ['nothing is a character of every text', 'src/lower/letters.rs', 'let one = self.cmpk(Cc::Lo, c, 256);', 'let one = self.cmpk(Cc::Ls, c, 256);', 'smallthings'],
  ['patterns: a zero ends the text', 'src/pattern.rs', 'let real = g.both(none, inside);', 'let real = { let _ = inside; g.both(none, none) };', 'patterns'],
  ['patterns: rounds that take nothing go on', 'src/pattern.rs', 'let ok = self.e(Op::A(Alu::Or), &[moved, needed], Rep::Bool);', 'let ok = { let _ = needed; self.cmp(Cc::Eq, moved, moved) };', 'rounds'],
  ['patterns: one round less is enough', 'src/pattern.rs', 'let ok = self.is(Cc::Ge, self.vars[count], min as i64);', 'let ok = self.is(Cc::Ge, self.vars[count], min as i64 - 1);', 'rounds'],
  ['patterns: one round too many', 'src/pattern.rs', 'let ok = self.is(Cc::Lt, self.vars[count], max as i64);', 'let ok = self.is(Cc::Le, self.vars[count], max as i64);', 'rounds'],
  ['patterns: going back gives up one character too few', 'src/pattern.rs', 'let ok = self.cmp(Cc::Gt, self.vars[at], self.vars[least]);', 'let one = self.add(self.vars[least], 1); let ok = self.cmp(Cc::Gt, self.vars[at], one);', 'patterns'],
  ['patterns: looking back does not ask for room', 'src/pattern.rs', 'let ok = self.is(Cc::Ge, self.vars[POS], n);', 'let ok = self.is(Cc::Ge, self.vars[POS], n - 1);', 'rounds'],
  ['patterns: what is looked at is taken', 'src/pattern.rs', '            self.unset();\n        }\n        self.vars[POS] = self.vars[at];\n        self.fail = out;\n        Ok(())', '            self.unset();\n        }\n        self.fail = out;\n        Ok(())', 'patterns'],
  ['patterns: groups keep what a failed round found', 'src/pattern.rs', 'kept.iter().for_each(|&(slot, keep)| self.vars[slot] = self.vars[keep]);', 'let _ = &kept;', 'rounds'],
  ['leaving a loop does not end the iterator', 'src/library.js', 'if (going) checked(it.return());', 'if (!going && sent) checked(it.return());', 'iterables'],
  ['yield* loses what is returned', 'src/front/stmt.rs', 'let returned = if let Term::Ret(v) = t { v } else { None };', 'let returned = None;', 'delegate'],
  ['closing an iterator takes any answer', 'src/library.js', 'if (going) checked(it.return());', 'if (going) it.return();', 'closing'],
  ['what is sent to an iterator is lost', 'src/library.js', 'checked($$call(next, it, sent));', 'checked($$call(next, it, undefined));', 'delegate'],
  ["setters do not learn what is stored under any name", "src/infer/props.rs", ".set.clone().filter(|_| self.has_name(names, name))", ".set.clone().filter(|_| p == o && self.has_name(names, name))", "accessors"],
  ['ranges of loop variables leave out where they start', 'src/opt/sums.rs', 'r = (r.0.min(q.0), r.1.max(q.1));', 'r = if r.0 > r.1 { q } else { (r.0.min(q.0), r.1) };', 'wholes'],
  ["a step is remembered whatever its objects inherit from", "rt/src/object.rs", "&& (define || proto::is_clear(vm, from)) {", "&& (define || true) {", "remembered_writes"],
  ['`super` with spread arguments loses the cause', 'src/lower/calls.rs', 'None => Arg::New(self.nth(args, 1, Rep::Loose)),', 'None => Arg::Undef,', 'spreadnew'],
  ["text is no table of names", "src/lower/iterate.rs", "|s| s.with(a[0], t.keep(OBJ), |s| s.is_in(a[1], a[0])), |s| s.k(1, Rep::Bool))", "|s| s.with(a[0], t.keep(OBJ), |s| s.is_in(a[1], a[0])), |s| s.k(0, Rep::Bool))", "copiedkinds"],
  ["built-in objects are copied without what was added", "rt/src/listing.rs", "            let mut list = object::added_names(vm, r);\n            list", "            let mut list = object::added_names(vm, r);\n            list.clear();\n            list", "copiedkinds"],
  ['what held a value before it got a getter has no place', 'src/layout.rs', 'p.set.is_none() || p.stored || p.hidden || p.lent;', 'p.set.is_none();', 'found'],
  ['nobody is told that lengths vary', 'src/infer/mod.rs', '        if yes {\n            self.len_read(o, r);', '        if yes {', 'lengths'],
  ["a place among the others is found again", "src/infer/props.rs", "(p.exists, p.born) = (true, !p.behind);", "(p.exists, p.born) = (true, true);", "found"],
  ['implicit constructors keep the rest to themselves', 'src/lower/calls.rs', 'rest = s.rest.map(|_| self.param(self.out.params.len() - 1));', 'let _ = &mut rest;', 'implicit'],
  ['a getter that nothing reads is left out', 'src/back/mod.rs', 'named || m.kind != 0 || Some(m.name)', 'named && m.kind == 0 || Some(m.name)', 'readonly'],
  ['methods that are only asked for are left out', 'src/back/mod.rs', '{ named || m.kind != 0', '{ m.kind != 0', 'askedfor'],
  ['objects without an iterator are lists', 'rt/src/object.rs', '_ => vm.s().names.iterator != 0 &&', '_ => vm.s().names.iterator == 0 ||', 'nolists'],
  ['messages name who was asked, not who has the getter', 'rt/src/fail.rs', 'object::held(vm, v as R, name as R).is_none() {', 'object::held(vm, v as R, name as R).is_none() && false {', 'readonly'],
  ['room in front is never used up', 'rt/src/gc.rs', '    if by > room {', '    if false && by > room {', 'bothends'],
  ['old storage still has its room in front', 'rt/src/gc.rs', '{ m & 7 } else { m };', '{ m } else { m };', 'bothends'],
  ['large storage is looked at where it was', 'rt/src/gc.rs', 'let gone = |b: &Big| b.at != r;', 'let gone = |b: &Big| b.at > r + (1 << 30);', 'bothends'],
  ['a gap in a table hides the entry after it', 'rt/src/map.rs', 'vm.set_d(e + VALUE, ENTRY_SIZE as u64);\n    vm.set_w(t + TABLE_LIVE', 'vm.set_d(e + VALUE, 2 * ENTRY_SIZE as u64);\n    vm.set_w(t + TABLE_LIVE', 'drained'],
  ['deleting in compiled code hides the entry after it', 'src/lower/tables.rs', 's.k(abi::ENTRY_SIZE as i64, Rep::I64));', 's.k(2 * abi::ENTRY_SIZE as i64, Rep::I64));', 'drained'],
  ['a copy of a map has no size', 'rt/src/map.rs', 'vm.set_w(new + MAP_SIZE, vm.w(m + MAP_SIZE));', '', 'drained'],
  ['what is left of a medium-sized object is no object', 'rt/src/gc.rs', '        g.spare.0 = to;\n        vm.set_d(to, 0);', '        let _ = to;', 'medium'],
  ['the whole of a shared text is given up', 'rt/src/gc.rs', 'shape::STR1 | shape::STR2 => !crate::text::shares(vm, r),', 'shape::STR1 | shape::STR2 => true,', 'sharedtext'],
  ['long texts end with one zero', 'abi/src/lib.rs', 'if bytes < STR_LONG { 1 } else { 8 }', '1', 'sharedtext'],
  ['the narrow end of a wide text is shared as a wide one', 'rt/src/text.rs', 'if last && !fits(&s[from..]) =>', 'if last =>', 'sharedtext'],
  ['growing texts look for the characters of others in them', 'src/opt/texts.rs', '(w.length(p), w.chars(p, true));', '(w.length(p), w.chars(p, false));', 'sharedtext'],
  ['the last piece of a text has all of its end', 'rt/src/text.rs', '_ if m < n => break,', '_ if false => break,', 'textends'],
  ['a buffer ends with the text that asks', 'rt/src/text.rs', 'vm.at(b + abi::ELEM_DATA).add(m - n)', 'vm.at(b + abi::ELEM_DATA).add((vm.w(b + crate::join::END) as usize).max(len(vm, x)) - len(vm, a) - n)', 'textends'],
  ['eight characters of a string count as none', 'src/opt/words.rs', 'self.e(Op::CmpK(Cc::Eq, Rep::I64, 64), &[bits], Rep::Bool)', 'self.e(Op::CmpK(Cc::Eq, Rep::I64, 65), &[bits], Rep::Bool)', 'textparts'],
  ['one character may lie before the text', 'src/lower/letters.rs', 'next && n.int && !n.nan && n.lo >= 0.0 &&', 'next && n.int && !n.nan &&', 'textparts'],
  ['an end before the text starts counts from there', 'src/lower/letters.rs', `                    to = self.not_below_zero(i);
                }
                self.slice(f, from, to)`, `                    to = i;
                }
                self.slice(f, from, to)`, 'textparts'],
  ['short texts take numbers below zero for others', 'src/opt/words.rs', `if lo < 0 || hi >= LARGE {
            let ok = self.below(x, LARGE);`, `if hi >= LARGE {
            let ok = self.below(x, LARGE);`, 'shorttexts'],
  ['short texts of one character are new strings', 'src/opt/words.rs', 'if s.least < 16 {', 'if s.least < 8 {', 'shorttexts'],
  ['nothing lies behind a string of a few characters', 'src/back/prep.rs', 'e(Op::Sel, &[less, hole, a[1]], Rep::I64)', 'e(Op::Sel, &[less, a[1], a[1]], Rep::I64)', 'shorttexts'],
  ['short texts lose what goes beyond the first word', 'src/opt/words.rs', 'let mut over = self.a(Alu::Shr, half, back);', 'let mut over = self.a(Alu::Xor, half, half); let _ = back;', 'shorttexts'],
  ['short texts take a long string for a short one', 'src/opt/words.rs', 'let ok = self.e(Op::CmpK(Cc::Ls, Rep::I32, most / 8), &[n], Rep::Bool);', 'let ok = self.e(Op::CmpK(Cc::Ge, Rep::I32, 0), &[n], Rep::Bool);', 'shorttexts'],
  ['short texts are padded with one character less', 'src/opt/words.rs', 'let (all, none) = (self.int(8 * to), self.int(0));', 'let (all, none) = (self.int(8 * to - 8), self.int(0));', 'shorttexts'],
  ['a fraction is taken for a whole number', 'src/opt/words.rs', 'let ok = self.e(Op::Cmp(Cc::Eq, Rep::F64), &[x, y], Rep::Bool);', 'let ok = self.e(Op::Cmp(Cc::Eq, Rep::F64), &[y, y], Rep::Bool);', 'doublekeys'],
  ['a key without a hash is looked up as if it had one', 'src/opt/words.rs', 'let known = m.e(Op::CmpK(Cc::Lt, Rep::I32, 0), &[w.hash], Rep::Bool);', 'let known = m.e(Op::CmpK(Cc::Ne, Rep::I32, 1), &[w.hash], Rep::Bool);', 'shortkeys'],
  ['the first characters of a key are not compared', 'src/opt/words.rs', 'm.e(Op::Cmp(Cc::Eq, Rep::I64), &[low, w.low], Rep::Bool)];', 'm.e(Op::Cmp(Cc::Eq, Rep::I64), &[low, low], Rep::Bool)];', 'shortkeys'],
  ['the last characters of a key are not compared', 'src/opt/words.rs', 'm.e(Op::Cmp(Cc::Eq, Rep::I64), &[high, x], Rep::Bool)', 'm.e(Op::Cmp(Cc::Eq, Rep::I64), &[x, x], Rep::Bool)', 'shortkeys'],
  ['the hash of a short text leaves out its second word', 'src/opt/words.rs', 'h = self.e(Op::Sel, &[two, more, h], Rep::I64);', 'h = { let _ = more; self.e(Op::Sel, &[two, h, h], Rep::I64) };', 'shortkeys'],
  ['characters of a text in a register are read from the wrong place', 'src/opt/value.rs', `self.e(Op::AK(Alu::Shl, 3), &[i], Rep::I64)
            }
            None if`, `self.e(Op::AK(Alu::Shl, 2), &[i], Rep::I64)
            }
            None if`, 'found'],
  ['rare paths keep only half of a vector', 'rt/src/unwind.rs', 'q16, q17, [sp, #400]', 'd16, d17, [sp, #400]', 'keptvector'],
  ['lists of what is in a table have its gaps', 'rt/src/map.rs', 'i += (vm.d(e) != EMPTY) as u32;', 'i += 1;', 'tablelists'],
  ['new room in an array is cleared beyond the end of the run', 'rt/src/array.rs', 'next + 64 <= vm.d(at::LIMIT)', 'next <= vm.d(at::LIMIT)', 'tablelists'],
  ['spreading an iterator does not end it', 'src/lower/tables.rs', `self.st(Mt::W, p, abi::ITER_AT, Alias::Iter, done);
            (t, at, what)`, `self.st(Mt::W, p, abi::ITER_AT, Alias::Iter, at); let _ = done;
            (t, at, what)`, 'tablelists'],
  ['every group takes part in a match', 'src/infer/regex.rs', 'p.sure.get(group) == Some(&true)', 'p.sure.get(group).is_some()', 'replacing'],
  ['all ways through a pattern are as long as the first', 'regex/src/code.rs', 'width(&v[0]).filter(|n| v.iter().all(|x| width(x) == Some(*n)))', 'width(&v[0])', 'replacing'],
  ['machine code of a pattern reads a wide text', 'src/lower/matches.rs', 'self.by_width(shape, None, g, |l, g| l.e(Op::CallFn(g), &[s, at], Rep::Bool), slow)', 'self.by_width(shape, None, [g[0], g[0]], |l, g| l.e(Op::CallFn(g), &[s, at], Rep::Bool), slow)', 'replacing'],
  ['a class is made without the fields that it can lose', 'src/layout.rs', 'd.aux = a.p.classes[c as usize].ctor;\n                    d.names = x.props.iter().filter(|(_, p)| p.born)', 'd.aux = a.p.classes[c as usize].ctor;\n                    d.names = x.props.iter().filter(|(_, p)| p.always)', 'found'],
  ['static methods are listed after static fields', 'src/infer/mod.rs', '.chain(after).chain(statics.flatten())', '.chain(after)', 'found'],
  ["only readers of a property learn what else has changed about it", "src/infer/props.rs", "let all = [&x.watch[..], &x.props[&name].cell.readers].concat();", "let all = x.props[&name].cell.readers.clone();", "found"],
  ['an array of several lengths keeps its types by position', 'src/infer/mod.rs', 'if !len.is_none() && len.num.single() != Some(items.len() as f64) {', 'if false && !len.is_none() && len.num.single() != Some(items.len() as f64) {', 'found'],
  ['a part of a text is handed on as a string', 'rt/src/join.rs', 'return Ok(text::whole(vm, a));', 'return Ok(a);', 'pieces'],
  ['a part of a text that is needed twice is no string', 'src/back/prep.rs', 'a.len() > 1 && n[x as usize] == 1', 'a.len() > 1 && n[x as usize] > 0', 'pieces'],
  ['a narrow part of a wide text is shared as a wide one', 'rt/src/text.rs', 'if fits(&s[from..to]));', 'if s[from..to].is_empty());', 'pieces'],
  ['a value is read before the place it goes to is known', 'src/front/pattern.rs', '            t => Some(self.place(t.to_simple_assignment_target())),\n', '            _ => None,\n', 'whatfirst'],
  ['an assignment asks for its first key before there is anything', 'src/front/pattern.rs', '                if early {\n', '                if early && false {\n', 'whatfirst'],
  ['a declaration asks for its first key before there is anything', 'src/front/pattern.rs', 'if o.properties.first().map_or(o.rest.is_none(), |p| worked_out(&p.key, p.computed)) {', 'if o.properties.first().map_or(o.rest.is_none(), |_| false) {', 'whatfirst'],
  ['keys known at run time are left over', 'src/front/pattern.rs', 'args.push(self.emit(Op::NewArr, &keys, pos));', 'let _ = self.emit(Op::NewArr, &keys, pos);', 'leftover'],
  ['what a pattern leaves out is still expected', 'src/infer/eval.rs', '                    self.lose_any(o, &k, r);\n                }\n                Ty::obj(o)', '                    let _ = k;\n                }\n                Ty::obj(o)', 'leftover'],
  ['a key becomes text when it is used', 'src/lower/ops.rs', 'UnOp::ToKey if !x.may(OBJ) => return self.alias(v, a),', 'UnOp::ToKey => return self.alias(v, a),', 'found'],
  ['an exception from a message is forgotten', 'rt/src/object.rs', 'crate::ops::to_str(vm, x).map(abi::reference)', 'Ok(crate::ops::to_str(vm, x).map_or(abi::reference(vm.s().names.empty), abi::reference))', 'found'],
  ['what fills a text is asked for when nothing is missing', 'rt/src/builtin.rs', 'let full = !(n >= text::len(vm, s) as f64 + 1.0);', 'let full = false;', 'found'],
  ['deleting from a number ignores the key', 'rt/src/ops.rs', '    let k = primitive(vm, k, true)?;\n    if !is_ref(v) || !object::is_object(vm, v as R) {', '    if !is_ref(v) {\n        return Ok(true);\n    }\n    let k = primitive(vm, k, true)?;\n    if !object::is_object(vm, v as R) {', 'found'],
  ['characters can be deleted', 'rt/src/ops.rs', 'return if its {', 'return if false && its {', 'found'],
  ['methods have prototypes', 'src/ir.rs', 'matches!(self.kind, FnKind::Arrow | FnKind::Method)', 'matches!(self.kind, FnKind::Arrow)', 'found'],
  ['a function with a property gets a prototype', 'rt/src/object.rs', 'bare: old.bare,', 'bare: false,', 'found'],
  ['every built-in function is a class', 'rt/src/ops.rs', "if name.contains(['.', '#']) || !name.as_bytes()[0].is_ascii_uppercase() {", 'if false {', 'found'],
  ['an iteration goes on after a bad entry', 'rt/src/map.rs', '            if vm.kind(it) == Kind::Generator {\n                let e', '            if false {\n                let e', 'entries'],
  ['the end of an iteration hides what ended it', 'rt/src/map.rs', '                vm.set_d(abi::vm::EXC, e);\n', '', 'entries'],
  ['a list of entries has the length it began with', 'rt/src/map.rs', 'let mut i = 0;\n        while i < vm.w(v as R + abi::ARR_LEN) {', 'let (mut i, n) = (0, vm.w(v as R + abi::ARR_LEN));\n        while i < n {', 'entries'],
  ['nobody expects a bad entry', 'src/infer/builtins.rs', '        self.enter_from_runtime(t, 2);\n', '', 'entries'],
  ['a literal without a prototype has a property instead', 'src/front/expr.rs', 'named && !p.computed && !p.shorthand', 'named && false && !p.computed && !p.shorthand', 'found'],
  ["the text of an array leaves its elements as they are", "src/infer/turns.rs", "if self.obj(o).kind == OKind::Array { self.elems(o, r) } else { Ty::none() }", "Ty::none()", "found"],
  ["the text of an error leaves its parts as they are", "src/infer/turns.rs", "for name in [\"name\", \"message\"].map(|n| self.p.atoms.find(n)).into_iter().flatten() {", "for name in [\"name\", \"message\"].map(|n| self.p.atoms.find(n)).into_iter().flatten().take(0) {", "errortexts"],
  ['a parent takes a message as it is', 'src/infer/eval.rs', 'args.first().into_iter().for_each(|m| self.coerce(m, r));', '', 'errortexts'],
  ['what is inside `yield*` ends by itself', 'src/infer/eval.rs', '                if other {\n                    // The runtime does it', '                if other && false {\n                    // The runtime does it', 'found'],
  ['anything can be walked over', 'src/lower/tables.rs', ' || !self.objs(base).iter().all(|&o| fits(self.a.obj(o).kind))', '', 'found'],
  ['a typed array takes what a loop would give', 'rt/src/typed.rs', 'to_number(vm, object::get(vm, from, vm.s().names.length)?)?', 'array::items(vm, from, 0)?.len() as f64', 'found'],
  ['a new length is worked out for a frozen array', 'rt/src/array.rs', '    crate::frozen::length(vm, a)?;\n    if is_ref(v)', '    if is_ref(v)', 'found'],
  ['a message asks an error for its text', 'rt/src/fail.rs', 'let (name, message) = (part(n.name), part(n.message));', 'let (name, message) = (part(n.name), object::get(vm, v, n.message).and_then(|m| to_str(vm, m)).unwrap_or(n.empty));', 'saying'],
  ["`await` is called what it waits for", "src/front/said.rs", "        _ => VALUE.into(),\n    }\n}\n/// The text of a template", "        Expression::AwaitExpression(a) => write(&a.argument),\n        _ => VALUE.into(),\n    }\n}\n/// The text of a template", "found"],
  ['`finally` always needs a function', 'src/library.js', "  if (typeof f !== 'function') return p.then(f, f);\n", '', 'found'],
  ['a number that can only be NaN has bounds', 'src/ty.rs', 'let num = if n.lo > n.hi { Num::constant(f64::NAN) } else { n };', 'let num = n;', 'found'],
  ['listing values runs no getters', 'src/opt/effect.rs', 'Rt::list => e.all = self.accessors && f.int(a[1]) != Some(0),', 'Rt::list => {}', 'effects_getters'],
  ['a typed array converts nothing that it copies', 'src/opt/effect.rs', 'Rt::typed_set => (e.arrays, e.all) = (true, self.coercions || self.accessors),', 'Rt::typed_set => e.arrays = true,', 'effects_conversions'],
  ['the text of an error runs no getters', 'src/infer/builtins.rs', '|| x.error && said.into_iter()', '|| false && said.into_iter()', 'effects_errors'],
  ['numbers name no getters', 'src/front/hidden.rs', '(self.number_getters || !self.is_number(a[1]))', '!self.is_number(a[1])', 'effects_getters'],
  ['a length needs no conversion', 'src/front/hidden.rs', 'b"length" && converts(a[1])', 'b"length" && false', 'effects_conversions'],
  ['a number names nothing that was written out', 'src/infer/props.rs', 'if open && self.obj(o).props[&name].exists', 'if open && !self.p.atoms.is_numeric(name) && self.obj(o).props[&name].exists', 'numbered'],
  ['a name written at run time is never one that was written out', 'src/infer/props.rs', 'if open && self.obj(o).props[&name].exists', 'if open && self.p.atoms.is_numeric(name) && self.obj(o).props[&name].exists', 'numbered'],
  ['copies lose what was under numbers', 'src/infer/eval.rs', '} else if self.obj(s).numbered {', '} else if false {', 'numbered'],
  ["setters are not under numbers", "src/infer/props.rs", "            self.set_all(o, t, &Set::Numbers, r);\n", "            let _ = r;\n", "numbered"],
  ['a weak map lets go of its values', 'rt/src/gc.rs', '|e| if lives(e) { mark_value(vm, g, vm.d(e + map::VALUE)) }', '|e| { let _ = lives(e); }', 'weak_collections'],
  ['weak maps are looked at only once', 'rt/src/gc.rs', '    loop {\n        let mut i = 0;\n        while i < g.weak.len() {', '    for _ in 0..1 {\n        let mut i = 0;\n        while i < g.weak.len() {', 'weak_collections'],
  ['entries of weak maps outlive their keys', 'rt/src/gc.rs', '|e| if !lives(e) { map::erase(vm, t, e) }', '|e| { let _ = (lives(e), &map::erase); }', 'weak_collections'],
  ['descriptors inherit nothing', 'rt/src/objects.rs', 'if object::has(vm, d, k)?', 'if object::own(vm, d as R, k).is_some()', 'define_properties'],
  ['properties are defined one descriptor at a time', 'rt/src/objects.rs', '            all.push((name, how));\n', '            define(vm, o, name, &how)?;\n            all.push((name, how));\n', 'define_properties'],
  ['a subclass of `Map` shows what stands in for it', 'rt/src/standard.rs', 'filter(|n| abi::is_base(n))', 'filter(|_| false)', 'extends_collections'],
  ['`instanceof Map` only finds maps', 'rt/src/ops.rs', 'if abi::is_base(name) && crate::standard::extends(vm, r, name) {', 'if false {', 'extends_collections'],
  ['`replace` calls nothing', 'src/opt/effect.rs', ' && !self.calls_back.contains(&b)', '', 'effects_callbacks'],
  ['a list only leaves out what is gone', 'rt/src/listing.rs', 'if asks && !is_shown(vm, v as R, n) {', 'if asks && !object::own(vm, v as R, n).is_some() {', 'visibility'],
  ['a list has the names that were shown at first', 'rt/src/listing.rs', 'let names = if asks { object::names(vm, v as R).iter().map(|p| p.name).collect() } else { object::key_list(vm, v)? };', 'let names = object::key_list(vm, v)?;', 'visibility'],
  ['copies take what is hidden by now', 'rt/src/listing.rs', 'object::own(vm, r, name).is_some_and(|s| object::given_as(vm, name, s.attrs) & HIDDEN == 0)', 'object::own(vm, r, name).is_some()', 'visibility'],
  ['setters show nothing', 'rt/src/listing.rs', ' && (define || ordinary(vm, vm.shape(r)) || !hides(vm, r))', '', 'visibility'],
  ['powers of known numbers are multiplied once too often', 'src/ty.rs', 'let n = (0..y as u32).fold(1.0', 'let n = (0..=y as u32).fold(1.0', 'whole_signs'],
  ['whole numbers: nothing is brought back at the end', 'src/opt/wholes.rs', '    if !past {\n        return (op, a);', '    if !past || true {\n        return (op, a);', 'whole_signs'],
  ['whole numbers: -0 goes unnoticed', 'src/opt/wholes.rs', 'filter(|&v| self.now[&v].1 && self.told(v))', 'filter(|&v| self.now[&v].1 && self.told(v) && false)', 'whole_signs'],
  ['whole numbers: a sum of two zeros has no sign', 'src/opt/wholes.rs', 'a.1.saturating_add(b.1)), m & n),', 'a.1.saturating_add(b.1)), false),', 'whole_signs'],
  ['whole numbers: -0 less 0 is 0', 'src/opt/wholes.rs', 'm && zero(b)),', 'false),', 'whole_signs'],
  ['whole numbers: products are never -0', 'src/opt/wholes.rs', 'm || n || zero(a) && b.0 < 0 || zero(b) && a.0 < 0)', 'm || n)', 'whole_signs'],
  ['whole numbers: the opposite of 0 is 0', 'src/opt/wholes.rs', 'Neg => ((-a.1, -a.0), zero(a)),', 'Neg => ((-a.1, -a.0), false),', 'whole_starts'],
  ['whole numbers: remainders are never -0', 'src/opt/wholes.rs', 'm || a.0 < 0),', 'm),', 'whole_starts'],
  ['whole numbers: halves of negative numbers are positive', 'src/opt/wholes.rs', 'Down(k) => (Op::AK(Alu::Sar, k)', 'Down(k) => (Op::AK(Alu::Shr, k)', 'whole_signs'],
  ['whole numbers: cutting off is rounding down', 'src/opt/wholes.rs', '(Fun::Floor, Op::FA(Fpu::Mul), &[x, y])', '(Fun::Floor | Fun::Trunc, Op::FA(Fpu::Mul), &[x, y])', 'whole_signs'],
  ['whole numbers: the start is compared as a number', 'src/opt/wholes.rs', 'ok.push(f.push(p, Op::Cmp(Cc::Eq, Rep::I64), &[a, b], Rep::Bool, 0));', 'let _ = (a, b);\n        ok.push(f.push(p, Op::Cmp(Cc::Eq, Rep::F64), &[x, y], Rep::Bool, 0));', 'whole_loops'],
  ['whole numbers: only one start is tested', 'src/opt/wholes.rs', 'ok.push(f.push(p, Op::Cmp(Cc::Eq, Rep::I64), &[a, b], Rep::Bool, 0));', 'let t = f.push(p, Op::Cmp(Cc::Eq, Rep::I64), &[a, b], Rep::Bool, 0);\n        if ok.is_empty() { ok.push(t); }', 'whole_signs'],
  ['whole numbers: a test that failed says the same', 'src/opt/wholes.rs', '{ self.learn(c, t == b, x, r) }', '{ self.learn(c, true, x, r) }', 'whole_signs'],
  ['whole numbers: one of two tests says both', 'src/opt/wholes.rs', 'Op::A(Alu::And) if yes =>', 'Op::A(Alu::And | Alu::Or) if yes =>', 'whole_signs'],
  ['whole numbers: less by two', 'src/opt/wholes.rs', 'Cc::Lt | Cc::NotGe => (i64::MIN, k.1 - 1),', 'Cc::Lt | Cc::NotGe => (i64::MIN, k.1 - 2),', 'wholes'],
  ['whole numbers: lower halves always fit', 'src/opt/wholes.rs', '        if !fits {', '        if !fits && false {', 'whole_signs'],
  ['whole numbers: ranges stop growing', 'src/opt/wholes.rs', 'if old == Some(new) {', 'if old == Some(new) || self.grown.get(&v).is_some_and(|&n| n > 3) {', 'whole_loops'],
  ['whole numbers: only one way into a block counts', 'src/opt/wholes.rs', '(Some((x, m)), Some((y, n))) => Some(((x.0.min(y.0), x.1.max(y.1)), m | n)),', '(Some((x, m)), Some((y, n))) => Some(((x.0.min(y.0), x.1), m | n)),', 'whole_loops'],
  ['whole numbers: the larger for the smaller', 'src/opt/wholes.rs', 'if how == Min { smallvec![less, of[0], of[1]] }', 'if how == Max { smallvec![less, of[0], of[1]] }', 'whole_starts'],
  ['whole numbers: the size keeps the sign', 'src/opt/wholes.rs', '(Op::Sel, smallvec![less, minus, of[0]])', '{ let _ = (less, minus); (Op::Copy, smallvec![of[0]]) }', 'whole_starts'],
  ['whole numbers: remainders lose their sign', 'src/opt/wholes.rs', 'matches!(f.op(c), Op::CmpK(Cc::Lt, _, 0))).then(|| (Rest(k), smallvec![x]))', 'matches!(f.op(c), Op::CmpK(Cc::Lt, _, 0))).then(|| (Rest(k), of.clone()))', 'whole_starts'],
  ['whole numbers: the second version starts with a whole number too', 'src/opt/wholes.rs', '        let x = f.args(v)[k];\n        f.insts[made.vals[&v] as usize].a.push(x);', '        let x = f.args(v)[k];\n        f.insts[made.vals[&v] as usize].a.push(same.get(&x).copied().unwrap_or(x));', 'whole_loops'],
  ['whole numbers: what was brought back says where it came from', 'src/opt/wholes.rs', 'let r = (if r.0 <= -END { i64::MIN } else { r.0 }, if r.1 >= END { i64::MAX } else { r.1 });', '', 'whole_signs'],
  ['whole numbers: the sides of a choice are swapped', 'src/opt/wholes.rs', 'join(side(of[0], true), side(of[1], false))', 'join(side(of[0], false), side(of[1], true))', 'whole_signs'],
  ['whole numbers: steps never go past the end', 'src/opt/wholes.rs', 'self.step(v).is_some_and(|up| if up { r.1 == END } else { r.0 == -END })', 'self.step(v).is_some_and(|up| up && r.0 == END)', 'whole_signs'],
  ['whole numbers: zero in place of anything', 'src/opt/simplify.rs', 'if self.f.args(c).iter().any(|&c| matches!(self.f.op(c), Op::CmpK(Cc::Eq, _, 0)) && same(self.f.args(c)[0])) {', 'if self.f.args(c).iter().any(|&c| matches!(self.f.op(c), Op::CmpK(Cc::Eq, _, 0)) || same(self.f.args(c)[0])) {', 'whole_signs'],
  ['whole numbers: zero has a sign', 'src/opt/simplify.rs', 'Now(Op::CmpK(c, self.f.rep(n), 0), smallvec![n])', 'Now(Op::CmpK(Cc::Le, self.f.rep(n), 0), smallvec![n])', 'whole_starts'],
  ['whole numbers: lower halves are the whole', 'src/opt/simplify.rs', 'if r.0 >= if c == Conv::Sext { i32::MIN as i64 } else { 0 } && r.1 <= i32::MAX as i64 { as_rep(self, a[0]) } else { Keep }', '{ let _ = r; as_rep(self, a[0]) }', 'wholes'],
  ["copies of a handler's function have variables of their own", "src/infer/proxies.rs", "self.origins.get(&f).copied().unwrap_or(f)", "f", "proxy_makers"],
  ["a name without a copy goes to the last one that has one", "src/lower/proxies.rs", "if any || i + 1 < names.len() {", "if i + 1 < names.len() {", "proxies"],
  ["a store that a handler refuses is not an error", "src/library.js", "else if (!$$trap(f, h, t, name, x, p)) throw", "else if (!$$trap(f, h, t, name, x, p) && 0) throw", "proxies"],
  ["what a handler keeps counts as deleted", "src/library.js", "if (!$$trap(f, h, t, name)) throw", "if (!$$trap(f, h, t, name) && 0) throw", "proxies"],
  ["reading through a proxy runs no code", "src/front/expr.rs", "self.p.proxies || self.has_accessor(name)", "self.has_accessor(name)", "proxies"],
  ["`in` asks no handler", "src/front/hidden.rs", "Op::Bin(BinOp::In) => converts(a[0]) || self.p.proxies,", "Op::Bin(BinOp::In) => converts(a[0]),", "proxy_makers"],
  ["a method that was not read counts as `undefined`", "src/lower/proxies.rs", "if s.unread.contains(&a[0]) {", "if false && s.unread.contains(&a[0]) {", "proxy_makers"],
  ["a proxy may stand for something that can not change", "src/infer/proxies.rs", "if t.objs.list().iter().any(|&x| fixed(self.obj(x))) {", "if false && t.objs.list().iter().any(|&x| fixed(self.obj(x))) {", "refused"],
  ["accessors behind a proxy get the object itself", "src/infer/props.rs", "if self.is_asker(r.0) {", "if false && self.is_asker(r.0) {", "refused"],
  ["a handler may have functions that nothing asks", "src/infer/proxies.rs", "if let Some(n) = odd {", "if let Some(n) = odd.filter(|_| false) {", "refused"],
  ["the runtime takes a proxy for an ordinary object", "rt/src/vm.rs", "crate::proxy::met()", "return Kind::Object", "refused"],
  ["nothing is looked for behind a proxy", "src/infer/makers.rs", "let first = if self.is_proxy(o) { self.behind(&Ty::obj(o)).objs.list().to_vec() } else { vec![o] };", "let first = vec![o];", "proxies_among"],
  ["a proxy never has a `then`", "src/infer/builtins.rs", "let gets = |a: &Self, o: Obj| a.is_proxy(o) || a", "let gets = |a: &Self, o: Obj| a", "proxies_among"],
  ["a handler hears of numbers", "src/lower/proxies.rs", "let y = self.rt(Rt::to_key, &[x]);\n        self.conv(y, Rep::Ref)", "let y = self.rt(Rt::to_key, &[x]);\n        let _ = y;\n        self.known(Known::Str(self.a.p.atoms.find(\"get\").unwrap()), Rep::Ref)", "proxies"],
  ["what comes before `__proto__` is lost", "src/front/expr.rs", "                    if let Some(v) = before {\n                        self.emit(Op::CopyProps, &[new, v], pos);", "                    if let Some(v) = before.filter(|_| false) {\n                        self.emit(Op::CopyProps, &[new, v], pos);", "object_parents"],
  ["only the first test for a parent counts", "src/front/expr.rs", "for (kind, k) in [(\"object\", ty::OBJ | ty::NULL), (\"function\", ty::OBJ)] {", "for (kind, k) in [(\"function\", ty::OBJ)] {", "object_parents"],
  ["what a promise was given counts again", "src/library.js", "const first = () => { const was = open; open = false; return was; };", "const first = () => open;", "thenables"],
  ["a promise can be answered twice", "src/library.js", "if (!$$lock(p)) return;", "$$lock(p);", "thenables"],
  ["a `then` that throws is forgotten", "src/library.js", "if (first()) $$fail(p, e);\n      }", "if (first() && 0) $$fail(p, e);\n      }", "thenables"],
  ["a getter for `then` that throws is an error of its own", "src/library.js", "try { then = x.then; } catch (e) { $$fail(p, e); return; }", "then = x.then;", "thenables"],
  ["only objects can have a `then`", "src/library.js", "if ((typeof x === \"object\" && x !== null || typeof x === \"function\") && !(x instanceof Promise)) {", "if ((typeof x === \"object\" && x !== null) && !(x instanceof Promise)) {", "thenables"],
  ["getters for `then` are not noticed", "src/infer/builtins.rs", "a.chain(o).iter().any(|&x| a.obj(x).props.get(&then).is_some_and(|p| p.get.is_some()))", "a.chain(o).is_empty()", "thenables"],
  ["a dictionary never waits", "src/lower/promises.rs", "let has = |o: Obj| self.a.obj(o).dict || self.a", "let has = |o: Obj| self.a", "refused"],
  ["a list of names that was changed names every property", "src/infer/cases.rs", "(Op::Call, &[f, _, x]) if is_only_read(g, y) => match", "(Op::Call, &[f, _, x]) if is_only_read(g, y) || true => match", "listed_names"],
  ["an inner sort chooses for itself", "src/infer/builtins.rs", "let some = !inner && (e", "let some = (!inner || true) && (e", "bykey"],
  ["deleting under unknown names is not noticed", "src/infer/eval.rs", "listed && !self.obj(o).sheds);", "listed);", "listed_names"],
  ["a default value sees nothing bound before it", "src/front/scope.rs", "sooner.push((a.right.span().start, a.right.span().end));", "sooner.push((0, u32::MAX));", "pattern_defaults"],
  ["an array is one even with properties of its own", "src/lower/among.rs", "ok = self.e(Op::A(Alu::And), &[ok, none], Rep::Bool);", "let _ = none;", "mixed_receivers"],
  ["going over a collection looks at nothing", "src/lower/tables.rs", "let ok = self.cmpk(Cc::Eq, s, shape as i64);\n        self.either(ok, Rep::None, |_| NONE, |s| {\n            // This throws.", "let ok = self.cmpk(Cc::Ne, s, shape::FREE as i64);\n        self.either(ok, Rep::None, |_| NONE, |s| {\n            // This throws.", "receivers"],
  ["a function is needed before a collection", "src/lower/builtins.rs", "        self.need_receiver(b, Arg::Src(this));\n        if let Some((i, what)) = takes_function(name) {\n            self.need_function(a.get(i).copied(), what);", "        if let Some((i, what)) = takes_function(name) {\n            self.need_function(a.get(i).copied(), what);", "receivers"],
  ["methods of `Map` work on a `Set`", "rt/src/builtin.rs", "if is_ref(this) && vm.kind(this as R) == kind {\n        return Ok(this as R);", "if is_ref(this) && matches!(vm.kind(this as R), Kind::Map | Kind::Set) {\n        return Ok(this as R);", "receivers"],
  ["compiled lookups in a `Set` do for a `Map`", "src/lower/tables.rs", "map != name.starts_with(\"Map#\") || a.is_empty()", "a.is_empty()", "receivers"],
  ["every iterator can be told to stop", "src/infer/props.rs", "OKind::Iter if is(self, \"return\") || is(self, \"throw\") => return Ty::kinds(UNDEF),", "OKind::Iter if false => return Ty::kinds(UNDEF),", "receivers"],
  ["the runtime lets every iterator be told to stop", "rt/src/object.rs", "if class == \"Iterator\" && vm.kind(v as R) == Kind::Iter && !symbol::is(vm, name) &&", "if class == \"Iterator\" && false && vm.kind(v as R) == Kind::Iter && !symbol::is(vm, name) &&", "receivers"],
  ["awaits go on during the first run", "src/lower/promises.rs", "let before = self.aluk(Alu::Sub, how, 1);", "let before = self.aluk(Alu::Sub, how, 0);", "awaits"],
  ["new names of a table have only their own type", "src/infer/props.rs", "out = out.join(&self.unnamed(o, name, r));", "let _ = self.unnamed(o, name, r);", "dictionaries"],
  ["methods that make clones look for arguments of their own", "src/infer/cases.rs", "if self.case.0 == f && makes(g.kind) { self.case.1 }", "if self.case.0 == f { self.case.1 }", "clones"],
];

const CRATE = dirname(dirname(fileURLToPath(import.meta.url)));
const OUT = join(process.env.CARGO_TARGET_DIR ?? join(CRATE, 'target'), 'faults');
const WORKERS = 4;
// What a fault can name instead of a program.
const PARTS = { units: ['--bins'], found: ['--test', 'programs', 'what_once'], refused: ['--test', 'programs', 'refused'] };

/** Runs a command and gives whether it worked, and what it printed. */
function run(command, args, options) {
  return new Promise((done) => {
    const child = spawn(command, args, { stdio: ['ignore', 'pipe', 'pipe'], ...options });
    let out = '';
    for (const s of [child.stdout, child.stderr]) s.on('data', (x) => { out += x; });
    child.on('close', (status) => done({ ok: status === 0, out }));
  });
}
/** A copy of the crate that can be broken. */
function copy(id) {
  const dir = join(OUT, String(id));
  cpSync(CRATE, join(dir, 'ibex4'), { recursive: true, force: true, filter: (p) => p !== join(CRATE, 'target') });
  return { cwd: join(dir, 'ibex4'), env: { ...process.env, CARGO_TARGET_DIR: join(dir, 'target'), RUSTUP_TOOLCHAIN: toolchain } };
}
/** The first thing that goes wrong in some of the tests, if anything does. */
async function wrong({ cwd, env }, args, only = '') {
  const { ok, out } = await run('cargo', ['test', ...args], { cwd, env: { ...env, ONLY: only } });
  return ok ? '' : /wrong:\n(.*?)(:|\n)/.exec(out)?.[1] ?? /^test (.*) \.\.\. FAILED/m.exec(out)?.[1] ?? out.slice(-2000);
}

async function work(faults, id) {
  const c = copy(id);
  for (let f; (f = faults.shift());) {
    const [name, file, from, to, test] = f, p = join(c.cwd, file), good = readFileSync(p, 'utf8');
    const say = (what) => { console.log(`${what.padEnd(48)} ${name}`); };
    if (good.split(from).length !== 2) { say('THE CODE IS NOT THERE'); missed++; continue; }
    writeFileSync(p, good.replace(from, () => to));
    const built = await run('cargo', ['build', '--workspace'], c);
    const by = built.ok && ((await wrong(c, PARTS[test] ?? ['--test', 'programs', 'programs_do'], test)) || (await wrong(c, ['--no-fail-fast'])));
    if (!by) missed++;
    say(!built.ok ? 'DOES NOT BUILD' : by || 'NOTHING NOTICES');
    writeFileSync(p, good);
  }
}

let missed = 0;
// The copies may lie where the toolchain that this repository asks for isn't found.
const toolchain = (await run('rustup', ['show', 'active-toolchain'], { cwd: CRATE })).out.split(' ')[0];
const parts = process.argv.slice(2), chosen = FAULTS.filter((f) => !parts.length || parts.some((p) => f[0].includes(p)));
// A test that fails without any fault says nothing.
const ill = await wrong(copy(0), ['--no-fail-fast']);
if (ill) console.log(`FAILS WITHOUT ANY FAULT: ${ill}`);
else await Promise.all(Array.from({ length: Math.min(WORKERS, chosen.length) }, (_, i) => work(chosen, i)));
process.exitCode = ill || missed ? 1 : 0;
