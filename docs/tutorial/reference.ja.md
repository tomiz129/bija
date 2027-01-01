# 復習と索引

[English（正本）](reference.md) · **日本語**

[目次](README.ja.md)　·　[修了制作に戻る](21.ja.md)　·　[言語仕様](../言語仕様.md)

## エラーが出たら

最初の診断を一つだけ読みます。`ファイル名:行:列` を探し、その行と一つ前の行を確認してください。列番号ではタブ1個を1文字と数えます。ブロックを閉じ忘れると、原因の行より後で診断されることがあります。

| 診断 | 最初に見る場所 | 小さな修正 |
|---|---|---|
| [E_END](01.ja.md) | 開始行と単独のドット | 閉じ忘れや余分なドットを確認する |
| [E_INDENT](06.ja.md) | 複数行文字列の内容 | 各行の先頭に終了記号と共通の空白があるか確認する |
| [E_NAME / E_TYPE](02.ja.md) | 宣言位置と値の型 | REPL の `:vars` で調べる。数値と文字列を区別する |
| [E_INIT / E_ASSIGN](03.ja.md) | 初期化していない経路や二度書く経路 | 最後の `default:` と途中の `return` を確認する |
| [E_LOGIC](03.ja.md) | `and` と `or` | 一つの条件として読む部分を括弧で囲む |
| [E_MIXED / E_ARITY](05.ja.md) | 引数名と個数 | 必須の引数から埋め、名前の有無を統一する |
| [E_INDEX / R_INDEX](07.ja.md) | 添字と長さ | 空の可能性があれば `get`、全部なら `for in` を使う |
| [R_KEY](08.ja.md) | Map の登録済みキー | 新規追加には `add`、有無の照会には `get` |
| [E_MOVE / E_MOVED](10.ja.md) | 所有する値を渡した行 | 相手に所有権が要るか確認する。移動後は受け取った側を使う |
| [E_BORROW](11.ja.md) | 同じ値の読み取りと変更 | 最後に借用を使う行を探す。コピー可能な値なら先に取り出す |
| [E_FROM / E_LIFETIME](11.ja.md) | 返す値の持ち主 | 入力を借りるなら由来を確認し、ローカルの結果なら所有値を返す |
| [E_PATTERN / E_EXHAUSTIVE](12.ja.md) | `match` の全候補 | 範囲の両端も含めて重複と漏れを調べる |
| [E_OVERFLOW / R_OVERFLOW](13.ja.md) | 結果の型、途中式の型 | 計算前に広げるか、失敗が予想される加算には `checked_add` |
| [E_CONSTRAINT](14.ja.md) | 推論された型引数 | 必要な演算をその型で使えるか調べる |
| [E_IMPORT](15.ja.md) | 呼び出すファイルの隣 | モジュール名と `.bija` のファイル名を合わせる |
| [R_STACK](19.ja.md) | 再帰の停止条件 | 入力が毎回停止条件に近づくか、小さな値で追う |
| [E_SYSTEM / E_UNSAFE / R_MMIO](20.ja.md) | プロファイル、操作種別、アドレス | 対象ボードと読み書きの方向を照合する |

## やりたいことから引く

| 目的 | 書き方と章 |
|---|---|
| 実行・整形・対話 | [check / run / fmt / build / repl](01.ja.md) ・ [borrows](11.ja.md) ・ [audit](20.ja.md) |
| 名前・数式 | [let / var / const / 算術 / 累乗 / コメント](02.ja.md) ・ [固定幅整数 / as / シフト / ビット演算](13.ja.md) |
| 条件・反復 | [if / when / match / and / or / not](03.ja.md) ・ [for / in / range / break / continue](04.ja.md) |
| 処理の分割 | [fn / return / Unit / 既定値 / 名前付き引数 / パイプライン](05.ja.md) |
| 文字の取り出し | [String / Char / 補間 / 生文字列 / 複数行 / length / at](06.ja.md) ・ [trim / split](06.ja.md) |
| データのまとまり | [Array / List](07.ja.md) ・ [Map / Set / タプル](08.ja.md) ・ [struct / self](09.ja.md) |
| 誰が使えるか | [無印 / ! / # / 自動コピー](10.ja.md) ・ [& / from / Slice / 最終使用](11.ja.md) |
| 失敗の扱い | [enum / alias / Option / Result / try](12.ja.md) ・ [checked_add / wrapping_add / saturating_add](13.ja.md) |
| 共通化と公開 | [型引数 / Integer / Copy / Equatable / interface](14.ja.md) ・ [import / pub](15.ja.md) |
| 外から読む | [args / read_line / parse_int](16.ja.md) ・ [read_csv_row](17.ja.md) |
| 資源と機器 | [defer / drop](18.ja.md) ・ [再帰 / Box / box / unbox / AllocError](19.ja.md) ・ [System / unsafe / mmio / call](20.ja.md) |

## 学び終わったら

次の質問にコードを見ずに答えてください。詰まったところだけ戻れば十分です。

<details>
<summary>1. 0件でも正しく動くように、配列全体をどう走査する？</summary>

`for item in items:` なら空のときは本体が一度も動きません。添字が不要なら終点を計算する理由もありません。[第4章](04.ja.md)

</details>

<details>
<summary>2. 商品名を受け取った後に別の処理でも使いたい。呼び出し側で何を確かめる？</summary>

読み取るだけなら無印、変更を許すなら `!` で貸します。`#` で所有する文字列を渡すと以前の名前は使えません。借用が戻る場合は、その最後の使用まで元の値の変更に注意します。[第10章](10.ja.md)・[第11章](11.ja.md)

</details>

<details>
<summary>3. CSVの金額が0、入力終了、読み取り失敗はどこで区別する？</summary>

`Ok(Some(fields))` から金額を変換した結果が0なら有効なデータです。`Ok(None)` で集計を終え、`Err` は読み取り失敗として伝えます。金額の変換にも独立した失敗があります。[第17章](17.ja.md)

</details>

<details>
<summary>4. System でホストの実行に成功すれば、ARM64でも動く？</summary>

出力先固有の検査と機器の動作が残ります。ホストのUARTは常に送信可能ですが、仮想ボードでは待機が必要になり得ます。[第20章](20.ja.md)

</details>

## 次の一歩

[修了制作](21.ja.md)に「金額が負なら返品件数も増やす」という仕様を追加してみてください。`1,120`、`1,-10`、`2,0` を各1行で渡したとき、明細3件、商品2種、返品1件、合計110円なら成功です。既存の出力を変えた後は、元の解答確認ツールとの表示差にも注意してください。
