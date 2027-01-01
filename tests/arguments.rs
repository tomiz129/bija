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
