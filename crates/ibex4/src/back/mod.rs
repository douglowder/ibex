//! From machine-level operations to an object file: registers and code for each function, in parallel, then the
//! tables the runtime needs.
//!
//! @ref LLP 0038#71-machine-code-our-own — our own emitter, with no other compiler behind it

mod alloc;
pub mod asm;
mod emit;
mod prep;

pub use alloc::Live;

use crate::builtins::{Bi, NAMES};
use crate::image::{Fixed, Image};
use crate::infer::{Infer, OKind};
use crate::ir::*;
use crate::layout::{Layout, Root};
use crate::rtsig::Rt;
use crate::ty::Set;
use asm::*;
use emit::Code;
use ibex4_abi as abi;
use object::write::{Object, Relocation, StandardSection, Symbol, SymbolId, SymbolSection};
use rustc_hash::FxHashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Assigns registers and writes code. The result is in the order given.
fn generate(fns: Vec<Func>, long: bool, testbit: bool, csinc: bool) -> Vec<Code> {
    let n = fns.len();
    let work: Vec<Mutex<Option<Func>>> = fns.into_iter().map(|f| Mutex::new(Some(f))).collect();
    let done: Vec<Mutex<Option<Code>>> = (0..n).map(|_| Mutex::new(None)).collect();
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(n.max(1));
    std::thread::scope(|s| {
        for _ in 0..threads {
            let run = || {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(f) = work.get(i) else { return };
                    let mut f = f.lock().unwrap().take().unwrap();
                    prep::prep(&mut f, testbit, csinc);
                    let frame = alloc::allocate(&mut f);
                    if cfg!(debug_assertions) {
                        alloc::check(&f, &frame);
                    }
                    *done[i].lock().unwrap() = Some(emit::emit(&f, &frame, long));
                }
            };
            std::thread::Builder::new().stack_size(256 << 20).spawn_scoped(s, run).unwrap();
        }
    });
    done.into_iter().map(|c| c.into_inner().unwrap().unwrap()).collect()
}

/// Calls a runtime function that may collect, throw or call back. The runtime needs to know where the stack ends
/// and which bytes of the nursery are in use.
fn stub(a: &mut Asm, r: Rt) {
    a.addk(true, T0, SP, 0);
    a.i(0xA9000000 | (abi::vm::JS_SP / 8) << 15 | (LR as u32) << 10 | (VM as u32) << 5 | T0 as u32);
    a.mem(false, Sz::X, ALLOC, VM, abi::vm::ALLOC as i32);
    a.push(LR, ZR, 16);
    a.movr(true, 0, VM);
    a.call(Sym::Extern(r.sig().name));
    if r.has('x') {
        return a.brk();
    }
    a.pop(LR, ZR, 16);
    a.mem(true, Sz::X, ALLOC, VM, abi::vm::ALLOC as i32);
    a.ret();
}

/// Everything about one program that ends up in its object file.
struct Out {
    code: Vec<u32>,
    externs: Vec<(u32, &'static str)>,
    frames: Vec<[u32; 2]>,
    handlers: Vec<[u32; 2]>,
}

fn assemble(code: Vec<Code>, number: &[FnId]) -> (Out, FxHashMap<FnId, u32>) {
    let mut o = Out { code: vec![], externs: vec![], frames: vec![], handlers: vec![] };
    let mut at: FxHashMap<FnId, u32> = Default::default();
    let mut calls: Vec<(u32, Sym)> = vec![];
    for (c, &f) in code.into_iter().zip(number) {
        o.code.resize(o.code.len().next_multiple_of(4), 0xD503201F);
        let start = o.code.len() as u32;
        at.insert(f, start * 4);
        o.frames.push([start * 4, c.frame as u32]);
        o.handlers.extend(c.handlers.iter().map(|h| [(start + h.0) * 4, (start + h.1) * 4]));
        calls.extend(c.calls.into_iter().map(|(i, s)| (start + i, s)));
        o.code.extend(c.words);
    }
    let mut stubs: FxHashMap<Rt, u32> = Default::default();
    let mut i = 0;
    while i < calls.len() {
        let (from, s) = calls[i].clone();
        i += 1;
        let to = match s {
            Sym::Extern(n) => {
                o.externs.push((from * 4, n));
                continue;
            }
            Sym::Fn(f) => at[&f] / 4,
            Sym::Stub(r) => *stubs.entry(r).or_insert_with(|| {
                let start = o.code.len() as u32;
                let mut a = Asm::default();
                stub(&mut a, r);
                a.resolve();
                calls.extend(a.calls.into_iter().map(|(i, s)| (start + i, s)));
                o.code.extend(a.code);
                start
            }),
        };
        let d = to as i32 - from as i32;
        assert!((-(1 << 25)..1 << 25).contains(&d), "the program is too large");
        o.code[from as usize] |= d as u32 & 0x3FF_FFFF;
    }
    o.handlers.sort();
    (o, at)
}

/// Compiles the program's functions and returns an object file.
pub fn build(a: &Infer, l: &Layout, im: &mut Image, fns: Vec<Option<Func>>, opt: &crate::opt::Opt) -> Vec<u8> {
    let n = fns.len() as u32;
    // Functions the runtime calls get a second entry, numbered after all the others.
    let mut list: Vec<(FnId, Func)> = vec![];
    for (f, g) in fns.into_iter().enumerate() {
        let Some(g) = g else { continue };
        if a.fns.get(f).is_some_and(|x| x.escapes) || im.back.contains(&(f as FnId)) {
            list.push((n + f as u32, crate::lower::wrapper(a, l, im, f as FnId)));
        }
        list.push((f as FnId, g));
    }
    list.sort_by_key(|x| x.0);
    let number: Vec<FnId> = list.iter().map(|x| x.0).collect();
    let code = generate(list.into_iter().map(|x| x.1).collect(), !opt.on("reach"), opt.on("testbit"), opt.on("csinc"));
    let (out, at) = assemble(code, &number);
    let calls: Vec<u32> = (0..n).map(|f| at.get(&(n + f)).copied().unwrap_or(abi::NO_CODE)).collect();
    let code = |s, f| im.patterns.iter().find(|p| (p.source, p.flags) == (s, f)).map_or([abi::NO_CODE; 2], |p| [at[&p.f], p.wide.map_or(abi::NO_CODE, |f| at[&f])]);
    let patterns: Vec<_> = a.known_patterns().into_iter().map(|(s, f)| (s, f.bits(), code(s, f), a.p.spelled(s, f))).collect();
    let mut told = vec![];
    for (s, f, [one, two], long) in patterns.into_iter().filter(|p| p.2[0] != abi::NO_CODE || p.3 != p.0) {
        let other = if long == s { 0 } else { im.atom(&a.p.atoms, l, long) };
        told.extend([im.atom(&a.p.atoms, l, s), f, one, two, other]);
    }
    let patterns = told;
    let mut syms: Vec<(u32, String)> = vec![];
    if std::env::var_os("IBEX4_SYMS").is_some() {
        syms = at.iter().map(|(&f, &x)| (x, format!("JS_{}{}_{}", if f >= n { "w_" } else { "" }, f % n, a.p.fns.get((f % n) as usize).map_or("pattern".to_string(), |g| g.name.to_string())))).collect();
        syms.sort();
    }
    tables(a, l, im, out, calls, patterns, at[&0], syms)
}

fn bytes(words: impl IntoIterator<Item = u32>) -> Vec<u8> {
    words.into_iter().flat_map(|w| w.to_le_bytes()).collect()
}

/// By class: the names of methods that the program may ask its instances for without calling them, texts and symbols.
fn asked(a: &Infer) -> FxHashMap<u32, [Set; 2]> {
    let mut out: FxHashMap<u32, [Set; 2]> = Default::default();
    let mut above: FxHashMap<u32, Vec<u32>> = Default::default();
    // The classes whose prototypes a search in an object can get to.
    let find = |o: u32| -> Vec<u32> { a.chain(o).into_iter().filter_map(|p| if let OKind::Proto(c) = a.obj(p).kind { Some(c) } else { None }).collect() };
    for (i, x) in a.fns.iter().enumerate().filter(|(_, x)| x.reached) {
        for g in &a.p.fns[i].insts {
            let (o, k) = match g.op {
                Op::Bin(BinOp::In) => (g.a[1], g.a[0]),
                Op::GetElem => (g.a[0], g.a[1]),
                _ => continue,
            };
            let (o, k) = (&x.vals[o as usize], &x.vals[k as usize]);
            let mut classes: Vec<u32> = if o.objs.any() { (0..a.p.classes.len() as u32).collect() } else { o.objs.list().iter().flat_map(|&o| above.entry(o).or_insert_with(|| find(o)).clone()).collect() };
            classes.sort();
            classes.dedup();
            for c in classes {
                let old = out.entry(c).or_insert_with(|| [Set::none(), Set::none()]);
                *old = [old[0].join(&k.strs, usize::MAX), old[1].join(&k.syms, usize::MAX)];
            }
        }
    }
    out
}

fn tables(a: &Infer, l: &Layout, im: &mut Image, out: Out, calls: Vec<u32>, patterns: Vec<u32>, main: u32, syms: Vec<(u32, String)>) -> Vec<u8> {
    // Classes' prototypes and methods, for objects that the runtime looks into.
    let mut methods: Vec<u32> = vec![];
    let mut nmethods = 0;
    let mut protos: FxHashMap<u32, u32> = Default::default();
    // Those of classes that something is an instance of, itself or through a class based on them, and those that the
    // program holds. A plain function that there can be several of gets one when something asks for it.
    let named: Vec<u32> = im.objects().filter_map(|x| if let Fixed::Proto(c) = x.0 { Some(c) } else { None }).collect();
    let single = |c: u32| !a.p.classes[c as usize].plain || a.is_static(a.p.classes[c as usize].ctor);
    let mut held: Vec<u32> = (0..a.p.classes.len() as u32).filter(|&c| single(c) && (a.find_single(OKind::Instance(c)).is_some() || a.valued.contains(&c) || named.contains(&c))).collect();
    let mut i = 0;
    while let Some(&c) = held.get(i) {
        i += 1;
        for &o in a.parents[c as usize].ty.objs.list() {
            if let OKind::Class(q) = a.obj(o).kind {
                if !held.contains(&q) {
                    held.push(q);
                }
            }
        }
    }
    held.sort();
    for c in held {
        protos.insert(c, im.object(Fixed::Proto(c), abi::shape::PLAIN, 16));
    }
    let (asked, tells) = (asked(a), a.p.atoms.find("toString"));
    let mut order: Vec<(u32, u32)> = protos.iter().map(|(&c, &p)| (c, p)).collect();
    order.sort();
    for &(c, p) in &order {
        let parent = a.parents[c as usize].ty.objs.list().first().map(|&o| a.obj(o).kind);
        let above = if let Some(OKind::Class(q)) = parent { protos.get(&q).copied().unwrap_or(0) } else { 0 };
        let name = im.atom(&a.p.atoms, l, a.p.classes[c as usize].name);
        let native = a.p.classes[c as usize].native as u32;
        let error = a.error_of(c).filter(|_| above == 0).map_or(0, |k| k as u32 + 1);
        methods.extend([p, above, name, 3 | if native != 0 { (native | abi::NATIVE_ABOVE) << abi::NATIVE_SHIFT } else { 0 } | error << abi::ERROR_SHIFT]);
        nmethods += 1;
    }
    for &(c, p) in &order {
        // The runtime only looks for private ones where the program's code can't be sure to find them. An assignment
        // finds a getter that nothing reads, and messages depend on whether there's a `toString`.
        let sought = |n: Atom| a.valued.contains(&c) || asked.get(&c).is_some_and(|x| x[a.is_symbol(n) as usize].has(n));
        let wanted = |m: &&crate::front::Method| {
            let named = im.mentions(m.name);
            if a.is_private(m.name) { named } else { named || m.kind != 0 || Some(m.name) == tells || a.fns[m.f as usize].reached || sought(m.name) }
        };
        for m in a.p.classes[c as usize].methods.iter().filter(|m| !m.is_static).filter(wanted).collect::<Vec<_>>() {
            let Some(o) = a.find_single(OKind::Function(m.f)) else { continue };
            let f = im.object(Fixed::Func(m.f), l.shape[&o], 16);
            let n = im.atom(&a.p.atoms, l, m.name);
            methods.extend([p, n, f, m.kind as u32]);
            nmethods += 1;
        }
        // The class itself, if the program asks anything for it.
        let plain = a.p.classes[c as usize].plain;
        let itself = a.find_single(if plain { OKind::Function(a.p.classes[c as usize].ctor) } else { OKind::Class(c) });
        if let (Some(n), Some(o)) = (a.p.atoms.find("constructor").filter(|&n| im.mentions(n) || sought(n)), itself) {
            let class = if a.p.classes[c as usize].native == abi::NATIVE_TEXT { im.builtin(Bi::find("String").unwrap()) } else if plain { im.object(Fixed::Func(a.p.classes[c as usize].ctor), l.shape[&o], 16) } else { im.object(Fixed::Class(c), l.shape[&o], l.sizes[&o].max(16)) };
            methods.extend([p, im.atom(&a.p.atoms, l, n), class, 0]);
            nmethods += 1;
        }
    }
    // Class objects that the program holds, with their static methods and the classes they inherit from.
    let mut classes: Vec<(u32, u32)> = im.objects().filter_map(|x| if let Fixed::Class(c) = x.0 { Some((c, x.1)) } else { None }).collect();
    let mut i = 0;
    while let Some(&(c, r)) = classes.get(i) {
        i += 1;
        for m in a.p.classes[c as usize].methods.iter().filter(|m| m.is_static) {
            let Some(o) = a.find_single(OKind::Function(m.f)) else { continue };
            let f = im.object(Fixed::Func(m.f), l.shape[&o], 16);
            methods.extend([r, im.atom(&a.p.atoms, l, m.name), f, m.kind as u32]);
            nmethods += 1;
        }
        let up = a.parents[c as usize].ty.objs.list().first().map(|&o| (o, a.obj(o).kind));
        let above = match up {
            Some((o, OKind::Class(q))) => im.object(Fixed::Class(q), l.shape[&o], l.sizes[&o].max(16)),
            Some((_, OKind::Builtin(b))) => im.builtin(b),
            _ => 0,
        };
        protos.insert(a.p.classes.len() as u32 + c, above);
        if let Some((_, OKind::Class(q))) = up {
            if classes.iter().all(|x| x.0 != q) {
                classes.push((q, above));
            }
        }
    }
    let mut names: Vec<u32> = vec![];
    let mut shapes: Vec<u32> = vec![];
    for d in &l.shapes {
        // Methods aren't listed with other properties.
        let method = |n: Atom| matches!(a.obj(d.obj).kind, OKind::Class(c) if a.p.classes[c as usize].methods.iter().any(|m| m.is_static && m.name == n));
        let how = |n: Atom| match a.obj(d.obj).props.get(&n) {
            Some(p) if p.lent && !p.hidden => abi::NAME_HIDDEN | abi::NAME_LENT,
            Some(p) if p.hidden && !a.is_symbol(n) => abi::NAME_HIDDEN,
            _ => method(n) as u32 * abi::NAME_HIDDEN,
        };
        let list: Vec<u32> = d.names.iter().map(|&n| im.atom(&a.p.atoms, l, n) | how(n)).collect();
        let size = if let OKind::Function(f) = a.obj(d.obj).kind { l.caps[f as usize].1 } else { d.size };
        let above = if let OKind::Class(c) = a.obj(d.obj).kind { protos.get(&(a.p.classes.len() as u32 + c)).copied() } else { None };
        let proto = match d.root {
            Root::Usual => above.unwrap_or(0),
            Root::Nothing => abi::EMPTY,
            Root::Class(c) if matches!(a.obj(d.obj).kind, OKind::Class(_)) => protos.get(&(a.p.classes.len() as u32 + c)).copied().unwrap_or(0),
            Root::Class(c) => protos[&c],
            Root::Inside => abi::INSIDE,
        };
        let made = match a.obj(d.obj).kind {
            OKind::Class(c) => protos.get(&c),
            OKind::Function(f) => a.makers.get(&f).and_then(|c| protos.get(c)),
            _ => None,
        };
        let mut made = made.copied().unwrap_or(0);
        let error = if let OKind::Instance(c) = a.obj(d.obj).kind { a.error_of(c).map_or(0, |k| k as u32 + 1) } else { 0 };
        let native = match a.obj(d.obj).kind {
            OKind::Class(c) if a.p.classes[c as usize].native != 0 => a.p.classes[c as usize].native as u32 | abi::NATIVE_ABOVE,
            OKind::Instance(c) => a.native_of(c).map_or(0, |c| {
                made = im.atom(&a.p.atoms, l, a.p.classes[c as usize].held);
                a.p.classes[c as usize].native as u32
            }),
            _ => 0,
        };
        let error = error | native << abi::NATIVE_SHIFT;
        let caps = if let OKind::Function(f) = a.obj(d.obj).kind {
            let n = |turn| l.caps[f as usize].0.iter().filter(|c| c.1.turn() == turn).count() as u32;
            n(0) | n(1) << 16
        } else {
            0
        };
        let flags = match a.obj(d.obj).kind {
            OKind::Class(_) => abi::KIND_CLASS,
            OKind::Function(f) if a.p.fns[f as usize].bare() => abi::KIND_BARE,
            OKind::Function(f) if a.makers.contains_key(&f) && made == 0 => abi::KIND_MAKER,
            OKind::Instance(_) if a.obj(d.obj).error => {
                let other = |n: &str| a.p.atoms.find(n).is_some_and(|n| a.replaces(d.obj, n));
                abi::KIND_NAMED * other("name") as u32 | abi::KIND_TOLD * other("message") as u32
            }
            _ => 0,
        };
        shapes.extend([d.kind as u32 | flags, size, proto, d.aux, list.len() as u32, made, error, caps]);
        names.extend(list);
    }
    // What functions say about themselves, for those the program can hold.
    let mut about = vec![0; 2 * a.p.fns.len()];
    for d in &l.shapes {
        if matches!(a.obj(d.obj).kind, OKind::Function(_) | OKind::Class(_)) {
            let g = &a.p.fns[d.aux as usize];
            about[2 * d.aux as usize] = if g.nameless { 0 } else { im.text(&a.p.atoms, l, &g.name) };
            about[2 * d.aux as usize + 1] = g.expects as u32 | g.sort << 16;
        } else if matches!(a.obj(d.obj).kind, OKind::Generator(g) if a.p.fns[g as usize].ours) {
            about[2 * d.aux as usize + 1] = abi::FN_MATCHES << 16;
        }
    }
    let globals: Vec<u32> = l
        .globals
        .iter()
        .zip(&a.p.globals)
        .flat_map(|(g, i)| [g.off, g.slot.store as u32 | if g.checked { abi::EARLY } else if !i.declared { abi::MISSING } else { 0 }])
        .collect();
    // Compiled code reads these where the runtime has to put them.
    let errors = a.find_single(OKind::Error).is_some() || (0..a.p.classes.len() as u32).any(|c| a.error_of(c).is_some());
    for n in crate::infer::ERROR_PROPS.iter().filter(|_| errors) {
        im.text(&a.p.atoms, l, n);
    }
    if a.objs.iter().any(|o| o.props.get(&a.p.above).is_some_and(|p| p.exists)) {
        im.atom(&a.p.atoms, l, a.p.above);
    }
    let atoms = im.strings();
    // The built-in functions this program can reach: by calling them, or by a method's name.
    let mut used: Vec<bool> = NAMES.iter().map(|n| n.1.split_once('#').is_some_and(|m| im.order.iter().any(|&a_| a.p.atoms.bytes(a_) == m.1.as_bytes()))).collect();
    im.called.iter().for_each(|b| used[b.0 as usize] = true);
    let mut known = |n: Option<Atom>| n.filter(|&n| im.mentions(n)).map_or(0, |n| im.atom(&a.p.atoms, l, n));
    let (iterator, async_iterator, tag, above) = (known(a.p.iterator), known(a.p.async_iterator), known(a.p.tag), known(Some(a.p.above)));
    if iterator != 0 {
        // What the language's own lists have under this name.
        ["Array", "Map", "Set", "Iterator"].iter().filter_map(|c| Bi::find(&format!("{c}#\0iterator"))).for_each(|b| used[b.0 as usize] = true);
    }
    let objects: Vec<(Bi, u32)> = im.objects().filter_map(|(x, r)| if let Fixed::Builtin(b) = x { Some((b, r)) } else { None }).collect();
    objects.iter().filter(|x| x.0.standard().is_none()).for_each(|x| used[x.0.0 as usize] = true);

    let mut o = Object::new(object::BinaryFormat::MachO, object::Architecture::Aarch64, object::Endianness::Little);
    let mut v = object::write::MachOBuildVersion::default();
    v.platform = object::macho::PLATFORM_MACOS;
    v.minos = object::macho::Version(13 << 16);
    v.sdk = object::macho::Version(13 << 16);
    o.set_macho_build_version(v);
    let text = o.section_id(StandardSection::Text);
    let code = o.append_section_data(text, &bytes(out.code), 16);
    let symbol = |o: &mut Object, name: &str, at: Option<(object::write::SectionId, u64, u64)>| {
        o.add_symbol(Symbol {
            name: name.into(),
            value: at.map_or(0, |x| x.1),
            size: at.map_or(0, |x| x.2),
            kind: object::SymbolKind::Text,
            scope: object::SymbolScope::Linkage,
            weak: false,
            section: at.map_or(SymbolSection::Undefined, |x| SymbolSection::Section(x.0)),
            flags: object::SymbolFlags::None,
        })
    };
    let start = symbol(&mut o, "ibex4_code", Some((text, code, 0)));
    for (at, name) in &syms {
        symbol(&mut o, name, Some((text, code + *at as u64, 0)));
    }
    let mut externs: FxHashMap<&str, SymbolId> = Default::default();
    for (at, name) in out.externs {
        let s = *externs.entry(name).or_insert_with(|| symbol(&mut o, &format!("ibex4_{name}"), None));
        let flags = object::RelocationFlags::MachO { r_type: object::macho::ARM64_RELOC_BRANCH26, r_pcrel: true, r_length: 2 };
        o.add_relocation(text, Relocation { offset: code + at as u64, symbol: s, addend: 0, flags }).unwrap();
    }
    let ro = o.section_id(StandardSection::ReadOnlyData);
    let rel = o.section_id(StandardSection::ReadOnlyDataWithRel);
    let counts = [im.data.len(), iterator as usize, async_iterator as usize, tag as usize, above as usize, im.adopts as usize, l.shapes.len(), atoms.len(), im.homes.len(), out.frames.len(), out.handlers.len(), calls.len(), l.globals.len(), nmethods, patterns.len() / 5, im.symbols.len(), main as usize];
    let blobs = [
        std::mem::take(&mut im.data),
        bytes(shapes),
        bytes(names),
        bytes(atoms),
        bytes(std::mem::take(&mut im.homes)),
        bytes(out.frames.into_iter().flatten()),
        bytes(out.handlers.into_iter().flatten()),
        bytes(calls),
        bytes(about),
        bytes(globals),
        bytes(methods),
        bytes(patterns),
        bytes(std::mem::take(&mut im.symbols)),
    ];
    let mut head = vec![0u8; 8 * (2 + blobs.len())];
    head.extend(bytes(counts.iter().map(|&n| n as u32)));
    head.resize(head.len().next_multiple_of(8), 0);
    let at = o.append_section_data(rel, &head, 8);
    symbol(&mut o, "ibex4_program", Some((rel, at, head.len() as u64)));
    let point = |o: &mut Object, at: u64, i: usize, s: SymbolId| {
        let flags = object::RelocationFlags::MachO { r_type: object::macho::ARM64_RELOC_UNSIGNED, r_pcrel: false, r_length: 3 };
        o.add_relocation(rel, Relocation { offset: at + 8 * i as u64, symbol: s, addend: 0, flags }).unwrap();
    };
    point(&mut o, at, 0, start);
    for (i, b) in blobs.iter().enumerate() {
        let data = o.append_section_data(ro, b, 16);
        let s = symbol(&mut o, &format!("ibex4_data{i}"), Some((ro, data, b.len() as u64)));
        point(&mut o, at, i + 1, s);
    }
    let mut list = vec![0u64; 2 * NAMES.len()];
    objects.iter().for_each(|&(b, r)| list[2 * b.0 as usize + 1] = r as u64);
    let list: Vec<u8> = list.iter().flat_map(|x| x.to_le_bytes()).collect();
    let size = list.len() as u64;
    let list = o.append_section_data(rel, &list, 8);
    let s = symbol(&mut o, "ibex4_builtins", Some((rel, list, size)));
    point(&mut o, at, 1 + blobs.len(), s);
    for (i, _) in used.iter().enumerate().filter(|x| *x.1) {
        let s = symbol(&mut o, &format!("ibex4_b_{}", NAMES[i].0), None);
        point(&mut o, list, 2 * i, s);
    }
    o.write().unwrap()
}
