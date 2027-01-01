use bija::compile_source;

fn output(src: &str, expected: &str) {
    let p = compile_source(src).unwrap();
    let mut out = vec![];
    p.run("main", &[], &mut out).unwrap();
    assert_eq!(String::from_utf8(out).unwrap(), expected);
}

#[test]
fn each_exit_unwinds_only_the_scopes_it_leaves() {
    output(
        include_str!("../examples/defer.bija"),
        include_str!("../examples/defer.out"),
    );
    output(
        "fn main():\n\tlet x = 1\n\tdefer print(x)\n\tlet ready = true\n\tdefer print(ready)\n.",
        "true\n1\n",
    );
}

#[test]
fn failed_try_and_normal_return_run_cleanup_once() {
    output(
        r#"fn read(text String) Result{Int, String}:
	defer print(text)
	let n = try parse_int(text)
	return Ok(n)
.
fn main():
	for text in ["5", "x"]:
		match read(text):
			Ok(n):
				print(n + 1)
			Err(reason):
				print(false)
		.
	.
."#,
        "5\n6\nx\nfalse\n",
    );
}

#[test]
fn cleanup_is_checked_at_each_exit() {
    for (src, code) in [
        ("defer 1", "E_DEFER"),
        ("defer parse_int(\"5\")", "E_TYPE"),
        (
            "fn f() Result{Int,String}:\n\tdefer print(try parse_int(\"1\"))\n\treturn Ok(1)\n.",
            "E_DEFER",
        ),
        (
            "let x = String(\"a\")\ndefer print(x)\nlet y = x#",
            "E_MOVED",
        ),
        (
            "fn edit(x String!):\n\tx = String(\"a\")\n.\nfn view(x String!) String&:\n\tdefer edit(x!)\n\treturn x\n.",
            "E_BORROW",
        ),
    ] {
        let error = compile_source(src)
            .err()
            .unwrap_or_else(|| panic!("accepted {src}"));
        assert_eq!(error.code, code, "{src}: {error}");
    }
}
