# LLP 0037: Static Whole-Program AOT (Bun-AOT-style `ibex-ssa` without a profile)

**Type:** RFC
**Status:** Draft
**Systems:** AOT, JIT (`crates/ibex-ssa`), Compiler, Bytecode, VM, Standalone, Benchmarks
**Author:** Charlie Cheever / Claude
**Implementer:** Charlie Cheever / Claude (branch `rfc/static-whole-program-aot`)
**Date:** 2026-12-19
**Related:** LLP 0004, LLP 0005.006, LLP 0019, LLP 0019.003, LLP 0024, LLP 0029, LLP 0032

---

## 1. Summary

Bun now ships a true ahead-of-time compiler (`bun compile`, experimental). It compiles the whole
program and its reachable npm code to arm64/x64 machine code at build time. It uses no profile
and no runtime JIT. A whole-program analysis ("Link") picks layouts, slots, calling conventions
and speculation targets. Failed checks run compiled generic code. Built-ins are frozen. The
interpreter remains only for `eval`, `new Function` and `node:vm`.

This RFC asks to build the same thing on Ibex:

> `.ibc` (one bundle) → **Scan** (per-function summaries) → **Link** (interprocedural fixpoint)
> → **Plan** (layouts, versions, entries) → `ibex-ssa` HIR/LIR with *static facts* in place of
> live inline caches → `driver_obj.rs` `.o` → link with the AOT runtime.

The backend, the deopt-to-interpreter contract, GC root stack, fuel and the `.o` writer already
exist (LLP 0029). What is missing is the analysis and the AOT-mode plumbing that today only
works with live feedback. Section 5 lists every work item. Section 6 orders them behind
measured gates. A scope trade in `rules/NOT-DOING.md` is needed only at Phase 5, when SSA AOT
would become the default build-time backend.

## 2. Bun's design (target)

Source: Bun's write-up (bun.com/bun-aot-how, November 2026, marked experimental). Bun publishes
no benchmark numbers there. Bun reports roughly 40% less CPU, 40% less memory and 20% faster
startup for Claude Code. Nobody has verified that yet.

| Aspect | Bun AOT |
|---|---|
| Front end | Source and TS go straight to SSA. TypeScript types are checked. There is no bytecode stage. |
| Pipeline | Scan (parallel per-function summaries) → Link (interprocedural fixpoint) → Plan → Walk (optimize) → Emit → Image |
| IR / backend | Its own SSA IR (`AOTSchema.def`) and a `machine/` layer for x64/arm64. It does not use DFG, FTL or B3. |
| Type source | Static only. TS types and inferred JS types choose what to speculate on, but never remove a check. Proofs come from definitions, dominating checks, Link, and facts direct callers proved. |
| Guard failure | No OSR exit. A diamond with a generic arm, a generic loop version (restart the iteration if no effect has happened since the header), or a `SlowBody` function version |
| Property access | `ShapeTest` + `GetSlot`. Unknown sites use shared stubs with per-site caches. Code is never patched. |
| Field type mismatch | The property moves to a per-object "extra properties" store. Build-time type errors abort the build. |
| Built-ins | Frozen. Writes to existing members throw. |
| Dynamic code | Runs in LLInt, and its values are widened to "anything" |
| Costs | No cache between builds, cold code is compiled too, no breakpoints, no cross-compilation |

## 3. Where Ibex is today

Measured facts. File references are to `main` at `f70d0655`.

| Need | State | Evidence |
|---|---|---|
| SSA IR + optimizer | Exists, about 192k lines, intra-procedural only | `crates/ibex-ssa/src/{hir,prove,rules,sink,slots}.rs` |
| `.o` writer without Clang | Exists: ELF x86-64, ELF arm64, Mach-O arm64 | `driver_obj.rs:20-24`. `--aot=ssa` is at `crates/ibex-compiler-cli/src/main.rs:199,590-657` |
| arm64 SSA AOT end to end | **Never linked or run.** The test only checks magic bytes. | `crates/ibex-ssa/tests/ssa_e2e.rs:169-268` |
| Type input for AOT | `from_pgo` fills 2 of 23 `FeedbackSnapshot` fields. Shape guards need a runtime `shape_id != 0`, and most speculation is gated on `live_realm`. | `snapshot.rs:71-200`, `build.rs:778-812`, `build_inline.rs:67-68` |
| Result | `--aot=ssa` with no live feedback is about as fast as the interpreter (`mixHash` external 57 ms vs 56 ms). The JIT with live caches runs the same compiler in 6 ms. | LLP 0029 §7.3 |
| Global stores | `PutGlobalById` without a live hint ends the block in `Deopt`. In AOT that is a permanent cold exit. | `build.rs:932-940` |
| Repeated guard failure | No despeculation outside `feature = "jit"`, so a failing guard deopts on every call | `crates/ibex-vm/src/jit_rt.rs:465-520` |
| Compiled→compiled calls | Direct stubs exist only under `feature = "jit"`, and `ibex3c` builds without it. Every call goes through `CallSlow`. | `arch/x86_64_call.rs:201,628`, `crates/ibex-compiler-cli/Cargo.toml:15` |
| Deopt from inlined code | Single frame (`DeoptState {bc_pc, reg_map}`). An inlined guard re-executes the whole call, so only effect-free callees can be inlined. | `hir.rs:206-210`, `build_inline_cfg.rs:11-19` |
| Whole-program analysis | `ibex-aot/src/closed_world.rs` (`classes`, `Types::infer`, `global_funcs`, `global_consts`): a class-bitmask fixpoint over fields, params, returns and globals, with calls resolved by name. It only recognises classic-script `C.prototype.m =` patterns, not ES `class` or ESM bundles. Only the C11 typed tier uses it, and it needs ≤ 30 classes. | `closed_world.rs:76-537`, `typed_emit.rs:1096-1218` |
| Interprocedural pieces | Typed tier: `Body::callees`, write-set fixpoint, recursion detection, 4-round param/return propagation, multi-frame exit into cold copies | `typed_emit.rs:1163-1407`, LLP 0024 §11.6 |
| AST-level facts | `ibex-compile/src/facts.rs` tracks escaped arrays, object shapes, callables and returns, within one module | `facts.rs:21-39` |
| Frozen built-ins | On by default in every `VmConfig`. Intrinsics get `FLAG_FROZEN \| FLAG_IMMUTABLE_PROTO`, and global bindings become non-writable. | `vm_config.rs:113`, `lockdown.rs:430-501` |
| Invalidation | Epoch guards (`proto_mutation_epoch`, `shape_generation`, per-feature clean epochs), plus `GuardProtoEpoch`, which can be hoisted | `shape.rs:186-190,560-571`, `hir.rs:302` |
| TS types in `.ibc` | Erased (`ts.rs:24-36`). The `.ibc` format allows flagged trailing sections, but the verifier rejects unknown flags. | `ibex-bc/src/format.rs:13-20`, `verify.rs:273-281` |
| Bundle shape | App plus `node_modules` compile to one `.ibc` (max 65,536 functions). fn#0 is the module graph, and exports are cell slots. | `ibex-standalone/src/native_resolver.rs:1044-1066`, `modules_bundle.rs:1-12` |
| Dynamic code | `eval`, `Function` and `node:vm` only in trusted standalone source. Packaged and bundled programs reject `node:vm`. | `source_loader.rs:220-310`, `bundler.rs:476-482` |

Baseline to beat (LLP 0032 §2, Linux x86-64): over the 10 real apps, `ibex3 --jit` takes 564 ms and
Bun 1.4.5 (JIT) takes 299 ms. True Bun AOT claims to beat Bun's JIT on CPU, so the target has
moved. Nobody has measured `bun compile` on our harness. `bench/run.mjs` "bun-aot" means
`bun build --compile` (`run.mjs:157`), which still uses JSC's JIT.

## 4. Decisions this RFC proposes

1. **Keep the bytecode-interpreter fallback instead of Bun's no-OSR-exit model.** Ibex retains
   `.ibc` in every AOT binary, and the deopt contract already resumes at the exact PC. Facts from
   Link are guarded *predictions* unless proven, as `closed_world.rs` already does. Generic
   versions (§5.4) are added where measurements show repeated failure. This keeps cold code as
   compact bytecode, which avoids Bun's code-size cost.
2. **Analyse `.ibc`, not the AST.** Every host already produces one verified `.ibc` per bundle.
   An AST pass would duplicate module linking. TS hints arrive later as an optional side table
   (§5.9).
3. **Feed `ibex-ssa` through `FeedbackSnapshot` first.** Add `FeedbackSnapshot::from_static`. The
   existing consumers then light up without rewriting the builder. Facts that do not fit the
   snapshot (proven types, versions, direct-call entries) get a separate `StaticFacts` input.
4. **Lockdown is a precondition for static facts about built-ins.** With `--no-lockdown`, Link
   treats every intrinsic as unknown.
5. **The analysis lives in a new crate, `crates/ibex-link`.** It depends on `ibex-bc` and is
   used by `ibex-ssa` and `ibex-compiler-cli`. Reusable parts of `closed_world.rs` move there and
   generalise. The C11 typed tier then consumes `ibex-link` output, so there is one inference
   engine.

## 5. Work items

### 5.1 Measurement harness (P0)
- Add a `bun-compile` engine in `bench/run.mjs` `detectEngines` and `prepare`, invoking Bun's
  AOT command once a Bun release ships it. Pin the version and record the hash, as for 1.4.5.
- Add `ibex3-aot-ssa` (`ibex3c --aot=ssa`) as a column next to `ibex3-aot` in `run.mjs` and in
  `bench/real-apps.mjs` `measureApp`.
- Record on Linux x86-64 and macOS arm64: warm and cold time, RSS, binary size, compile time.
  Cover the 10 real apps plus `mixHash`, `S2a-split` and `spatial-delaunay-rbush`.

### 5.2 Make `--aot=ssa` a real target before adding analysis (P1)
- **arm64 end to end:** link and run Mach-O and ELF arm64 SSA `.o` files in a test. Decide
  whether arm64 needs a stub table like x86-64 (`driver_obj.rs:97-106`) or keeps going through
  `VmState::jit_helpers`. Pin `aarch64_jscvt` to the target CPU, not the build host (`lib.rs:69`).
- **Correctness suites under `--aot=ssa`:** `tests/conformance.mjs`, `tests/test262-core.mjs`,
  `tests/real-libs.mjs`, `IBEX_GC_STRESS=1`, and bit-identical `--step-fuel` against the
  interpreter. These run as async checks, not blocking ones.
- **Surface refusals:** `main.rs:617` drops build errors silently. Report each refused
  function's `BuildError` and `declined_ops` under `--aot-report`.
- **Generic `PutGlobalById`:** lower it to a store, not a block-ending `Deopt` (`build.rs:932-940`).
- **Opcode coverage:** lower `Throw`/`ThrowError`, `DeleteById`/`DeleteByVal`,
  `NewObjectWithProto`, `NewRestArray` and `UShr` (they currently fall to the default deopt arm).
- **Respect selection and budgets:** `--aot-select` and `--aot-text-budget-kb` are ignored on the
  SSA path (`main.rs:590`). Route them through `plan_selective_aot` (LLP 0005.006).

### 5.3 Calls without the JIT feature (P1)
- Split direct-call stubs (`emit_direct_call_shared_stub`) and the prepared-frame entry
  (LLP 0032.002) out of `cfg(feature = "jit")` so AOT builds get them.
- Add register-argument entries for SSA functions, matching the C11 ABI 10 register entries
  (LLP 0024 §12.1). Link supplies the arity and argument types for each direct call.
- arm64 parity for both.

### 5.4 Versions and despeculation without a recompiler (P1–P4)
- **Function versions (P1):** emit the speculated body plus a pointer to a generic fallback. The
  fallback is a second SSA compile with an empty snapshot, or the interpreter if code size
  matters. Each function gets a failure counter in `FuncExecMeta` (or a side table). Past a
  threshold, `aot_fn` switches to the fallback. This replaces the JIT's evict-and-recompile,
  which AOT lacks.
- **Diamonds (P2):** for predicted-but-unproven property sites, emit an inline generic arm (a
  shared PIC stub call) instead of a deopt when the site is inside a loop with effects.
- **Loop versions (P4):** a typed loop plus a generic loop, restarting the failing iteration
  when no observable effect has happened since the header. `prove_loops.rs` already identifies
  header and effect regions.

### 5.5 `ibex-link`: the whole-program analysis (P2)
**Scan (per function, parallel, from `ModuleView`):** a summary of allocations (object literal
templates, `NewObjectWithBuffer`, `Construct` sites, arrays, closures with `fn_id`), property
reads and writes by atom, calls (with callee value), returns, cell and upvalue flows, global and
export-slot flows, and escapes (computed-key writes, `delete`, `defineProperty`, `__proto__`,
values passed to unknown natives, `arguments` aliasing; the compiler is strict-only, so there is no `with`).

**Abstract values (bounded lattice, widened to `Any` past k = 4):**
- tag set: smi/i32, f64, bool, null, undefined, string (ASCII or two-byte), symbol, bigint, object
- object layout set: *allocation-site layouts*, i.e. a template, constructor or literal site,
  plus the ordered field list reached by stores before escape
- closure identity set (`fn_id`s)
- array element kind: packed smi, packed double, packed values, or holey
- typed-array kind

**Link (fixpoint over the call graph):**
- 0-CFA with closure-identity sets, through module export cells, upvalue cells and globals
  (generalising `global_funcs`)
- methods resolved via layout → prototype chain. ES `class` lowering and
  `C.prototype.m = f` are both first-class, which removes `closed_world`'s classic-script and
  ≤ 30-class limits
- parameter and return facts propagated through direct callers (generalising the typed tier's
  4-round propagation), handling recursion by SCC
- field type per (layout, field). A store of a different type widens that field, the way Bun
  uses its extra-properties store, but here the guard stays.
- constants: once-written globals and export slots (generalising `global_consts`)

**Plan:**
- maps each static layout to a *layout slot* in a per-module table (§5.6)
- chooses, per function, which facts to speculate on, using static position for frequency:
  loop depth and call-graph depth from entry. Bun does the same: "Static position is the only
  frequency information."
- picks function versions and diamonds (§5.4) and direct-call entries (§5.3)
- stays within code-size budgets: run-once module initialisers stay as bytecode

**Output:** a `StaticFacts` per function plus `FeedbackSnapshot::from_static(fn_id, &facts)`.
The first slice must populate at least `ic_hints` (`MonoOwnInline`/`Overflow`/proto/native),
`mono_callees`, `param_closures`, `upval_closures`, `*_ta_kinds`, `num_obj_slots`,
`param_packed_arr_kinds`, `param_ascii_strs` and `callee_ic_hints`.

### 5.6 Shape identity at build time (P2)
Today shape guards compare against a runtime `shape_id`, which does not exist at build time.
- **Proposed:** a per-module *layout table* `u32 layout_shape[k]`. Each entry is filled when the
  first object of that layout is created (constructor or template), as `ty_learn` does in
  `typed_runtime.c:625`. Guards compare against `layout_shape[k]`. The load can be hoisted. If
  the table entry is still unset (0), the guard fails safely.
- Alternative: build the shapes at module registration from `.ibc` object templates, so most
  entries are known before user code runs. Cheaper guards, but it covers only template layouts.
- Remove the `live_realm` gates in `build_inline.rs:67-68`, `hir.rs:1383-1395` and similar wherever
  a static fact gives the same guarantee. Keep a fact-source enum in the snapshot so JIT
  behaviour is unchanged.

### 5.7 Built-in summaries (P3)
- A table of intrinsic call signatures (argument effects, result type, whether it allocates or
  escapes arguments) for frozen intrinsics: `Array.prototype.*`, `String.prototype.*`, `Math.*`,
  `Map`/`Set`, `JSON`, `Object.keys`/`entries`, typed arrays. Lockdown makes these sound.
- Direct lowering of known intrinsic calls using the existing `StringMethod`/`ProtoMethod`/
  `OwnNativeFn` builders (`build_calls.rs:620-928`), with Link supplying the receiver kind
  instead of a live PIC.
- Treat host-installed globals (Web Core, Node shims) as opaque unless their JS sources are in
  the bundle, in which case they are analysed like user code.

### 5.8 Multi-frame deopt and deeper inlining (P4)
- Extend `DeoptState` to a chain of frames (caller PC, callee `fn_id`, register map per frame).
  Exit materialises interpreter frames innermost first, as the typed tier already does
  (LLP 0024 §11.6).
- Then allow inlining callees with side effects when Link proves the target. Today only
  effect-free leaves can be inlined (`build_inline_cfg.rs:11-19`).

### 5.9 TypeScript hints (P6, optional)
- Add a `.ibc` trailing section (new header flag bit plus a verifier change) mapping
  `(fn_id, reg)` and `(atom, layout)` to declared TS types, emitted by `ibex-compile` before
  `unwrap_ts` erases them.
- Hints only seed speculation and are never trusted as proofs, as in Bun. Measure the gain
  over pure inference before landing.

### 5.10 Dynamic code and escapes (P2)
- If the bundle can reach `eval`, `Function` or `node:vm` (statically visible calls, or a
  `function_compiler` host hook), Link widens every global, export slot and object reachable
  from those calls to `Any`.
- Values passed to native addons, FFI or `node:vm` contexts escape.
- Packaged programs already reject `node:vm` (`bundler.rs:476-482`), so most AOT targets are
  closed worlds.

### 5.11 Packaging and hosts (P5)
- `ibex build --aot=ssa` in `ibex-standalone` alongside the Clang `--aot`. It needs a system
  linker but no C compiler. Open question: link inside `ibex` (a minimal static linker for one
  `.o` plus the runtime archive) versus requiring `cc`/`ld`.
- Ensure `ibex-standalone-aot-rt` installs the jit root stack and stubs the way `aot_rt.rs:461-466`
  does.
- Exact3 / embedded: SSA `.o` for iOS through Xcode (Mach-O arm64). This needs code signing
  and bitcode-free linking to be checked.

### 5.12 Verification (all phases)
- **Adversarial facts mode** (`IBEX_AOT_LIE=<seed>`): Plan randomly corrupts a fraction of
  predictions (wrong layout slot, wrong closure, wrong element kind). Every suite must still pass
  bit-identically. This is the main defence against unsound Link output.
- `check.rs` root and clobber checks, `-d=clobberdead`, and the differential fuzz matrix
  (`ssa_e2e.rs`) extended with an AOT driver
- Extend the Lean `JitOpt` theorems only for new rewrite rules. The analysis itself stays
  outside `TCB.md`, the same as `ibex-aot` and `ibex-ssa` today.

### 5.13 Scope, rules and structure
- Files near the 1,500-line cap must be split before growing: `build.rs` (1499),
  `build_inline_helpers.rs` (1499), `aarch64.rs` (1497), `aarch64/packed.rs` (1498),
  `slots.rs` (1484), `build_inline_cfg.rs` (1482), `snapshot.rs` (1479). `from_static` goes in a
  new `snapshot_static.rs`.
- No new blocking check. AOT suites run async (`rules/RULES.md`: five blocking checks, 60 s).
- `rules/NOT-DOING.md` currently defers "replacing the C11 AOT backend before 1.0". Phases 0–4
  add an option without replacing anything. Phase 5 makes SSA the default only after the gate.
  It then records the scope trade, keeping `.ibx.ts` C11 leaves and taking an item off the
  doing-list.

## 6. Phases and gates

Every gate is an interleaved same-host A/B run (N ≥ 5) on Linux x86-64 *and* macOS arm64.

| Phase | Delivers | Gate to proceed |
|---|---|---|
| **P0** | §5.1 harness, true `bun compile` column | Baseline table recorded in this LLP |
| **P1** | §5.2, §5.3, function versions (§5.4) | `--aot=ssa` passes conformance, test262-core, real-libs, GC stress and step-fuel on both arches. No real app slower than the interpreter. |
| **P2** | §5.5, §5.6, §5.10, diamonds | Without any profile, `--aot=ssa` is within 1.3× of `--jit` on `mixHash` (6 ms), `S2a-split` (49 ms) and `spatial-delaunay-rbush` (46 ms), and adversarial facts stay green. **This is the go/no-go for the whole program.** |
| **P3** | §5.7 built-in summaries | 10-app total ≤ `--jit` total |
| **P4** | §5.8, loop versions | 10-app total within 1.5× of Bun JIT (299 ms on x86-64) |
| **P5** | §5.11, default switch, scope trade | Compile time ≤ 2 s for the largest real app. Binary ≤ 2× the current `ibex3-aot`. RSS ≤ the interpreter. No Hermes-bar regression (`rules/RULES.md`). |
| **P6** | §5.9 TS hints | Measurable gain over P5 on typed real apps, or the work is dropped |

If P2 misses its gate, stop. Record the result here and keep the parts that pay for themselves
regardless: P1 hygiene, the measurement column, and `ibex-link` feeding the C11 typed tier.

## 7. Alternatives considered

- **Feed `ibex-link` facts into the C11 emitter instead of `ibex-ssa`.** This gets Clang's
  optimiser, but keeps 15–25 s builds on large apps and Clang as a build dependency
  (LLP 0029 §7.2). It is still worth doing as a by-product, since the typed tier already
  consumes `closed_world` facts.
- **Training-run PGO only (`--pgo-feedback`).** It works today, but needs representative runs,
  and `PgoFeedback` stores no shape ids (`pgo_feedback.rs:7-9`). Bun deliberately avoided it. Kept
  as an optional extra input that Plan can merge.
- **Opt-in JIT everywhere.** Not legal on iOS, and it is excluded as a default by `NOT-DOING.md`.
- **Bun's fully static model (no interpreter fallback, extra-properties store).** It would let
  the binary drop `.ibc`, but costs code size and a second property-storage path. We can revisit
  it after P4 if versions cover most failure sites.

## 8. Open questions

1. Is a per-module layout table (§5.6) cheap enough on hot guards, or do we need
   registration-time shapes?
2. What threshold and granularity should function-version switching use: per function or per
   guard site? Does it need to be deterministic across runs for replay?
3. Should `ibex-link` run inside `ibex3c` only, or also in `ibex build` for stub-only binaries
   (facts unused), to warn about dynamic-code widening?
4. Link scalability: the largest real bundle (`prettier-format-js`) has many thousands of
   functions. Bun has no build cache. Should we cache Scan summaries by function hash?
5. In-process linker versus system linker for `ibex build --aot=ssa` (§5.11).
6. Interaction with snapshots (IBS0): can layout tables be prefilled from a boot snapshot?

## 9. References

- Bun, "How Bun's ahead-of-time compiler works", https://bun.com/bun-aot-how (fetched 2026-12-19)
- LLP 0029 §7.2–7.5 (SSA `.o` compile times, Arm A vs Arm B)
- LLP 0032 §2 (10-app scoreboard vs Bun 1.4.5)
- LLP 0024 §11–12 (typed tier, closed-world predictions, register entries)
