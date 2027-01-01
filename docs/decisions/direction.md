# Project direction and validation

**English** · [日本語](Bijaの方向性と検証計画-62e7a8c.md)

Historical design record. See the [language specification](../specification.md) for current behavior.

The broad scope was retained. Scripts and kernel code remain long-term use cases. Bluut stays independent. Restricting Bija to applications or systems would simplify implementation but leave one aim untested. The evaluation plan remains a proposal. Compare reading accuracy, elapsed time and correction attempts on equivalent programs. Include borrowed results and generic constraints. Treat small samples as exploratory.

## Examples from the review

```text
fn amount(price Int, count Int, active Bool) Int:
	if active:
		return price * count
	.
	return 0
.
```

```rust
use bija::{compile_source, Value::{Int, Bool}};
let program = compile_source(source).unwrap();
let result = program.run("amount", &[Int(30), Int(2), Bool(true)], Vec::new());
assert_eq!(result.unwrap(), Int(60));
```

```rust
fn pick<'a>(a: &'a i64, b: &'a i64, left: bool) -> &'a i64 {
    if left { a } else { b }
}
```

```text
fn pick(a &Int, b &Int, left Bool) &Int from a, b:
	if left:
		return a
	.
	return b
.
```

```rust
struct Entry<'a> { value: &'a i64 }
```

```text
struct Entry:
	value &Int
.
```

```rust
fn same<T: Eq>(a: &T, b: &T) -> bool { a == b }
```

```text
fn same{T}(a &T, b &T) Bool where T Eq:
	return a == b
.
```
