# LLP 0037: Static Whole-Program AOT (Bun-AOT-style compilation without a profile)

**Type:** RFC
**Status:** Draft
**Systems:** AOT, JIT (`crates/ibex-ssa`), Compiler, Bytecode, VM, Standalone, Benchmarks
**Author:** Charlie Cheever / Claude
**Implementer:** Charlie Cheever / Claude (branch `rfc/static-whole-program-aot`)
**Date:** 2026-12-19
**Revised:** 2026-12-19, after two blind panel passes (Astra, Fable, Neon; `llp/reviews/0037-rfc.p{1,2}.*`).
Only Stage A, Stage B and SSA correctness hygiene are authorised. Each stage has a time-based
gate. The C11 typed tier's failure model is adopted unchanged. A profile-fed build is the
first deliverable. Replacing the C11 backend is listed as follow-on work that needs the
`NOT-DOING.md` trade.
**Related:** LLP 0004, LLP 0005.006, LLP 0019, LLP 0019.003, LLP 0024, LLP 0029, LLP 0032

---

## 1. Summary

Bun now has a true ahead-of-time compiler (`bun compile`, experimental). It compiles the whole
program and its reachable npm code to machine code at build time. It uses no profile and no
runtime JIT. A whole-program analysis ("Link") chooses layouts, call targets and what to
speculate on.

Ibex has most of the ingredients:
- one verified `.ibc` per bundle
- built-ins frozen by default
- a C11 typed tier that already speculates on whole-program class facts and exits safely when
  they fail
- an SSA `.o` backend

Nobody has measured whether static analysis of type-erased bytecode can replace live feedback
on real npm code, or whether jitless execution has enough addressable time to make it worth
doing.

This RFC authorises three things, each dated and gated:

1. **Stage A** (§6) measures the gap that facts could close, with a stop condition.
2. **Stage B** (§7) compiles a profile-fed program and a Link-fed program through the same C11
   typed-tier pipeline, and gates on measured time.
3. **SSA hygiene** (§8) makes the retained `--aot=ssa` option correct on both architectures.

Everything else is listed in §9 as follow-on work that needs a dated revision after Stage B.
That includes `ibex-link` at full scope, SSA fact consumption, Clang-free packaging and the
C11 replacement. The C11 replacement also needs the `rules/NOT-DOING.md` scope trade up front.

## 2. Bun's design (reference, not the yardstick)

Source: bun.com/bun-aot-how (November 2026, marked experimental). It publishes no benchmarks,
and no Bun release we have pinned ships it. Bun reports roughly 40% less CPU and memory and
20% faster startup for Claude Code; that is unverified. Nothing here depends on those numbers.

| Aspect | Bun AOT |
|---|---|
| Pipeline | Source and TS go to its own SSA. Then Scan (per-function summaries), Link (interprocedural fixpoint), Plan, Walk, Emit |
| Type source | Static only. Checked TS types and inferred JS types choose speculation and never remove a check. |
| Unknown sites | Shared stubs with per-site caches. Code is never patched. |
| Guard failure | No exit. A generic diamond arm, a generic loop version, or a slow function version |
| Built-ins | Frozen. Writes to existing members throw. |
| Costs | No build cache, cold code is compiled too, no breakpoints, no cross-compilation |

Bun seeds speculation from checked TS types. Ibex's `.ibc` erases them (`ibex-compile/src/ts.rs:24-36`),
so Bun's result would not transfer even if verified.

## 3. Where Ibex is today

All file references are to `main` at `f70d0655`.

| Need | State | Evidence |
|---|---|---|
| Binding bar | Default C11 AOT beats pinned Hermes on 21/21 canonical workloads | LLP 0024 §2.2 |
| Jitless real-app speed | No 10-app total for C11 AOT. Partial numbers show it can lose to the interpreter (`css-linter-postcss` 56 ms against 49 ms). | LLP 0029 §7.3 |
| JIT real-app speed | 10 apps: `ibex3 --jit` 564 ms vs Bun 1.4.5 JIT 299 ms. That is JIT against JIT. No breakdown, and no warm number with compile time removed. | LLP 0032 §2 |
| Typed-tier facts | `closed_world.rs`: a class-bitmask fixpoint over fields, params, returns and globals, calls resolved by name. Only classic-script `C.prototype.m =` code with ≤ 30 classes, not ES `class` or ESM. | `closed_world.rs:76-537`, `typed_emit.rs:1096-1218` |
| Typed-tier entry | The first entry checks every global, class and method relied on and records witnesses. Later entries compare witnesses after checking that no prototype changed and no major collection ran. State is per VM and module instance. | LLP 0024 §11.1 |
| Typed-tier layouts | Learned from the first instance. Prototypes, frozen objects, dictionary-mode objects and unknown own properties never match. Setters and read-only properties on the chain are excluded. Shape families and differing inline capacity are handled. `ty_learn` verifies field order and prototype before latching. | LLP 0024 §11.2, `typed_runtime.c:625-655` |
| Typed-tier failure | A failed check writes interpreter-format frames and finishes in cold copies, innermost first. "Completed stores and fuel charges are final." Then a backoff: wait 16 fuel refills or 1,024 calls. Calls compare closure, module, function and argument count. | LLP 0024 §11.1, §11.5, §11.6 |
| SSA `.o` backend | Writers for ELF x86-64, ELF arm64 and Mach-O arm64. arm64 has never been linked or run. Compiles 108–150× faster than Clang on x86-64. | `driver_obj.rs:20-24`, `ssa_e2e.rs:169-268`, LLP 0029 §7.2 |
| SSA in AOT mode | `from_pgo` fills 2 of 23 snapshot fields. Most speculation is gated on `live_realm`. With no live feedback it runs at interpreter speed (`mixHash` 57 ms vs 56 ms), against 6 ms for `--jit`. Build errors are dropped silently. | `snapshot.rs:71-200`, `build_inline.rs:67-68`, `ibex-compiler-cli/src/main.rs:617` |
| Profile input | `PgoFeedback` records IC cardinality and monomorphic call edges, not shapes | `ibex-aot/src/pgo_feedback.rs:7-72` |
| Frozen built-ins | Lockdown on by default in every `VmConfig` | `vm_config.rs:113`, `lockdown.rs:430-501` |
| Trust | `ibex-aot` and `ibex-ssa` (and the code they emit) are outside the verified boundary | `TCB.md` §1 |

## 4. Problem and scope

The Hermes bar is met. This is a stretch program like LLP 0024. It aims at one unblock:
**faster real-app execution where no JIT is allowed**, meaning packaged CLIs and iOS. Boot
is a guard rail, not a goal: module init stays bytecode, and every gate must keep canonical
boot and execution at parity with pinned Hermes.

Clang-free builds are a second possible unblock. They belong to the C11 replacement (§9.3),
which `rules/NOT-DOING.md` defers, so this RFC does not pursue them.

**Authorised:** Stage A, Stage B and §8 hygiene, all inside options `NOT-DOING.md` retains.
**Not authorised:** §9. Any item there needs a dated revision of this LLP after Stage B. §9.3
also needs the scope trade, with a doing-list removal, made in the same change.

## 5. Decisions

1. **Predictions only.** No fact from Link or a profile removes a check. A fact chooses which
   guard to emit and which fast path follows it. Checks are removed only by proofs the typed
   tier and `ibex-ssa` already make inside a function. Letting Link remove checks would need
   its own RFC, TCB treatment, and a build where every removed check becomes a trapping
   assertion.
2. **Adopt the typed tier's failure model, unchanged** (LLP 0024 §11.1, §11.6). Entry checks
   with witnesses. Exits to cold copies, innermost first, with stores and fuel final. A
   deterministic backoff after a failed guard. Unpredicted sites stay in ordinary AOT code
   with its per-site caches. There are no inline diamonds and no loop-iteration restarts, so
   guards dominate what follows and can be hoisted. The model is implemented, fuel-correct and
   tested. Stage B measures it as it is.
3. **Descriptors carry facts across VMs. Binding stays inside one VM.**
   - **Descriptor contents.** A profile or Link emits *layout descriptors*: ordered atoms, the
     expected prototype (a descriptor, a typed-tier class, or a frozen intrinsic), and
     plain-writable-data requirements. They never carry shape ids.
   - **Binding.** A runtime shape is bound to a descriptor only through the typed tier's
     learning rules (§3), generalised from classes to descriptors. A mismatch leaves the
     descriptor unbound, and unbound means exit.
   - **What keeps a binding valid** is what keeps typed-tier state valid today:
     - Witnesses cover globals, methods and prototypes, re-checked at entry, together with
       `proto_mutation_epoch` and the no-major-GC check.
     - A shape-table sweep or rewind (`shape_generation`) clears the descriptor bindings.
     - Calls compare the closure itself, not only its `fn_id`, so captured environments
       are covered.
     - Hoisted guards are not carried across calls that can run user code.

   The binder is part of the AOT runtime and sits with it outside the verified boundary.
   `TCB.md`'s AOT entry names it when it lands.
4. **Fuel invariant.** Every path charges exactly what the interpreter charges for the same
   bytecode at the same points. Decision 2 already provides this. Any later change that replays
   work must prove it, using bit-identical `--step-fuel` at arbitrary budgets.
5. **Lockdown is a precondition** for facts about built-ins. With `--no-lockdown`, intrinsics
   are unknown.
6. **Analyse `.ibc`.** Every host already produces one verified bundle.

## 6. Stage A — measure, with a stop (by 2026-12-23)

- **Configurations** in `bench/run.mjs` and `bench/real-apps.mjs`:
  - interpreter
  - C11 `ibex3-aot`, default and `--aot-select auto`
  - `--jit`, with warm execution reported with compile time removed
  - Bun JIT
  - pinned Hermes: the canonical 21 workloads, and the real apps where it runs

  `bun compile` is added when a pinned release ships it, and is off the critical path.
- **Hosts:** Linux x86-64 and macOS arm64, interleaved, N ≥ 5. Record boot, warm execution,
  RSS, binary size and compile time.
- **Jitless and long-running workloads:** the jitless arm64 mobile suite
  (`bench/jitless-arm-mobile.md`), plus one long-running app loop (≥ 5 s), so the iOS case
  has numbers.
- **Attribution**, with `bench/attribution.mjs` and the profiler, of the best jitless
  configuration per app. Split it into module init, interpreted bytecode, compiled code by
  operation class (property access, calls, arithmetic, element access), built-ins, and GC.
- **Explain every app where C11 AOT loses to the interpreter.** Fixes there are ordinary AOT
  work and land under their own LLPs.

Definitions used by every later gate:
- **J** is the best jitless 10-app total, the best configuration per app.
- **W** is the warm `--jit` 10-app total with compile time removed. It approximates what this
  backend family reaches with live feedback.
- The gap is **G = J − W**. **A** is the share of J that attribution assigns to
  fact-addressable operations.

**Stop** Stage B if G < 15% of J, or A < 30%. Record the numbers here and stop. Otherwise
choose the first opportunity class for E1 from the attribution, for example property access
on ES-class instances.

## 7. Stage B — measure the design, in time (by 2027-01-08)

Every experiment compiles through the same pipeline: C11 typed tier, Decision 2 failure model,
Decision 3 descriptors. Each uses the same `--aot-text-budget-kb` and runs on inputs held out
from any training run. Each covers only the opportunity class Stage A chose, which bounds the
work.

- **Z (zero facts):** current C11 AOT. This is the floor.
- **E0 (local control):** descriptors inferred inside one function only.
- **E1 (profile-fed):** one training run per app records per-site descriptors, call targets
  and element and number kinds. That replaces the shape-free `PgoFeedback`. If Stage B passes,
  E1 ships as `--aot-feedback` descriptors, Track F's first deliverable. An unrepresentative
  profile costs speed, never correctness (Decision 1).
- **E2 (Link-fed, profile-free):** a prototype Scan/Link over `.ibc` emits the same descriptor
  format. It covers:
  - 0-CFA with closure-identity sets, with 1-CFA on small helpers where E2's own diagnostics
    show visitors collapsing
  - structural grouping
  - number and element kinds
  - widening on computed-key writes, `delete`, `defineProperty`, `__proto__`, unknown natives,
    callback-invoking intrinsics, and reachable `eval`/`Function`

  A profile-free planner picks sites by static position (loop and call depth).

**Gate** (per host, as shares of the Stage A gap G):

| Result | Decision |
|---|---|
| E1 closes ≥ 40% of G, no app slower than Z, canonical Hermes parity holds | E1 proceeds as a deliverable in a dated revision |
| Additionally, E2 retains ≥ 60% of E1's gain, beats E0 by ≥ 10% of G, and no app is slower than Z | Link proceeds (§9.1) in a dated revision |
| E1 < 15% of G | Stop the facts program. Record why here. |
| Anything else | Bring the numbers to the user: E1 only, TS hints (§9.4), or stop |

## 8. SSA hygiene (by 2027-01-08; self-justifying)

These only make the option `NOT-DOING.md` retains correct and visible. They add no capability.
- Link and run Mach-O and ELF arm64 `--aot=ssa` objects in a test, and pin `aarch64_jscvt` to
  the target CPU (`lib.rs:69`).
- Report refused functions (`BuildError`, `declined_ops`) instead of dropping them
  (`main.rs:617`).
- Run `conformance`, `test262-core`, `real-libs`, `IBEX_GC_STRESS=1` and bit-identical
  `--step-fuel` under `--aot=ssa` as async suites. Add no blocking check.

## 9. Follow-on work (inventory, not authorised)

This is everything a Bun-equivalent Ibex AOT would need beyond Stages A and B. Each item needs
a dated revision of this LLP, gated on Stage B's numbers.

### 9.1 `crates/ibex-link` at full scope (Track F)
- **Scan**, per function and in parallel: allocations, reads and writes by atom, calls with
  callee values, returns, cell, upvalue, global and export-slot flows, and escapes.
- **Link**: closure identity through export cells, upvalues and globals. Methods resolved
  through descriptor → prototype chain (ES `class` and `C.prototype.m = f`). Param and return
  facts propagated by SCC. Field kinds. Once-written constants, as guarded predictions.
- **Plan**: static-position frequency, run-once init kept as bytecode, text budgets, and
  optional merging of E1 profiles.
- **Built-in summaries** for frozen intrinsics: effects, result kind, and whether a call
  allocates or invokes callbacks.
- **Escapes**: dynamic code, addons, FFI, and host-declared embedder entry points, whose
  arguments are `Any`.
- The typed tier reads `ibex-link` output in place of `closed_world.rs`. That removes the
  30-class and classic-script limits.
- Scan summaries cached by function content hash.

### 9.2 SSA as a fact consumer
- `FeedbackSnapshot::from_static`, after auditing each `live_realm` gate and snapshot field for
  whether it relies on heap identity or only on a type fact.
- The typed tier's failure model ported to `ibex-ssa`: multi-frame `DeoptState`, cold
  continuation, backoff.
- Calls without the JIT feature: direct stubs, prepared-frame entry (LLP 0032.002), and
  register entries matching C11 ABI 10.
- Generic lowering of `PutGlobalById`, `Throw`, `Delete*`, `NewObjectWithProto`,
  `NewRestArray` and `UShr`.
- Honour `--aot-select` and the text budget on the SSA path.
- Split files at the cap first: `build.rs`, `build_inline_helpers.rs`, `aarch64.rs`,
  `aarch64/packed.rs`, `slots.rs`, `build_inline_cfg.rs` and `snapshot.rs`.

### 9.3 Replacing the C11 backend (needs the `NOT-DOING.md` trade first)
- SSA reaching parity with C11 plus facts on real apps, on both architectures.
- `ibex build --aot=ssa` with an in-process or system linker. Through system `cc`, a C
  compiler is still needed. `ibex-standalone-aot-rt` stub installation. iOS Mach-O through
  Xcode with signing. Clang is present under Xcode anyway, which weakens the Clang-free case
  on iOS.
- One fact consumer at the end, not two. C11's typed tier retires, or SSA never consumes
  facts.

### 9.4 TypeScript hints
- A `.ibc` trailing section (a new flag bit plus a verifier change) carrying declared types as
  speculation seeds. Pursue it only if E2 falls short on typed apps.

## 10. Verification

- **`IBEX_AOT_LIE=<seed>`** corrupts descriptors and predictions at build time, so bind-time
  rejection is exercised and every suite still passes bit-identically.
- **Mutate-after-bind tests**, so runtime invalidation is exercised:
  - replace or delete a user prototype method
  - add an accessor on a user prototype
  - `setPrototypeOf` on a prototype
  - two closures with the same `fn_id` but different environments
  - shape-table sweep and shape-id reuse
  - more than 4 shapes per descriptor
  - an atypical first instance
  - two VMs in one process
- **Fuel:** `--step-fuel` at small prime budgets across every exit, bit-identical to the
  interpreter.
- `IBEX_GC_STRESS=1` and the existing typed-tier tests extended to descriptor-bound classes.

## 11. Alternatives considered

- **Bun's no-exit model** (diamonds, loop versions, extra-properties store). Diamonds break
  guard dominance in an SSA design unless loop versions are added too. The typed tier's exit
  and backoff model already works.
- **Building Link straight into `ibex-ssa`.** It couples two unproven bets and grows files
  already at the cap. It is now §9.2, after Stage B.
- **Opt-in JIT everywhere.** Not legal on iOS, and excluded as a default.
- **Link proofs that remove guards.** Deferred (Decision 1).

## 12. Open questions

1. Does the typed tier's backoff need tuning for static predictions, which may be wrong more
   often than learned ones? Stage B measures exit rates.
2. Should descriptor bindings live in the typed tier's static per-VM state or in VM-owned
   tables? That depends on the multi-VM test.
3. Can boot snapshots (IBS0) prebind descriptors?

## 13. Review history

- **Pass 1** (2026-12-19; Astra 0.93 proceed with changes, Fable 0.75 proceed with changes,
  Neon 0.85 do not proceed). Agreed concerns:
  - Bun was the yardstick instead of the Hermes bar and C11.
  - The go/no-go used kernels only.
  - Learned shape ids could validate a wrong layout.
  - Proofs and predictions were mixed.
  - Fallbacks were per function and ran at interpreter speed.

  The "no implementer" flag came from packet redaction.
- **Pass 2** (2026-12-19; all proceed with changes: Astra 0.94, Fable 0.8, Neon 0.85).
  Agreed concerns:
  - Stage A had no stop.
  - Stage B gated on precision, not time.
  - Per-site diamonds contradicted guard hoisting, and the design was unproven.
  - No rule said what invalidates a binding after it is made.
  - Track S was the deferred C11 replacement without the trade.
  - Stage C was undated.

  Single-seat concerns accepted:
  - PGO as the first deliverable (Fable, Neon).
  - Held-out inputs and equal budgets (Astra).
  - A local-inference control (Astra).
  - A long-running workload (Fable).
  - Explain C11-vs-interpreter losses first (Neon).

  Checking the code showed that the typed tier already implements the failure and
  invalidation model the reviewers asked for (LLP 0024 §11.1–11.6), so Decision 2 adopts it.
  Two passes is the panel limit.

## 14. References

- Bun, "How Bun's ahead-of-time compiler works", https://bun.com/bun-aot-how (fetched 2026-12-19)
- LLP 0024 §2.2, §11–12; LLP 0029 §7.2–7.5; LLP 0032 §2
