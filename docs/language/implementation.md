# Reference implementation

**English** · [日本語](最小処理系.md)

The Rust implementation defines current behavior. See the [specification](../specification.md) for syntax and the [tour](../tutorial/README.md) for runnable programs.

The [package resolver](../../tools/package.bija) uses `args()`, `print` and `read_line()`. The [host adapter](../../src/package.rs) answers manifest requests, applies validated edits and supplies direct import edges. Package access gives no file permissions to user code. The [integration tests](../../tests/packages.rs) cover the CLI and compiled applications. Self-host tests compare the resolver’s output against the VM.

## Build and exercise the compiler

Use stable Rust with the minimum version in [Cargo.toml](../../Cargo.toml). The REPL uses rustyline for editing and history. Run commands from the repository root.

```sh
cargo run --quiet -- check examples/fibonacci.bija
cargo run --quiet -- run examples/fibonacci.bija
cargo run --quiet -- run examples/iterative.bija
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo test --locked --release
```

```rust
use bija::{compile_source, Value::Int};

let source = "fn add(a Int, b Int) Int:\n\treturn a + b\n.\n";
let program = compile_source(source).unwrap();
let result = program.run("add", &[Int(2), Int(3)], std::io::sink()).unwrap();
assert_eq!(result, Int(5));
```

```text
demo.bija:1:5 [E_RESERVED] default は when と match の末尾の分岐に使います。名前には fallback などを使ってください
let default = 1
    ^
```

```sh
cargo test --locked --test parity -- --include-ignored
```

## Execution limits

Host run, build and REPL allow 16,384 simultaneous calls including the entry point. This is the next power of two above the existing 12,000-call test. R_STACK identifies the call site. A stored REPL function uses the definition listing and the current submission ends without closing the session.

Selected integer loops lower to Rust loops with i64 locals. Some single-argument recursion uses fixed storage. Short decreasing double recursion may expand up to five leaf levels if enough depth remains. Other programs retain general instruction execution. See [measurements](../decisions/host-performance.md).

## Checking

Test named arguments and defaults, explicit conversions, alias expansion, exhaustive patterns, error propagation and deferred cleanup on every exit path. Check array and list indices once per update. Independent fields can be borrowed together. Overlap with a mutable path fails, methods cover the receiver and uncertain return origins protect the entire source. Mutable indexed arguments are unsupported.

A condition in `if`, a `when` arm or a conditional `for` may use a mutable borrow. Combining it with `and` or `or` anywhere in the same condition is a compile-time error (`E_CONDITION`).

Use indirection to break recursive layouts. Apply visibility and generic constraints at module boundaries. Compare diagnostics and output across execution modes. The bootstrap has separate coverage. Hardware operations are restricted to System code and the [ARM64 subset](ARM64.md).
