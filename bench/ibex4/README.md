# Ibex4 evidence

Prototypes behind the measurements in [LLP 0038](../../llp/0038-ibex4-whole-program-native-javascript.rfc.md)
and its research papers. They aren't part of the build, and no check runs them.

`./run.sh <part>` builds in a temporary folder and prints the result.

| Part | Question | Paper |
|---|---|---|
| `race mine=path/to/ibex4 …` | How fast is each version of Ibex4 on those kernels, against Bun and C? | 0038 §13 |
| `kernels` | How fast is good native code for six JavaScript kernels, with each collector? | 0038.001 §5–6 |
| `stress` | Does the non-moving collector stay correct when it runs constantly? | 0038.001 §6 |
| `lines` | What does one ordinary line elsewhere in a program cost Bun's compiled code? | 0038.001 §3 |
| `ladder` | Which costs in Ibex's compiled code account for the gap to Bun? | 0038.000 |
| `reads` | What does a property read cost without a proof? | 0038.001 §4 |
| `homes a.mjs …` | How many of a program's reads land at a home assigned from source alone? | 0038.001 §4 |
| `rust` | Can Rust hold plain references safely, and how fast is it? | 0038.001 §7 |
| `inline` | Does LLVM inline a Rust function into a JavaScript loop? | 0038.001 §7 |
| `llvm` | How close does LLVM come to hand-written assembly? | 0038.002 §2 |
| `tree` | The same, on a larger kernel | 0038.002 §2 |
| `pair` | Does saving two registers together delay the early one? | 0038.002 §3 |
| `forecast` | What do these results predict for ten applications? | 0038.001 §9 |

**Setup.** These run on an Apple Silicon Mac only. `inline`, `llvm` and `tree` need
`rustup component add llvm-tools`. `homes` needs Node, and fetches the acorn parser with npm. `race`,
`lines` and `ladder` need Node and Python 3. Set `BUN` to a Bun 1.5 binary to run the same work in Bun,
which `race` and `lines` require.

`ladder` edits the C that `ibex3c` emits, so it works only with the compiler from commit 5fa4bc91. Build
that one and set `IBEX3C` to it.

**Reading the output.** `chk` is a checksum. The JavaScript versions of the kernels print the same
values. `kernels/dynamic.mjs` holds 14 more kernels, which have no C version. The two sets gave the
times in 0038.000 §6.

`race` stops at the first answer that differs from Node's. `× Bun` is the median over rounds of the
version's time divided by Bun's in the same round, then the 95% interval. Set `ROUNDS` to change their number,
which is 20. `tokens` appears twice in C, once copying each token and once not.

`lines` and `ladder` print nanoseconds per tree node. In `homes`, each pair is the share of reads at
home and the extra object memory. The first three pairs use the source alone, with no limit on waste,
16 bytes, then 8. The next three also use run-time counts.

`homes/drivers` holds the six unseen test programs. Replace `PKGS` with a folder of unpacked npm
packages, bundle each driver into one file, and pass that to `homes`.
