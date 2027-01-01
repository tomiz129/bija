# Bijaのシンタックスハイライトと整形

[English](README.md) · **日本語**

ソースの意味を変えずに、ブロック、型、処理、借用の印を見つけやすくします。字下げは行末の `:` と単独の `.` から復元します。保存時の整形は利用者が選べます。

## コードを読む

信頼済みのワークスペースでは Rust 版 `bija blocks -` が編集中の開始行と終端行を対応付けます。折りたたみのほか、開始から6行以上離れたコメントなしの終端に開始行を表示します。`when` と `match` の対応は全体で一つです。差分だけでも説明が必要なら終端にコメントを添えられます。

保存すると `bija hints file.bija` がファイルと依存先を検査します。エディターのインレイヒントを有効にして `examples/borrow.bija` を開くと、`current` に `Score! from game.home` と表示され、代入先が分かります。総称関数の具体化ごとの型は省きます。編集中や検査失敗時には型と借用元の表示を止めます。コードは実行しません。出力は行、列、表示内容をタブで区切ります。行と列は1始まりで列は Unicode スカラー値単位、列0は行末です。

## VS Code / Cursor

このディレクトリがローカル拡張機能です。リポジトリのルートで `cargo build --bin bija` を実行し、以下のどちらかの方法で使用します。

- 試す場合は `code --extensionDevelopmentPath="$PWD/tools/vscode" .` で起動します。Cursor のコマンドが利用可能なら `code` を `cursor` に替えます。
- 継続して使う場合は、`tools/vscode` をフォルダーごと `~/.vscode/extensions/bija-local.bija-language-0.1.0` または `~/.cursor/extensions/bija-local.bija-language-0.1.0` に配置し、ウィンドウを再読み込みします。既存の設定を上書きしないよう、配置先を先に確認してください。

`.bija` を開くと Bija の色分けが使えます。色は現在のテーマに従います。コンパイラが PATH にない場合はユーザー設定の `bija.compilerPath` に `target/debug/bija` の絶対パスを設定してください。整形には新しい Rust 版の `bija fmt -` が必要です。

信頼済みのワークスペースで「ドキュメントのフォーマット」を実行します。未保存の内容を標準入力で渡し、成功した結果だけを編集画面に反映します。開いているBijaのプログラム自体は実行しません。Bijaだけ保存時に揃える場合は以下を設定に追加します。

```json
{
    "[bija]": {
        "editor.defaultFormatter": "bija-local.bija-language",
        "editor.formatOnSave": true
    }
}
```

## Vim

リポジトリ直下で Vim 9.1 を起動し、以下を実行します。

```vim
let g:bija_compiler = getcwd() . '/target/debug/bija'
source tools/vim/bija.vim
edit examples/hello.bija
```

`:BijaFormat` は保存済みファイルの整形結果を編集画面に戻します。確認してから `:write` で保存します。`:BijaBorrows` で借用元を表示、`:BijaClear` で消去できます。

## 端末とツアー

`cargo run --quiet -- repl` では対話端末だけで入力を色分けします。色を消したい場合は `NO_COLOR=1 cargo run --quiet -- repl` を使えます。ファイルの整形は `cargo run --quiet -- fmt examples/hello.bija` でプレビューできます。結果を入力と同じファイルにリダイレクトすると読み込み前に空になるので避けてください。

[ツアー](../../docs/tutorial/README.ja.md)には、同じ色分け規則を使うオフラインHTML版があります。
