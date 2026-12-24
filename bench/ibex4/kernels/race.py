"""Runs the kernels as each compiler built them, in turns, checks every answer against Node's and compares the times.
usage: race.py folder rounds builder...   (called by `run.sh race`)"""
import json
import math
import os
import random
import re
import statistics
import subprocess
import sys

out, rounds, builders = sys.argv[1], int(sys.argv[2]), sys.argv[3:]
# The kernels that also exist in C, by the names used there.
C = {"alloc": "alloc", "trees": "trees, leaf inlined", "ast": "ast", "tokens": "tokens, slices alloc", "methods": "methods"}
ALSO = {"tokens": "tokens, borrowed"}
MATMUL = "LLVM, loop arranged by our optimizer"


def run(name):
    p = subprocess.run([f"{out}/{name}"], capture_output=True, text=True, timeout=120)
    if p.returncode:
        sys.exit(f"{name} failed with status {p.returncode}:\n{p.stderr[-2000:]}")
    return p.stdout


def middle(values):
    """The median, and the interval that holds 95% of the medians of random samples of the rounds."""
    r = random.Random(1)
    many = sorted(statistics.median(r.choices(values, k=len(values))) for _ in range(2000))
    return statistics.median(values), many[50], many[1949]


def show(x):
    return f"{x[0]:5.2f} [{x[1]:.2f}, {x[2]:.2f}]"


def mean(ratios):
    """The geometric mean over kernels, with its interval: every sample takes the same rounds for all of them."""
    r = random.Random(1)

    def of(rows):
        return math.exp(statistics.fmean(math.log(statistics.median([k[i] for i in rows])) for k in ratios))

    many = sorted(of(r.choices(range(rounds), k=rounds)) for _ in range(2000))
    return of(range(rounds)), many[50], many[1949]


if os.getloadavg()[0] > os.cpu_count() / 2:
    print(f"The load is {os.getloadavg()[0]:.0f} on {os.cpu_count()} processors: a quieter machine gives better times.")
for program in ("kernels", "dynamic"):
    want = {k: v[1] for k, v in json.loads(open(f"{out}/{program}.node").read().splitlines()[-1]).items()}
    times = {b: {k: [] for k in want} for b in ["bun", *builders]}
    in_c = {}
    for n in range(rounds):
        order = [*times, *(["c", "race"] if program == "kernels" else [])]
        for b in order[n % len(order):] + order[:n % len(order)]:
            if b == "c":
                for name, ms in re.findall(r"^(\w.*?)\s+([\d.]+) ms  chk", run(b), re.M):
                    in_c.setdefault(name, []).append(float(ms))
            elif b == "race":
                ns = float(re.search(re.escape(MATMUL) + r"\s+([\d.]+) ns", run(b))[1])
                in_c.setdefault("matmul", []).append(ns * 96**3 * 6 / 1e6)
            else:
                got = json.loads(run(f"{program}.{b}").splitlines()[-1])
                for k, (ms, answer) in got.items():
                    if answer != want.get(k):
                        sys.exit(f"{b}, {k}: the answer is {answer}, but Node says {want.get(k)}")
                    times[b][k].append(max(ms, 1e-6))
    for b in builders:
        sizes = [os.path.getsize(f"{out}/{program}.{x}") / 1e6 for x in (b, "bun")]
        print(f"\n{program}.mjs: {b} against Bun, {rounds} rounds, every answer the same as Node's, {sizes[0]:.2f} MB against {sizes[1]:.1f} MB")
        print(f"{'':12}{'ms':>9}{'Bun ms':>9}   {'× Bun [95%]':20}{'× C' if in_c else ''}")
        ratios = []
        for k in want:
            ratios.append([x / y for x, y in zip(times[b][k], times["bun"][k])])
            line = f"{k:12}{statistics.median(times[b][k]):9.4f}{statistics.median(times['bun'][k]):9.4f}  {show(middle(ratios[-1])):20}"
            for name in [C.get(k, k), ALSO.get(k)]:
                if name in in_c:
                    x = middle([x / y for x, y in zip(times[b][k], in_c[name])])
                    line += f" {show(x)}" + (f" ({name})" if name != k else "")
            print(line.rstrip())
        print(f"{'mean':30}  {show(mean(ratios))}")
        # On a busy machine a round may run on a slow core. The fastest rounds of both didn't.
        best = math.exp(statistics.fmean(math.log(min(times[b][k]) / min(times["bun"][k])) for k in want))
        print(f"{'mean of the fastest rounds':30}  {best:5.2f}")
