#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Eugenio BAYE
#
# Test seed and asm. Usage: tests/first_tools.sh
# Needs qemu-riscv64 and python3, and as references llvm-mc and riscv64-linux-gnu-as.

root=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work" || exit 1
set -e
cp "$root"/{seed,seed.hex,asm,asm.hex,riscv.txt,elf.txt} "$root"/tests/first_tools/* .
mkdir build
# The programs can only use RV64I + C
echo 'exec timeout 60 qemu-riscv64 -cpu rv64i,c=true "$@"' > run.sh

echo "== seed makes itself, and asm"
sh run.sh ./seed build/seed seed.hex
cmp build/seed seed
sh run.sh ./seed build/asm asm.hex
cmp build/asm asm

echo "== The bytes agree with the assembly text of the comments"
python3 check_hex.py seed.hex seed
python3 check_hex.py asm.hex asm

echo "== seed"
timeout 60 python3 test_seed.py

echo "== A program with elf.txt"
sh run.sh build/asm build/hello riscv.txt elf.txt hello.txt
sh run.sh build/hello > build/hello.out
printf 'Hello, "asm"\n' | cmp - build/hello.out

echo "== asm"
for group in instructions data errors garbage speed; do
    timeout 60 python3 test_asm.py "$group"
done
echo "ALL OK"
