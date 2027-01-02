use bija::{Session, Status};

#[test]
fn checked_arithmetic_and_bitwise() {
    let s = &mut Session::default();
    for (expr, n) in [
        ("-7 / 2", -3),
        ("-7 % 2", -1),
        ("3 * 4 / 2", 6),
        ("1 << 3 | 2", 10),
        ("~0", -1),
        ("8 >> 1", 4),
        ("7 & 3 ^ 1", 2),
    ] {
        assert_eq!(
            s.submit(expr, Vec::new()).unwrap(),
            Status::Display(n.to_string()),
            "{expr}"
        );
    }
    for (expr, code) in [
        ("1 / 0", "E_ZERO"),
        ("1 % 0", "E_ZERO"),
        ("1 << 64", "E_SHIFT"),
        ("1 >> -1", "E_SHIFT"),
        ("-9223372036854775808 / -1", "E_OVERFLOW"),
        ("not 1", "E_TYPE"),
        ("true and false or true", "E_LOGIC"),
        ("true or false and true", "E_LOGIC"),
    ] {
        assert_eq!(s.submit(expr, Vec::new()).unwrap_err().code, code, "{expr}");
    }
    s.submit("var n = 10", Vec::new()).unwrap();
    s.submit("n /= 2", Vec::new()).unwrap();
    s.submit("n %= 3", Vec::new()).unwrap();
    assert_eq!(
        s.submit("n", Vec::new()).unwrap(),
        Status::Display("2".into())
    );
}
#[test]
fn short_circuit() {
    let s = &mut Session::default();
    s.submit("var zero = 0", Vec::new()).unwrap();
    for line in [
        "true or 7 / zero == 1",
        "not (false and 7 % zero == 1)",
        "(false and true) or true",
        "not false and\n\ttrue",
    ] {
        assert_eq!(
            s.submit(line, Vec::new()).unwrap(),
            Status::Display("true".into())
        );
    }
    assert_eq!(
        s.submit("false or 7 / zero == 1", Vec::new())
            .unwrap_err()
            .code,
        "R_ZERO"
    );
}

#[test]
fn integer_identities_keep_errors_and_evaluate_operands_once() {
    let source = r#"fn seen(x Int) Int:
	print(x)
	return x
.
fn main(zero Int = 0):
	print(0 + seen(7))
	print(seen(8) * 1)
	print(9 + seen(0))
	print((3 / zero) * 1)
.
"#;
    let p = bija::compile_source(source).unwrap();
    let mut expected = Vec::new();
    let err = p.run("main", &[], &mut expected).unwrap_err();
    assert_eq!(expected, b"7\n7\n8\n8\n0\n9\n");
    assert_eq!((err.code, err.line), ("R_ZERO", 9));

    let exe = std::env::temp_dir().join(format!(
        "bija-identities-{}{}",
        std::process::id(),
        std::env::consts::EXE_SUFFIX
    ));
    p.build(&exe).unwrap();
    let output = std::process::Command::new(&exe).output().unwrap();
    std::fs::remove_file(exe).unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(output.stdout, expected);
    assert_eq!(
        String::from_utf8_lossy(&output.stderr).trim_end(),
        err.to_string()
    );
}

#[test]
fn identities_do_not_bypass_type_or_overflow_checks() {
    for (src, code) in [
        ("let x Int = 0 + true", "E_TYPE"),
        ("print(true * 1)", "E_TYPE"),
        ("let x I8 = (127 + 1) * 1", "E_OVERFLOW"),
        ("print(42 / (0 * 1))", "E_ZERO"),
    ] {
        assert_eq!(bija::compile_source(src).err().unwrap().code, code, "{src}");
    }
    let mut s = Session::default();
    s.submit("var x = 9223372036854775807", Vec::new()).unwrap();
    assert_eq!(
        s.submit("(x + 1) * 1", Vec::new()).unwrap_err().code,
        "R_OVERFLOW"
    );
}
