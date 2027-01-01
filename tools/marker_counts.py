"""Estimate visual cost on formatted Bija. Ignore strings and line comments.

This intentionally counts source glyphs, not type-checked moves. Multiline
literals, interpolation expressions and block comments need manual review.
"""
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[1]
SKIP = re.compile(r'"(?:\\.|[^"\\])*"|//.*')


def report(label, files):
    lines = markers = headers = touched = 0
    for path in files:
        before = markers
        for raw in path.read_text(encoding="utf-8").splitlines():
            line = SKIP.sub("", raw).strip()
            if not line:
                continue
            lines += 1
            count = line.count("#")
            markers += count
            if re.match(r"(?:pub )?fn ", line):
                headers += count
        touched += markers > before
    print(f"{label}: {markers} markers ({headers} in headers), {lines} lines, "
          f"{touched}/{len(files)} files, {100 * markers / max(1, lines):.2f} per 100 lines")


if __name__ == "__main__":
    report("examples", list((ROOT / "examples").rglob("*.bija")))
    report("bootstrap", [ROOT / "bootstrap/compiler.bija"])
