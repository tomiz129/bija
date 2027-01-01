# Development roadmap

**English** · [日本語](開発方針と計画.md)

The first milestone is a small program with a predictable result in both profiles. Specify accepted inputs, rejected inputs with a location and error code, and runtime failures before implementing each rule.

## Dependencies

1. L0. Parse, resolve and type-check bindings, expressions and control flow. Keep checked arithmetic consistent across profiles and optimization levels.
2. L1. Check collections, bounds, variants, exhaustive matching and error propagation. Implement just enough generic machinery for typed results.
3. L2. Verify borrowing and cleanup on success, early return and allocation failure. Test allocator lifetimes before exposing buffers.
4. L3. Extend modules, visibility, type parameters and constraints. Compare rejection cases across compilers.
5. L4. Exercise freestanding code generation and explicit resources on a virtual board. Separate low-level permissions from service authorization.
6. L5. Compare pipelines, scripts and interactive execution against compiled programs.
7. L6. Test task lifetimes, contracts and consistent access to operations across interfaces.

These tracks overlap. Working examples cover portions of several tracks. Check the [implementation](language/implementation.md) and [ARM64 target](language/ARM64.md) for limits.

## Acceptance

Pair programs with expected output or diagnostics. Check that failures occur for the intended reason. Require repeatable builds and record skipped tests separately. A passing demo only covers its exercised path.
