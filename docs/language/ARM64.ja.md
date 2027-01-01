# ARM64 向けの起動イメージ

[English（正本）](ARM64.md) · **日本語**

`bija build --target aarch64-virt` は System の検査を行い、ホスト OS やヒープを使わない起動イメージを出力します。対象は単一 CPU の virt ボードです。実機のディスクに書き込む形式ではありません。

```sh
cargo run --quiet -- build --target aarch64-virt examples/virt/main.bija -o target/hello.bin
```

[この例](../../examples/virt/main.bija)では、シリアル出力に `Bija on ARM64` と `55` が順に現れます。`main` から戻ると CPU は待機します。

## UART

[送信例](../../examples/virt/uart.bija) は `unsafe(mmio, "理由"):` 内で状態（0x09000018）を読み、送信可能ならデータ（0x09000000）に書きます。各操作は32ビットの volatile アクセスです。他のアドレスや逆方向の操作はアクセス前に `R_MMIO` で停止します。ホスト上の模擬動作では確認できない送信待ちに備え、例では試行回数に上限を設けています。

## 実行できる範囲

- `Int`、`Bool`、文字列リテラルの出力と等値比較、通常関数、再帰、可変引数、`if`、`when`、条件ループ、整数の範囲に対応します。ホスト版と同様にオーバーフローやゼロ除算は停止します。エラー時は診断コードをシリアル出力に書いて待機します。
- 使わない関数も検査します。コレクション、構造体、列挙型、Byte・U32・U64 以外のサイズ別整数（Int とその別名を除く）、標準入力などに対応する命令があると出力を拒否します。`check --profile system` は共通の型検査を行うため、対象固有の対応範囲はビルド時にも確認してください。
- 最大256段の呼び出しと8192個の値の領域を用意します。各関数はローカル変数と命令数から見積もった最大使用量で検査し、領域が足りないときは `R_STACK` で停止します。

## 生成と検証

検査済みの中間表現を C の関数と分岐に変換し、Clang の `aarch64-none-elf` と Rust ツールチェーンの `rust-lld` を使ってリンクします。[起動コード](../../src/compiler/arm64/start.S)がスタックを設定し、[ランタイム](../../src/compiler/arm64/runtime.c)が UART に出力します。物理アドレス `0x40080000` から開始し、UART は `0x09000000` です。

[試験用のエミュレーター](../../tools/virt-run.c)は Unicorn 2.1.4 の C ライブラリを使用します。環境変数 `UNICORN_DIR` は `include` と `lib` があるディレクトリを指します。

```sh
mkdir -p target
clang -I"$UNICORN_DIR/include" tools/virt-run.c "$UNICORN_DIR/lib/libunicorn.a" -o target/virt-run
BIJA_ARM64_RUNNER="$PWD/target/virt-run" cargo test --test arm64 -- --ignored
```

試験は CPU とメモリをエミュレートし、UART データレジスターへの書き込みを VM の期待出力と照合します。試験側の上限はイメージ4 MiB、RAM 8 MiB、100万命令です。割り込みや実際の UART のタイミング、実機や QEMU 全体での起動は検証していません。
