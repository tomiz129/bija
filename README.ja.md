<h1><a href="docs/brand/README.ja.md"><img src="docs/brand/logo.png" alt="Bija" width="336"></a></h1>

[English](README.md) · **日本語**

**数行のスクリプトから、オペレーティングシステムまで。**

Bija（ビージャ）は、**プログラミング言語そのものの UI/UX を追求する**静的型付け言語です。コードを書くときに何を指定し、読むときに何が分かり、迷ったときにどこで確認できるか。構文、診断、エディターを一緒に設計します。

「種」を意味する Bija には、小さなスクリプトをアプリケーションへ育てるという願いを込めています。現在は試作段階で、ホスト上のスクリプトや小さなアプリケーションを実行でき、一部の機能で ARM64 仮想ボードを起動できます。

[Bija ツアー](https://tomiz129.github.io/bija/tutorial/README.ja.html) ・ [言語仕様](docs/言語仕様.md) ・ [エディター設定](tools/vscode/README.ja.md)

## 3つの設計思想

### 1. プログラミング言語を UI/UX の設計対象として捉える

**コードの見た目に、処理の意味を反映する。** 関係の深い情報は近くに置き、影響の違う操作は見分けられるようにします。たとえば次の `height = 4` は `4` より長い表記ですが、引数の順番を覚えていなくても高さの指定だと分かります。

次の3行のうち、長方形の大きさを変えてよいのはどの行でしょうか。

```bija
print(rect.area())
rect!.resize(height = 4, width = 5)
print(rect#.finish())
```

[長方形の例](examples/methods.bija)では、1行目は面積を読み、2行目の `!` は変更を許し、3行目の `#` は所有権を渡します。この後 `rect` は使えません。呼び出し先を開かずに、操作の影響を見分けられるようにしています。

同じ考えで、ブロックの始まりは `:`、終わりは単独行の `.` で示します。貼り付けで字下げが崩れても処理の範囲は変わりません。`bija fmt` が構文に合わせて字下げを揃えます。[視覚設計の六つの観点](docs/視覚設計の原則.md#uiuxの六つの観点)も参照してください。

### 2. 人間が意図を記述し、機械が導出できる情報は機械に任せる

```bija
let price = 120
var total = price * 3
total -= 10
print(total)
```

単価は変えず、合計からは値引きしたい。その違いを `let` と `var` で伝えます。どちらも整数の `Int` だと初期値から分かるため、型名は省けます。結果は `350` です。

### 3. 人間が記述する情報と、人間が確認できる情報を分ける

[長い方の文字列を返す関数](examples/longer.bija)は、どちらの引数を借りて返す可能性があるでしょうか。

```sh
bija borrows examples/longer.bija
```

```text
examples/longer.bija:1:4 longer  from a, b (推論)
```

関数の本体からコンパイラが推論した `from a, b` を、端末や [Vim](docs/言語仕様.md#エディターで借用元を確認する) で確認できます。表示してもソースは変わりません。公開関数で候補が複数あるときは、呼び出し側との約束として借用元を明記します。

## 試作版を動かす

Rust の安定版（1.88 以上）と Cargo を使います。REPLの行編集には `rustyline` を使い、初回ビルド時に Cargo が依存クレートを取得します。リポジトリ直下で次のコマンドを実行してください。

検査、整形、ビルド、実行はすべて `bija` から始めます。まずコンパイラをビルドし、今の端末で使えるようにします（macOS・Linux）。

```sh
cargo build --release --locked
export PATH="$PWD/target/release:$PATH"
bija run examples/hello.bija
```

「こんにちは、Bija！」と表示されます。新しい端末ではリポジトリ直下でもう一度 `export` の行を実行するか、`bija` の代わりに `./target/release/bija` と入力してください。

[パッケージ管理](docs/packages.ja.md)も `bija` で行います。空のディレクトリで `bija init demo`、`bija run` の順に実行できます。ローカルのライブラリを `bija add ../math` で追加し、`bija tree` で依存関係を確認します。依存解決は [Bija](tools/package.bija) で書かれており、オフラインで動作します。

Bija でライブラリを作ってアプリから呼び出す例として、[試作版の HTTP クライアント](packages/http/README.ja.md)を用意しています。

以前のプロジェクトを移行するときは、入口と読み込むモジュールの両方を `.bija` に揃えてください。`import math` は同じディレクトリの `math.bija` を探します。実行スクリプトやエディターの設定も `bija` に切り替えます。

### 最初のプログラム

[hello.bija](examples/hello.bija) のように、短いスクリプトはそのまま書けます。

```text
let name = "Bija"
print("こんにちは、${name}！")
```

```sh
bija run examples/hello.bija
bija run examples/scores.bija
```

[採点例](examples/scores.bija)では、配列から得点を取り出し、合否と範囲外の値を別々に扱い、最後に合格者の人数を表示します。

### 一行ずつ試す

```sh
bija repl
```

`>>>` は新しい入力、`...` は続きの入力を待つ表示です。式の値は `print` を使わずに確認できます。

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

**↑ で前のコード、↓ で次のコードを呼び出せます。** 編集して Enter を押すと実行します。履歴はセッション内だけに残ります。

端末では `:` の後で Enter を押すと自動で1段下がり、行頭の `.` で開始位置に戻ります。貼り付けたコードの字下げは自由です。

行頭の `|>` で式をつなげるときは `:begin` と `:end` の間に入力してください。

`:vars` で変数一覧、`:cancel` で入力の取り消し、`:reset` で初期化、`:help` でヘルプ、`:quit` で終了できます。詳しくは[対話実行の仕様](docs/language/最小処理系.md#対話実行)を参照してください。

### 実行時に値を渡す

[合計の例](examples/total.bija)は `--` の後ろの引数を読み、カンマで区切って合計します。

```sh
bija run examples/total.bija -- '120, 30' -10
```

結果は `合計 140` です。空欄や整数に変換できない値があれば、途中の合計を表示せずに理由を知らせます。この例は単純なカンマ区切り専用です。

### CSV ファイルを集計する

[売上集計](examples/sales/main.bija)は、標準入力から商品名と金額の2列を読みます。見出しは付けません。商品名にカンマや改行があっても二重引用符で囲めます。

```sh
bija run examples/sales/main.bija < examples/sales/sales.csv
```

[サンプルデータ](examples/sales/sales.csv)では `合計 140` と表示します。`read_csv_row()` は一度に1件だけ読みます。入力元のファイルはシェルで指定します。

### 単独で実行できるファイルを作る

```sh
cargo build --release --locked
./target/release/bija build examples/scores.bija -o target/scores
./target/scores
```

`build` は検査済みの処理を Rust の関数に変換し、ホスト用のネイティブ実行ファイルを生成します。作成には Cargo と依存クレートのキャッシュが必要です。起動時には元のソースも Cargo も不要です。既存の出力先は上書きしません。現在の対象は開発中のコンピューターと同じ環境です。

### OS なしで実行する ARM64 イメージ

```sh
bija build --target aarch64-virt examples/virt/main.bija -o target/hello.bin
```

[最小の起動例](examples/virt/main.bija)はシリアル出力に `Bija on ARM64` と `55` を表示します。Clang と rust-lld が必要です。対応する言語機能とエミュレーターでの確認方法は [ARM64 向けの仕様](docs/language/ARM64.ja.md)を参照してください。

`bija build --profile system` でもホスト用の実行ファイルを作れます。System の検査を通ってもこの出力形式にはホスト OS とヒープが必要です。

### コレクションを試す

| 目的 | 実行例 |
|---|---|
| 値がない場合も処理を続ける | [配列とリストの get、pop](examples/queue.bija) |
| 学籍番号を使って得点を集計する | [Map と Set](examples/grades.bija) |
| 配列の一部分を借りて変更する | [スライス](examples/slices.bija) |
| 商と余りをまとめて返す | [タプル](examples/divide.bija) |

### ファイルを検査・実行する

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

検査に成功すると最初のコマンドは何も表示しません。[再帰版](examples/fibonacci.bija)と[反復版](examples/iterative.bija)はどちらも `55` を表示します。`run` と REPL は仮想マシンで実行します。

[引数と既定値](examples/arguments.bija)の例は `100`、`10`、`120` を順に表示します。[長方形](examples/rectangle.bija)の例では、フィールド名を指定して構造体を作り、幅を変更する前後の面積 `96` と `120` を表示します。

[メソッドの例](examples/methods.bija)では、読み取り・変更・所有権の移動を順に試せます。面積は `96`、サイズ変更後は `20` です。

[合否判定](examples/grade.bija)は型付き `let` と `when`、日本語の文字列補間を組み合わせた例です。

## 開発と検証

`cargo test` で回帰試験を実行できます。サンプルを一つずつビルドし、直接実行した結果と単独実行ファイルの両方を期待出力と比べるには、次のコマンドを使います。

```sh
cargo test --release --locked --test examples_build -- --ignored --nocapture
```

[Bijaで書いたコンパイラ](bootstrap/compiler.bija)は、Clang を使い、Rust がない環境でも `mkdir -p target` と `sh tools/selfhost.sh target/bija-native` で再構築できます。再構築後は `sh tools/selfhost.sh run examples/total.bija -- 1,2 3` で合計を計算できます。対応する文法はBijaの一部です。[再構築の手順と制限](docs/言語仕様.md#selfhost)を確認できます。

`cargo run --quiet --example tutorial -- --html` でオフライン用のツアーを生成できます。ブラウザーで `target/tutorial/00.ja.html` を開いてください。[エディターで色分けと整形を使う](tools/vscode/README.ja.md)

## 学習と資料

**[Bija ツアー](https://tomiz129.github.io/bija/tutorial/README.ja.html)**

[Hello, World!](https://tomiz129.github.io/bija/tutorial/01.ja.html) から始め、[スライス](https://tomiz129.github.io/bija/tutorial/17.ja.html)や[所有権の移動](https://tomiz129.github.io/bija/tutorial/24.ja.html)を短いコードで確認できます。[早見表](https://tomiz129.github.io/bija/tutorial/reference.ja.html)から記号別に探せます。

**[Bija言語仕様 ── 例を動かしながら読む](docs/言語仕様.md)**

3件の売上を集計する例から、[借用の寿命](docs/言語仕様.md#lifetime)、[ジェネリクス](docs/言語仕様.md#generics)、[ファイル分割](docs/言語仕様.md#modules)まで順に試せます。

- [最小処理系](docs/language/最小処理系.md) — 実装範囲、診断、試験方法
- [型とモジュール](docs/language/型とモジュール.md) — 構造体、メソッド、列挙型、ジェネリクス、公開範囲の設計案
- [視覚設計の原則](docs/視覚設計の原則.md) — 記号や配置を選ぶ理由
- [コーディング規約](docs/コーディング規約.md) — 合意した書き方とコード例
- [予約語と記号](docs/予約語と記号.md) — 採用済みの表記と検討中の候補
- [開発方針と計画](docs/開発方針と計画.md) — 処理系からOSまでの開発順序

構想の出発点は[開発構想書](docs/開発構想書.md)と[初期言語仕様書](docs/初期言語仕様書.md)です。初期仕様書のコード例には、その後の議論で変更した表記も含まれます。
