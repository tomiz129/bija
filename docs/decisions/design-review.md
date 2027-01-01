# Review of design priorities

**English** · [日本語](設計方針の再レビュー-46a1683.md)

Historical design record. See the [language specification](../specification.md) for current behavior.

Evaluate misreading risk first, local visibility second and brevity third. Compare prefix mutation with a receiver suffix and a word. Separate mutation from a Boolean test. Distinguish copyable inputs from named owners in declarations, returns, constructors and patterns. Make ambiguous public borrow contracts visible even in plain diffs. This review records proposals.

## Examples from the review

```text
// 案1　前置を維持し、条件の前で更新結果に名前を付ける
let added = !ids.add(40)
if added:
	print("追加した")
.

// 案2　メソッドでは受け手の直後に置く
if ids!.add(40):
	print("追加した")
.

// 案3　可変借用を単語で示す
if mut ids.add(40):
	print("追加した")
.
```

```text
if !ids.add(40):
   ^
ここで ! は ids の変更を許可します。追加の結果は反転しません。
まず let added = !ids.add(40) と書いてください。
新規追加を調べる場合は if added:、既存なら if not added: と書けます。
```

```text
if ready:
	let added = !ids.add(40)
	if added:
		print("追加した")
	.
.
```

```text
// ① 所有権を受け取り、返却時も移動を示す
fn identity{T}(value #T) T:
	return #value
.
let result = identity(#name)

// ② 所有権を受け取り、直接の返却だけ移動を省略
fn identity{T}(value #T) T:
	return value
.
let result = identity(#name)

// ③ コピー可能な型に限定する。where と Copy は仮表記
fn identity{T}(value T) T where T Copy:
	return value
.
let result = identity(n)
```

```text
// ① すべての名前付き移動に明示（2個）
fn make_user(name #String) User:
	let user = User(name = #name)
	return #user
.

// ② 所有ローカルの直接返却を省略（1個）
fn make_user(name #String) User:
	let user = User(name = #name)
	return user
.

// ③ 所有フィールドの初期化と直接返却を省略（0個）
fn make_user(name #String) User:
	let user = User(name = name)
	return user
.
```

```text
// ① 本体から推論し、契約をツールで表示
pub fn select(a String, b String, left Bool) &String:
	if left:
		return a
	.
	return b
.

// ② 公開時に曖昧なら明示
pub fn select(a String, b String, left Bool) &String from a, b:
	if left:
		return a
	.
	return b
.

// ③ 公開・非公開とも曖昧なら明示（ここでは非公開の場合を示す）
fn select(a String, b String, left Bool) &String from a, b:
	if left:
		return a
	.
	return b
.
```
