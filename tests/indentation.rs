use bija::{Session, Status, compile_source, format_source};
use std::{
    io::Write,
    process::{Command, Stdio},
};

fn check(raw: &str, expected: &str, output: &str) {
    let formatted = format_source(raw).unwrap();
    assert_eq!(formatted, expected);
    assert_eq!(format_source(&formatted).unwrap(), formatted);
    for input in [raw, expected] {
        let mut actual = vec![];
        compile_source(input)
            .unwrap()
            .run("main", &[], &mut actual)
            .unwrap();
        assert_eq!(actual, output.as_bytes());
    }
}

#[test]
fn layout_follows_blocks_and_arms_not_whitespace() {
    let expected = "fn main():
	for i in 1..2:
		when:
			i == 1:
				match i:
					1:
						if true:
							print(i)
						.
					default:
						print(0)
				.
			default:
				print(2)
		.
	.
	print(3)
.
";
    let flat = expected.replace('\t', "");
    check(&flat, expected, "1\n2\n3\n");
    let mixed = flat
        .lines()
        .enumerate()
        .map(|(i, s)| format!("{}{s}\n", ["  \t ", " ", "\t\t\t", ""][i % 4]))
        .collect::<String>();
    check(&mixed, expected, "1\n2\n3\n");
}

#[test]
fn continuations_comments_and_literals() {
    let expected = "fn add(
	a Int
	b Int
) Int:
	return a +
		b
.

fn main():
	// : .
	let values = [
		add(
			1
			2
		)
		4
	]
	/* when: /* . */ */
	values[0]
		|> print
	print(\"\"\"
  kept
    extra
  \"\"\")
.
";
    check(&expected.replace('\t', ""), expected, "3\nkept\n  extra\n");
}

#[test]
fn repl_and_positions_use_original_input() {
    let mut session = Session::default();
    assert_eq!(
        session
            .submit(" fn add(x Int) Int:\nreturn x + 1\n  .", vec![])
            .unwrap(),
        Status::Done
    );
    assert_eq!(
        session.submit("  add(2)", vec![]).unwrap(),
        Status::Display("3".into())
    );
    let err = compile_source("  fn main():\n  \t  print(missing)\n .")
        .err()
        .unwrap();
    assert_eq!((err.code, err.line, err.column), ("E_NAME", 2, 12));
    for src in ["fn main():\nprint(1)", "fn main():\n.\n."] {
        assert!(compile_source(src).is_err());
    }
}

#[test]
fn editor_can_format_unsaved_input() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_bija"))
        .args(["fmt", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b" fn main():\nprint(\"Hello\")\n   .")
        .unwrap();
    let result = child.wait_with_output().unwrap();
    assert!(result.status.success());
    assert_eq!(result.stdout, b"fn main():\n\tprint(\"Hello\")\n.\n");
}
