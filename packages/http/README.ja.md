# HTTP クライアント（試作版）

[English](README.md) · **日本語**

[ライブラリ本体](src/lib.bija)では URL の解析、HTTP/1.1 リクエストの組み立て、ステータス・ヘッダー・本文の解析を Bija で実装しています。Rust 側で追加した機能は TCP 通信とバイト列の UTF-8 変換です。HTTP の処理を Bija に置くことで、通信せずにテスト用の応答を同じコードで解析できます。

## 手元で試す

リポジトリ直下でテスト用サーバーを起動します。

```sh
python3 -m http.server 8000 --bind 127.0.0.1 --directory packages/http/demo
```

別のターミナルを開き、リポジトリ直下から[デモ](demo/src/main.bija)を実行します。

```sh
cargo build --locked
export PATH="$PWD/target/debug:$PATH"
cd packages/http/demo
BIJA_TCP=127.0.0.1:8000 bija run -- http://127.0.0.1:8000/bija.pkg
```

`200` に続いてデモのパッケージ定義が表示されます。サーバーは Ctrl+C で終了できます。ほかのアプリで使うには、アプリのルートで `bija add ../http` を実行します。配置に合わせて相対パスを調整してください。

```bija
import http

fn main():
	match http.get("http://127.0.0.1:8000/"):
		Ok(reply):
			print(reply.status)
			print(reply.body)
		Err(reason):
			print(reason)
	.
.
```

- `http.get(url)` と `http.post_json(url, body)` の戻り値は `Result{http.Response, String}` です。POST は指定した文字列を `application/json` として送ります。JSON の構文検査は行いません。
- `reply.is_success()` は 2xx の場合に真になります。404 や 500 も HTTP 応答として受け取れます。接続失敗、不正な応答形式、UTF-8 の変換失敗は `Err` です。
- `BIJA_TCP=ホスト名:ポート番号` は信頼できるプログラムにだけ指定してください。プロセス全体にその宛先への任意の TCP 送信を許可します。既定の80番でも許可には番号を指定します。平文の HTTP なので機密情報を送らないでください。

## 対応範囲

Application の VM とホスト向けビルドで使えます。接続ごとに1回だけ要求し、`Connection: close` で切断を求めます。送信・受信はヘッダーを含めて各 1 MiB まで。Content-Length がある場合も相手が接続を閉じるまで待ちます。名前解決後の通信は合計10秒までです。本文は Content-Length、チャンク転送、切断までの読み取りに対応します。URL には DNS 名または IPv4 と、必要に応じてパーセントエンコードした ASCII 文字を使います。HTTPS、IPv6 リテラル、暫定応答、リダイレクトの自動追跡、圧縮、バイナリ本文は未対応です。

リポジトリ直下で `cargo test --test http` を実行すると通信なしで検査できます。`cargo test --test http -- --include-ignored` では VM とビルド版から端末内のテストサーバーに GET と POST を送る試験も行います。
