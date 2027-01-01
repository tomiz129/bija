use bija::{Session, Status, compile_source};
fn run(src: &str, expected: &[u8]) {
    let p = compile_source(src).unwrap();
    let mut out = vec![];
    p.run("main", &[], &mut out).unwrap();
    assert_eq!(out, expected);
}
const EDIT: &str = "fn edit(x !Int) !Int:\n\treturn !x\n.\n";
#[test]
fn returned_reference_updates_owner_and_ends_after_last_use() {
    run(include_str!("../examples/borrow.bija"), b"15\n");
    run(
        r#"pub fn select(a !Int,b !Int) !Int from b:
	a += 2
	return !b
.
fn inc(x !Int):
	x += 1
.
fn main():
	var a = 1
	var b = 3
	let view = select(b = !b,a = !a)
	view = 6
	inc(!view)
	print(a)
	print(b)
."#,
        b"3\n7\n",
    );
    run(
        r#"fn edit(s !String) !String:
	return !s
.
fn main():
	var text String = "a"
	let v = edit(!text)
	v = String("b")
	print(text)
."#,
        b"b\n",
    );
}

#[test]
fn conflicts_are_checked_on_every_path() {
    for stmt in [
        "print(x)\n\tv += 1",
        "x = 5\n\tprint(v)",
        "v = x",
        "print(edit(!x))",
        "let w = edit(!v)",
        "defer print(v)\n\tprint(x)",
        "for i in 1..2:\n\t\tv += 1\n\t\tprint(x)\n\t.",
    ] {
        let src = format!("{EDIT}fn main():\n\tvar x = 0\n\tlet v = edit(!x)\n\t{stmt}\n.");
        let err = compile_source(&src)
            .err()
            .unwrap_or_else(|| panic!("accepted {stmt}"));
        assert_eq!(err.code, "E_BORROW", "{stmt}: {err}");
    }
    for bad in [
        "fn bad(x Int) !Int:\n\treturn !x\n.",
        "fn bad(x !Int) !Int:\n\treturn x\n.",
        "fn bad() !Int:\n\tvar x = 0\n\treturn !x\n.",
        "fn bad(a !Int,b !Int) !Int:\n\tif a > b:\n\t\treturn !a\n\t.\n\treturn !b\n.",
    ] {
        assert!(compile_source(bad).is_err(), "{bad}");
    }
}
#[test]
fn repl_retains_exclusive_binding() {
    let mut s = Session::default();
    for cmd in [EDIT, "var x = 1", "let view = edit(!x)", "view += 1"] {
        s.submit(cmd, vec![]).unwrap();
    }
    assert_eq!(
        s.submit("view", vec![]).unwrap(),
        Status::Display("2".into())
    );
    assert_eq!(s.submit("x", vec![]).unwrap_err().code, "E_BORROW");
}

#[test]
fn nested_paths_and_whole_value_replacement() {
    run(
        r#"struct Point:
	x Int
	y Int
.
struct State:
	p Point
.
fn edit(s !State) !Int:
	return !s.p.x
.
fn inc(n !Int):
	n += 1
.
fn main():
	var s = State(p = Point(x = 0,y = 7))
	let x = edit(!s)
	x = 42
	inc(!x)
	print(s.p.x)
	print(s.p.y)
."#,
        b"43\n7\n",
    );
}
#[test]
fn reject_path_dependent_returns_and_read_conflicts() {
    let decl = "struct Pair:\n\tx Int\n\ty Int\n.\n";
    let src = format!(
        "{decl}fn pick(p !Pair) !Int:\n\tif p.x > p.y:\n\t\treturn !p.x\n\t.\n\treturn !p.y\n."
    );
    assert_eq!(compile_source(&src).err().unwrap().code, "E_FROM");
    let mut s = Session::default();
    for cmd in [
        decl,
        "fn first(p !Pair) !Int:\n\treturn !p.x\n.",
        "var p = Pair(x = 1,y = 4)",
        "let x = first(!p)",
        "x += 1",
    ] {
        s.submit(cmd, vec![]).unwrap();
    }
    assert_eq!(s.submit("x", vec![]).unwrap(), Status::Display("2".into()));
    assert_eq!(
        s.submit("p.y", vec![]).unwrap(),
        Status::Display("4".into())
    );
    assert_eq!(s.submit("p.x", vec![]).unwrap_err().code, "E_BORROW");
}

#[test]
fn repl_skips_expired_and_uninitialized_aliases() {
    let mut s = Session::default();
    s.submit("struct Pair:\n\tx Int\n\ty Int\n.", vec![])
        .unwrap();
    s.submit("fn first(p !Pair) !Int:\n\treturn !p.x\n.", vec![])
        .unwrap();
    for cond in ["false", "true"] {
        s.submit(&format!("if {cond}:\n\tvar local = Pair(x = 1,y = 4)\n\tlet temp = first(!local)\n\ttemp += 1\n."), vec![]).unwrap();
    }
    assert_eq!(
        s.submit("42", vec![]).unwrap(),
        Status::Display("42".into())
    );
}
