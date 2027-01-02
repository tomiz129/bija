<h1><a href="docs/brand/README.md"><img src="docs/brand/logo.png" alt="Bija" width="336"></a></h1>

**English** · [日本語](README.ja.md)

English is the source of truth for Bija documentation. Japanese editions follow the English text.

**From a few lines of script to an operating system.**

Bija is a statically typed language that treats **the language itself as a user interface**. What do you have to specify when writing code? What can you tell at a glance when reading it? Where can you check an assumption? Those questions guide the design of the syntax, diagnostics and editor tools.

Bija means “seed”. The aim is to let a small script grow into an application and ultimately support kernel development. The prototype runs scripts and programs on a host computer. A subset can boot on a virtual ARM64 board.

[A Tour of Bija](https://tomiz129.github.io/bija/tutorial/README.html) · [Language specification](docs/specification.md) · [Editor setup](tools/vscode/README.md)

## Three design principles

### 1. Design the language for the people who use it

**The layout of code should reflect its meaning.** Keep related information together and give different effects distinct forms. In the example below, `height = 4` takes more space than `4`, but it tells you which dimension changes without asking you to remember the order of the arguments.

Which line gives a method permission to resize the rectangle?

```bija
print(rect.area())
rect!.resize(height = 4, width = 5)
print(rect#.finish())
```

In this [working example](examples/methods.bija), the first line reads the area. The `!` on the second permits mutation. On the third, `#` transfers ownership. You can no longer use `rect` after that call. You can see all three effects without opening the method definitions.

Block boundaries follow the same principle. A colon opens a block and a period on its own line closes it. Losing indentation while pasting code leaves the boundaries intact. Run `bija fmt` to restore indentation. See the [six UI/UX criteria](docs/visual-design.md).

### 2. Write down intent and let the compiler infer what follows

```bija
let price = 120
var total = price * 3
total -= 10
print(total)
```

The price stays fixed, but the total can change when you apply a discount. Express that distinction with `let` and `var`. The compiler infers `Int` for both from their initial values. The program prints `350`.

### 3. Let readers inspect information that writers can omit

Which input could be the source of the reference returned by [longer](examples/longer.bija)?

```sh
bija borrows examples/longer.bija
```

```text
examples/longer.bija:1:4 longer  from a, b (推論)
```

The compiler infers both possible sources. You can see the result in the terminal or [in Vim](docs/specification.md#lifetime) without changing the source file. A public function with several possible sources must declare its contract explicitly.

## Run the prototype

Use stable Rust 1.88 or later and Cargo. From the repository root on macOS or Linux, run the following commands. Cargo downloads dependencies on the first build.

```sh
cargo build --release --locked
export PATH="$PWD/target/release:$PATH"
bija run examples/hello.bija
```

The [hello script](examples/hello.bija) prints `こんにちは、Bija！`. Repeat the export in a new terminal or call `./target/release/bija` directly. Use the `.bija` extension for the entry file and imported modules. For example, `import math` looks for a sibling file named `math.bija`.

The [package manager](docs/packages.md) is built into `bija`. In an empty directory, run `bija init demo` and then `bija run`. Add a local library with `bija add ../math` and inspect dependencies with `bija tree`. Resolution is written in [Bija](tools/package.bija) and works offline.

Try the [experimental HTTP client](packages/http/README.md) for an example of a Bija library and a local app using it.

### Try a script or an interactive session

```text
let name = "Bija"
print("こんにちは、${name}！")
```

```sh
bija run examples/hello.bija
bija run examples/scores.bija
```

```sh
bija repl
```

```text
>>> let x = 10
>>> let y = 20
>>> x + y
30
>>> fn add(a Int, b Int) Int:
...     return a + b
... .
>>> add(x, y)
30
```

The REPL prints expression values. At `>>>` enter new code. At `...` continue the current block. Up and down recall session history. A colon starts indentation and a leading period returns to the opener. Wrap a pipeline with leading `|>` lines in `:begin` and `:end`. Use `:vars`, `:cancel`, `:reset`, `:help` and `:quit` to manage the session.

### Pass arguments or read CSV

```sh
bija run examples/total.bija -- '120, 30' -10
```

The [argument example](examples/total.bija) splits the arguments after `--` on commas and prints `合計 140`. Empty or invalid integers produce an error without a partial total.

```sh
bija run examples/sales/main.bija < examples/sales/sales.csv
```

The [sales example](examples/sales/main.bija) reads [two columns](examples/sales/sales.csv) without a header, one record at a time. Quoted names may contain commas or newlines. The total is 140.

### Build a standalone program

```sh
cargo build --release --locked
./target/release/bija build examples/scores.bija -o target/scores
./target/scores
```

The host backend translates checked code into Rust functions. Building requires Cargo and cached dependencies. The resulting executable runs on the host without the original source or Cargo. Existing outputs are never overwritten.

### Boot an ARM64 image

```sh
bija build --target aarch64-virt examples/virt/main.bija -o target/hello.bin
```

The [virtual board example](examples/virt/main.bija) prints `Bija on ARM64` and `55` over serial. You need Clang and rust-lld. See the [ARM64 guide](docs/language/ARM64.md). An ordinary host build with `--profile system` still uses the host OS and heap.

### Explore the examples

| Topic | Try |
|---|---|
| Collections | [Array and List](examples/queue.bija), [Map and Set](examples/grades.bija), [slices](examples/slices.bija), [tuples](examples/divide.bija) |
| Functions | [Defaults](examples/arguments.bija), [structs](examples/rectangle.bija), [methods](examples/methods.bija) |
| Control flow | [Grading](examples/grade.bija), [arrays](examples/scores.bija), [type aliases](examples/lookup.bija) |
| Fibonacci | [Recursion](examples/fibonacci.bija) and [iteration](examples/iterative.bija) both print 55 |

```sh
bija check examples/fibonacci.bija
bija run examples/fibonacci.bija
bija run examples/iterative.bija
bija run examples/arguments.bija
bija run examples/rectangle.bija
bija run examples/methods.bija
bija run examples/grade.bija
bija run examples/summary.bija
bija run examples/delivery.bija
bija run examples/results.bija
bija run examples/lookup.bija
bija run --profile system examples/fibonacci.bija
bija run examples/scores.bija
```

A successful check is silent unless there are warnings. The REPL and `run` use the virtual machine.

## Development and testing

Run `cargo test` for regression tests. Compare the host builds and VM against expected output with this command.

```sh
cargo test --release --locked --test examples_build -- --ignored --nocapture
```

The [self-hosted compiler](bootstrap/compiler.bija) supports a subset of the language. With Clang and no Rust installation, run `mkdir -p target` and `sh tools/selfhost.sh target/bija-native`. Try `sh tools/selfhost.sh run examples/total.bija -- 1,2 3`. See [bootstrapping](docs/specification.md#selfhost).

## Documentation

Start with [Hello, World!](https://tomiz129.github.io/bija/tutorial/01.html), [slices](https://tomiz129.github.io/bija/tutorial/17.html) or [ownership transfer](https://tomiz129.github.io/bija/tutorial/24.html). The [quick reference](https://tomiz129.github.io/bija/tutorial/reference.html) links syntax to examples. Run `cargo run --quiet --example tutorial -- --html` and open `target/tutorial/README.html` for the offline tour.

- [Language specification](docs/specification.md) and [implementation status](docs/language/implementation.md)
- [Types and modules](docs/language/types-and-modules.md), [keywords and symbols](docs/keywords.md)
- [Visual design](docs/visual-design.md) and [coding conventions](docs/style.md)
- [Roadmap](docs/roadmap.md), [project vision](docs/vision.md), [initial draft](docs/initial-specification.md)
- [Design records](docs/decisions/README.md), [logo](docs/brand/README.md), [website](tools/site/README.md)
