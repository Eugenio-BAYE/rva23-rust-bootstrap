#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Eugenio BAYE
#
# Compare the small assembler of rustc/ with the one of LLVM, that is in the rustc of this
# computer. Also check that it refuses what it does not know.
# Usage: tests/assembler.sh

root=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work" || exit 1
rustc -A warnings --edition 2024 -o assembler "$root/tests/assembler.rs" || exit 1

registers="zero ra sp gp tp t0 t1 t2 s0 s1 a0 a1 a2 a3 a4 a5 a6 a7 s2 s3 s4 s5 s6 s7 s8 s9 s10 s11 t3 t4 t5 t6"
{
    printf '%s\n' nop ret ecall ebreak pause "mv a0, x17" "addi x5, x31, 0x7ff"
    for register in $registers; do
        echo "mv $register, t0"
        echo "mv t0, $register"
        echo "ld $register, 8($register)"
        echo "sd $register, 16($register)"
    done
    for number in -2048 -1 0 1 31 32 33 2047; do
        echo "addi sp, sp, $number"
        echo "ld a0, $number(sp)"
        echo "sd a0, $number(sp)"
    done
} > lines

{
    echo '#![no_std]'
    # norvc: only instructions of 4 bytes, like ours
    echo 'core::arch::global_asm!(r"'
    echo '.option norvc'
    cat lines
    echo '");'
} > expected.rs
rustc --target riscv64gc-unknown-linux-gnu --edition 2024 --crate-type lib --emit=obj -o expected.o expected.rs || exit 1
./assembler < lines > found || exit 1
python3 -I -c 'import sys; sys.exit(open("found", "rb").read() not in open("expected.o", "rb").read())' ||
    { echo "WRONG: other bytes than LLVM"; exit 1; }

while read -r line; do
    ./assembler <<< "$line" > /dev/null && { echo "WRONG: accepted $line"; exit 1; }
done << 'EOL'
addi a0, a0, 2048
addi a0, a0, -2049
mv a0, x32
mv a0
ld a0, 8
vadd.vv v0, v1, v2
EOL
echo "same bytes as LLVM: $(wc -l < lines) instructions"
