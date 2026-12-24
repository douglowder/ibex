"""Clang gives every call its own error slot, and LLVM never removes the spares. Keep one per function."""
import re
import sys

first, spare = None, {}
for line in open(sys.argv[1]):
    if line.startswith("define"):
        first, spare = None, {}
    slot = re.match(r"\s+(%[\w.]+) = alloca swifterror ptr", line)
    if slot and first:
        spare[slot.group(1)] = first
        continue
    if slot:
        first = slot.group(1)
    sys.stdout.write(re.sub(r"%[\w.]+", lambda m: spare.get(m.group(), m.group()), line))
