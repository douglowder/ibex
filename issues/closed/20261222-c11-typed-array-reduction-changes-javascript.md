# C11 typed-array reduction changes JavaScript addition order

**Status:** Closed
**Resolution:** Leave general loop-carried arithmetic ordered in both C11 typed emitters and check cancellation against the interpreter across fuel grants.
**Systems:** AOT, Compiler, Benchmarks
**Author:** Codex
**Date:** 2026-12-22

On Apple M1 Max, the workspace release compiler produces
`-125000000000002880000`. Node 26.15 produces `-125000000000000000000`.
The difference also occurs with the frozen Ibex3 compiler used for
[LLP 0038.006](../../llp/0038.006-spatial-callbacks-and-allocation.research.md).

Save this as `mini.mjs`.

```js
function fold(a,k) {
  const bias = 0.375 + k/16;
  let s = 0;
  for (let i = 0; i < a.length; i++) s += a[i]*1.25+bias;
  return s;
}
const a = new Float64Array(8192);
for (let i = 0; i < a.length; i++) a[i] = i%4 === 0 ? 1e20 : i%4 === 2 ? -1e20 : 1;
a[0] = 0;
console.log(fold(a,0));
```

```sh
node mini.mjs
target/release/ibex3c mini.mjs --aot --aot-select all -o mini.aot
./mini.aot
```

Recompiling emitted C with Apple Clang 21 at `-O2 -ffp-contract=off
-fno-fast-math` still differs. Changing the emitted loop directives from
`vectorize(enable) interleave(enable)` to `vectorize(disable) interleave(disable)`
in the same C file restores the Node result. The same intervention recovers
two larger reductions and a direct callback control already agrees.

Keep the addition order observable in floating-point accumulations. Test
ordinary inputs, cancellation, tails, signed zero and multiple chunk sizes.
The isolated replay is in `target/bun-aot-0038.006/proofs/mini.sh`.
