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
