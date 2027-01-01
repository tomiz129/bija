use bija::{Session, Status, compile_source};
#[test]
fn coverage_and_boundaries() {
    let f = "fn status(n Int) Int:\n\tmatch n:\n\t\t200, 201:\n\t\t\treturn 1\n\t\t400..499:\n\t\t\treturn 2\n\t\tdefault:\n\t\t\treturn 3\n\t.\n.";
    let mut s = Session::default();
    s.submit(f, Vec::new()).unwrap();
    for (n, expected) in [(200, 1), (201, 1), (399, 3), (400, 2), (499, 2), (500, 3)] {
        assert_eq!(
            s.submit(&format!("status({n})"), Vec::new()).unwrap(),
            Status::Display(expected.to_string())
        );
    }
    assert_eq!(
        compile_source(&f.replace("400..499", "201..499"))
            .err()
            .unwrap()
            .code,
        "E_PATTERN"
    );
    assert_eq!(
        compile_source(&f.replace("\t\tdefault:\n\t\t\treturn 3\n", ""))
            .err()
            .unwrap()
            .code,
        "E_EXHAUSTIVE"
    );
}
#[test]
fn match_once_and_definite_assignment() {
    let p = compile_source(
        "fn check() Bool:
	print(7)
	return false
.
fn main():
	let n Int
	match check():
		true:
			n = 1
		false:
			n = 2
	.
	print(n)
.",
    )
    .unwrap();
    let mut out = vec![];
    p.run("main", &[], &mut out).unwrap();
    assert_eq!(out, b"7\n2\n");
}
#[test]
fn enum_payload_and_move() {
    let mut s = Session::default();
    s.submit("enum Event:\n\tIdle\n\tMessage(data String)\n.", Vec::new())
        .unwrap();
    s.submit("var e = Event.Message(\"hi\")", Vec::new())
        .unwrap();
    let code = "match e:\n\tEvent.Message(x):\n\t\tprint(x)\n\tEvent.Idle:\n\t\tprint(0)\n.";
    for (bad, err) in [
        (code.replace("Event.Idle", "Event.Unknown"), "E_ENUM"),
        (code.replace("print(x)", "let y = #x"), "E_MOVE"),
        (code.replace("print(x)", "e = Event.Idle"), "E_BORROW"),
        (
            code.replace("\tEvent.Idle:\n\t\tprint(0)\n", ""),
            "E_EXHAUSTIVE",
        ),
    ] {
        assert_eq!(s.submit(&bad, Vec::new()).unwrap_err().code, err);
    }
    let mut out = vec![];
    s.submit(code, &mut out).unwrap();
    assert_eq!(out, b"hi\n");
    s.submit(
        &code
            .replace("match e", "match #e")
            .replace("print(x)", "let y = #x"),
        Vec::new(),
    )
    .unwrap();
    assert_eq!(s.submit("e", Vec::new()).unwrap_err().code, "E_MOVED");
    assert_eq!(s.submit("x", Vec::new()).unwrap_err().code, "E_NAME");
}
