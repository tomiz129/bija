"""Run from the repository root with python3 benches/host/measure.py."""
from pathlib import Path
from tempfile import TemporaryDirectory
import statistics
import subprocess
import time


def measure(command, expected, count=5):
    subprocess.run(command, check=True, stdout=subprocess.DEVNULL)
    times = []
    for _ in range(count):
        start = time.perf_counter()
        value = subprocess.check_output(command)
        times.append(time.perf_counter() - start)
        if value != expected:
            raise RuntimeError(f"{command}: unexpected {value!r}")
    return statistics.median(times)


root = Path(__file__).resolve().parents[2]
cases = Path(__file__).resolve().parent
subprocess.run(["cargo", "build", "--release", "--offline", "--locked", "--bin", "bija"],
               cwd=root, check=True)
with TemporaryDirectory() as temp:
    reference = Path(temp) / "reference"
    subprocess.run(["rustc", "-O", "-C", "overflow-checks=yes",
                    cases / "reference.rs", "-o", reference], check=True)
    for case, expected in [("fib", b"9227465\n"), ("modulo", b"299999995\n"),
                           ("list", b"92500000\n"), ("text", b"4000000\n"),
                           ("point", b"12999991\n"), ("format", b"10888890\n")]:
        binary = Path(temp) / case
        subprocess.run([root / "target/release/bija", "build", cases / f"{case}.bija",
                        "-o", binary], cwd=root, check=True)
        rust = measure([reference, case], expected)
        bija = measure([binary], expected)
        if case == "format":
            reuse = measure([reference, "reuse"], expected)
            print(f"format (Rust buffer reuse): Rust {reuse:.5f}s, Bija {bija:.5f}s, Bija/Rust {bija/reuse:.2f}")
        print(f"{case}: Rust {rust:.5f}s, Bija {bija:.5f}s, Bija/Rust {bija/rust:.2f}")
