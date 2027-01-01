use bija::{Session, Value, compile_source};
#[test]
fn ranges() {
    for (range, expected) in [
        ("3..1", "3\n2\n1\n"),
        ("-1..1", "-1\n0\n1\n"),
        ("range(5,1)", ""),
        ("range(5,1,-2)", "5\n3\n1\n"),
        ("range(step = 3,start = 0,end = 10)", "0\n3\n6\n9\n"),
        (
            "9223372036854775807..9223372036854775807",
            "9223372036854775807\n",
        ),
        (
            "range(-9223372036854775808,-9223372036854775808,-1)",
            "-9223372036854775808\n",
        ),
    ] {
        let mut out = vec![];
        Session::default()
            .submit(&format!("for i in {range}:\n\tprint(i)\n."), &mut out)
            .unwrap();
        assert_eq!(out, expected.as_bytes());
    }
}
#[test]
fn nested_loops() {
    let src = "fn next(n Int) Int:
	print(n)
	return n
.
fn f() Int:
	var total = 0
	for i in range(next(1),next(4)):
		if i == 2:
			continue
		.
		for j in 1..3:
			if j == 3:
				break
			.
			total += i * j
		.
	.
	for:
		return total
	.
.";
    let mut out = vec![];
    assert_eq!(
        compile_source(src)
            .unwrap()
            .run("f", &[], &mut out)
            .unwrap(),
        Value::Int(24)
    );
    assert_eq!(out, b"1\n4\n");
}
#[test]
fn invalid_ranges() {
    let s = &mut Session::default();
    s.submit("var zero = 0", Vec::new()).unwrap();
    for (line, code) in [
        ("for i in 0..zero:\n.", "E_RANGE"),
        ("for i in range(1,2,0):\n.", "E_RANGE"),
        ("for i in range(1,2,zero):\n.", "R_RANGE"),
        ("for i in 1..2:\n\ti = 3\n.", "E_ASSIGN"),
        ("break", "E_LOOP"),
        ("continue", "E_LOOP"),
    ] {
        assert_eq!(s.submit(line, Vec::new()).unwrap_err().code, code, "{line}");
    }
    assert!(compile_source("fn f() Int:\n\tfor:\n\t\tbreak\n\t.\n.").is_err());
}
