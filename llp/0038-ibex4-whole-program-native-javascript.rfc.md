# LLP 0038: Ibex4, a whole-program native JavaScript system

**Type:** RFC
**Status:** Accepted (Charlie Cheever, 2026-12-21). Stopped on 2026-12-26 ([section 15](#15-decisions)).
**Systems:** Compiler, AOT, VM, Heap, GC, Seam, Capabilities, Standalone
**Author:** Claude, for Charlie Cheever
**Implementer:** Claude, starting 2026-12-21. Others may build it too ([section 13.1](#131-building-it-more-than-once)).
**Date:** 2026-12-21
**Revised:** 2026-12-21 with the owner's decisions ([section 15](#15-decisions)). 2026-12-22 with what the
first build changed and measured ([section 13.2](#132-where-stage-0-stands)). 2026-12-26 with the results
of stage 1 ([section 13.3](#133-where-stage-1-stands)) and the decision to stop.
**Related:** LLP 0004, LLP 0006.005, LLP 0007, LLP 0037, LLP 0037.000.000, LLP 0038.000, LLP 0038.001, LLP 0038.002

## 1. Summary

**Goal.** Run ordinary JavaScript and TypeScript applications at least 1.2 times as fast as Bun 1.5's
ahead-of-time output, which is 0.83× the time. Keep the three things that make Ibex worth having:
close interop with Rust and similar languages, small binaries, and capability security.

**Design.** Six decisions carry it:

1. **Native code is the program.** It doesn't mirror, count for or exit to an interpreter.
2. **Every property name has one home.** Reads stay fast even when the compiler can't prove what an
   object is.
3. **Objects never move while code runs.** Rust can hold plain references to them.
4. **Security rules are compiler facts.** Frozen intrinsics and lexical capabilities remove checks
   that other engines must keep.
5. **Rust and JavaScript share one memory.** They use the same layouts and call each other directly.
6. **We emit the machine code ourselves.** Calls, frames, exceptions and registers are ours to
   design.

**Forecast.** My central estimate is 0.82× Bun's time, with a range of 0.69–0.95×. That meets the
goal with almost no margin. So the first application stage is a slice of three that can fail cheaply
([section 13](#13-stages-and-gates)).

This replaces an earlier Ibex4 plan, LLP 0037.000.000. [Section 16](#16-what-came-from-llp-0037000000)
lists what it took from there. Three papers hold the evidence:

- [LLP 0038.000](0038.000-why-bun-aot-beats-ibex-aot.research.md): why Bun's compiled code is faster
- [LLP 0038.001](0038.001-where-bun-aot-can-be-beaten.research.md): where Bun can be beaten, tested
  with prototypes
- [LLP 0038.002](0038.002-does-llvm-limit-ibex4-speed.research.md): whether LLVM limits how fast
  Ibex4 can be

"Measured" below means measured in those papers. Everything else is a design claim.

## 2. Targets

| | Ibex3 today | Bun 1.5 | Ibex4 target |
|---|---:|---:|---:|
| Ten applications, warm, geometric mean | 3.9× (2.6× trained) | 1.0× | **≤ 0.83×** |
| Slowest single application | 6.7× | 1.0× | ≤ 1.0× |
| First five runs, geometric mean | 4.5× | 1.0× | ≤ 0.83× |
| Peak memory, geometric mean | 0.58× | 1.0× | ≤ 0.6× |
| Hello world, on disk | 3.6 MB | 19.5 MB trimmed | ≤ 3.6 MB |
| Size added by compiling Prettier | 19.3 MB | 13.7 MB | ≤ 7 MB |
| Startup, CPU cycles | 7.6 million | 26.4 million | ≤ 7.6 million |
| Rust reads 10,000 small objects | 74 µs | | ≤ 20 µs |
| Capability guarantees of LLP 0006.005 | all | none | all |

Ibex3 figures are for the default C11 backend. "Trained" means the project's best builds, tuned for
each application on its own profile. The code size target rests on one function, where the
prototype was 3.3 times denser than Bun's code (680 bytes against 2,268).

## 3. What gets compiled

`ibex build` takes entry points, a lockfile and a capability policy. It produces an executable, or
a library with a header for embedding. Every module is known at build time. The language is what Ibex3
supports today, judged by the same test262 set.

Code that arrives later runs in a small interpreter for verified bytecode. It uses the native
calling convention and object layouts, so native code can't tell which kind of function it calls.
It is linked only when an application needs it. There are two profiles:

| | Sealed | Updatable |
|---|---|---|
| For | CLIs, servers, desktop | Exact3 on iOS and Android |
| New code after build | none, or `eval` where policy allows | signed, verified bytecode |
| Whole-program facts | used freely | recorded per function |
| When an update breaks a fact | can't happen | affected functions run as bytecode |
| Extra cost | none | an indirect call between update units |

Performance targets apply to the sealed profile. The updatable profile keeps the budget in
`RULES.md`: no slower than Hermes.

## 4. Values and objects

### 4.1 Values

- **A value of unknown type** is 64 bits: a plain double, a tagged 32-bit integer, or a tagged
  32-bit heap reference.
- **A value of known type** has no tag: `f64`, `i32`, `bool`, or a 32-bit reference. This holds in
  registers, in arguments and return values, and in object fields.

An integer that overflows continues as a double. That is a representation change, not an exit.

### 4.2 Every name has a home

The compiler sees every property name in the program. It assigns each name a **home**: an offset
and a storage type. Names used together in one object get different homes. This is graph
coloring, weighted by how often each name is used.

Each shape has a table listing which name occupies each offset. A read of `x.start` then takes one
of four forms:

| What the compiler knows | Code | Time per node |
|---|---|---:|
| The exact layout | load | 1.9 ns |
| The object belongs to a known family | compare shape family, load | 2.0 ns |
| Nothing | check the home table, load | 2.7 ns |
| The name isn't at its home | shared lookup table | about 7 ns |

The times are measured on a walk with five reads and two calls per node. Bun's equivalents are 1.8
ns with a proof, where it also inlines the leaf case, and 4.1–4.3 without.

This has useful consequences:

- **No inline caches.** There is no per-site state to fill, miss or patch, and startup is as fast
  as warm code.
- **A missing property is fast.** Each shape records whether its table lists everything the object
  has. If it does and the home holds another name, the property is absent.
- **`JSON.parse` results are ordinary.** They use the same homes, so parsed data reads as fast as
  the program's own objects. Bun's documentation advises copying it instead.
- **Dynamic code hurts only what it touches.** A computed write or `delete` changes that object's
  shape. Other objects, and the compiled code, stay as they were.

**Homes hold up in real programs, at a cost in memory.** I assigned homes from source code alone, then
scored them on recorded runs ([details](0038.001-where-bun-aot-can-be-beaten.research.md#do-real-programs-fit)):

| | Reads at home | Worst program | Larger objects |
|---|---:|---:|---:|
| The ten applications | 96% | 92% | 11% |
| Six programs the method had never seen | 92% | 83% | 15% |

The worst was the TypeScript compiler. A field stays away from home if its home would waste more than
16 bytes.

**Methods** are on the prototype, which is part of the shape. Where the class isn't certain, a call
compares that prototype with the few that the compiler knows, and calls the method directly. It
doesn't matter how many shapes the class has. Programs that change a built-in prototype are refused.

**Surprises.** If a field typed `i32` receives a string, that object switches to a shape that
stores the field away from home. The program stays correct, and only that object gets slower.

**Unusual objects** have no homes: proxies, and objects with very many or computed keys. Their reads go
straight to the general path. If the compiler sees that an object is filled under computed keys, it's an
ordered hash table from the start, which compiled code searches itself. A getter or setter that the
compiler can identify is called directly.

**Private names** (`#x`) and `Symbol.iterator` are names that no text equals. They have homes like any
other.

### 4.3 Arrays

An array is a 16-byte object pointing at its elements. Elements are stored as `f64`, `i32`, 32-bit
references or untyped values. A read checks the kind and the bounds, and tests for holes unless the
compiler has ruled them out. A frozen array has an object attached that says so. Compiled code looks
for one only where an array may be frozen, so other programs pay nothing.

### 4.4 Strings

Strings take 13% of Bun's time, and up to 31% in one application. Six measures address that:

- **Atoms.** Constant strings and property names have a number. Comparing two atoms compares
  numbers, and a `switch` on atoms is a jump table.
- **Short comparisons inline.** A dynamic string is compared with a constant by length and first
  eight bytes before anything is called.
- **Borrowed slices.** A slice that doesn't outlive its source is a pointer and a length. Measured
  on a tokenizer: 0.59× Bun's time, or 0.80× when every slice is copied. So far this covers slices
  that are only compared or measured, and the groups of a match that are only read.
- **Builders.** `out += piece` in a loop appends to one growing buffer when nothing else sees the
  intermediate strings. Otherwise it builds a rope, as today.
- **Short texts in registers.** `${x},${y}` with up to 15 characters is put together in two registers. It
  becomes an object only where something needs one, which a lookup that finds its key doesn't. Made by
  calls, such texts were 9–13 times slower than in Bun.
- **Shared ends.** The rest of a long string refers to the original's characters if it's at least an
  eighth as long. Cutting pieces off the front would copy everything each time otherwise.

## 5. Memory

The heap is a 4 GB cage with 32-bit references, as in Ibex3. The collector is new:

- **Non-moving and generational.** New objects are bump-allocated into free 256-byte lines.
  Survivors stay where they are and count as old. A minor collection visits only new objects and
  old ones that were written to.
- **Conservative on the stack, exact in the heap.** A word on the native stack that could be a
  reference keeps its object alive. Compiled code records nothing about where its references are.
- **Exact between turns.** When the stack is empty, collection is precise. `WeakRef` clearing and
  snapshots stay deterministic, as LLP 0006.005 requires.
- **Adaptive.** 4–32 MB of allocation between collections, less on phones.

Measured against Bun: 0.88× on record allocation and 0.96× on short-lived trees, at 8 MB. The
non-moving prototype beat a copying one on both.

**The cost** is locality. A copying collector put a large syntax tree in visiting order and walked
it 15% faster. Ibex4 may therefore compact between turns, when no native frame or Rust scope can
hold a reference.

**Not built yet:** exact collection between turns, and compaction.

**One hazard needs a rule.** An optimizer may keep only a pointer past the end of an object and drop
the original. The compiler must keep the original reference alive across every call that can
collect. Tests run every build with a collection at each opportunity.

## 6. Running code

| Concern | Ibex3 AOT | Ibex4 |
|---|---|---|
| Arguments | guest register file in memory | machine registers, untagged when the type is known |
| Frames | a 64-byte `CallFrame` beside the native one | the native frame |
| Exceptions | status code, then state reloads | nothing until one is thrown, then a table finds the handler |
| Interrupts | fuel count on calls and loops | one load and branch per turn, none in loops that count to an end |
| Stack depth | counter, limited to 256 | stack-pointer check, only on recursion and unknown calls |
| Failed assumption | exit, or slow helper with reloads | general code for that operation, then continue |

- **Function entries.** Each function has one general entry, plus typed entries where they pay.
- **Metering.** Exact fuel is a build option (`--meter`) for hosts that need deterministic limits.
  Wall-clock limits, cancellation and memory limits are always on and use the loop check.
- **Pausing.** Guest code runs on its own native stack. Pausing switches stacks and leaves the
  frames as they are.
- **Async functions and generators.** These become state machines that save only live, typed
  variables. When the compiler sees both producer and consumer, it removes the state machine. Bun
  does this already, so Ibex4 must match it. A function that is awaited at once goes on without a
  trip through the queue if nothing else is waiting there, because then nobody can tell.
- **Stack traces.** These come from a table that maps return addresses to source positions, which
  costs nothing until an error is created.

## 7. The compiler

```
 Oxc parse → link modules → seal → follow values → assign homes and signatures
           → optimize → our own machine code → link with the Rust runtime and app crates
```

- **Seal.** Bind intrinsics and capabilities, and remove unreachable code.
- **Follow values.** Track which objects, functions and numbers can reach each site, across the
  whole program.
- **Three kinds of evidence.** *Proven* facts remove checks. *Predicted* facts choose the fast path
  and keep a check; TypeScript types and profiles are only ever predictions. *Unknown* uses homes.
- **Optimize.** Inline, remove allocations that don't escape, fuse array callbacks, borrow slices,
  and lower generators.
- **Size budget.** Hot code is optimized for speed and most code for size. Code that runs once,
  such as module setup, is evaluated at build time where possible
  ([section 11](#11-size-and-startup)).

**When types can't be told apart.** Making objects of a class from parsed JSON, as PostCSS's `fromJSON`
does, would let any value into any property. If the analysis fails because of that, it assumes that the text
holds only what the program itself puts into such objects. The runtime checks each one, and the program
stops if that's wrong. The build prints a note with the line.

**Performance must not depend on proofs.** In the ten applications Bun looks up 44% of property
sites by name, and can't prove 51% of call sites. In Bun, a proof saves over half the time of the
small walk above. Here it should save about a quarter.

### 7.1 Machine code: our own

The owner chose our own emitter over LLVM on 2026-12-21, for control.
[LLP 0038.002](0038.002-does-llvm-limit-ibex4-speed.research.md) found that better instructions alone
would gain only 1–4%. The case rests on what control allows:

- **Exceptions are free until thrown.** A table maps each return address to its handler, so calls
  need no error check. The same table gives stack traces.
- **Calls fit the callee.** Values travel in registers by type. Callees compile first, so a caller
  knows which registers a call will overwrite and saves only those.
- **Frames exist only where needed.** Simple cases return before one is built. In the paper's largest
  kernel that was worth 15%.
- **The heap base and allocation pointer keep their own registers.**
- **Builds are fast.** Bun's take about a second. If ours do too, development and release can use one
  compiler, with no separate mode to keep in step.

**What it costs:**

- **Rust no longer inlines into JavaScript.** Calling a small Rust function costs a call. A function
  that must inline should be written in TypeScript.
- **We maintain the hard parts:** register allocation, instruction selection, vector loops, and an
  encoder for each processor.
- **x86-64 needs its own back half.** It starts once arm64 passes stage 1.

**The yardstick.** `bench/ibex4` has kernels in hand-tuned C and assembly. Compiled JavaScript should
come within 10% of them. A bigger gap is a compiler bug to explain, not a limit to accept.

### 7.2 Rules for the optimizer

Most of these come from LLP 0037.000.000:

- **Know the prize first.** Before building an optimization, measure the share `f` of application time
  it can reach. Making that `s` times as fast saves at most `f × (1 − 1/s)`. If that's small, build
  something else.
- **Track effects.** Every function has a summary of what it reads, writes, allocates and throws, and
  whether it calls unknown code. A value read from memory is reused only if nothing on any path
  between could have changed it. Unknown code can change anything reachable.
- **Do effects once, in order.** A getter or callback never runs twice because of an optimization.
- **Keep identity.** An allocation may be removed only if nothing can tell. If an object is needed
  later, it is created once.
- **Every pass has an off switch.** Report its gain against the same build without it.
- **No special cases for benchmarks.** Nothing may depend on an application's name or source text.
- **Check the compiler's work.** Test builds verify the intermediate form after every pass, and verify
  after register allocation that each use reads the right value.

## 8. Built-ins

Simple ones, such as array callbacks, are written in JavaScript. Each call gets its own copy, which is
typed and inlined. The rest are Rust. A built-in is linked only if the program can reach it.

**Regular expressions** that are known at build time become machine code, which goes back by jumping.
An interpreter runs the others, as well as backreferences, and patterns with the `u` or `v` flag on text
with characters beyond Latin-1.

## 9. Capability security

LLP 0006.005 stays in force: no ambient authority, frozen intrinsics, per-package lexical
capabilities, revocable `HostCap`s. Native code changes how some of it is enforced:

| Guarantee | How Ibex4 enforces it |
|---|---|
| Packages get only granted capabilities | Bound at link time. Host functions nobody was granted aren't in the binary. |
| Revocation is immediate | Each capability call compares an epoch before running, and hosts check again before committing a side effect. |
| Guest code stays in the cage | Heap addresses are the cage base plus a 32-bit offset. Host memory is reached only through the external pointer table. |
| Guest data can't redirect control | Objects hold function numbers, not code addresses. The table is outside the cage and read-only. |
| Updates are untrusted | They arrive as bytecode and pass the existing verifier. |

**Security pays for speed.** Because intrinsics are frozen and `globalThis` holds no authority,
`Math.max` and `Array.prototype.map` are constants. Ibex4 needs no code to watch for someone
replacing them.

**A new build artifact.** The compiler can list every host function each package can reach. That
makes an authority change visible in review.

**What gets weaker.** Ibex3's proofs cover the interpreter, and its AOT output is already outside
them. Making native code the main path means more users rely on unproven compiled code. Our own
emitter adds to that, because a bug in it is a security bug. The emitter, its register allocator and
the collector are what need new assurance, and [section 12](#12-correctness) aims at them.

## 10. Rust and other languages

JavaScript objects and Rust structs share a layout:

```rust
#[ibex::class]
struct Row { x: f64, y: f64, id: i32 }

#[ibex::export(cap = "app:scoring")]
fn weigh(row: &Row) -> f64 { row.x.get() * 2.0 + row.y.get() }  // fields become Cells: JS can write them
```

```ts
import { Row, weigh } from "app:scoring";
let total = 0;
for (const row of rows) total += weigh(row);   // typed, called directly, still revocable
```

A layout declared in Rust fixes its names' homes first, and the program's other names work around
them. Rust can call exported JavaScript functions through typed signatures that return `Result`.

Rust's borrow checker enforces the memory rules at compile time:

| Rust code | Result |
|---|---|
| Borrow a `&Row` while nothing can collect | allowed, no cost |
| Root an object in a scope, then use it across calls into JavaScript | allowed, one push per root |
| Keep an unrooted reference across an allocation or a JavaScript call | doesn't compile |
| Store an unrooted handle in a `Vec`, a `static` or another thread | doesn't compile |

I tested each row on a prototype of the API. The second row depends on objects not moving.

**Other languages** get a generated C header with the same layouts and typed entry points. C, C++,
Swift and Zig can use it, but without the borrow checker, so they get rooted handles only.

**What stays.** LLP 0007's law was "never alias a moving GC heap across languages". This heap
doesn't move, so references within a turn become safe. Nothing may be kept across turns, so
`SharedBytes`, `TypedSlab`, `FrameBuffer` and `OpaqueHandle` remain the way to share for longer.

## 11. Size and startup

- **Build-time setup.** Module code that uses no capability runs during the build. The resulting
  heap is mapped at startup. References are cage offsets, so nothing needs relocating.
- **Smaller output.** There are no inline caches, exit maps, stack maps or guest frame metadata. The
  interpreter is linked only on demand.
- **Risk.** Inlining and typed entries duplicate code. The build enforces a size budget and reports
  what used it.

## 12. Correctness

Each program is built several ways, and all must behave identically:

1. as normally compiled
2. with type annotations erased
3. with a third of predictions forced to fail
4. with every proof checked at run time
5. with homes shuffled

Bun's CI runs [the first four on 23,244 programs](https://bun.com/blog/bun-v1.5), and the method suits
this design. Shuffling homes catches code that assumes an offset it didn't check. Added to that are
test262, differential runs against Ibex3 and Bun, and collection at every opportunity. The full set
runs nightly, because `NOT-DOING.md` rules out blocking checks over 60 seconds.

**What runs now.** The compiler doesn't use annotations or predictions yet, so the second and third have
nothing to test. Shuffled homes aren't built yet. `cargo test` in `crates/ibex4` runs every program five
ways and compares each with Node: as usual, collecting at every allocation, checking the whole heap at
every collection, with all optimizations off, and with every type checked while the program runs.

**Planted faults** show that the tests can catch what they claim to. `tests/faults.mjs` breaks the
compiler or the runtime in one place at a time: it drops a write barrier, skips a root, swaps two
registers or repeats an effect. Each one must make a test fail.

**Tests aren't enough.** Random programs compared with Node, and small ordinary programs that the compiler
had never seen, found most of the wrong answers in the first build.

## 13. Stages and gates

Each stage ends with a measurement that can stop the project. Three rules, taken from LLP
0037.000.000, apply to every gate: hold back fresh inputs until the compiler is frozen, run at least
20 paired rounds and report 95% intervals, and measure macOS arm64 and Linux x86-64 separately. My
evidence comes from one M1 Max. Builds without profiles are the ones that count.

| Stage | Build | Continue only if |
|---|---|---|
| 0. First light | The whole pipeline on `bench/ibex4`'s kernels, on arm64 | Same answers as Node. Faster than Bun by geometric mean, and within 10% of the hand-tuned C. |
| 1. Slice | Spatial, PostCSS and Hono, correct, with homes, the new collector and our emitter. General paths may be slow. | Each ≤ 0.95× Bun, geometric mean ≤ 0.85× |
| 2. Ten applications | The language features they use, plus strings, async and JSON, and x86-64 | Geometric mean ≤ 0.83×, none above 1.0×, memory and size on target |
| 3. Whole language | test262 parity with Ibex3, the five builds, the Rust API | No regression against stage 2 |
| 4. Exact3 | Updatable profile, iOS and Android, LLP 0006.005 tests | No slower than Hermes. Then delete the C11 JavaScript backend. |

Stage 0 tests the emitter, homes and the collector together on programs that already have a known
best time. The slice covers the three ways this can fail. Spatial leaves the least room, PostCSS is
strings and varied objects, and Hono is mostly property lookups. If it misses its gate after three
rounds of fixes, stop, and keep the parts that help Ibex3 anyway: homes, atoms and the collector.

**Programs it can't compile yet are refused at build time.** Until stage 3, an unsupported feature is
an error that names the line. If only some values that reach a line lack something, the program stops
when one does, and can't catch that. It never becomes a wrong answer.

### 13.1 Building it more than once

Astra and Neon may build this RFC too. For the results to compare:

- Each builder has a worktree and a branch, `ibex4/<name>`, and puts all its code in `crates/ibex4`.
- Every version has the same command: `ibex4 build app.mjs -o app`.
- `bench/ibex4/run.sh race` judges them all, with the same inputs on the same machine.
- Nobody reads another version until both have been measured at the same stage.
- A change to this RFC applies to everyone.

### 13.2 Where stage 0 stands

Measured on 2026-12-22 on one M1 Max that other work kept busy, against Bun 1.5.0's `--compile --aot`.
Every figure is our time divided by Bun's: the geometric mean over programs, after 200 ms of warm-up for
the sets of small programs.

| Programs | Median of 20 paired rounds [95%] | Fastest rounds |
|---|---:|---:|
| `kernels.mjs`, which the compiler was tuned on | 0.63 [0.62, 0.64] | 0.64 |
| `dynamic.mjs`, likewise | 0.46 [0.46, 0.46] | 0.46 |
| **22 unseen programs, compiler frozen first** | **0.77 [0.70, 0.81]** | **0.83** |
| 113 programs in five sets, after work on them | 0.60–0.81 | 0.66–0.84 |
| Async code | 1.10 [1.10, 1.10] | 1.10 |

**Read the fastest rounds.** On a busy machine a process sometimes runs on a slow core, which moves the
medians. So small unseen programs just reach the goal's 0.83. No application had been tried then.

**Unseen programs used to be much worse.** At first contact, my own four sets took 2.11, 1.30, 1.40 and
0.90 times as long as in Bun. A set by an agent that didn't know the compiler took 1.62 times as long. It
had one wrong answer, and two programs that took 392 and 18 times as long. The 22 above are the next such
set, which had neither.

**Against the gate.** Every kernel gives Node's answers, and the mean is below Bun's. Against the
hand-tuned C the kernels take 0.58–0.99 times as long. Only a C tokenizer that points into its input
instead of making strings is further ahead, at 1.24.

**What it refuses.** Of the 48 programs in the last two sets, 8 don't compile: two each for `Date`,
`BigInt` and async generators, one for `DataView`, and one for a Unicode property in a pattern. A program
is one file without imports, and its classes are at the top level.

**Wrong answers.** After the freeze, random programs found one more, about properties that an error loses
and gets back. About 7,000 small cases on the presence and order of properties, written because of it,
found two more. Then about 75,000 cases put some 60 kinds of values into 543 forms of expressions, and
compared results, side effects and turns of the job queue with Node. They found about 15 wrong results,
most of them about the order of side effects or a missing exception, and five stops with an internal
error. All are fixed. Two differences are left on purpose: `sort` without a function converts each element
once, and messages name a function instead of quoting its source.

**Size, startup and memory.** Hello world is 0.31 MB against Bun's 53 MB, and starts in 5.1 million
cycles against 26.4 million. Peak memory is 0.38–0.93× Bun's on four sets, 0.67× on average, which misses
the target of 0.6×. Building takes 0.6–1.6 times Bun's CPU time, about a second at most.

**Work that grows faster than its input** doesn't show in small programs. So 143 operations on text,
arrays and tables were also timed at three sizes, up to 64 times as large as the smallest.

**Not built:** annotations and profiles, modules, x86-64, and the parts of the collector that
[section 5](#5-memory) names.

### 13.3 Where stage 1 stands

Measured on 2026-12-26 on the same M1 Max, still busy, against Bun's canary `f4d77acea`. The three rounds
of fixes are used up. After the third the compiler was frozen. Only then were fresh inputs made for the
three applications, and nine new programs opened. An agent that didn't know the compiler had written those
with the same three libraries. Figures are our time divided by Bun's over the last 10 of 30 calls, in 32
paired rounds, as geometric means over the programs. The last column takes each of those calls at its
fastest over all rounds.

| Programs | Hono | PostCSS | Spatial | Mean [95%] | Mean of fastest calls |
|---|---:|---:|---:|---:|---:|
| The gate | 0.95 | 0.95 | 0.95 | 0.85 | |
| The applications as given | 0.47 | 0.34 | 0.83 | 0.51 | 0.67 |
| **With three fresh inputs each** | 0.64 | 0.63 | 0.62 | **0.63 [0.54, 0.69]** | **0.77** |
| Nine new programs | 0.87 | 0.77 | 0.90 | 0.84 [0.81, 0.85] | 0.88 |

**The gate is met on arm64.** Read the fastest calls here too, because Bun's medians suffer more on a busy
machine than ours. By those, the fresh inputs take 0.71, 0.78 and 0.84 times as long as in Bun, and none of
the nine takes more than 0.90. x86-64 isn't built.

**New programs aren't reliably faster.** Three of the nine are slower than in Bun, by 6–24%. Two spend
much of their time on properties whose names are known only at run time, from parsed JSON, `Object.entries`
and spreads. That still goes through the runtime. The third is an R-tree whose compiled code runs 1.7
times as many instructions as Bun's. At first contact, one of three new programs didn't compile in round 1,
one of nine in round 2, and none in round 3.

**A runtime built with a profile** takes 5–11% off the Hono programs and 7–12% off the PostCSS ones, and
nothing off Spatial. It was trained once, on five applications that use none of the three libraries, so
nobody has to train anything per application. The nine new programs then take 0.79 on average, and 0.83 by
fastest calls. It isn't part of the build.

**All ten applications.** Eight compile unmodified and give Node's answers. By the single fastest call of
all, they take 0.86 times as long as in Bun: Hono 0.60, MiniSearch 0.62, PostCSS 0.72, Spatial 0.86, Async SSE 0.90, React TSX
1.06, Protocols 1.14 and React DOM 1.25. The five that stage 1 didn't work on take 0.97. Stage 2 asks for
0.83, with none above 1.0. GraphQL exceeds the limit on the analysis, and Prettier needs `globalThis` as a
value and more of `Proxy`. All races use `--stops`, which makes a missing feature stop the program when it's
reached instead of failing the build.

**Wrong answers.** Comparing with Node found about 30 more, most of them where a getter, a conversion or an
iterator runs code while the compiler remembers an earlier read. All are fixed or refused.

**Size, memory and build time.** Programs are 0.7–1.6 MB against Bun's 54–59 MB. Peak memory is 0.2–0.9 times
Bun's for 19 of the 21 programs above, and 1.3 and 1.7 times on two large stylesheets. Building takes 1–3
seconds of CPU time against 0.5–2.

**Not built, and so not in these times:** capability checks, metering, the Rust API, modules, annotations
and profiles, shuffled homes, and x86-64.

## 14. Risks

| Risk | Early sign | Response |
|---|---|---|
| Real programs don't show the prototypes' gains | Slice above 0.85× | Stop at stage 1 |
| Homes collide or waste memory in large programs | Under 90% of reads at home, or objects over 10% larger. **Partly seen already.** | Better static assignment, an optional profile, or a tighter limit on waste |
| Whole-program analysis is slow or imprecise | Prettier's analysis takes over 10 s | Coarser tracking; homes keep unproven code fast |
| Our emitter is slower than LLVM would be | A kernel more than 10% behind the hand-tuned C | Compare the two instruction by instruction and fix the cause. LLP 0038.002 lists the usual ones. |
| Our emitter is wrong | Any planted fault goes unnoticed, or the register check fails | Stop adding features until it's caught |
| Two processors double the work | x86-64 not at stage 1's gate when arm64 passes stage 2 | Share everything above instruction selection |
| Conservative scanning retains too much | Peak memory above target | Exact collection between turns |
| Built-ins lag behind Bun's | They dominate the slice's profile | Fund that work separately |

**On homes.** I set those limits before testing. The mean for reads passes and the mean for memory
fails. The forecast doesn't change. With 96% of reads at home, the small walk takes what my central
case assumes. At the worst program's 83%, it falls between the central and low cases.

## 15. Decisions

Charlie Cheever decided on 2026-12-21:

1. **We emit the machine code ourselves,** for control. This agrees with LLP 0037, which had already
   chosen an emitter of our own over Clang.
2. **Exact fuel metering is a build option,** off by default.
3. **This RFC is the Ibex4 plan,** with the best of LLP 0037.000.000 folded in. `NOT-DOING.md` records
   the trade.
4. **"20% faster" means 1.2 times the speed,** or 0.83× the time.
5. **Claude builds it.** Astra and Neon may build it too.

I dropped the first task proposed here before, which was to try homes in Ibex3's C11 backend. It
was a way to start without choosing a plan. Stage 0 tests homes in the real design instead.

On 2026-12-26 Charlie Cheever decided that Ibex4 stops if it's worse than Ibex5. It's no faster: on the
eight applications that both compile, the single fastest call takes 0.86 and 0.84 times as long as Bun's,
measured on different Macs. And it does less. Ibex5 also compiles GraphQL and Prettier, and
[its figures](https://ibex-engines.expo.app) include permission checks, memory limits and time limits. So
**Ibex4 stops here.** What it has that Ibex5 doesn't is this speed without a training run for each
application.

## 16. What came from LLP 0037.000.000

That RFC would have rebuilt the optimizer inside Ibex3, keeping its bytecode, fuel and object model.
This one replaces those too. These parts of it were better than mine, and are now rules here:

| Idea | Where |
|---|---|
| Work out the most an optimization could save before building it | [7.2](#72-rules-for-the-optimizer) |
| Effect summaries for every function, and versions of memory | [7.2](#72-rules-for-the-optimizer) |
| Report each gain against the same build without it | [7.2](#72-rules-for-the-optimizer) |
| Verify the intermediate form after rewrites, and registers after allocation | [7.2](#72-rules-for-the-optimizer) |
| Never select on application names | [7.2](#72-rules-for-the-optimizer) |
| Plant faults to prove the tests work | [12](#12-correctness) |
| Fresh inputs, 20 paired rounds, and each platform measured separately | [13](#13-stages-and-gates) |

**What it did better and this gives up:** it was smaller, and each step could ship alone. This RFC
replaces far more before it shows a result.

**Why this one anyway.** The evidence says Ibex3's contract is the limit:

- I removed lookup, fuel, frames and register copies from Ibex's own compiled walk. It still took
  5.7 ns against Bun's 1.8. How values and calls are represented accounts for the rest.
- That RFC's own trials saved about 3% with hand-specialized C under the current contract, against a
  goal of 10%.
- Keeping interpreter state recoverable at each call is itself a cost that Bun doesn't pay.

## 17. Open questions

- How are homes kept stable in the updatable profile, when an update adds new names?
- Do 32-bit references need scaling to support heaps above 4 GB for servers?
- Should major collections be incremental from the start? The prototype stops the program.
- Can the build find a program's hot code without a profile well enough to spend its size budget?
- Can small native functions inline without LLVM? Laser P's core is simple enough that our compiler
  could take it as input.
