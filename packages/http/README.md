# HTTP client · experimental

**English** · [日本語](README.ja.md)

The [Bija implementation](src/lib.bija) parses the URL, writes an HTTP/1.1 request and reads the response status, headers and UTF-8 body. The Rust host provides TCP and byte decoding. Keeping the wire format in Bija lets the same parser handle local test fixtures and network responses.

## Try it locally

From the repository root, start a local test server.

```sh
python3 -m http.server 8000 --bind 127.0.0.1 --directory packages/http/demo
```

In another terminal at the repository root, run the [demo](demo/src/main.bija).

```sh
cargo build --locked
export PATH="$PWD/target/debug:$PATH"
cd packages/http/demo
BIJA_TCP=127.0.0.1:8000 bija run -- http://127.0.0.1:8000/bija.pkg
```

Expect `200` followed by the demo manifest. Stop the server with Ctrl+C. To use the package in another application, run `bija add ../http` from a sibling package, adjusting the relative path as needed.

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

- `http.get(url)` and `http.post_json(url, body)` return `Result{http.Response, String}`. POST sends the supplied UTF-8 text as `application/json` without validating it.
- Check `reply.is_success()` for 2xx. A 404 or 500 is still an HTTP response. Connection, framing and decoding failures return `Err`.
- Only grant `BIJA_TCP=host:port` to trusted code. This permits the entire process to send arbitrary TCP data to that destination. Use the explicit port in the grant even for port 80. Plain HTTP has no encryption. Keep secrets out of requests.

## Scope

Application VM and host builds only. One request per connection, `Connection: close` and a 1 MiB limit each way including headers. The client waits for EOF even with Content-Length. The socket budget is ten seconds after DNS. The parser supports Content-Length, chunked and close-delimited bodies. The URL must be percent-encoded ASCII with a DNS name or IPv4 address. HTTPS, IPv6 literals, interim responses, automatic redirects, compression and binary response bodies are outside this prototype.

From the repository root, run `cargo test --test http` for offline checks or `cargo test --test http -- --include-ignored` to also exercise GET and POST against a loopback listener in the VM and a built executable.
