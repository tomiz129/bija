use bija::{Session, Status, compile_source, format_source};

fn reject(src: &str, code: &str) {
    let e = compile_source(src)
        .err()
        .unwrap_or_else(|| panic!("accepted {src}"));
    assert_eq!(e.code, code, "{src}: {e}");
}

#[test]
fn selected_arm_and_test_run_once_in_vm_and_build() {
    let src = r#"fn check(n Int!) Bool:
	n += 1
	return n == 1
.
fn show(n Int) Int:
	print(n)
	return n
.
fn main():
	var n = 0
	let first = check(n!) ? show(10) : show(20)
	let next = check(n!) ? show(30) : show(40)
	print(n)
	print(first + next)
	print(1 < 2 and n == 2 ? 1 + 2 * 3 : 10 / (n - 2))
	print(false ? 10 / (n - 2) : -3)
	let score = 85
	let label = score >= 80 ? "合格" : "不合格"
	print(label)
.
"#;
    let p = compile_source(src).unwrap();
    let mut out = vec![];
    p.run("main", &[], &mut out).unwrap();
    assert_eq!(out, "10\n40\n2\n50\n7\n-3\n合格\n".as_bytes());
    let exe = std::env::temp_dir().join(format!(
        "bija-choice-{}{}",
        std::process::id(),
        std::env::consts::EXE_SUFFIX
    ));
    p.build(&exe).unwrap();
    let result = std::process::Command::new(&exe).output().unwrap();
    std::fs::remove_file(exe).unwrap();
    assert!(result.status.success());
    assert_eq!(result.stdout, out);
}

#[test]
fn errors_are_checked_before_selection() {
    for (expr, code) in [
        ("1 ? 2 : 3", "E_TYPE"),
        ("false ? 2 : true", "E_TYPE"),
        ("true ? 1 : missing", "E_NAME"),
        ("true ? 1 : 1 / 0", "E_ZERO"),
        ("(true ? true : false) ? 1 : 2", "E_TERNARY"),
        ("false ? (false ? 1 : 2) : 3", "E_TERNARY"),
        ("true ? 1 : false ? 2 : 3", "E_TERNARY"),
        ("true ? 1", "E_SYNTAX"),
    ] {
        reject(&format!("let n = {expr}"), code);
    }
    for cond in ["ids!.add(40) and true", "false or (ids!.add(20))"] {
        reject(
            &format!("var ids Set{{Int}} = []\nlet n = {cond} ? 1 : 0"),
            "E_CONDITION",
        );
    }
}

#[test]
fn contextual_types_ownership_and_repl() {
    let mut repl = Session::default();
    let mut run = |s: &str| repl.submit(s, Vec::new()).unwrap();
    run("let small U8 = true ? 255 : 1");
    assert_eq!(run("small"), Status::Display("255".into()));
    assert_eq!(run("false ? 1 : 42"), Status::Display("42".into()));
    assert_eq!(
        run("(true ? 10 : 20) + (false ? 1 : 2)"),
        Status::Display("12".into())
    );
    let vars = "let a String = \"a\"\nlet b String = \"b\"\n";
    reject(&format!("{vars}let s = true ? a : b"), "E_MOVE");
    let src = format!("{vars}let s = true ? a# : b#\nprint(s)");
    let mut out = vec![];
    compile_source(&src)
        .unwrap()
        .run("main", &[], &mut out)
        .unwrap();
    assert_eq!(out, b"a\n");
    reject(&format!("{src}\nprint(a)"), "E_MOVED");
    reject(&format!("{src}\nprint(b)"), "E_MOVED");
}

#[test]
fn choose_a_borrowed_result() {
    let mut out = vec![];
    compile_source(
        r#"fn longer(a String, b String) String&:
	return a.length() >= b.length() ? a : b
.
fn main():
	print(longer("春", "秋の空"))
.
"#,
    )
    .unwrap()
    .run("main", &[], &mut out)
    .unwrap();
    assert_eq!(out, "秋の空\n".as_bytes());
}

#[test]
fn formatting_distinguishes_a_separator_from_a_block() {
    let pretty = "if x ? (a > b) : false:\n\tprint(y ? -1 : -2)\n.\n";
    assert_eq!(
        format_source("if x?(a>b):false:\nprint(y?-1:-2)\n.").unwrap(),
        pretty
    );
    assert_eq!(format_source(pretty).unwrap(), pretty);
}
