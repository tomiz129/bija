use std::{
    io::{Read, Write},
    net::TcpListener,
    process::Command,
    time::Duration,
};

const DEMO: &str = "packages/http/demo";
const CLI: &str = env!("CARGO_BIN_EXE_bija");

fn output(cmd: &mut Command) -> String {
    let out = cmd.output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn access_is_explicit_and_bad_urls_never_connect() {
    for (url, reason) in [
        ("http://127.0.0.1:9/", "TCP destination not granted"),
        ("https://example.invalid", "Only http://"),
        ("http://user:pass@localhost", "Invalid HTTP authority"),
        ("http://localhost/a\r\nInjected:1", "Use a percent-encoded"),
        ("http://localhost:65536", "Invalid TCP destination"),
    ] {
        let result = output(
            Command::new(CLI)
                .current_dir(DEMO)
                .args(["run", "--", url])
                .env_remove("BIJA_TCP"),
        );
        assert!(result.starts_with(reason), "{result}");
    }
    let invalid = output(
        Command::new(CLI)
            .current_dir(DEMO)
            .args(["run", "--", "http://127.0.0.1:9"])
            .env("BIJA_TCP", "127.0.0.1:10"),
    );
    assert!(invalid.starts_with("TCP destination not granted"));
}

#[test]
fn decode_bounds_and_invalid_utf8() {
    let src = format!(
        "{}\n{}",
        include_str!("../packages/http/src/lib.bija"),
        r#"
fn main():
	let data List{U8} = [65, 195, 169, 255]
	match decode_utf8(data, 1, 2):
		Ok(text):
			print(text)
		Err(reason):
			print(reason)
	.
	for count in 3..5:
		match decode_utf8(data, 1, count):
			Ok(text):
				print(text)
			Err(reason):
				print(reason)
		.
	.
.
"#
    );
    let mut out = vec![];
    bija::compile_source(&src)
        .unwrap()
        .run("main", &[], &mut out)
        .unwrap();
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "é\nInvalid UTF-8\nInvalid byte range\nInvalid byte range\n"
    );
}

// The listener and client are local to this test. No external DNS or HTTP service.
fn exchange(client: &mut Command, json: Option<&str>, reply: &[u8]) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    client
        .env("BIJA_TCP", &addr)
        .arg(format!("http://{addr}/api/a?x=1#local"));
    let mut request = format!(
        "{} /api/a?x=1 HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n",
        if json.is_some() { "POST" } else { "GET" }
    );
    if let Some(data) = json {
        client.arg(data);
        request.push_str(&format!(
            "Content-Type: application/json\r\nContent-Length: {}\r\n",
            data.len()
        ));
    }
    request.push_str("\r\n");
    request.push_str(json.unwrap_or_default());
    // Spawn the client first and detect early failures without blocking on accept.
    let mut child = client.stdout(std::process::Stdio::piped()).spawn().unwrap();
    listener.set_nonblocking(true).unwrap();
    let start = std::time::Instant::now();
    loop {
        match listener.accept() {
            Ok((mut socket, _)) => {
                socket.set_nonblocking(false).unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                let mut received = vec![0; request.len()];
                socket.read_exact(&mut received).unwrap();
                assert_eq!(String::from_utf8(received).unwrap(), request);
                socket.write_all(reply).unwrap();
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                if child.try_wait().unwrap().is_some() {
                    break;
                }
                assert!(start.elapsed() < Duration::from_secs(8));
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(err) => panic!("{err}"),
        }
    }
    let result = child.wait_with_output().unwrap();
    assert!(result.status.success());
    String::from_utf8(result.stdout).unwrap()
}

#[test]
#[ignore = "requires permission to listen on loopback"]
fn loopback_vm_and_build() {
    let exe = std::env::temp_dir().join(format!("bija-http-{}", std::process::id()));
    output(
        Command::new(CLI)
            .current_dir(DEMO)
            .args(["build", "-o"])
            .arg(&exe),
    );
    for native in [false, true] {
        let client = || {
            if native {
                Command::new(&exe)
            } else {
                let mut cmd = Command::new(CLI);
                cmd.current_dir(DEMO).args(["run", "--"]);
                cmd
            }
        };
        assert_eq!(
            exchange(
                &mut client(),
                None,
                b"HTTP/1.1 404 Not Found\r\ncontent-LENGTH: 6\r\n\r\nabsent"
            ),
            "404\nabsent\n"
        );
        assert_eq!(exchange(&mut client(),Some(r#"{"name":"東京"}"#),b"HTTP/1.1 201 Created\r\nTransfer-Encoding: Chunked\r\n\r\n1\r\n\xe6\r\n2\r\n\x9d\xb1\r\n0\r\n\r\n"),"201\n東\n");
        assert_eq!(
            exchange(&mut client(), None, b"HTTP/1.0 200 OK\r\n\r\na\r\n\r\nb"),
            "200\na\r\n\r\nb\n"
        );
        assert_eq!(
            exchange(
                &mut client(),
                None,
                b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nabc"
            ),
            "Content-Length mismatch\n"
        );
        assert_eq!(
            exchange(
                &mut client(),
                None,
                b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nContent-Length: 0\r\n\r\n"
            ),
            "Ambiguous HTTP framing\n"
        );
    }
    std::fs::remove_file(exe).unwrap();
}

#[test]
fn framing_in_bija_without_a_socket() {
    let mut source = include_str!("../packages/http/src/lib.bija").to_owned();
    source.push_str(
        r#"
fn show(raw List{U8}):
	match response(raw):
		Ok(reply):
			print(reply.is_success())
			print(reply.body)
		Err(message):
			print(message)
	.
.
fn main():
"#,
    );
    for wire in [
        "HTTP/1.1 200 OK\r\nContent-Length: 6\r\n\r\n東京",
        "HTTP/1.1 301 Moved\r\nLocation: /other\r\n\r\n",
        "HTTP/1.1 204 No Content\r\n\r\n",
        "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nA;v=1\r\n0123456789\r\n0\r\nX-Test: 1\r\n\r\n",
        "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\na",
        "HTTP/1.1 200 OK\r\nContent-Length: 2\r\ncontent-length: 2\r\n\r\nok",
        "HTTP/1.1 200 OK\r\n",
    ] {
        source.push_str(&format!("\tshow({:?})\n", wire.as_bytes()));
    }
    source.push_str(".\n");
    let mut out = vec![];
    bija::compile_source(&source)
        .unwrap()
        .run("main", &[], &mut out)
        .unwrap();
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "true\n東京\nfalse\n\ntrue\n\ntrue\n0123456789\nIncomplete HTTP chunk\nAmbiguous HTTP framing\nIncomplete HTTP line\n"
    );
}

#[test]
fn system_disallows_tcp() {
    let program = "fn main():\n\tlet data = tcp_exchange(\"localhost\", 80, \"\")\n.";
    assert_eq!(
        bija::compile_with_profile(program, bija::Profile::System)
            .err()
            .unwrap()
            .code,
        "E_SYSTEM"
    );
}
