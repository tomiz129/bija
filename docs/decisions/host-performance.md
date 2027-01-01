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
