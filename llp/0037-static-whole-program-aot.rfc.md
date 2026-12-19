# LLP 0037: Static Whole-Program AOT (Bun-AOT-style compilation without a profile)

**Type:** RFC
**Status:** Draft
**Systems:** AOT, JIT (`crates/ibex-ssa`), Compiler, Bytecode, VM, Standalone, Benchmarks
**Author:** Charlie Cheever / Claude
**Implementer:** Charlie Cheever / Claude (branch `rfc/static-whole-program-aot`)
**Date:** 2026-12-19
**Revised:** 2026-12-19, after a pass-1 blind panel (Astra, Fable, Neon; `llp/reviews/0037-rfc.p1.*`).
The program now starts with measurements and two experiments. Link facts only ever choose a
guard and never remove one. Layout binding is verified. Facts flow first into the C11 typed
tier. The SSA backend is a separate track that has to justify itself, and this RFC no longer
proposes replacing the C11 default.
**Related:** LLP 0004, LLP 0005.006, LLP 0019, LLP 0019.003, LLP 0024, LLP 0029, LLP 0032

---

## 1. Summary

Bun now has a true ahead-of-time compiler (`bun compile`, experimental). It compiles the whole
program and its reachable npm code to machine code at build time, with no profile and no runtime
JIT. A whole-program analysis ("Link") chooses layouts, call targets and what to speculate on.

Ibex could do the same. Its bundle is already one verified `.ibc`, built-ins are frozen by
default, and it has two native backends. The open question is whether static analysis of
erased bytecode can stand in for live inline-cache feedback on real npm code. That has never
been measured. This RFC therefore:

1. **Stage A** measures where time goes today, with C11 AOT and Hermes columns (§6).
2. **Stage B** runs two cheap experiments that bound the gain before any analysis crate is
   built (§7). One finds the ceiling with perfect facts, the other the precision of a
   prototype Link. Their result is the go/no-go.
3. **Stage C**, only if Stage B passes, builds `ibex-link`. It feeds the existing C11 typed tier
   first, then the SSA backend (§8).

Two bets are kept apart. **Track F (facts)** asks whether whole-program inference pays off.
**Track S (SSA backend)** asks whether a Clang-free `.o` backend can match C11. Each has its own
gate, so either can stop without dragging the other down.

## 2. Bun's design (reference, not the yardstick)

Source: Bun's write-up (bun.com/bun-aot-how, November 2026, marked experimental). Bun publishes
no benchmarks there, and no Bun release we have pinned ships it. Bun reports roughly 40% less
CPU and memory and 20% faster startup for Claude Code; that is unverified. Nothing here depends
on those numbers.

| Aspect | Bun AOT |
|---|---|
| Pipeline | Source and TS go to its own SSA. Then Scan (per-function summaries), Link (interprocedural fixpoint), Plan, Walk, Emit |
| Type source | Static only. Checked TS types and inferred JS types choose speculation and never remove a check. |
| Unknown sites | Shared stubs with per-site caches. Code is never patched. |
| Guard failure | No exit. A generic diamond arm, a generic loop version, or a slow function version |
| Built-ins | Frozen. Writes to existing members throw. |
| Costs | No build cache, cold code is compiled too, no breakpoints, no cross-compilation |

Bun seeds speculation from checked TS types. Ibex's `.ibc` erases them (`ibex-compile/src/ts.rs:24-36`).
So Bun's result would not transfer automatically even if verified. Stage B measures what
erased bytecode yields.

## 3. Where Ibex is today

All file references are to `main` at `f70d0655`.

| Need | State | Evidence |
|---|---|---|
| Binding bar | The default C11 AOT already beats pinned Hermes on 21/21 canonical workloads | LLP 0024 §2.2 |
| C11 AOT on real apps | Partial numbers only (for example `spatial-delaunay-rbush` 50 ms, `css-linter-postcss` 56 ms against 49 ms interpreted). There is no 10-app total. | LLP 0029 §7.3 |
| Speed gap | 10 real apps: `ibex3 --jit` 564 ms vs Bun 1.4.5 JIT 299 ms (Linux x86-64). No breakdown of that time into startup, compile, interpreter, calls, property access, built-ins and GC. | LLP 0032 §2 |
| C11 typed tier facts | `closed_world.rs`: a class-bitmask fixpoint over fields, params, returns and globals, with calls resolved by name. It handles only classic-script `C.prototype.m =` code with ≤ 30 classes, not ES `class` or ESM. | `closed_world.rs:76-537`, `typed_emit.rs:1096-1218` |
| Verified layout learning | `ty_learn` checks the prototype and that `ibex_aot_ty_layout` places the fields in constructor order before latching a shape | `typed_runtime.c:625-655` |
| Multi-frame exit, register entries | Typed tier exits into cold ordinary-AOT copies, innermost frame first. C11 ABI 10 register entries. | LLP 0024 §11.6, §12.1 |
| SSA `.o` backend | ELF x86-64, ELF arm64 and Mach-O arm64 writers. arm64 has **never been linked or run**. 108–150× faster to compile than Clang on x86-64. | `driver_obj.rs:20-24`, `ssa_e2e.rs:169-268`, LLP 0029 §7.2 |
| SSA in AOT mode | `from_pgo` fills 2 of 23 `FeedbackSnapshot` fields. Shape guards need a runtime `shape_id`, and most speculation is gated on `live_realm`. With no live feedback it runs at interpreter speed (`mixHash` external 57 ms vs 56 ms). The same compiler with live feedback (`--jit`) takes 6 ms. | `snapshot.rs:71-200`, `build_inline.rs:67-68`, LLP 0029 §7.3 |
| SSA AOT gaps | `PutGlobalById` ends the block in `Deopt`. No despeculation outside `feature = "jit"`. Calls go through `CallSlow` because direct stubs are jit-only. Deopt is single-frame. Some opcodes always deopt. Build errors are dropped silently. | `build.rs:932-940,1462-1469`, `jit_rt.rs:465-520`, `x86_64_call.rs:201`, `hir.rs:206-210`, `ibex-compiler-cli/src/main.rs:617` |
| Unpredicted property sites | Generic `HirOp::GetById` keeps its IC index, so runtime-filled caches are available without code patching | `build.rs:882-918` |
| Frozen built-ins | Lockdown is on by default in every `VmConfig` | `vm_config.rs:113`, `lockdown.rs:430-501` |
| Bundle shape | App plus `node_modules` compile to one `.ibc`. Packaged programs reject `node:vm`. | `native_resolver.rs:1044-1066`, `bundler.rs:476-482` |

## 4. Problem and scope

The Hermes bar is met. This is a stretch program, like LLP 0024. It names three unblocks, each
measured in Stage A:

1. **Real-app execution speed without a JIT.** Packaged CLIs and iOS cannot use `--jit`. Today
   they get C11 AOT or the interpreter.
2. **Clang-free AOT builds.** C11 AOT takes 15–25 s on large apps and needs a C compiler. The
   SSA backend needs only a linker.
3. **Boot.** Compiled module initialisation without parsing or tiering. Checked at every gate,
   because boot is half the binding bar.

**Scope.** This RFC authorises Stages A and B, and Stage C if B passes. All of that sits inside
options `rules/NOT-DOING.md` already retains: C11 stays the default AOT, and `--aot=ssa` stays
an option. Making SSA the default backend is **not** proposed here. If Stage C reaches that
point, it gets its own RFC, with the scope trade and the doing-list item it removes made up front.

## 5. Decisions

1. **Predictions only.** In this RFC no Link fact removes a check. A fact chooses which guard to
   emit and which fast path follows it. Checks are removed only by proofs `ibex-ssa` and the
   typed tier already make inside one function (dominating checks, definitions). Letting Link
   remove checks would put it in the trusted computing base, with a trapping-assertion build
   and per-host lists of entry points and escape sources. That would need a separate RFC.
2. **Guard failure falls back at the site.** A failed prediction takes the site's generic path,
   which is the runtime-filled per-site cache (`Pic4`) and costs a probe. It does not exit the
   function. Unpredicted sites use the same path. Deopt to the interpreter is kept for
   operations with no generic compiled form. There is no function-level version switching and
   no loop-iteration restart, so behaviour stays stateless and deterministic.
3. **Verified layout descriptors, not shape ids.** Link and recorded feedback produce a *layout
   descriptor*: the ordered atoms, the slot of each and whether it is inline or overflow, the
   minimum inline capacity, data-property and writable flags, and the expected prototype (a
   descriptor of its own, or a frozen intrinsic). Compiled code takes every offset from the
   descriptor. A runtime shape is bound to a descriptor only after a check that the shape
   satisfies every one of those facts, generalising `ty_learn`. A mismatch leaves the entry
   unbound, and unbound guards fail to the generic path. Binding happens when a site first
   meets a candidate object, not at allocation, so post-constructor shapes are seen. A
   descriptor can hold up to 4 bound shapes. Tables are VM-owned (per realm), because shape ids
   differ between VMs in one process. Descriptors group objects by structure (same atoms,
   order and prototype), not by allocation site.
4. **Fuel invariant.** Every compiled path, including every fallback, charges exactly the fuel
   the interpreter would charge for the same bytecode, at the same points. Any replay must
   prove it charges nothing twice under arbitrary `--step-fuel` budgets.
5. **Lockdown is a precondition** for any fact about built-ins. Under `--no-lockdown`,
   intrinsics are unknown.
6. **Analyse `.ibc`.** Every host already produces one verified `.ibc` per bundle. TS hints
   would arrive later as an optional side table, and only as seeds for speculation.

## 6. Stage A — measure (implementer above; by 2026-12-23)

- Columns in `bench/run.mjs` and `bench/real-apps.mjs`: interpreter, C11 `ibex3-aot` (default
  and `--aot-select auto`), `--aot=ssa`, `--jit`, Bun 1.4.5 / 1.5.0 JIT, and pinned Hermes. Use
  Hermes on the canonical 21-workload suite, and on real apps where it runs. Add `bun compile`
  when a pinned Bun release ships it; it is not on the critical path.
- Hosts: Linux x86-64 and macOS arm64, interleaved, N ≥ 5. Record boot, warm execution, RSS,
  binary size and compile time.
- Mobile proxy: add C11 AOT to the jitless arm64 mobile suite (`bench/jitless-arm-mobile.md`)
  so the iOS case has numbers before Stage C.
- **Attribution.** Split the 10-app time for `--jit` and for C11 AOT into startup and module
  init, compile, interpreted bytecode, generic calls, property access, built-ins and GC, using
  `bench/attribution.mjs` and the profiler. The output is the share of time static facts could
  plausibly affect, which caps every later target.

## 7. Stage B — bound the gain before building (by 2027-01-08)

### E1 — ceiling with perfect facts
- Run each of the 10 apps once as a training run. Record, for each hot site, the runtime
  shapes seen, converted into §5.3 layout descriptors (not shape ids), the call targets
  (`fn_id`) and the element and number kinds.
- Feed them to the C11 typed tier through the descriptor-binding mechanism, which E1 builds
  anyway because Track F needs it. Compile and run on a *different* input.
- The result is the best any static analysis could do with this backend. A finished E1 is also
  a build-time PGO path (`--aot-feedback`) for packaged apps, worth keeping even if Link stops.

### E2 — precision of a prototype Link (no codegen)
- Scan and Link over `.ibc`: 0-CFA with closure-identity sets, structural descriptors, a k = 4
  bound, and widening on computed-key writes, `delete`, `defineProperty`, `__proto__`, unknown
  natives and reachable `eval`/`Function`.
- Score its predictions against E1's recorded states at hot sites, weighted by profile
  samples. Record the share of hot executions with a correct non-`Any` prediction, the shapes
  per descriptor, and how often each widening source fires.
- Try 1-CFA on calls to small helpers when 0-CFA collapses visitors and option bags.

### E3 — zero-fact compiled code
- `--aot=ssa` after the cheap Track S hygiene in §8.2 (calls without `CallSlow`, generic
  `PutGlobalById`, PIC-backed generic sites), with no facts at all. Compare it with C11 AOT and
  the interpreter on the 10 apps. This is the floor that mispredictions fall back to.

### Go/no-go (recorded in this LLP by 2027-01-09)

| Result | Decision |
|---|---|
| E1 cuts the 10-app total by ≥ 20% against current C11 AOT on both hosts, **and** E2 predicts correctly on ≥ 75% of hot executions | Go: Stage C Track F |
| E1 < 10% | Stop Track F. Keep E1 as an optional PGO path if it pays for itself. |
| In between, or E2 < 75% | Bring the numbers to the user. Options: E1 as PGO only, TS hints (§8.4), or stop. |
| E3 within 10% of C11 AOT on execution with ≥ 10× faster compiles | Go: Stage C Track S |
| E3 otherwise | Track S stops at hygiene (§8.2). C11 stays the AOT backend. |

Every gate also requires boot no worse than today's default on the canonical suite.

## 8. Stage C — build (only what Stage B approved)

### 8.1 Track F: `crates/ibex-link` feeding the C11 typed tier
- **Scan**, per function and in parallel, from `ModuleView`: allocations (templates,
  `NewObjectWithBuffer`, `Construct`, arrays, closures with `fn_id`), reads and writes by atom,
  calls with the callee value, returns, cell, upvalue, global and export-slot flows, and escapes.
- **Link**: closure-identity sets through export cells, upvalues and globals. Methods resolved
  through descriptor → prototype chain, covering ES `class` and `C.prototype.m = f`. Param and
  return facts propagated by SCC. Field kinds per descriptor. Once-written constants. All of
  these generalise `closed_world.rs` and the typed tier's 4-round propagation.
- **Plan**: chooses facts per function, using static position (loop depth, call depth) as the
  only frequency signal unless a profile is supplied. Run-once module init stays bytecode.
  Stays within the `--aot-text-budget-kb` budget.
- **Built-in summaries** for frozen intrinsics: argument effects, result kind, and whether a
  call allocates or invokes user callbacks. A callback-invoking intrinsic ends fact validity
  for anything the callback could reach.
- **Dynamic code**: if `eval`, `Function` or `node:vm` is reachable, widen every global, export
  slot and object reachable from it. Native addons and FFI arguments escape. So do embedded
  host entry points: the host declares each entry point, and its arguments are `Any`.
- The typed tier then reads `ibex-link` output in place of `closed_world.rs`, so there is one
  inference engine, and the 30-class and classic-script limits go away.
- Scan summaries are cached by function content hash (Bun has no cache). This matters for
  `prettier-format-js`-sized bundles.

### 8.2 Track S hygiene (self-justifying, any outcome)
These make the retained `--aot=ssa` option correct and are worth doing whatever Stage B shows.
- **arm64 end to end.** Link and run Mach-O and ELF arm64 SSA objects in a test. Decide between
  a stub table and `jit_helpers`. Pin `aarch64_jscvt` to the target CPU (`lib.rs:69`).
- **Async suites under `--aot=ssa`.** `conformance`, `test262-core`, `real-libs`,
  `IBEX_GC_STRESS=1`, and bit-identical `--step-fuel`. No new blocking check.
- **Report refused functions** (`BuildError`, `declined_ops`) instead of dropping them
  (`main.rs:617`).
- **Generic forms.** A generic `PutGlobalById`. `Throw`, `Delete*`, `NewObjectWithProto`,
  `NewRestArray` and `UShr` lowered generically rather than to deopt.
- **Calls.** Direct-call stubs and prepared-frame entry (LLP 0032.002) taken out of
  `cfg(feature = "jit")`. Register-argument entries matching C11 ABI 10, with argument kinds
  checked at callee entry (Decision 1).
- **Honour `--aot-select` and the text budget** on the SSA path (`main.rs:590`).

### 8.3 Track S with facts (only if both tracks pass)
- `FeedbackSnapshot::from_static` in a new `snapshot_static.rs`. Before that, an audit of every
  `live_realm` gate and snapshot field: does it depend on heap identity or only on a type fact?
  Only type-fact consumers are opened to static input.
- Descriptor guards in `ibex-ssa` (load the VM-owned bound-shape set, compare, then use the
  descriptor offsets), hoisted by the existing `prove` passes.
- Per-site fallback (Decision 2) as an inline arm calling the shared PIC stub.
- Multi-frame `DeoptState` for inlined callees with side effects, following the typed tier's
  innermost-first exit (LLP 0024 §11.6) and the fuel invariant.
- Split files at the cap before growing them: `build.rs` (1499), `build_inline_helpers.rs`
  (1499), `aarch64.rs` (1497), `aarch64/packed.rs` (1498), `slots.rs` (1484),
  `build_inline_cfg.rs` (1482) and `snapshot.rs` (1479).

### 8.4 TypeScript hints (optional; only if E2 falls short and typed apps are the gap)
- A `.ibc` trailing section (a new header flag bit plus a verifier change) mapping registers
  and descriptors to declared types, written by `ibex-compile` before types are erased. These
  are seeds for speculation only.

### 8.5 Packaging (if Track S passes)
- `ibex build --aot=ssa` in standalone. It needs a linker (in-process or system `cc`/`ld`, an
  open question) but no C compiler. `ibex-standalone-aot-rt` installs the root stack and stubs
  as `aot_rt.rs:461-466` does. For iOS, Mach-O arm64 through Xcode, with code signing verified.

## 9. Verification

- **`IBEX_AOT_LIE=<seed>`** corrupts a fraction of predictions and descriptors (wrong atom
  order, wrong prototype, wrong closure, wrong element kind). Because of Decisions 1 and 3,
  every suite must still pass bit-identically, and corrupted descriptors must stay unbound.
  This now tests the whole fact path, because nothing Link produces is trusted.
- **Binding tests**: a conditional field order, a subclass via `new.target`, a setter on a user
  prototype, an atypical first instance, more than 4 shapes per descriptor, and two VMs in one
  process.
- **Fuel**: `--step-fuel` at small prime budgets, bit-identical to the interpreter, across every
  fallback path.
- The differential fuzz matrix (`ssa_e2e.rs`) gets an AOT driver, plus `check.rs`, `-d=clobberdead`
  and `IBEX_GC_STRESS=1`. The analysis stays outside `TCB.md`, which is now accurate under
  Decision 1.

## 10. Alternatives considered

- **Bun's no-exit model with an extra-properties store.** It lets binaries drop `.ibc`, but
  costs code size and a second storage path. Per-site fallback (Decision 2) gets most of the
  benefit.
- **Build Link straight into `ibex-ssa` (the first draft).** Rejected by the pass-1 panel. It
  couples two unproven bets and grows files already at the cap.
- **Training-run PGO only.** E1 builds this anyway, and it may ship as an option. It is not the
  goal, because it needs representative inputs.
- **Opt-in JIT everywhere.** Not legal on iOS, and excluded as a default by `NOT-DOING.md`.
- **Link proofs that remove guards.** Deferred to a later RFC with TCB treatment (Decision 1).

## 11. Open questions

1. Is the VM-owned bound-shape lookup cheap enough on hot guards once hoisted, or are
   registration-time shapes from `.ibc` templates needed for the common case?
2. Does 0-CFA collapse on visitor-heavy apps (`prettier`, `graphql`, `postcss`) badly enough to
   need selective 1-CFA? E2 answers this.
3. In-process linker or system linker for `ibex build --aot=ssa`?
4. Can boot snapshots (IBS0) prebind descriptor tables?

## 12. Review history

- **Pass 1** (2026-12-19; Astra, Fable, Neon). All three found the first draft's direction
  premature:
  - Astra: proceed with changes, 0.93
  - Fable: proceed with changes, 0.75
  - Neon: do not proceed, 0.85

  Agreed concerns:
  - The yardstick was Bun rather than the Hermes bar and C11.
  - The P2 gate tested three kernels instead of real apps.
  - Learned shape ids could validate a wrong layout.
  - Proofs and predictions were not separated.
  - Fallbacks were interpreter-speed and per function.

  Single-seat concerns accepted after checking:
  - Fuel determinism under replay (Astra).
  - Shape ids are per VM (Fable).
  - Learning at allocation sees pre-constructor shapes (Neon).
  - Feeding C11 first (Neon).
  - The perfect-facts ceiling experiment (Fable, Astra).

  The "no implementer" flag (Fable, Neon) came from packet redaction: the metadata lines were
  removed before sending. The missing phase dates were real and have been added.

## 13. References

- Bun, "How Bun's ahead-of-time compiler works", https://bun.com/bun-aot-how (fetched 2026-12-19)
- LLP 0024 §2.2, §11–12; LLP 0029 §7.2–7.5; LLP 0032 §2
