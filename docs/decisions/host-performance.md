# Host performance

**English** · [日本語](ホスト実行速度.md)

Historical design record. See the [language specification](../specification.md) for current behavior.

Run `python3 benches/host/measure.py` with Cargo, rustc and cached dependencies. The harness verifies results, includes startup and excludes compilation. Rust overflow checks stay enabled. The first measurements compare seconds. The later leaf expansion experiment uses milliseconds. Results depend on hardware and workload.

| Workload | Before | After | Rust | Ratio |
|---|---:|---:|---:|---:|
| [fib(35)](../../benches/host/fib.bija) | 0.15415 | 0.06455 | 0.03230 | 2.00 |
| [Modulo](../../benches/host/modulo.bija) | 2.69091 | 0.05541 | 0.06078 | 0.91 |
| [List reads](../../benches/host/list.bija) | 0.63559 | 0.01867 | 0.01082 | 1.72 |

| Workload | Bija | Rust | Bija / Rust |
|---|---:|---:|---:|
| fib(35) | 9.38 | 32.52 | 0.29 |
| Modulo | 55.26 | 55.05 | 1.00 |
| List reads | 18.06 | 10.20 | 1.77 |

## Checked range loops on the host

On macOS arm64 with rustc 1.101.0, median milliseconds over five runs after warmup. The baseline uses the compiler before c9c4773. Each ratio uses the Rust run paired with the optimized build. Short tests include process startup.

| Case | Before | After | Rust | Bija/Rust |
|---|---:|---:|---:|---:|
| [fib](../../benches/host/fib.bija) | 8.99 | 9.85 | 33.78 | 0.29 |
| [modulo](../../benches/host/modulo.bija) | 60.59 | 54.84 | 57.58 | 0.95 |
| [list](../../benches/host/list.bija) | 18.80 | 11.27 | 10.48 | 1.08 |
| [text](../../benches/host/text.bija) | 68.97 | 9.02 | 7.73 | 1.17 |
| [point](../../benches/host/point.bija) | 53.59 | 3.43 | 3.00 | 1.14 |
| [format](../../benches/host/format.bija) | 198.76 | 13.01 | 63.55 | 0.20 |

The text case trims alternating UTF-8 strings and counts bytes. Borrowed views avoid cloning the backing storage. A short leaf function such as score can use invariant integer fields directly, while retaining call-depth and arithmetic checks. Repeated reads can amortize packing a single integer table. Limit the extra space to 32 KiB and fall back if reservation fails.

The format case measures temporary allocation. A buffer can be cleared each iteration because the result stays inside the loop. The Rust column uses format! each time. With explicit buffer reuse in Rust, the reference took 17.32 ms and the ratio was 0.75. This does not measure allocation of persistent objects.

These results apply to supported straight-line, unit-step ranges in host builds. Branches, writes through arguments and cleanup calls retain the regular path. The measurements do not establish a bound for the VM, package manager, arbitrary collections or applications.
