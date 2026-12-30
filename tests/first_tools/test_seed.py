#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Eugenio BAYE
"""Tests of seed, called by first_tools.sh. check_hex.py gives the reference, with llvm-mc."""
import subprocess
import sys

OUT = "build"


def seed(*arguments):
    return subprocess.run(["sh", "run.sh", "./seed", *arguments]).returncode


def good(name, text):
    """seed must make the same bytes as check_hex.py, which uses llvm-mc for the distances."""
    source, made = f"{OUT}/seed_{name}.hex", f"{OUT}/seed_{name}.bin"
    open(source, "w").write(text)
    if seed(made, source):
        sys.exit(f"seed: {name}: error")
    subprocess.run([sys.executable, "check_hex.py", source, made], check=True,
                   stdout=subprocess.DEVNULL)


def far(code, text, size):
    """An instruction and a label, size bytes apart, in the two directions."""
    zeros = "00 " * 16 + "\n"
    filler = zeros * (size // 16) + "00 " * (size % 16) + "\n"
    return (f"=back\n{filler}    {code} >back # {text} back\n"
            f"    {code} >next # {text} next\n{filler}=next\n")


# Every distance that uses one bit alone, and the limits
for power in range(3, 13):
    good("branch", far("63100500", "bnez a0,", (1 << power) - (6 if power == 12 else 0)))
good("branch", "=back\n" + "00 " * 4096 + "\n    63100500 >back # bnez a0, back\n")
for power in range(3, 19):
    good("jal", far("EF000000", "jal ra,", 1 << power))
good("data", "=start\n    13850100 >start # addi a0, gp, start\n" + "00 " * 2043 +
     "\n=end\n    13850100 >end # addi a0, gp, end\n")
good("names", "=a 0a 0b =12345678 =2345678\n    6F000000 >a # j a\n"
     "    6F000000 >2345678 # j 2345678\n    6F000000 >12345678 # j 12345678\n"
     "=b\n    6F000000 >b # j b\n0B # comment without a new line")

for name, text in {"label": "6F000000 >missing\n", "label2": "=a 6F000000 >b\n", "empty": ""}.items():
    open(f"{OUT}/bad.hex", "w").write(text)
    if seed(f"{OUT}/bad.bin", f"{OUT}/bad.hex") != 1:
        sys.exit(f"seed: error not detected: {name}")
for arguments in ([], [f"{OUT}/bad.bin"], [f"{OUT}/bad.bin", "missing.hex"], [f"{OUT}/bad.bin", "."],
                  ["missing/x", "seed.hex"], ["/dev/full", "seed.hex"]):
    if seed(*arguments) != 1:
        sys.exit(f"seed: error of file not detected: {arguments}")
print("seed: distances, names and errors are right")
