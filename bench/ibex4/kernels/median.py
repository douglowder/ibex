"""Runs programs that print [ns, checksum] in turns, and prints the median time and process instructions of each."""
import re
import statistics
import subprocess
import sys

modes, rounds, programs = sys.argv[1], int(sys.argv[2]), sys.argv[3:]
times, work, sums = ({p: [] for p in programs} for _ in range(3))
for r in range(rounds):
    k = r % len(programs)
    for p in programs[k:] + programs[:k]:
        out = subprocess.run([modes, p], capture_output=True, text=True).stdout
        m = re.match(r'\[([\d.]+),"([\d.]+)"\].*?instr ([\d.]+)M', out)
        if not m:
            sys.exit(f"{p}: unexpected output {out[:200]!r}")
        times[p].append(float(m[1]))
        sums[p].append(m[2])
        work[p].append(float(m[3]))
for p in programs:
    t, name = times[p], p.split("/")[-1]
    print(f"{name:18s} {statistics.median(t):6.2f} ns  range {min(t):.2f}-{max(t):.2f}  "
          f"{statistics.median(work[p]):6.0f}M instructions  chk={'/'.join(sorted(set(sums[p])))}")
