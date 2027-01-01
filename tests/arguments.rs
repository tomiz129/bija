use bija::{Value::Int, compile_source};

fn reject(source: &str, code: &str) {
    let e = compile_source(source)
        .err()
        .unwrap_or_else(|| panic!("accepted {source}"));
    assert_eq!(e.code, code, "{e}: {source}");
}
#[test]
fn source_order_and_nested_calls() {
    let src = "fn mark(n Int) Int:
	print(n)
	return n
.
fn digits(a Int, b Int = 2, c Int = 3) Int:
	return a * 100 + b * 10 + c
.
fn main():
	print(digits(c = mark(3), a = mark(1), b = mark(2)))
	print(digits(
		c = mark(n = 5)
		a = mark(4)
	))
.
";
    let mut out = vec![];
    let program = compile_source(src).unwrap();
    program.run("main", &[], &mut out).unwrap();
    assert_eq!(out, b"3\n1\n2\n123\n5\n4\n425\n");
    assert_eq!(
        program.run("digits", &[Int(1)], &mut out).unwrap(),
        Int(123)
    );
}
#[test]
fn invalid_arguments() {
    for (args, code) in [
        ("a = 1, 2", "E_MIXED"),
        ("1, b = 2", "E_MIXED"),
        ("x = 1", "E_ARG"),
        ("a = 1, a = 2", "E_DUP"),
        ("b = 2", "E_ARITY"),
        ("", "E_ARITY"),
        ("1, 2, 3", "E_ARITY"),
        ("a = true", "E_TYPE"),
        ("1,", "E_SYNTAX"),
        ("\n\t\t1,\n\t\t2\n\t", "E_SYNTAX"),
    ] {
        reject(
            &format!("fn f(a Int, b Int = 2):\n.\nfn main():\n\tf({args})\n."),
            code,
        )
    }
}
#[test]
fn invalid_defaults_are_checked_even_if_unused() {
    for (params, code) in [
        ("x Int = 1, y Int", "E_DEFAULT"),
        ("x Int, y Int = x", "E_DEFAULT"),
        ("x Int = f()", "E_DEFAULT"),
        ("x Int = true", "E_TYPE"),
        ("x Int = 9223372036854775807 + 1", "E_OVERFLOW"),
    ] {
        reject(&format!("fn f({params}):\n."), code)
    }
}

#[test]
fn named_only_preserves_order_defaults_and_contextual_identifiers() {
    let src = r#"fn mark(n Int) Int:
	print(n)
	return n
.
fn digits named(
	a Int = 1
	b Int = 2
) Int:
	return a * 10 + b
.
fn named(named Int) Int:
	return named
.
fn main():
	print(digits(b = mark(4), a = mark(3)))
	print(digits())
	print(digits(b = 5))
	print(named(6))
."#;
    let mut out = vec![];
    compile_source(src)
        .unwrap()
        .run("main", &[], &mut out)
        .unwrap();
    assert_eq!(out, b"4\n3\n34\n12\n15\n6\n");
    let formatted = bija::format_source(src).unwrap();
    assert!(formatted.contains("fn digits named(\n"));
    compile_source(&formatted).unwrap();
}

#[test]
fn named_only_diagnostics() {
    for (call, code) in [
        ("f(1)", "E_NAMED"),
        ("f(1, 2)", "E_NAMED"),
        ("1 |> f", "E_NAMED"),
        ("1 |> f(b = 3)", "E_NAMED"),
        ("f(1, b = 2)", "E_MIXED"),
        ("f(a = 1, 2)", "E_MIXED"),
        ("f(a = 1, a = 2)", "E_DUP"),
        ("f(b = 1)", "E_ARITY"),
        ("f(c = 1)", "E_ARG"),
    ] {
        reject(
            &format!("fn f named(a Int, b Int = 2):\n.\nfn main():\n\t{call}\n."),
            code,
        );
    }
}

#[test]
fn named_only_methods_generics_and_repl() {
    let src = "fn show{T} named(value T):\n\tprint(value)\n.";
    let mut s = bija::Session::default();
    s.submit(src, vec![]).unwrap();
    for call in ["show(1)", "show{Int}(1)"] {
        assert_eq!(s.submit(call, vec![]).unwrap_err().code, "E_NAMED");
    }
    let mut out = vec![];
    s.submit("show(value = 3)", &mut out).unwrap();
    s.submit("show{Int}(value = 4)", &mut out).unwrap();
    assert_eq!(out, b"3\n4\n");
    let src = include_str!("../examples/counter.bija").replace("fn add(", "fn add named(");
    compile_source(&src).unwrap();
    reject(&src.replace("amount = 5", "5"), "E_NAMED");
    reject(&src.replacen("fn add named(", "fn add(", 1), "E_CONSTRAINT");
}
