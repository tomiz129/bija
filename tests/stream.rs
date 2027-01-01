use bija::{Profile, compile_source, compile_with_profile};
use std::io::Write;
use std::process::{Command, Stdio};

const SALES: &str = include_str!("../examples/sales/main.bija");
const ROWS: &str = r#"fn main():
	for:
		match read_csv_row():
			Ok(record):
				match record#:
					Some(fields):
						for field in fields:
							print("[${field}]")
						.
					None:
						return
				.
			Err(message):
				print(message)
				return
		.
	.
.
"#;
fn run(source: &str, data: &[u8]) -> String {
    let mut out = vec![];
    compile_source(source)
        .unwrap()
        .run_with_input(&[], data, &mut out)
        .unwrap();
    String::from_utf8(out).unwrap()
}
#[test]
fn csv_records_and_errors() {
    assert_eq!(run(ROWS, b""), "");
    assert_eq!(
        run(ROWS, b"\r\n,,\n\"a,\"\"b\r\nc\",z"),
        "[]\n[]\n[]\n[]\n[a,\"b\r\nc]\n[z]\n"
    );
    for bad in ["\"unfinished", "x\"", "\"x\"y"] {
        assert!(run(ROWS, bad.as_bytes()).starts_with("CSV"));
    }
    assert!(run(ROWS, &[255]).starts_with("UTF-8"));
    assert!(run(SALES, b"a,10\nb,\n").starts_with("入力エラー"));
    assert!(run(SALES, b"a,9223372036854775807\nb,1").contains("範囲外"));
    assert_eq!(
        run(SALES, include_bytes!("../examples/sales/sales.csv")),
        "合計 140\n"
    );
}
#[test]
fn line_input_is_separate_from_arguments() {
    let src = r#"fn main():
	for:
		match read_line():
			Ok(line):
				match line#:
					Some(text):
						print(text)
					None:
						return
				.
			Err(message):
				return
		.
	.
.
"#;
    assert_eq!(run(src, "雪\r\n\n末尾".as_bytes()), "雪\n\n末尾\n");
    for s in [src, SALES] {
        assert_eq!(
            compile_with_profile(s, Profile::System).err().unwrap().code,
            "E_SYSTEM"
        );
    }
    assert_eq!(
        compile_source("read_line(1)").err().unwrap().code,
        "E_ARITY"
    );
}
#[test]
fn cli_and_standalone_read_the_same_stream() {
    let exe = std::env::temp_dir().join(format!(
        "bija-stdin-{}{}",
        std::process::id(),
        std::env::consts::EXE_SUFFIX
    ));
    compile_source(SALES).unwrap().build(&exe).unwrap();
    let mut cli = Command::new(env!("CARGO_BIN_EXE_bija"));
    cli.args(["run", "examples/sales/main.bija"]);
    for cmd in [&mut cli, &mut Command::new(&exe)] {
        let mut child = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(b"\"a,b\",15\nc,-2")
            .unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success());
        assert_eq!(out.stdout, "合計 13\n".as_bytes());
    }
    std::fs::remove_file(exe).unwrap();
}
