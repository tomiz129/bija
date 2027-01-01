# Development roadmap

**English** · [日本語](開発方針と計画.md)

The first milestone is a small program with a predictable result in both profiles. Specify accepted inputs, rejected inputs with a location and error code, and runtime failures before implementing each rule.

## First standalone release

The immediate target is a script that can grow into a small application. Keep the kernel path viable with a separate System test. Resolve conflicting results before adding syntax.

| Area | Release check |
|---|---|
| Language core | Give each rule a passing example and a failing one where applicable. Test diagnostic code, location and useful advice. Compare VM and host builds on both normal and failing paths. Record intentional compatibility breaks with migration examples. |
| Library and Application | Read text, validate input, aggregate a collection across modules and propagate a failure. Exercise empty input and cleanup paths. |
| System | Boot the freestanding ARM64 example and compare UART output. Keep allocation restrictions and unsafe operations explicit. |
| Tools | Verify the REPL, formatter idempotence, tour examples in both languages, and the three-stage bootstrap. Keep an explicit list of differences between implementations. |

A shell, GUI, IPC, capability-based services and a complete OS remain long-term projects. Their APIs do not gate this release. No release is declared by this plan.

For generics, check fixed facts at definition time first. Next check interface obligations against symbolic parameters and test public templates in importing modules. Add generic record methods and exported interfaces separately, with visibility tests. For loans, improve explanations before relaxing indexed access or allowing borrowed collection elements. Keep exclusive parent/child conflicts. See the [small usability study](decisions/usability.md).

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
