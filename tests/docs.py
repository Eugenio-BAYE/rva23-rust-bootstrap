# Copyright (C) 2026 Eugenio BAYE
#
# Run the commands of docs/chain.md and docs/rust2.md in their order, and compare the results
# with the ones that the pages give. Usage: python3 tests/docs.py
# Needs qemu-riscv64 and curl, but not rustc.
#
# The first line of a block says what it is:
#   ```sh      commands to run. They must not fail
#   ```output  lines that the commands before must write. A comment can follow the words of a line
#   ```        not tested
# If the text after some commands starts with "The result is `42`" or "It writes `42`", then 42
# must be the last line that they write.

import pathlib
import re
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
PAGES = ["docs/chain.md", "docs/rust2.md"]
TIME_LIMIT_SECONDS = 15 * 60
START = "== start of block "
END = "== end of block "


class Block:
    def __init__(self, page, line, kind, text, text_after):
        self.place = f"{page}:{line}"
        self.kind = kind
        self.text = text
        self.text_after = text_after


def read_blocks(page):
    parts = re.compile(r"^```(\w*)\n(.*?)^```\n(?=\s*(.*?)$)", re.M | re.S)
    content = (ROOT / page).read_text()
    for part in parts.finditer(content):
        line = content.count("\n", 0, part.start()) + 1
        yield Block(page, line, *part.groups())


def make_script(blocks, directory):
    """All the commands in one script, because a block uses the variables of the ones before."""
    lines = []
    page = None
    for block in blocks:
        if block.kind != "sh":
            continue
        if page != block.place.split(":")[0]:
            page = block.place.split(":")[0]
            lines.append(f"cd '{ROOT}'")
        lines.append(f"echo '{START}{block.place}'")
        lines.append(block.text.replace("/tmp/chain", directory))
        lines.append(f'echo "{END}$?"')
    return "\n".join(lines)


def run(script, directory):
    """What the commands of each block write, and the exit code of the last one."""
    forbidden = pathlib.Path(directory, "forbidden")
    forbidden.mkdir()
    rustc = forbidden / "rustc"
    rustc.write_text("#!/bin/sh\necho 'The pages must not use rustc'\nexit 1\n")
    rustc.chmod(0o755)
    script = f"PATH='{forbidden}':$PATH\n{script}"
    result = subprocess.run(
        ["bash", "-c", script],
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        errors="replace",
        timeout=TIME_LIMIT_SECONDS,
    )
    found = {}
    for part in result.stdout.split(START)[1:]:
        place, rest = part.split("\n", 1)
        output, _, code = rest.partition(END)
        found[place] = (output, code.strip())
    return found


def is_written(line, output):
    """The spaces can be different, and the line of the page can have more words: a comment."""
    words = line.split()
    written_lines = [written.split() for written in output.splitlines()]
    return any(written and words[: len(written)] == written for written in written_lines)


def find_errors(blocks, found):
    output = ""
    for block in blocks:
        if block.kind == "sh":
            output, code = found.get(block.place, ("", "none"))
            if code != "0":
                yield f"{block.place}: exit code {code}\n{output[-500:]}"
            answer = re.match(r"(?:The result is|It writes) `([^`]+)`", block.text_after)
            if answer and output.splitlines()[-1:] != [answer[1]]:
                yield f"{block.place}: not {answer[1]}\n{output[-500:]}"
        elif block.kind == "output":
            for line in block.text.splitlines():
                if not is_written(line, output):
                    yield f"{block.place}: nothing writes this line: {line}"


def main():
    blocks = [block for page in PAGES for block in read_blocks(page)]
    with tempfile.TemporaryDirectory() as directory:
        found = run(make_script(blocks, f"{directory}/chain"), directory)
    errors = list(find_errors(blocks, found))
    for error in errors:
        print("WRONG", error)
    print(f"{len(found)} blocks of commands, {len(errors)} errors")
    print("ALL OK" if not errors else "WRONG")
    sys.exit(bool(errors))


main()
