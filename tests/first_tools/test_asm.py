#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Eugenio BAYE
"""Tests of asm, called by first_tools.sh. The formats below are written from the manual, apart from
riscv.txt, and the bytes are compared with those of GNU as and of llvm-mc.

test_asm.py instructions|data|errors|garbage|speed
"""
import os
import random
import resource
import subprocess
import sys
import time

OUT = "build"
TABLE = "riscv.txt"
random.seed(1)

REGISTERS = ("zero ra sp gp tp t0 t1 t2 s0 s1 a0 a1 a2 a3 a4 a5 a6 a7 "
             "s2 s3 s4 s5 s6 s7 s8 s9 s10 s11 t3 t4 t5 t6").split()
NOT_ZERO = REGISTERS[1:]
SHORT = REGISTERS[8:16]
SETS = "w r rw o ow or orw i iw ir irw io iow ior iorw".split()


class Range:
    """The numbers from low to high by steps, without 0 if zero is False."""

    def __init__(self, low, high, step=1, zero=True):
        self.low, self.high, self.step, self.zero = low, high, step, zero

    def good(self):
        some = {self.low, self.high, self.low + self.step, self.high - self.step, 0, self.step}
        if self.low < 0:
            some.add(-self.step)
        bit = self.step
        while bit <= self.high:  # each bit alone, so that each move of a bit is seen
            some.add(bit)
            bit *= 2
        some |= {random.randrange(self.low, self.high + 1, self.step) for _ in range(12)}
        return sorted(n for n in some if self.low <= n <= self.high and (n or self.zero))

    def bad(self):
        some = [self.low - self.step, self.high + self.step, 1 << 40, -(1 << 40)]
        if self.step > 1:
            some += [self.low + 1, self.high - 1, self.step // 2]
        return some + ([] if self.zero else [0])


class Lui:
    """c.lui: 1 to 31, and the 32 highest numbers of 20 bits."""

    def good(self):
        return [1, 2, 4, 8, 16, 30, 31, 0xFFFE0, 0xFFFE1, 0xFFFF0, 0xFFFFF]

    def bad(self):
        return [0, 32, 0xFFFDF, 0x100000, -1]


I12, SH6, SH5, U20 = Range(-2048, 2047), Range(0, 63), Range(0, 31), Range(0, 0xFFFFF)
R, N, C = REGISTERS, NOT_ZERO, SHORT
S6 = Range(-32, 31)

# name -> the operands, and the shape of the text
FORMATS = {}


def add(names, operands, shape=None):
    for name in names.split():
        FORMATS[name] = (operands, shape or ", ".join(["{}"] * len(operands)))


add("lui auipc", [R, U20])
add("jalr lb lh lw ld lbu lhu lwu sb sh sw sd", [R, I12, R], "{}, {}({})")
add("addi slti sltiu xori ori andi addiw", [R, R, I12])
add("slli srli srai", [R, R, SH6])
add("slliw srliw sraiw", [R, R, SH5])
add("add sub sll slt sltu xor srl sra or and addw subw sllw srlw sraw", [R, R, R])
add("ecall ebreak fence.tso c.nop c.ebreak", [])
add("fence", [SETS, SETS])
add("c.addi", [N, Range(-32, 31, zero=False)])
add("c.addiw c.li", [N, S6])
add("c.addi16sp", [["sp"], Range(-512, 496, 16, zero=False)])
add("c.addi4spn", [C, ["sp"], Range(4, 1020, 4)])
add("c.lui", [["ra"] + REGISTERS[3:], Lui()])
add("c.slli", [N, Range(1, 63)])
add("c.srli c.srai", [C, Range(1, 63)])
add("c.andi", [C, S6])
add("c.mv c.add", [N, N])
add("c.sub c.xor c.or c.and c.addw c.subw", [C, C])
add("c.lw c.sw", [C, Range(0, 124, 4), C], "{}, {}({})")
add("c.ld c.sd", [C, Range(0, 248, 8), C], "{}, {}({})")
add("c.lwsp", [N, Range(0, 252, 4), ["sp"]], "{}, {}({})")
add("c.ldsp", [N, Range(0, 504, 8), ["sp"]], "{}, {}({})")
add("c.swsp", [R, Range(0, 252, 4), ["sp"]], "{}, {}({})")
add("c.sdsp", [R, Range(0, 504, 8), ["sp"]], "{}, {}({})")
add("c.jr c.jalr", [N])

# Jumps: name -> operands before the label, size, reach in bytes
JUMPS = {name: ([R, R], 4, 4096) for name in "beq bne blt bge bltu bgeu".split()}
JUMPS |= {"jal": ([R], 4, 1 << 20), "c.j": ([], 2, 2048),
          "c.beqz": ([C], 2, 256), "c.bnez": ([C], 2, 256)}


def values(operand):
    return operand if isinstance(operand, list) else operand.good()


def statements():
    """For each instruction: all the values of each operand, with the others at random."""
    for name, (operands, shape) in FORMATS.items():
        if not operands:
            yield name
        for i, operand in enumerate(operands):
            for value in values(operand):
                words = [random.choice(values(o)) for o in operands]
                words[i] = value
                yield f"{name} {shape.format(*words)}"


def jumps():
    """For each jump: the two limits, and distances that use each bit, in both directions."""
    number = 0
    for name, (operands, size, reach) in JUMPS.items():
        def jump(label):
            return f"{name} " + ", ".join([random.choice(o) for o in operands] + [label])
        distance = 256 if reach > 4096 else 2
        while distance <= reach:
            number += 1
            # Backward: the label is at a multiple of the distance, the jump at the next one.
            # Forward: the jump is 2 bytes after the label, so the distance is 2 bytes less.
            yield from (f".balign {distance}", f"back{number}:")
            if distance > size:
                yield from ("c.nop", jump(f"next{number}"))
            else:
                yield "c.nop"
            yield from (f".balign {distance}", f"next{number}:", jump(f"back{number}"),
                        jump(f"next{number}"), jump(f"end{number}"), "c.nop", f"end{number}:")
            distance *= 2
    for name in ("beq", "jal", "c.j", "c.bnez"):  # random distances
        operands, size, reach = JUMPS[name]
        for i in range(60):
            before, after = (2 * random.randrange(min(reach, 4096) // 2 - 4) for _ in range(2))
            first = f"{name} " + "".join(random.choice(o) + ", " for o in operands)
            yield f"{name}.back{i}:"
            yield from ["c.nop"] * (before // 2)
            yield from (first + f"{name}.back{i}", first + f"{name}.next{i}")
            yield from ["c.nop"] * (after // 2)
            yield f"{name}.next{i}:"


def run_asm(text, name, *before):
    source, output = f"{OUT}/{name}.txt", f"{OUT}/{name}.bin"
    with open(source, "wb") as f:
        f.write(text if isinstance(text, bytes) else text.encode())
    if os.path.exists(output):
        os.remove(output)
    run = subprocess.run(["sh", "run.sh", f"{OUT}/asm", output, TABLE, *before, source],
                         capture_output=True)
    made = open(output, "rb").read() if os.path.exists(output) else None
    return run.returncode, run.stderr.decode(), made


def reference(text, tool):
    """Give the bytes that GNU as or llvm-mc makes from the same text."""
    lines = []
    for line in text.split("\n"):
        if line.startswith(".balign"):
            line += ", 0"  # zeros, and not instructions that do nothing
        lines += [".option rvc" if line.strip().startswith("c.") else ".option norvc", line]
    source, made = f"{OUT}/reference.s", f"{OUT}/reference.{tool}"
    open(source, "w").write(".option norelax\n" + "\n".join(lines) + "\n")
    command = {"as": ["riscv64-linux-gnu-as", "-march=rv64ic", "-mno-relax"],
               "llvm": ["llvm-mc", "-triple=riscv64", "-mattr=+c", "-filetype=obj"]}[tool]
    subprocess.run(command + ["-o", made + ".o", source], check=True)
    subprocess.run(["riscv64-linux-gnu-objcopy", "-O", "binary", "-j", ".text", made + ".o",
                    made], check=True)
    return open(made, "rb").read()


def compare(name, text, expected_text=None):
    code, message, made = run_asm(text, name)
    if code:
        line = int(message) - open(TABLE).read().count("\n")
        sys.exit(f"{name}: asm refuses line {line}: {text.split(chr(10))[line - 1]}")
    for tool in ("as", "llvm"):
        good = reference(expected_text or text, tool)
        if tool == "as":  # it fills the end of the section, up to its largest .balign
            good = good[:len(made)]  # llvm-mc does not, so it checks the size
        if made != good:
            place = next((i for i, (a, b) in enumerate(zip(made, good)) if a != b), "the end")
            sys.exit(f"{name}: different from {tool} at byte {place}, "
                     f"sizes {len(made)} and {len(good)}")
    print(f"{name}: {text.count(chr(10))} lines, {len(made)} bytes, the same as as and llvm-mc")


def split(n):
    """The two parts of li and la."""
    high = ((n + 0x800) >> 12) & 0xFFFFF
    return high, n - ((n + 0x800) >> 12 << 12)


def test_instructions():
    names = set()
    for line in open(TABLE):
        words = line.split()
        if words[:2] == [".define", "instruction"]:
            names.add(words[2])
    known = set(FORMATS) | set(JUMPS) | {".byte", ".word", ".quad", "li", "la"}
    if names != known:
        sys.exit(f"instructions without a test, or missing: {names ^ known}")
    text = "\n".join(statements()) + "\n"
    compare("instructions", text)
    compare("jumps", "\n".join(jumps()) + "\n")

    ours, theirs = [], []
    for n in Range(-1 << 31, (1 << 32) - 1).good() + [0x7FFFF7FF, 0x7FFFF800, 0x800, 0x7FF,
                                                      -0x800, -0x801]:
        rd = random.choice(REGISTERS)
        high, low = split(n)
        ours.append(f"li {rd}, {n}")
        theirs += [f"lui {rd}, {high}", f"addiw {rd}, {rd}, {low}"]
    compare("li", "\n".join(ours) + "\n", "\n".join(theirs) + "\n")

    ours, theirs = [], []
    places = {}
    for i, rd in enumerate(REGISTERS * 9):  # labels 0 to 287, one every 20 bytes
        places[i] = 20 * i
    for i, rd in enumerate(REGISTERS * 9):
        target = random.choice(list(places))
        high, low = split(places[target] - places[i])
        ours += [f"L{i}: la {rd}, L{target}", ".word 0, 0, 0"]
        theirs += [f"auipc {rd}, {high}", f"addi {rd}, {rd}, {low}", ".word 0, 0, 0"]
    compare("la", "\n".join(ours) + "\n", "\n".join(theirs) + "\n")


def expect(name, text, good):
    code, message, made = run_asm(text, "data")
    if code or made != good:
        sys.exit(f"data: {name}: code {code}, line {message}, {made!r} and not {good!r}")


def little(size, *numbers):
    return b"".join((n % (1 << 8 * size)).to_bytes(size, "little") for n in numbers)


def test_data():
    base = 0x600000
    long_name = "a_long.Name_0123456789" * 6
    cases = {
        "hex": (".hex 7F45 4C46 aB cd\n.hex\n.hex 00#1", b"\x7fEL\x46\xab\xcd\x00"),
        "byte": (".byte 1, -128,255 0x7f\t-1", little(1, 1, -128, 255, 0x7F, -1)),
        "word": (".word 4294967295, -2147483648, 'A'", little(4, -1, -1 << 31, 65)),
        "quad": (".quad 18446744073709551615, -9223372036854775808, 0xfFFfffffffffffff",
                 little(8, -1, -1 << 63, -1)),
        "characters": (r".byte 'a' '#' ' ' ',' '(' ':' '\n' '\'' '\\' '\t' '\r' '\0' '\"' '" + "\"'",
                       b"a# ,(:\n'\\\t\r\0\"\""),
        "negative": (".byte -'a', -0x10, -5, -0", little(1, -97, -16, -5, 0)),
        "text": ('.asciz "a#b: \'(\\n\\t\\r\\0\\\\\\"\xe9" # end', "a#b: '(\n\t\r\0\\\"\xe9\0".encode()),
        "empty text": ('.asciz ""', b"\0"),
        "address": ("x: .word x, y\ny: .quad y - x, x - y, y, 7 - 9",
                    little(4, base, base + 8) + little(8, 8, -8, base + 8, -2)),
        "label with digits": (".word 002A, 12\n002A: .word 002A 1f\n1f:",
                              little(4, base + 8, 12, base + 8, base + 16)),
        "long label": (f"{long_name}: {long_name}x: .word {long_name}\n", little(4, base)),
        "labels on one line": ("a: b:c: .byte 1\n.word c", b"\x01" + little(4, base)),
        "label with the name of an instruction":
            ("add: a0: jal ra, add\n.word a0", little(4, 0xEF, base)),
        "balign": (".byte 1\n.balign 4\n.balign 4\n.byte 2\n.balign 1\n.balign 16",
                   b"\1\0\0\0\2" + b"\0" * 11),
        "no last new line": (".byte 1", b"\1"),
        "end with a comment": (".byte 1 # no new line", b"\1"),
        "return before the new line": (".byte 1\r\n.byte 2\r\n", b"\1\2"),
        "nothing": ("", b""),
        "no space before a comment": ("ebreak#x", little(4, 0x100073)),
    }
    for name, (text, good) in cases.items():
        expect(name, text, good)

    # The inputs are one text: a label of the first file is known in the second one.
    open(f"{OUT}/first.txt", "w").write("first: .word second\n")
    code, _, made = run_asm("second: .word first\n", "data", f"{OUT}/first.txt")
    if code or made != little(4, base + 4, base):
        sys.exit("data: two files")
    print(f"data: {len(cases) + 1} cases")


def test_errors():
    bad = [
        "foo", "addx a0, a0, a0", "ADD a0, a0, a0", ".hexa 00", ".he 00", ".define", ".define set",
        "add a0, a0", "add a0, a0, a0, a0", "add a0, a0, x5", "add a0, a0, 5", "add a0, a0, rw",
        "fence", "fence a0, rw", "ecall a0", "add", "addi a0, a0", "addi a0, a0, foo",
        "addi a0, a0, 0x", "addi a0, a0, -", "addi a0, a0, 12a", "addi a0, a0, 0xg",
        "addi a0, a0, 1-1", "addi a0, a0, --1", "addi a0, a0, 0X10", "addi a0, a0, +1",
        "addi a0, a0, 'ab'", "addi a0, a0, '", "addi a0, a0, 'a", "addi a0, a0, ''",
        r"addi a0, a0, '\q'", r"addi a0, a0, '\'", "addi a0, a0, 'a'b", "addi a0, a0, '\t'",
        "addi a0, a0, 18446744073709551616", "addi a0, a0, 0x10000000000000001",
        "addi a0, a0, 184467440737095516160", "addi a0, a0, -18446744073709551615",
        "addi a0, a0, 23058430092136939520",
        "jal ra, missing", "beq a0, a0, 8", "la a0, missing", "la a0, 0", "jal ra", "li a0",
        ".word missing", ".word a - ", ".word 1 - missing", ".byte", ".word", ".byte 256",
        ".byte -129", ".byte x", ".word 4294967296", ".word -2147483649", ".quad 0x1ffffffffffffffff",
        ".quad -9223372036854775809", ".word 1 -2147483649",
        "li a0, 4294967296", "li a0, -2147483649", "li a0, 0x1FFFFFFFF",
        ".hex 7", ".hex 7F4", ".hex 7 F", ".hex 7G", ".hex 0x10",
        ".asciz", ".asciz abc", '.asciz "abc', '.asciz "abc\\"', '.asciz "\\q"', '.asciz "a" "b"',
        '.asciz "a"b', ".asciz # \"a\"",
        ".balign", ".balign 0", ".balign 3", ".balign -4", ".balign 4 4", ".balign x",
        ".balign 0x200000", ":", "a: :",
        "c.jr zero", "c.mv a0, zero", "c.lui sp, 1", "c.lui zero, 1", "c.addi4spn a0, a0, 16",
        "c.addi16sp a0, 16", "c.lw a0, 0(s2)", "c.lw a6, 0(a0)", "c.and a0, t0", "c.lwsp zero, 0(sp)",
        "c.lwsp a0, 0(a0)", "c.nop a0", "c.li zero, 1",
        "nop\0", "\0",
    ]
    for name, (operands, shape) in FORMATS.items():
        for i, operand in enumerate(operands):
            if not isinstance(operand, list):
                for value in operand.bad():
                    words = [values(o)[0] for o in operands]
                    words[i] = value
                    bad.append(f"{name} {shape.format(*words)}")
    # A jump too far by 2 bytes, and to an odd place. The error is on the line of the jump.
    several = []
    for name, (operands, size, reach) in JUMPS.items():
        first = f"{name} " + "".join(o[0] + ", " for o in operands)
        several += [(1, f"{first}x\n.balign {reach}\nx:"),
                    (4, f"x: c.nop\n.balign {reach}\nc.nop\n{first}x"),
                    (1, f"{first}x\n.byte 1\nx:")]
    several += [(3, "a: ecall\nb: ecall\na:"), (1, "a: a: ecall"), (3, "\n# a\n  foo\nfoo"),
                (2, "ecall\n.define register a0 3"), (2, ".byte 1\n.quad 1, 2, foo\n")]

    lines = open(TABLE).read().count("\n")
    cases = [(1, text) for text in bad] + several
    for line, text in cases:
        code, message, made = run_asm(text + "\n", "error")
        if (code, message, made) != (1, f"{lines + line}\n", None):
            sys.exit(f"error not detected, or bad line: {text!r}: code {code}, "
                     f"line {message.strip()} and not {lines + line}")

    files = [[], ["/dev/null"], [f"{OUT}/x", "missing.txt"], [f"{OUT}/x", TABLE, "missing.txt"],
             [f"{OUT}/x", "."], ["missing/x", TABLE], ["/dev/full", TABLE, f"{OUT}/first.txt",
                                                       f"{OUT}/second.txt"]]
    open(f"{OUT}/second.txt", "w").write("second:\n")
    for arguments in files:
        run = subprocess.run(["sh", "run.sh", f"{OUT}/asm", *arguments], capture_output=True)
        if (run.returncode, run.stderr) != (1, b"0\n"):
            sys.exit(f"error of file not detected: {arguments}: {run}")
    print(f"errors: {len(cases)} errors in the text, {len(files)} errors of files")


def test_garbage():
    """A damaged text gives a result or an error, but asm does not crash and does not loop."""
    good = "\n".join(random.sample(list(statements()), 60)).encode() + \
        b"\nx: .asciz \"a\\n\"\n.hex 0011\n.balign 8\nla a0, x\n.word x - x, 'a'\n"
    codes = []
    for _ in range(150):
        text = bytearray(good)
        for _ in range(random.randrange(1, 4)):
            place = random.randrange(len(text))
            text[place:place + random.randrange(3)] = random.choice(
                [b"", b"'", b'"', b"\\", b"\n", b"#", b":", b"-", b"\0", b"\xff", b" ", b"9", b"."])
        codes.append(run_asm(bytes(text), "garbage")[0])
    for _ in range(50):
        codes.append(run_asm(random.randbytes(300), "garbage")[0])
    if not set(codes) <= {0, 1}:
        sys.exit(f"garbage: codes {sorted(set(codes))}")
    print(f"garbage: {len(codes)} damaged texts, {codes.count(0)} accepted, no crash")


def test_speed():
    pool = list(statements())
    lines = []
    for i in range(60000):
        if i % 15 == 0:
            lines.append(f"function_{i}:")
        if i % 10 == 0:
            lines.append(f"  jal ra, function_{random.randrange(4000) * 15}")
        else:
            lines.append(f"  {random.choice(pool)}")
    text = "\n".join(lines) + "\n"
    missing = max(0, 1_050_000 - len(text)) // 60000 + 1
    text = "\n".join(line + " #" + "x" * missing for line in lines) + "\n"
    start = time.time()
    code, message, made = run_asm(text, "speed")
    seconds = time.time() - start
    memory = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss // 1024
    if code or seconds > 20:
        sys.exit(f"speed: code {code}, line {message}, {seconds:.1f} s")
    print(f"speed: {len(text)} bytes, 60000 statements, 4000 labels: {seconds:.2f} s in qemu, "
          f"{len(made)} bytes made, at most {memory} MB of memory")
    if made != reference(text.replace("#" + "x" * missing, ""), "as"):
        sys.exit("speed: different from as")


globals()[f"test_{sys.argv[1]}"]()
