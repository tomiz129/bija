# Language review

**English** · [日本語](言語仕様レビュー-62e7a8c.md)

Historical design record. See the [language specification](../specification.md) for current behavior.

Proposals at the time of review covered receiver effects, pipeline input, single initialization, inclusive ranges, rebinding and string views. Decide ownership before methods. Check empty collections and descending bounds. Test REPL continuation, misplaced fallback branches and functions with no reachable end. Prefer an explicit receiver when shorthand hides its origin. Keep a single current specification.

## Examples from the review

```text
// ① 借用を受け手と段ごとに表示
(!scores).append(95)
let rows = text |> normalize |> &parse_csv

// ② メソッドとパイプだけ宣言から推論
scores.append(95)
let rows = text |> normalize |> parse_csv

// ③ 借用する箇所で通常関数に戻す
append(!scores, 95)
let clean = normalize(text)
let rows = parse_csv(&clean)
```

```text
// ① 全体と部分に共通の読み取り借用
fn first(s &String) Option{&String}:
	return s.at(0)
.

// ② 読み取り専用ビューを分離
fn first(s &String) Option{&TextView}:
	return s.at(0)
.
```

```text
// ① 現行
let raw_name = read_name()
const name = trim(&raw_name)
save(&name)

// ② 再宣言禁止、const はコンパイル時のみ
let raw_name = read_name()
let name = trim(&raw_name)
save(&name)

// ③ let 同士なら同型も可
let name = read_name()
let name = trim(&name)
save(&name)
```

```text
// ① 試作の規則
fn f() Int:
	for:
		return 1
	.
	return 1
.

// ② 末尾に到達しないことを構文から判定
fn f() Int:
	for:
		return 1
	.
.
```

```text
// ① 文専用を維持して関数に抽出
fn label_for(score Int) &String:
	if score >= 80:
		return "合格"
	.
	return "不合格"
.
let label = label_for(score)

// ② 初期化を遅らせる
let label &String
when:
	score >= 80:
		label = "合格"
	else:
		label = "不合格"
.

// ③ 式としても使う
let label = when:
	score >= 80:
		"合格"
	else:
		"不合格"
.
```

```text
// ① 空を先に除外
if items.length() > 0:
	for i in range(0, items.length() - 1):
		print(i)
	.
.

// ② 添字の反復を標準ライブラリで提供
for i in items.indices():
	print(i)
.
```

```text
// ① REPL 操作で入力をまとめる
:begin
let names = users
	|> names_of
:end

// ② 式全体を丸括弧で囲む
let names = (
	users
		|> names_of
)
```

```text
// 誤入力
if ok:
	print(1)
else:
	print(0)
.

// ① 試作で実行できる例（関数内の最後の処理に限る）
if ok:
	print(1)
	return
.
print(0)

// ② when の実装後に案内する例
when:
	ok:
		print(1)
	else:
		print(0)
.
```

```text
// ① 現行の明示
user.name = new_name
user.id = new_id

// ② 排他借用した対象を省略
with !user:
	.name = new_name
	.id = new_id
.

// ③ 通常関数にまとめる
fn update_user(u !User, name String, id Int):
	u.name = name
	u.id = id
.
update_user(!user, new_name, new_id)
```

```text
// ① メモリ上の CSV を先行
let sales = try csv.parse("price\n10\n20\n")
let total = try sales.sum("price")
print("合計金額は${total}円です")

// ② README のファイル版を先行
let sales = try csv.read("sales.csv")
let total = try sales.sum("price")
print("合計金額は${total}円です")
```
