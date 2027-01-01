use bija::{Session, Status, compile_source};
#[test]
fn split_owned_result_once() {
    let source = r#"fn make(n Int) (String, Bool):
	print(n)
	return ("雪", n > 0)
.
fn main():
	let pair = make(5)
	let (s, flag) = pair#
	print(s)
	print(flag)
	let (a, b) = (flag, 21)
	print(b)
.
"#;
    let p = compile_source(source).unwrap();
    let mut out = vec![];
    p.run("main", &[], &mut out).unwrap();
    assert_eq!(out, "5\n雪\ntrue\n21\n".as_bytes());
    for (from, to, code) in [
        ("pair#", "pair", "E_MOVE"),
        ("print(s)", "let (x, y) = pair#", "E_MOVED"),
        ("s, flag", "s, s", "E_DUP"),
        ("s, flag", "s, flag, x", "E_TUPLE"),
        ("(String, Bool)", "(String, Int)", "E_TYPE"),
    ] {
        assert_eq!(
            compile_source(&source.replace(from, to))
                .err()
                .unwrap()
                .code,
            code,
            "{to}"
        );
    }
}
#[test]
fn typed_tuples_and_prompt() {
    let mut s = Session::default();
    s.submit("let t (Int, Bool) = (2, true)", vec![]).unwrap();
    assert_eq!(
        s.submit("t", vec![]).unwrap(),
        Status::Display("(2, true)".into())
    );
    s.submit("let (n, flag) = t#", vec![]).unwrap();
    assert_eq!(s.submit("n", vec![]).unwrap(), Status::Display("2".into()));
    for src in [
        "let p (Int) = (1)",
        "let (x,y) = 1",
        "let a (Int, Bool) = (1, true)\nprint(a.0)",
    ] {
        assert!(compile_source(src).is_err(), "{src}");
    }
}
