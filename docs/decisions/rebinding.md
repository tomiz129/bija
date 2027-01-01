# Rebinding and recursion

**English** · [日本語](再宣言と再帰型.md)

Historical design record. See the [language specification](../specification.md) for current behavior.

Proposal. Reusing a name after a type change can help express transformations. Returning to an earlier type makes it harder to identify the binding. A warning preserves existing programs. For recursion, separate call depth limits from type layout cycles.

## Examples from the review

```bija
let x = 1
let x = "a"
let x = 2
print(x)
```

```bija
fn format_number(raw String) Result{String, String}:
	let number = try parse_int(raw)
	let display = "${number}"
	return Ok(#display)
.
```

```bija
enum Tree:
	Leaf(value Int)
	Branch(left Box{Tree}, right Box{Tree})
.

enum Chain:
	End
	Link(value Int, tail Box{Chain})
.
```
