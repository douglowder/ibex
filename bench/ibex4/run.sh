#!/bin/bash
# Runs one part of the Ibex4 evidence. Builds in a temporary folder. See README.md.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
out=${OUT:-$(mktemp -d)}
part=${1:-help}
[ $# -gt 0 ] && shift
cd "$here"
flags=(-O2 -ffp-contract=off "-DNURS=(8u<<20)" -Wno-null-dereference)
tools=$(rustc --print sysroot)/lib/rustlib/$(rustc -vV | sed -n 's/^host: //p')/bin

# C through the pinned Rust toolchain's LLVM instead of the system Clang: ir, then pinned
ir() { # output source [flags...]
  local o=$1 src=$2
  shift 2
  clang "${flags[@]}" "$@" -Xclang -disable-llvm-passes -S -emit-llvm -o "$o.c.ll" "$src"
  sed -E 's/"probe-stack"="[^"]*"//g' "$o.c.ll" >"$o.ll"
}
pinned() { # output [assembly...], from output.ll
  local o=$1
  shift
  "$tools/opt" -mcpu=apple-m1 -passes='default<O2>' -o "$o.bc" "$o.ll"
  "$tools/llc" -O2 -mcpu=apple-m1 -filetype=obj -o "$o.o" "$o.bc"
  clang -o "$o" "$o.o" "$@"
}
bun() { # Bun's compiled code for the same work, if BUN names a Bun 1.5 binary
  [ -n "${BUN:-}" ] || { echo "(set BUN to compare with Bun 1.5)"; return; }
  "$BUN" build --compile --aot --outfile="$out/js" "$1" >"$out/js.log" 2>&1 && "$out/js"
}

case $part in
race)
  : "${BUN:?set BUN to a Bun 1.5 binary}"
  [ $# -gt 0 ] || { echo "usage: run.sh race name=path/to/ibex4 …"; exit 2; }
  clang "${flags[@]}" -o "$out/c" kernels/kernels.c && clang "${flags[@]}" -o "$out/race" llvm/race.c llvm/race.s
  for p in kernels dynamic; do
    node "kernels/$p.mjs" >"$out/$p.node"
    "$BUN" build --compile --aot --outfile="$out/$p.bun" "kernels/$p.mjs" >"$out/$p.log" 2>&1
    for b in "$@"; do "${b#*=}" build "kernels/$p.mjs" -o "$out/$p.${b%%=*}"; done
  done
  python3 kernels/race.py "$out" "${ROUNDS:-20}" "${@%%=*}" ;;
kernels)
  clang "${flags[@]}" -o "$out/k" kernels/kernels.c && echo "== non-moving" && "$out/k"
  clang "${flags[@]}" -DCOPYING -o "$out/kc" kernels/kernels.c && echo "== copying" && "$out/kc"
  bun kernels/kernels.mjs && bun kernels/dynamic.mjs ;;
lines)
  : "${BUN:?set BUN to a Bun 1.5 binary}"
  clang -O2 -o "$out/modes" kernels/modes.c
  names=$(node kernels/walk.mjs list)
  for n in $names; do
    node kernels/walk.mjs 6 "$n" >"$out/$n.mjs"
    "$BUN" build --compile --aot --outfile="$out/$n" "$out/$n.mjs" >"$out/$n.log" 2>&1 &
  done
  wait
  (cd "$out" && python3 "$here/kernels/median.py" ./modes 9 $(printf './%s ' $names)) ;;
ladder)
  : "${IBEX3C:?set IBEX3C to an ibex3c built from commit 5fa4bc91}"
  clang -O2 -o "$out/modes" kernels/modes.c && node kernels/walk.mjs 6 >"$out/walk.mjs"
  export LADDER_OUT=$out
  for n in 0 1 2 3 4 5 6; do
    LEVEL=$n PATH=$here/ladder:$PATH "$IBEX3C" "$out/walk.mjs" --aot -o "$out/level$n" >"$out/level$n.log" 2>&1 &
  done
  wait
  (cd "$out" && python3 "$here/kernels/median.py" ./modes 7 ./level{0..6}) ;;
stress)
  for kb in 16 48 64; do
    clang -O2 -ffp-contract=off -Wno-null-dereference -DSTRESS=1 "-DNURS=(${kb}u<<10)" -o "$out/s$kb" kernels/kernels.c
    "$out/s$kb" >"$out/s$kb.txt" &
  done
  wait
  for kb in 16 48 64; do echo "== $kb KB between collections" && grep chk "$out/s$kb.txt"; done ;;
reads) clang "${flags[@]}" -DCOPYING -o "$out/r" kernels/reads.c && "$out/r" ;;
llvm)
  clang "${flags[@]}" -o "$out/a" llvm/race.c llvm/race.s && echo "== system Clang" && "$out/a"
  ir "$out/b" llvm/race.c && pinned "$out/b" llvm/race.s && echo "== pinned LLVM" && "$out/b"
  bun llvm/matmul.mjs ;;
tree)
  for n in 3 0 1 2; do
    ir "$out/t$n" llvm/tree.c -DSTEPS=$n && mv "$out/t$n.ll" "$out/t.ll"
    python3 llvm/one_error_slot.py "$out/t.ll" >"$out/t$n.ll" && pinned "$out/t$n" llvm/tree.s
  done
  clang -O2 -Wno-override-module -o "$out/a" "$out/t3.ll" llvm/tree.s && echo "== system Clang" && "$out/a"
  echo "== pinned LLVM" && "$out/t3"
  for n in 0 1 2; do echo "== pinned LLVM, first $n of 3 steps" && "$out/t$n"; done ;;
pair) clang -O2 -o "$out/p" llvm/pair.c llvm/pair.s && "$out/p" ;;
inline)
  rustc -A unused -O -C target-cpu=${HOST_CPU:-apple-m1} -C panic=abort --emit=llvm-bc -o "$out/host.bc" llvm/host.rs
  "$tools/opt" -o "$out/js.bc" llvm/total.ll && "$tools/llvm-link" -o "$out/all.bc" "$out/js.bc" "$out/host.bc"
  "$tools/opt" -passes='default<O2>' -o "$out/o.bc" "$out/all.bc" && "$tools/llc" -O2 -o "$out/o.s" "$out/o.bc"
  awk '/^_js_total:/{p=1} p && /\.globl/{exit} p{print}' "$out/o.s" >"$out/total.s"
  cat "$out/total.s"
  if grep -qE '^[[:space:]]+bl[[:space:]]+_user_weigh' "$out/total.s"; then
    echo "NOT inlined" && exit 1
  fi
  echo "The Rust function is inlined." ;;
homes)
  [ $# -gt 0 ] || { echo "usage: run.sh homes program.mjs"; exit 2; }
  cp homes/*.mjs "$out"
  (cd "$out" && npm pack acorn --silent >/dev/null && tar xzf acorn-*.tgz && cp package/dist/acorn.mjs .)
  for p in "$@"; do
    n=$(basename "$p" .mjs)
    node "$out/record.mjs" "$p" "$out/$n.i.mjs" 1 && OUT="$out/$n.json" node --stack-size=4000 "$out/$n.i.mjs" >"$out/$n.txt"
    node "$out/assign.mjs" "$p" "$out/$n.json"
  done ;;
rust)
  rustc --edition 2024 -O -C target-cpu=native -o "$out/rows" rust/rows.rs 2>/dev/null && "$out/rows"
  rustc --edition 2024 -O -o "$out/scope" rust/scope_main.rs 2>/dev/null && "$out/scope"
  for f in rust/reject/*.rs; do
    want=reject && [[ $f == */control_* ]] && want=accept
    got=accept && rustc --edition 2024 --emit=metadata -o "$out/x.rmeta" "$f" 2>"$out/x.log" || got=reject
    echo "$got (want $want) $(basename "$f") $(grep -m1 -oE '^error\[E[0-9]+\]' "$out/x.log" || true)"
  done ;;
forecast) python3 forecast/forecast.py ;;
*) sed -n '/^| `/p' README.md ;;
esac
