# Bija language specification

**English** · [日本語](言語仕様.md)

The English edition specifies the current Rust implementation. Where an earlier design proposal differs, use this guide and the executable examples. Save source as `.bija`. The command is `bija`. Japanese strings and output are preserved in both editions.

[1. Your first program](#start) · [2. Names and types](#names) · [3. Branches and loops](#flow) · [4. Functions](#functions) · [5. Ownership and borrowing](#ownership) · [6. Lifetimes](#lifetime) · [7. Structs, aliases and generic types](#generics) · [8. Modules](#modules) · [9. Strings and collections](#data) · [10. Absence, failure and cleanup](#errors) · [Numbers](#numbers) · [Limits](#limits) · [Bootstrap](#selfhost)

<a id="start"></a>
## 1. Your first program

Run a UTF-8 file with `bija run file.bija`. Top-level statements form a script. When defining functions, move executable statements into `fn main()`. Use one statement per line. A colon at the end of a header opens a block. A period on a line by itself closes it. Indentation does not select the scope. Run `bija fmt file.bija` to preview canonical indentation. Multiline strings have their own whitespace rules.

The closing period must be the only code on its line. A trailing comment such as `. // main` or `. /* main */` is allowed. A `when` or `match` closes with one period for the whole statement.

The example iterates over three prices. The accumulator changes on each iteration. Each output block below is checked against the preceding example.

```bija
let sales = [120, 30, 50]
var total = 0

for amount in sales:
	total += amount
.

print("売上は${total}円です")
```

```output
売上は200円です
```

<a id="names"></a>
## 2. Names and types

Use `let` by default and `var` for reassignment. Redeclaring a visible binding gives `E_DUP` regardless of type, including in a nested block or the REPL. A block-local name becomes available again after the block ends.

Replace legacy `const` declarations with `let`. File-level bindings alongside functions require constant initializers. Locals can hold runtime values. Naming a conversion result separately keeps the original available.

```bija
let price = 120
let quantity = 3
let total = "${price * quantity}円"
print(total)
```

```output
360円
```

<a id="flow"></a>
## 3. Branches and loops

Use `if` for one guard. It has no else arm. Use `when` for ordered conditions and `match` to classify a value evaluated once. Both are statements. One period closes the entire construct. The optional fallback is spelled `default:` and must be last. Match must cover all possibilities. Overlapping alternatives are rejected.

### Choosing a value

`condition ? a : b` evaluates the `Bool` condition once, then evaluates only `a` if true or only `b` if false. Both arms must have the same type. Both are checked even for a constant condition, including errors such as division by a constant zero.

```bija
let score = 85
let label = score >= 80 ? "pass" : "retry"
print(label)
```

```output
pass
```

The ternary operator binds more loosely than `and`, `or` and pipelines. Write `(ready ? a : b) |> show` to pipe the selected value. The formatter puts spaces around `?` and the separating `:`. To keep each choice easy to scan, nesting in any operand is an error (`E_TERNARY`), even with parentheses. Use a separate `let` for an independent choice or `when` for several cases.

Normal ownership rules apply. After `let chosen = ready ? a# : b#`, either owner may have moved, so neither can be read again on that path. A borrowed result must remain valid for either possible source.

### Loops

Use `for` for collection traversal, counting, conditional loops and indefinite loops. `break` leaves the innermost loop. `continue` skips its remaining body. Literal ranges such as `3..1` include both endpoints and infer direction. For computed bounds, `range(start, end, step)` defaults to a positive step. Supply a negative step for descending iteration. Zero is invalid. See [range tests](../tests/ranges.rs).

```bija
let score = 80
let label String
when:
	score >= 80:
		label = "合格"
	default:
		label = "再試験"
.
print(label)
```

```output
合格
```

```bija
for status in [200, 404, 503]:
	match status:
		200:
			print("成功")
		404:
			print("見つかりません")
		default:
			print("その他の応答 ${status}")
	.
.
```

```output
成功
見つかりません
その他の応答 503
```

<a id="functions"></a>
## 4. Functions

Use `fn`, a name and parentheses even for zero parameters. Omitting the return type gives Unit. Put required parameters before parameters with constant defaults. A call uses either positional arguments or named arguments with `=`. Mixing the two is E_MIXED. Evaluation follows the written argument order.

Separate parameters on one line with commas. A multiline list can put one parameter per line. Place a binary operator at the end of a continued line. A [pipeline](../examples/summary.bija) starts each continuation with `|>` and passes the preceding value as the first argument.

```bija
fn subtotal(price Int, count Int = 1) Int:
	return price * count
.

fn main():
	print(subtotal(120))
	print(subtotal(count = 3, price = 120))
	120
		|> subtotal(count = 3)
		|> print
.
```

```output
120
360
360
```

### Requiring argument names

Put `named` between the function name and `(` when swapping values would change their meaning. The caller must label every argument it supplies. For example, `power(2, 3)` and `power(3, 2)` both use two integers, but exchanging the base and exponent changes the result.

```bija
fn power named(base Int, exponent Int = 2) Int:
	return base ** exponent
.

fn main():
	print(power(base = 3))
	print(power(exponent = 3, base = 2))
.
```

```output
9
8
```

- `power(2, 3)` and `2 |> power(exponent = 3)` fail with `E_NAMED`. A pipeline supplies its first argument without a name. Mixing positions and names within the parentheses still gives `E_MIXED`.
- Omitted defaults need no label. If all parameters have defaults, `f()` is valid. Evaluate supplied expressions once in the order written.
- A method such as `fn resize named(self!, width Int, height Int):` takes `rect!.resize(width = 5, height = 4)`. The receiver is outside the argument list at the call site. An interface and its implementation must agree on `named`.
- Put type parameters first, as in `fn show{T} named(value T):`. The rule applies whether type arguments are written or inferred. `named` is contextual and remains available as an identifier elsewhere.

Ordinary functions still accept positional calls, including when several parameters have the same type. Adding `named` to an existing public function breaks positional calls.

<a id="ownership"></a>
## 5. Ownership and borrowing

Suffixes describe access to a particular value. A write through a mutable return such as `current.points += 2` visibly assigns to the borrowed field. Its permission came from `game!.home_score()`. No second marker is needed. Extracting a temporary into a named owner makes it available for reuse, so transferring it requires `#` even on its last use.

A read-only argument does not guarantee a pure function. Document I/O and possible allocation on the API. Use `Result` for recoverable errors. Checked arithmetic can stop execution, as can failure of an infallible allocation. The System profile restricts operations separately. Review `defer` at registration and `drop` on the owning type when reasoning about scope exit.

An owner determines how long a value lives. Put the marker after the complete type in a declaration and after the value at a use site. In `Slice{Int}&` the marker applies to the whole slice. In `users!.append(user#)`, the caller permits changes to `users` and transfers ownership of `user`. Ordinary reads need no marker. A suffix `!` grants exclusive access and `#` transfers ownership. A consuming parameter is immutable unless declared with var. The owner after a move is responsible for cleanup.

Integers, Bool and Char are copied. Owned strings and structs require an explicit move when transferred from a named location. A newly constructed temporary can move directly. Logical negation is `not`. See [method calls](../examples/methods.bija) and [ownership tests](../tests/ownership.rs).

```bija
struct Counter:
	value Int

	fn increment(self!):
		self.value += 1
	.
.

fn finish(counter Counter#) Int:
	return counter.value
.

fn main():
	var counter = Counter(value = 2)
	counter!.increment()
	print(finish(counter#))
.
```

```output
3
```

### Mutable borrows in conditions

A condition in `if`, a `when` arm, a conditional `for` or a ternary expression may use a mutable borrow. Combining it with `and` or `or` anywhere in the same condition is a compile-time error (`E_CONDITION`). Each `when` arm is checked separately. The rule covers both operands, parentheses, call arguments and pipelines, even if a constant would skip the call. `not` is allowed.

Short-circuit evaluation can skip a change. To always attempt the insertion, bind its result before testing other conditions. To insert only when `enabled` is true, put the call inside `if enabled:`.

This restriction makes execution predictable within a control-flow test. It also covers the left operand so reordering the test cannot silently make a change conditional. Ordinary Boolean initializers still short-circuit. Moving the entire expression to `let` can still skip the change.

```bija
var ids Set{Int} = []
if ids!.add(40):
	print(40)
.
let added = ids!.add(41)
if added and ids.contains(40):
	print(41)
.
```

```output
40
41
```

<a id="lifetime"></a>
## 6. Lifetimes

A method borrows the receiver for the call. After it returns, a known field path protects that field, its descendants and its parents. An unknown path protects the entire source. An indexed element cannot be passed as a mutable argument. Update it directly. To keep a borrowed string in a collection, construct an owned `String(view)`. A borrow diagnostic may point to a reachable use along a loop or exit path. That use need not be the last textual occurrence.

Run `bija hints examples/borrow.bija` for inferred local types and origins. Use `bija blocks -` for matching line numbers from standard input. Both commands belong to the Rust toolchain.

A borrowed result must refer to storage that outlives its use. A shared reference such as `String&` allows reading. The implementation tracks uses so the owner can change after the last use of the reference. Returning a reference to local storage fails with E_LIFETIME.

For private functions the compiler infers possible sources from the body and calls. State `from` explicitly when inference cannot resolve recursion. Public functions with multiple candidates declare the contract, for example `from a, b`. The body must obey it. A mutable result must identify the same source and field path on every returning path.

Disjoint fields can be borrowed separately. A parent overlaps its descendants. Do not assume two dynamic array indices are independent. See [field tests](../tests/field_loans.rs).

### Inspect inferred sources

Run `bija borrows examples/longer.bija` or use [Vim](../tools/vscode/README.md). The report distinguishes inferred sources from written contracts and includes imported files. It does not run the program.

```bija
fn longer(a String, b String) String&:
	if a.length() >= b.length():
		return a
	.
	return b
.

fn main():
	var left String = "春"
	let right String = "秋の空"
	let selected = longer(left, right)
	print(selected)
	left = "春の夕暮れ"
	print(longer(left, right))
.
```

```output
秋の空
春の夕暮れ
```

```bija
struct Score:
	points Int
	fn add(self!, amount Int):
		self.points += amount
	.
.

struct Game:
	home Score
	away Score
	fn home_score(self!) Score!:
		return self.home!
	.
.

fn main():
	var game = Game(home = Score(points = 10), away = Score(points = 0))
	let current = game!.home_score()
	current.points += 2
	current!.add(3)
	print(game.home.points)
.
```

```output
15
```

`current` refers to `game.home`. Between the two updates you may read or change `game.away`. Direct access to `game.home` or the whole receiver must wait until the last use of `current`.

```bija
pub fn first(a String, b String) String& from a:
	return a
.

fn main():
	let name String = "Bija"
	var memo String = "下書き"
	let chosen = first(name, memo)
	memo = "確定"
	print(chosen)
.
```

```output
Bija
```

<a id="generics"></a>
## 7. Structs, aliases and generic types

Construct structs by naming fields. Access fields and call methods with a dot. Receivers are `self`, `self!` or `self#`. A type alias names an existing type. Borrow and move markers cannot be written directly inside an alias definition. See [nested aliases](../examples/lookup.bija).

Use braces for type parameters and arguments. A bound such as Integer or Equatable restricts valid substitutions. An interface can require methods. Interfaces are local constraints, not value types. Their signatures exclude defaults, local aliases and generic structs.

Even for unused functions the compiler checks local names, duplicates and some fixed return mismatches such as `return false` for `Int`. Type-dependent operations and constraints require specialization. Test each promised combination in client code. Interfaces are file- or session-local. Use a free generic function for a generic record operation until generic methods are supported.

A result annotation can supply a missing type argument. If defaults, empty collections or variants such as None leave it ambiguous, provide an explicit argument. Default field values are checked after specialization. The examples below cover each case.

```bija
struct Pair{T}:
	first T
	second T
.

fn same{T Equatable}(pair Pair{T}) Bool:
	return pair.first == pair.second
.

fn main():
	let scores = Pair(first = 80, second = 92)
	let names = Pair{String}(first = "海", second = "海")
	print(same(scores))
	print(same{String}(names))
.
```

```output
false
true
```

```bija
fn twice{T Integer}(n T) T:
	return n + n
.

fn main():
	print(twice{U16}(21))
.
```

```output
42
```

```bija
interface Counter:
	fn add(self!, amount Int)
	fn read(self) Int
.

struct Score:
	points Int
	fn add(self!, amount Int):
		self.points += amount
	.
	fn read(self) Int:
		return self.points
	.
.

fn award{T Counter}(target T!) Int:
	target!.add(amount = 5)
	return target.read()
.

fn main():
	var score = Score(points = 10)
	let total = award(score!)
	print(total)
	print(score.read())
.
```

```output
15
15
```

```bija
struct Counter{T Integer}:
	value T = 7
.

fn main():
	let counter Counter{U16} = Counter()
	print(counter.value)
.
```

```output
7
```

<a id="modules"></a>
## 8. Modules

### Local packages

A package declares an application (`src/main.bija`) or a library (`src/lib.bija`) in `bija.pkg`. In package mode, `import math` may name a direct dependency. It exposes the public API of that library’s entry module. A sibling `math.bija` conflicts with a dependency of the same name. Dependencies of dependencies stay private. The selected compilation profile applies to the entire program.

The [package guide](packages.md) defines the manifest format, exact version checks and lock behavior. A package error (`E_PACKAGE`) stops the command before program execution. Standalone source files still work without a manifest.

### Experimental host I/O

The Rust VM and host build provide two Application functions for the [HTTP package](../packages/http/README.md). System rejects them with `E_SYSTEM`. They are unavailable in the independent bootstrap compiler.

- `tcp_exchange(host String, port Int, request String) Result{List{U8}, String}` opens one TCP connection, writes UTF-8 and reads bytes until the peer closes the stream. Set `BIJA_TCP=host:port` at execution time to grant one exact destination to the whole process. Without a match the call returns `Err` before DNS. The host is an ASCII DNS name or IPv4 address. Each direction is limited to 1 MiB. A ten-second socket budget starts after DNS resolution. There is no TLS.
- `decode_utf8(bytes List{U8}, start Int, count Int) Result{String, String}` decodes a zero-based byte range. A bad range or invalid UTF-8 returns `Err`. Keeping bytes intact until decoding allows the library to join chunks that split a Unicode character.

### Sibling files

Save the provider as [geometry.bija](../examples/modules/geometry.bija) beside [main.bija](../examples/modules/main.bija). Import by stem. Qualify public names with the module name. Names inside a function resolve where it was defined. Public signatures cannot expose private types.

Cross-module generic inference currently uses direct parameters such as `a T`. Provide type arguments that occur only inside a container or in the result. Cross-module specialization accepts primitive types and supported arrays, lists, maps and sets of primitives. The program-wide limit is 128 new combinations.

Run `bija run examples/modules/main.bija`. The two source blocks below form one program.

```bija-file geometry.bija
pub fn larger{T Integer}(a T, b T) T:
	if a > b:
		return a
	.
	return b
.

pub enum Area:
	Zero
	Value(size Int)
.

pub struct Square:
	pub side Int
	pub fn area(self) Area:
		if self.side == 0:
			return Area.Zero
		.
		return Area.Value(square_area(self.side))
	.
.

fn square(n Int) Int:
	return n * n
.

pub fn square_area(side Int) Int:
	return square(side)
.
```

```bija-file main.bija
import geometry

fn main():
	let side = geometry.larger(3, 5)
	let shape geometry.Square = geometry.Square(side = side)
	match shape.area():
		geometry.Area.Zero:
			print(0)
		geometry.Area.Value(size):
			print(size)
	.
.
```

```output
25
```

<a id="data"></a>
## 9. Strings and collections

`text.contains(needle)` returns a Bool. It searches for an exact, case-sensitive substring without Unicode normalization. The empty string matches every string. Both inputs may be borrowed. The operation does not allocate a copy.

An untyped nonempty sequence defaults to Array. Empty `[]` needs a context such as `let items List{Int} = []`. Without one, `E_INFER` lists the four collection families. A map uses `key = value` inside brackets.

Strings use UTF-8. Interpolate with `${name}`, including simple names. Use double quotes for ordinary strings, backticks for raw strings and triple double quotes for multiline strings. The closing delimiter sets indentation. Char holds a Unicode scalar. `length()` counts graphemes, `char_count()` counts scalars and `byte_count()` counts bytes. Use dedicated accessors such as `at` rather than indexing text.

An unannotated array literal is a fixed-size Array. List supports growth. Indices start at zero. Known invalid accesses fail during checking and dynamic failures trap with R_INDEX. Use get if absence is expected. Updating a field of an indexed element evaluates the index once. Mutation during iteration is restricted.

A slice borrows a contiguous range specified by start and count. Changes through a mutable slice are visible to its owner. Check that a returned slice borrows a live input.

Map distinguishes insertion from update. Set stores unique elements. Duplicate initial entries can cause E_DUP or R_DUP. Supported keys include integers, Bool, Char and owned String. Map and Set use the Application profile. A tuple returns several values in a fixed order.

```bija
let family = "👨‍👦"
print(family.length())
print(family.char_count())
print(family.byte_count())
```

```output
1
3
11
```

```bija
fn main():
	var names List{String} = ["春", "夏"]
	print(names.contains("春"))
	match names.get(0):
		Some(first):
			print(first)
		None:
			print("空")
	.
	match names!.pop():
		Some(last):
			print(last)
		None:
			print("空")
	.
	print(names.length())
.
```

```output
true
春
夏
1
```

```bija
fn middle(numbers Array{Int, 5}!) Slice{Int}!:
	let part = numbers!.slice(1, 3)
	return part
.

fn show(items Slice{Int}&):
	for n in items:
		print(n)
	.
.

fn replace(items Slice{Int}!, first Int):
	items[0] = first
	items[1] = items[0] + 1
.

fn main():
	var numbers = [10, 20, 30, 40, 50]
	let part = numbers&.slice(start = 1, count = 3)
	show(part)
	let editable = middle(numbers!)
	replace(editable!, 100)
	print(numbers[1])
	print(numbers[2])
.
```

```output
20
30
40
100
101
```

```bija
fn main():
	var scores Map{Int, Int} = [
		101 = 80
		102 = 90
	]
	scores!.add(103, 75)
	scores[101] = 95
	var passed Set{Int} = []
	for id in scores:
		if scores[id] >= 80:
			passed!.add(id)
		.
	.
	let submitted Set{Int} = [101, 102, 103]
	let remaining = submitted.difference(passed)
	for id in remaining:
		print(id)
	.
	match scores.get(104):
		Some(score):
			print(score)
		None:
			print("未登録")
	.
.
```

```output
103
未登録
```

```bija
fn divide(a Int, b Int) (Int, Int):
	return (a / b, a % b)
.

fn main():
	let (quotient, remainder) = divide(10, 3)
	print(quotient)
	print(remainder)
.
```

```output
3
1
```

<a id="errors"></a>
## 10. Absence, failure and cleanup

Use `Option{T}` for Some or None and `Result{T, E}` for Ok or Err. Match explicitly, or use try to unwrap success and immediately return failure from a compatible Result-returning function. Discarding a Result as a statement is E_RESULT. [Delivery](../examples/delivery.bija) illustrates a custom enum.

Recursive ownership needs indirection. Application supports explicit allocation with box, which returns a Result. See the [tree](../examples/recursive/tree.bija) and [chain](../examples/recursive/chain.bija). System can use [indices in a fixed pool](../examples/recursive/fixed/pool.bija).

Deferred statements run in reverse registration order when leaving their block, including early return and propagation through try. Break and continue clean up scopes they leave. A [destructor](../examples/resource.bija) follows ownership across a move. On partial initialization only successfully initialized values require cleanup. See the [cleanup example](../examples/cleanup.bija).

For standard input, distinguish a blank line from end of input. A successful read returns Some data or None at EOF. An error carries a reason. The [CSV program](../examples/sales/main.bija) reads one record at a time. The REPL reserves its input for commands.

```bija
enum Tree:
	Leaf(value Int)
	Branch(left Box{Tree}, right Box{Tree})
.

fn main():
	match box(Tree.Leaf(42)):
		Ok(child):
			match child.get():
				Tree.Leaf(value):
					print(value)
				Tree.Branch(left, right):
					print(0)
			.
		Err(error):
			print(-1)
	.
.
```

```output
42
```

```bija
fn finish(total Int) Int:
	defer print("終了")
	defer print(total)
	return total + 1
.

fn main():
	print(finish(5))
.
```

```output
5
終了
6
```

```bija
struct Ticket:
	id Int
	fn drop(self!):
		print(self.id)
	.
.

fn consume(ticket Ticket#):
	print("received")
.

fn main():
	let first = Ticket(id = 1)
	defer print("done")
	let second = Ticket(id = 2)
	consume(second#)
	print("leaving")
.
```

```output
received
2
leaving
done
1
```

```bija
fn double(text String) Result{Int, String}:
	let n = try parse_int(text)
	return Ok(n * 2)
.

fn main():
	for text in ["21", "雪"]:
		match double(text):
			Ok(value):
				print(value)
			Err(reason):
				print(reason)
		.
	.
.
```

```output
42
10進整数が必要です
```

<a id="numbers"></a>
## 11. Numbers and operators

Int is I64, UInt is U64 and Byte is U8. Signed and unsigned widths are 8, 16, 32 and 64 bits. Write conversions explicitly with `as`. Even explicit conversions must fit the target type. Widen operands before arithmetic or shifts.

Use `+ - * / % **` for arithmetic. Choose `(-2) ** 2` or `-(2 ** 2)` explicitly. Conditions require Bool. Compare with `==` and assign with `=`. Parenthesize mixed and/or expressions.

Ordinary arithmetic checks overflow regardless of build settings. A statically known failure is rejected. A dynamic failure traps. Division by zero also traps. Use checked_add to return None, wrapping_add to wrap, or saturating_add to clamp.

<a id="limits"></a>
## 12. Execution and limits

Application is the default. System checks for prohibited implicit allocation and restricts device access. Host run uses the VM and build lowers to native code through Rust. Both still use host resources. The host call limit is 16,384 including the entry point. Exceeding it produces R_STACK. See [implementation limits](language/implementation.md).

Application rejects unsafe operations even in unused declarations. System permits specific operations within a block with a nonblank literal reason. `unsafe(call, "reason"):` permits calls to unsafe functions. Declaring the function unsafe does not authorize operations in its body. `unsafe(mmio, "reason"):` permits the supported 32-bit device operations. Only the innermost permission applies. Ownership and type checks continue. Inspect reasons with `bija audit examples/virt/uart.bija`.

The host simulates UART access. An [ARM64 image](language/ARM64.md) actually targets the virtual device and supports a smaller instruction set.

<a id="selfhost"></a>
## 13. Rebuild the compiler in Bija

The [compiler](../bootstrap/compiler.bija) reads a source file on standard input and emits C++. With a GNU C++20 capable Clang, run these commands from the repository root, choosing unused output paths.

1. `mkdir -p target`
2. `sh tools/selfhost.sh target/bija-native`
3. `BIJA_BOOTSTRAP=./target/bija-native sh tools/selfhost.sh target/bija-rebuilt`

The bootstrap compares successive generated C++ files and runs examples. To inspect the snapshot, run `./target/bija-native < bootstrap/compiler.bija > target/seed.cpp` and compare it with [seed.cpp](../bootstrap/seed.cpp). Regenerate the snapshot from compiler source rather than editing the generated file.

Use `sh tools/selfhost.sh run examples/total.bija -- 1,2 3` to execute, `sh tools/selfhost.sh check examples/scores.bija` to check, and `sh tools/selfhost.sh borrows examples/longer.bija` to inspect sources. Use `sh tools/selfhost.sh fmt examples/hello.bija` for formatting.

The bootstrap narrows a mutable loan for a unique, direct, zero-argument getter returning `self.field!` in the simple form shown in the score example. More complex method bodies may conservatively protect the whole value. Its name checks cover ordinary local declarations. Use the Rust checker for full scope rules and definition-time checks.

The bootstrap handles scripts, functions, common collections, modules, some generics and constraints, ownership markers, variants and cleanup. Unicode grapheme support depends on ICU. The two implementations differ in inference, visibility, integer conversion, diagnostics and tracking indirect borrows. A passing example does not establish that all invalid programs are rejected. Continue using the Rust checker and [parity tests](../tests/parity.rs).
