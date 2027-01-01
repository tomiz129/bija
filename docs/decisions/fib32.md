# Profiling fib(32)

**English** · [日本語](fib32の計測.md)

Historical design record. See the [language specification](../specification.md) for current behavior.

The VM median was 320.4 ms. Compiled execution took 239.3 ms and preallocation took 237.7 ms. Across 7,049,155 calls the history grew four times and the value stack five times. Maximum pending depth was 32. Capacity changes alone could not explain the cost. Investigate generic values and indirect dispatch separately.

## Examples from the review

```sh
cargo build --release --locked --offline
work=$(mktemp -d)
sed 's/fibonacci(10)/fibonacci(32)/' examples/fibonacci.bija > "$work/fib32.bija"
target/release/bija build "$work/fib32.bija" -o "$work/fib"
target/release/bija run "$work/fib32.bija"
"$work/fib"
```
