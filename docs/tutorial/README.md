# Learn Bija

**English** · [日本語](README.ja.md)

<img src="../brand/logo.png" alt="Bija" width="240">

[Start with Hello, World!](01.md) · [Diagnostics](reference.md) · [Specification](../specification.md)

Start with one line, build a receipt calculator and process CSV records. Finish with a daily report. Follow the setup in lesson 1. Each chapter includes executable examples, expected results and an exercise. Japanese text in quoted strings, test inputs and output is shared with the Japanese edition.

## Read offline

```sh
cargo run --quiet --example tutorial -- --html
```

Open `target/tutorial/README.html`. Use the language link on each page to switch editions. See [editor setup](../../tools/vscode/README.md) for syntax highlighting and formatting.

## Practice

Save examples in separate files. Predict the output, run the code and change one input. Use the last command below to compare your own solution with the expected output. Only run code you trust. The checker compares results and does not enforce the implementation technique.

```sh
bija run hello.bija
cargo run --quiet --example tutorial -- 01
cargo run --quiet --example tutorial -- 01 answer.bija
```


## First steps

- [01  Hello, World!](01.md)
- [02  Print a receipt](02.md)
- [03  Choose the shipping fee](03.md)
- [04  Repeat a calculation](04.md)
- [05  Project — Quote a price including shipping](05.md)

## Organizing data

- [06  Count characters in Unicode text](06.md)
- [07  Store line items in arrays and lists](07.md)
- [08  Look up keys and compare sets](08.md)
- [09  Give data its own operations](09.md)

## Ownership and errors

- [10  Read, modify or take ownership](10.md)
- [11  How long does a borrow last?](11.md)
- [12  Model delivery and failure](12.md)
- [13  Plan for overflow](13.md)

## Building tools

- [14  Reuse code across types](14.md)
- [15  Split a program into modules](15.md)
- [16  Read arguments and standard input](16.md)
- [17  Project — Total a CSV file](17.md)

## Systems and resources

- [18  Clean up on exit](18.md)
- [19  Traverse recursive data](19.md)
- [20  Project — Send one character over UART](20.md)

## Final project

- [21  Final project — Daily sales report](21.md)

## Maintaining the guide

Run `cargo test --example tutorial`. Chapters use fenced Bija source followed by optional input and output or a diagnostic. Each exercise contains a single solution. Keep both editions’ test fixtures identical. This guide covers the Rust implementation. See [bootstrap limitations](../specification.md#selfhost).

The structure draws on the [Rust Book](https://doc.rust-lang.org/book/ch00-00-introduction.html), [Go tutorials](https://go.dev/learn/) and [Zig samples](https://ziglang.org/learn/samples/).
