# Generated integer rewrites

**English** · [日本語](integer-rules.ja.md)

The Rust compiler reads [integer rules](../../rules/integers.rules) at build time. For example, `x / 1 => x` leaves the value of `x` on the stack. For an integer parameter `x` the expression needs one load, saving a literal push and a checked division. An expression such as `read() / 1` still calls `read()` once and propagates any error.

## How it works

[Cargo's build script](../../build.rs) runs the [generator](../../rules/generate.rs) when the rules or generator change. It writes a deterministic Rust matcher to `OUT_DIR/integer_rules.rs`. Cargo compiles the matcher into Bija. There is no rules file to install with the executable. Leave the generated file out of Git.

[Expression lowering](../../src/compiler/expressions.rs) applies the matcher while the integer type is known and before emitting the redundant operations. The VM, REPL, host build and ARM64 backend share the resulting instructions. This avoids repairing jump offsets or borrow records. The independent Bija bootstrap compiler does not read these rules.

## Changing a rule

1. Use one rule per line. `//` starts a comment. The only forms are `x op literal => x` and `literal op x => x`. Enable each direction explicitly. For example, `x - 0` is safe but `0 - x` changes the sign.
2. The generator accepts only validated operator, side and neutral-value combinations. A new operator requires a safety review and a change to the generator. Check all integer widths, signedness and failure behavior. Only numeric literals may disappear. Even a call known to return zero may perform I/O. Replacing `x * 0` with zero could suppress effects or overflow in `x`.
3. Run `cargo test --test rule_generator`, `cargo test --lib rewrite::` and `cargo test --test operators`. These check rule syntax, emitted instructions, all signed and unsigned byte values against parameterized arithmetic, side effects and diagnostics. Run `cargo test` and `cargo test --test examples_build -- --ignored` before merging.

Rules are an implementation detail. No new Bija syntax or build flags are required.
