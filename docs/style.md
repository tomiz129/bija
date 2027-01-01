# Bija style guide

**English** · [日本語](コーディング規約.md)

Use snake_case for values and functions and PascalCase for types. Format with `bija fmt`. Tabs at four columns are a display convention. Block punctuation carries structure. Treat examples of pending features as design guidance. Check [implementation status](language/implementation.md) before relying on them.

## Functions and layout

Keep short lists on one line with commas. Break long lists one parameter per line. Keep the return type beside the signature and use an explicit function body.

```text
fn add(a Int, b Int) Int:
	return a + b
.

fn clamp_value(
	value Int
	lower_bound Int
	upper_bound Int
) Int:
	if value < lower_bound:
		return lower_bound
	.

	if value > upper_bound:
		return upper_bound
	.

	return value
.
```

```text
fn save_changes(changed Bool):
	if changed:
		validate()
	save()
	.
.
```

```text
fn default_width() Int:
	return 800
.

fn main():
	print(default_width())
.
```

## Bindings

Choose the narrowest permission. Reserve var for mutation, let for a value that may acquire a new type and const for a stable name. Returning to a previous type under the same name is a compile-time error (`E_LET_REUSE`). Use a new name for the result.

```text
let input String = read_input()
let input Int = try parse_int(input)
```

```text
let label String

when:
	score >= 80:
		label = "合格"
	default:
		label = "不合格"
.

print(label)
```

```text
const page_size = 4096
let buffer_size = page_size * 4
const available_memory = detect_memory_size()
```

```text
let small I32 = 100
let large I64 = small as I64
let total Int = large
```

## Ownership

Put the marker after the complete type in a declaration and after the value at a use site. In `Slice{Int}&` the marker applies to the whole slice. In `users!.append(user#)`, the caller permits changes to `users` and transfers ownership of `user`. Ordinary reads need no marker. Mark modification and transfer of named owners where the reader can see the effect. Use `if ids!.add(40):` directly. Bind the result first if you need to combine it with `and` or `or` in the condition.

```text
fn is_active(user User) Bool:
	return user.active
.

fn deactivate(user User!):
	user.active = false
.
```

```text
if is_active(user):
	deactivate(user!)
.
```

```text
var ids Set{Int} = [10, 20, 30]
let added = ids!.add(40)
if not added:
	print("すでに登録されています")
.
```

```text
let user = create_user()
inspect(user)
register(user#)

register(create_user())
```

```text
let count = 10
let saved = count
let name = String("HIROMU")
let owner = name#
```

```text
fn register(user User#):
	store(user#)
.
```

```text
fn register(var user User#):
	user.active = true
	store(user#)
.
```

```text
let count = users.length()
users!.append(user#)
users!.append(create_user())
```

## Type names and contracts

Name intermediate domain concepts when nested types obscure the result. Keep ownership markers visible at use sites. Document ambiguous public borrow origins.

```text
fn identity{T}(value T#) T:
	return value#
.
```

```text
Map{String, List{User}}

Map{
	String
	List{User}
}
```

```text
alias UserSlice = Slice{User}
alias DatabaseResult{T} = Result{T, DatabaseError}
alias LookupResult{T} = DatabaseResult{Option{T}}
alias QueryResult{T} = DatabaseResult{List{T}}
```

```text
fn find_user(db Database, key String) User&:
	return db.find(key)
.

fn longer(a String, b String) String&:
	if a.length() >= b.length():
		return a
	.
	return b
.
```

```text
pub fn first(a String, b String) String& from a:
pub fn longer(a String, b String) String& from a, b:
```

## Continuation

End a continued line with its operator. Start pipeline stages with the pipe so the operations line up.

```text
let total = price +
	shipping -
	discount

let names = users
	|> filter_active
	|> extract_names
```

```text
let total = apply_discount(
	price +
		shipping
	discount
)
```

```text
var user = create_user() |> normalize
user! |> deactivate
user# |> register
```

```text
let adults = read_file("users.csv")
	|> parse_csv
	|> filter_by_age(min_age = 18)

let total = count(adults)
let preview = adults |> take(10)
```

## Arguments

Use one argument style per call. Choose `fn resize named(width Int, height Int):` when a positional call could silently swap two values. Group related options into a record when the same group travels together.

```text
fn clamp_value(
	value Int
	lower_bound Int = 0
	upper_bound Int = 100
) Int:
	if value < lower_bound:
		return lower_bound
	.

	if value > upper_bound:
		return upper_bound
	.

	return value
.
```

```text
struct WindowOptions:
	width Int = 800
	height Int = 600
	resizable Bool = true
.

let options = WindowOptions(
	width = 1200
	height = 800
)

create_window("Editor", options)
```

```text
clamp_value(
	add(base, offset)
	0
	100
)
```

## Collections

Choose fixed or growing storage deliberately. Prefer iteration when indices have no meaning. Use a view to avoid copying a subrange.

```text
let numbers = [10, 20, 30]
var scores List{Int} = [80, 90, 100]
scores!.append(95)
```

```text
var numbers = [10, 20, 30, 40, 50]
let part = numbers&.slice(start = 1, count = 3)
print(part[0])
```

```text
var numbers = [10, 20, 30, 40, 50]
let editable = numbers!.slice(1, 3)
editable[0] = 100
```

```text
var scores Map{Int, Int} = [
	101 = 80
	102 = 90
]
scores!.add(103, 75)
scores[101] = 95
let result = scores.get(104)
scores!.remove(102)
```

```text
var ids Set{Int} = [10, 20, 30]
let added = ids!.add(40)
let duplicate = ids!.add(10)
```

```text
fn divide(a Int, b Int) (Int, Int):
	return (a / b, a % b)
.

let (quotient, remainder) = divide(10, 3)
```

## Text

Use interpolation consistently. Distinguish graphemes from bytes and compare lengths explicitly.

```text
let path = "C:\\temp\\new"
let raw_path = `C:\temp\new`
let literal = "\${name}"
```

```text
let message = """
	予定
		${event}
	"""
```

```text
print("こんにちは、${name}さん")
print("進捗 ${current}/${total}")
print("合計 ${total_price}円")
```

```text
let name = "Bija"
var title = String("Bija")
let greeting = "Hello, ${name}"
```

## Control flow

Use a guard for early exit, when for ordered conditions and match for alternatives of one value. Close each enclosing block separately.

```text
if not ready:
	return
.
```

```text
when:
	score >= 90:
		print("A")
	score >= 80:
		print("B")
	default:
		print("C")
.
```

```text
match status_code:
	200, 201:
		success()
	400..499:
		client_error()
	default:
		handle_other()
.
```

```text
for i in range(start = count, end = 1, step = -1):
	print(i)
.
```

## Comments

Document intent and constraints that the code cannot express.

```text
/// 幅と高さから長方形の面積を返す。
fn area(width Int, height Int) Int:
	return width * height
.
```

```text
fn main():
	// 寸法が確定するまで試算を保留する
	/*
		/* 仮の寸法 */
		print(area(10, 20))
	*/
.
```
