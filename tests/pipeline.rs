use bija::{Session, Status, compile_source};
#[test]
fn pipe_preserves_order_and_parameter_rules() {
    let src = "fn mark(x Int) Int:
	print(x)
	return x
.
fn combine(x Int, y Int, z Int = 1) Int:
	return x * 100 + y * 10 + z
.
fn main():
	let result = mark(1)
		|> combine(z = mark(3), y = mark(2))
	result |> print
.";
    let mut out = vec![];
    compile_source(src)
        .unwrap()
        .run("main", &[], &mut out)
        .unwrap();
    assert_eq!(out, b"1\n3\n2\n123\n");
}
#[test]
fn pipe_errors() {
    let s = &mut Session::default();
    s.submit(
        "fn f(a Int,b Int,c Int = 0) Int:\n\treturn a + b + c\n.",
        Vec::new(),
    )
    .unwrap();
    for (src, code) in [
        ("1 |> f(a = 1,b = 2)", "E_DUP"),
        ("1 |> f(1,c = 2)", "E_MIXED"),
        ("1 |> f()", "E_PIPE"),
        ("1 |>\nf(1)", "E_PIPE"),
        ("|> f(1)", "E_PIPE"),
    ] {
        assert_eq!(s.submit(src, Vec::new()).unwrap_err().code, code, "{src}");
    }
}
#[test]
fn pipe_uses_ordinary_ownership() {
    let s = &mut Session::default();
    for src in [
        "fn grow(x Int!):\n\tx += 1\n.",
        "fn take(s String#) Int:\n\treturn s.length()\n.",
        "var n = 1",
        "n! |> grow",
        "let text = String(\"雪\")",
    ] {
        s.submit(src, Vec::new()).unwrap();
    }
    assert_eq!(
        s.submit("n", Vec::new()).unwrap(),
        Status::Display("2".into())
    );
    assert_eq!(
        s.submit("text |> take", Vec::new()).unwrap_err().code,
        "E_MOVE"
    );
    assert_eq!(
        s.submit("text# |> take", Vec::new()).unwrap(),
        Status::Display("1".into())
    );
    assert_eq!(s.submit("text", Vec::new()).unwrap_err().code, "E_MOVED");
}
