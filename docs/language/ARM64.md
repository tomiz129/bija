# ARM64 virtual board

**English** · [日本語](ARM64.ja.md)

The freestanding System target runs a restricted program on a virtual board. Build the UART example from the repository root. The toolchain uses Clang and rust-lld. The emulator tests use Unicorn.

```sh
cargo run --quiet -- build --target aarch64-virt examples/virt/main.bija -o target/hello.bin
```

```sh
mkdir -p target
clang -I"$UNICORN_DIR/include" tools/virt-run.c "$UNICORN_DIR/lib/libunicorn.a" -o target/virt-run
BIJA_ARM64_RUNNER="$PWD/target/virt-run" cargo test --test arm64 -- --ignored
```

The UART status register is at `0x09000018`. Check transmit readiness before writing to `0x09000000`. Use volatile U32 access inside the restricted MMIO boundary. The addresses belong to the example board.

The subset includes Int, Bool, Byte, U32, U64 and limited string literals. The runtime bounds calls at 256 and slots at 8192. Exceeding a stack limit raises R_STACK. Host limits do not apply here.
