#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Eugenio BAYE
"""Check a .hex file against llvm-mc. Only for tests: the chain never needs it.

check_hex.py file.hex binary   every instruction must have the bytes of the assembly text in its
                               comment, and the whole file must give exactly the binary
check_hex.py --fill file.hex   write again the bytes of each instruction from its comment

An instruction is a line with one group of 4 or 8 digits, and `# assembly ; reason`.
Data is written in separate bytes, so it is not checked against a comment.
"""
import re
import subprocess
import sys

INSTRUCTION = re.compile(r"^(\s*)([0-9A-Fa-f]{8}|[0-9A-Fa-f]{4}|\?+)(\s+>(\S+))?\s*# ([^;]*?)\s*(;.*)?$")
JUMPS = {"j", "jal", "beq", "bne", "blt", "bge", "bltu", "bgeu", "beqz", "bnez", "bltz", "bgez",
         "blez", "bgtz"}
MAX_LABEL = 8


def encode(texts):
    """Give the bytes of each instruction, with one run of llvm-mc."""
    lines = []
    for text in texts:
        lines.append(".option rvc" if text.startswith("c.") else ".option norvc")
        lines.append(text)
    run = subprocess.run(["llvm-mc", "-triple=riscv64", "-mattr=+c", "-show-encoding"],
                         input="\n".join(lines) + "\n", capture_output=True, text=True)
    if run.returncode:
        sys.exit(run.stderr)
    found = re.findall(r"encoding: \[([^\]]*)\]", run.stdout)
    assert len(found) == len(texts), "llvm-mc did not give one encoding for each instruction"
    return [bytes(int(b, 16) for b in f.split(",")) for f in found]


def read(path):
    """Give the lines, the position of each line in the binary, and the labels."""
    lines, positions, labels, position = open(path).read().split("\n"), [], {}, 0
    for number, line in enumerate(lines, 1):
        positions.append(position)
        for word in line.split("#")[0].split():
            if word[0] == "=":
                name = word[1:]
                if name in labels or not 0 < len(name) <= MAX_LABEL:
                    sys.exit(f"{path}:{number}: label {name} is double, empty or too long")
                labels[name] = position
            elif word[0] == "?":
                position += 2 if "# c." in line else 4
            elif word[0] != ">":
                if len(word) % 2 or not re.fullmatch("[0-9A-Fa-f]+", word):
                    sys.exit(f"{path}:{number}: bad digits {word}")
                position += len(word) // 2
    return lines, positions, labels


def resolve(where, text, position, labels):
    """Replace the name of a label by a distance (jumps) or by a position (addi)."""
    words = text.split()
    name = words[-1]
    if name not in labels:
        return text, None
    target = labels[name]
    if words[0] in JUMPS:
        target -= position
        limit = 1 << 20 if words[0] in ("j", "jal") else 4096
        ok = -limit <= target < limit
    else:
        ok = words[0] == "addi" and words[2] == "gp," and target < 2048
    if not ok:
        sys.exit(f"{where}: the reference does not reach {name}")
    return " ".join(words[:-1] + [str(target)]), name


def main():
    fill = sys.argv[1] == "--fill"
    path = sys.argv[2] if fill else sys.argv[1]
    lines, positions, labels = read(path)
    if fill:  # the sizes can change, so the positions are only right at the second reading
        for i, line in enumerate(lines):
            m = INSTRUCTION.match(line)
            if m:
                lines[i] = line.replace(m[2], "????" if m[5].startswith("c.") else "????????", 1)
        open(path, "w").write("\n".join(lines))
        lines, positions, labels = read(path)

    items = []
    for i, line in enumerate(lines):
        m = INSTRUCTION.match(line)
        if m:
            text, name = resolve(f"{path}:{i + 1}", m[5], positions[i], labels)
            items.append((i, m, text, name))
        elif re.match(r"\s*([0-9A-Fa-f]{4,}|\S+\s+>)", line) and not line.lstrip().startswith("#"):
            sys.exit(f"{path}:{i + 1}: neither data in separate bytes nor an instruction: {line}")
    codes = encode([text for _, _, text, _ in items])

    # A reference is added by seed, so the digits must have a distance of zero.
    bare = encode([" ".join(text.split()[:-1] + ["0"]) if name else text
                   for _, _, text, name in items])
    binary = bytearray()
    code_of = {i: code for (i, _, _, _), code in zip(items, codes)}
    for (i, m, _, name), zero in zip(items, bare):
        digits = zero.hex().upper()
        if fill:
            reference = f">{name}" if name else ""
            lines[i] = f"    {digits:<8} {reference:<10} # {m[5]:<24} {m[6] or ''}".rstrip()
        elif m[2].upper() != digits or m[4] != name:
            sys.exit(f"{path}:{i + 1}: expected {digits} and reference {name}: {lines[i]}")
    if fill:
        open(path, "w").write("\n".join(lines))
        return
    for i, line in enumerate(lines):
        if i in code_of:
            binary += code_of[i]
        else:
            data = [w for w in line.split("#")[0].split() if w[0] not in "=>"]
            binary += bytes.fromhex("".join(data))
    if bytes(binary) != open(sys.argv[2], "rb").read():
        sys.exit(f"{path}: the binary is different")
    print(f"{path}: {len(items)} instructions agree with llvm-mc, {len(binary)} bytes")


main()
