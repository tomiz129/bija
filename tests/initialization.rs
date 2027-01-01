use bija::{Session, Status, Value, compile_source};

#[test]
fn only_paths_reaching_the_use_must_initialize() {
    let p = compile_source(
        "fn grade(score Int) Int:
	let result Int
	when:
		score < 0:
			return -1
		score >= 80:
			result = 1
		default:
			result = 0
	.
	return result
.",
    )
    .unwrap();
    for (n, v) in [(-3, -1), (79, 0), (80, 1)] {
        assert_eq!(
            p.run("grade", &[Value::Int(n)], Vec::new()).unwrap(),
            Value::Int(v)
        );
    }
}

#[test]
fn invalid_paths() {
    for (body, code) in [
        ("if ok:\n\t\tx = 1\n\t.\n\tprint(x)", "E_INIT"),
        ("when:\n\t\tok:\n\t\t\tx = 1\n\t.\n\tprint(x)", "E_INIT"),
        ("if ok:\n\t\tx = 1\n\t.\n\tx = 2", "E_ASSIGN"),
        ("x = x + 1", "E_INIT"),
        ("x += 1", "E_INIT"),
        ("x = true", "E_TYPE"),
        ("for ok:\n\t\tx = 1\n\t.", "E_ASSIGN"),
        ("if ok:\n\t\tlet x = true\n\t.\n\tprint(x)", "E_INIT"),
    ] {
        let src = format!("fn f(ok Bool):\n\tlet x Int\n\t{body}\n.");
        assert_eq!(compile_source(&src).err().unwrap().code, code, "{body}");
    }
}

#[test]
fn prompt_allows_typed_let_and_restarts_loop_locals() {
    let mut s = Session::default();
    for src in ["let x", "var x Int", "const x Int"] {
        assert!(s.submit(src, Vec::new()).is_err());
    }
    s.submit("let x Int", Vec::new()).unwrap();
    assert_eq!(s.variables(), ["x Int = 未初期化"]);
    assert_eq!(s.submit("x", Vec::new()).unwrap_err().code, "E_INIT");
    s.submit(
        "when:\n\ttrue:\n\t\tx = 42\n\tdefault:\n\t\tx = 0\n.",
        Vec::new(),
    )
    .unwrap();
    assert_eq!(
        s.submit("x", Vec::new()).unwrap(),
        Status::Display("42".into())
    );
    assert_eq!(s.submit("x = 0", Vec::new()).unwrap_err().code, "E_ASSIGN");
    s.submit("var i = 0", Vec::new()).unwrap();
    s.submit(
        "for i < 3:\n\tlet y Int\n\ty = i + 1\n\ti = y\n.",
        Vec::new(),
    )
    .unwrap();
    assert_eq!(
        s.submit("i", Vec::new()).unwrap(),
        Status::Display("3".into())
    );
}
