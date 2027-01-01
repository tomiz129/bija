# Designing Bija as a user interface

**English** · [日本語](視覚設計の原則.md)

A reader should be able to follow a program from top to bottom and spot consequential operations. Count the rules the reader has to recall as well as characters on screen. These criteria guide proposals. The [specification](specification.md) defines the implemented language.

## Making trade-offs

When these tests conflict, prevent a silent change of meaning first, keep access visible locally next, then minimize notation. A stable name avoids reconstructing the history of its types. A write through an alias already has an assignment operator. The editor can show the target beside the alias. For I/O, allocation and termination, see [the effect boundary](specification.md#ownership).

## Seven questions

| Principle | Test |
|---|---|
| Brevity | Does removing repetition introduce an exception? |
| Visibility | Can you locate a function, branch, loop and closing line at a glance? |
| Alignment | Can you compare conditions vertically? |
| Consistency | Will the spelling work in a script, a system module and the REPL? |
| Distinction | Can you distinguish access from execution and assignment from comparison? |
| Predictability | Can you anticipate mutation, transfer and failure propagation at a call? |
| Locality | Can you answer the question without opening a distant declaration or enabling hints? |

Put the marker after the complete type in a declaration and after the value at a use site. In `Slice{Int}&` the marker applies to the whole slice. In `users!.append(user#)`, the caller permits changes to `users` and transfers ownership of `user`. Ordinary reads need no marker. This keeps the names aligned and lets readers identify the target before its permissions.

## Compare two designs

Give readers identical tasks. Check six things in each version.

1. Visual weight. Find the mutable receiver and moved argument in `users!.append(user#)`.
2. Eye travel. Add a long parameter and check how far short names move from their types. Limit optional editor alignment to eight columns.
3. Vertical alignment. Scan a `when` from condition to condition.
4. Information density. Identify permissions before expanding an alias.
5. Reading order. Explain a pipeline one stage at a time.
6. Authored and inferred information. Hide hints and check that explicit contracts remain visible.

Try the same example with nested blocks, long names and errors. Compare formatted source and plain diffs. Prefer one spelling that keeps effects visible in both. Use [style examples](style.md) for the individual constructs.

### How layout conveys meaning

**Group related information and make differences in meaning visible.** To judge readability, ask what a reader needs to keep in mind at once. A few extra characters can save a trip to a declaration.

- Keep a marker next to its target, as in `rect!`, and a label next to its value, as in `height = 4`.
- Align items that readers compare, such as the conditions in a `when` block.
- Make consequential operations stand out. A reader scanning `users!.append(user#)` should spot both the collection that can change and the value being transferred.
- Use blank lines to separate steps such as preparing inputs and computing a result. Preserve intentional grouping when formatting. Whitespace alone must never change block boundaries.
- Limit how much a reader must track at once. If a nested expression hides an intermediate decision, give its result a name.
- Test a plain, uncolored diff. Syntax highlighting may reinforce a distinction, but the text must carry it on its own.

For example, compare `rect!.resize(5, 4)` with `rect!.resize(width = 5, height = 4)`. Can readers tell which number sets the height without opening the method? Both calls are valid for an ordinary method. With `fn resize named(self!, width Int, height Int):` only the labeled call is valid. Placing `named` beside the list shows that the rule covers every argument.

Adapted from [Nagoya University’s handbook on visual communication](https://web.cshe.nagoya-u.ac.jp/publication/handbook/img/design_fundation.pdf), pp. 10–22 and 48.

## Design examples

```text
fn calculate_total(items List{Item}, tax Float) Float:
	var total = 0.0

	for item in items:
		if item.active and not item.deleted:
			total += item.price * item.quantity
		.
	.

	return total * (1.0 + tax)
.
```

```text
fn identity{T}(value T#) T:
	return value#
.
```

```text
fn first_name(user User) String&:
	return user.name
.
```

```text
fn select(a String, b String) String&:
```

```text
fn select(a String, b String) String& from a, b:
```

```text
alias UserSlice = Slice{User}
alias LookupResult{T} = Result{Option{T}, DatabaseError}
```

```text
struct User:
	id       UInt
	name     String
	last_successful_login_at Timestamp
	active   Bool
.
```

```text
let adults = read_file("users.csv")
	|> parse_csv
	|> filter_by_age(min_age = 18)
```

```text
fn add(a Int, b Int) Int:
	return a + b
.

fn create_window(
	title String
	size Size2D
	visible Bool
) Window:
	...
.

create_window(
	"Editor"
	Size2D(width = 1200, height = 800)
	true
)
```
