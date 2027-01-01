use bija::{Value::Int, compile_source};
fn reject(source: &str, code: &str) {
    let err = compile_source(source)
        .err()
        .unwrap_or_else(|| panic!("accepted {source}"));
    assert_eq!(err.code, code, "{source}: {err}");
}

const TYPES: &str = "struct Size:
	x Int = 20
	y Int = 2 * 10
.
struct Panel:
	shown Bool = true
	size Size
.
";
#[test]
fn nested_fields_and_value_semantics() {
    let source = "fn make() Panel:
	return Panel(size = Size())
.
fn main():
	var panel Panel = make()
	let original = Panel(size = Size(x = panel.size.x, y = panel.size.y), shown = panel.shown)
	panel.size.x += 5
	print(original.size.x)
	print(panel.size.x)
	panel.size = Size(y = 7)
	print(panel.size.y)
	print(make().shown)
.
";
    let mut out = vec![];
    compile_source(&format!("{source}{TYPES}"))
        .unwrap()
        .run("main", &[], &mut out)
        .unwrap();
    assert_eq!(out, b"20\n25\n7\ntrue\n")
}
#[test]
fn field_and_constructor_diagnostics() {
    for (body, code) in [
        (
            "let panel = Panel(size = Size())\n\tlet original = panel",
            "E_MOVE",
        ),
        ("Panel()", "E_ARITY"),
        ("Size(1, 2)", "E_FIELD"),
        ("Size(x = true)", "E_TYPE"),
        ("Size(x = 1, x = 2)", "E_DUP"),
        ("Size(w = 1)", "E_ARG"),
        ("let s = Size().width", "E_FIELD"),
        ("let x = 1\n\tprint(x.y)", "E_FIELD"),
        ("let s = Size()\n\ts.x = 1", "E_ASSIGN"),
        ("var s = Size()\n\ts.x = true", "E_TYPE"),
        ("let a = Size() == Size()", "E_TYPE"),
        ("let a = Panel(size = Size())\n\ta.size.y += 1", "E_ASSIGN"),
        ("print(Size())", "E_TYPE"),
    ] {
        reject(&format!("{TYPES}fn main():\n\t{body}\n."), code)
    }
}
#[test]
fn nominal_types() {
    reject(
        "struct A:\n\tx Int\n.\nstruct B:\n\tx Int\n.\nfn main():\n\tlet b B = A(x = 1)\n.",
        "E_TYPE",
    );
    for (source, code) in [
        ("struct A:\n\tx Int\n\tx Int\n.", "E_DUP"),
        ("struct A:\n.\nfn A():\n.", "E_DUP"),
        ("struct A:\n.\nstruct A:\n.", "E_DUP"),
        ("struct A:\n\tx Unknown\n.", "E_TYPE"),
        ("struct A:\n\tx B\n.\nstruct B:\n\ty A\n.", "E_TYPE"),
        ("struct A:\n\tx Int = true\n.", "E_TYPE"),
        (
            "struct A:\n\tx Int = 9223372036854775807 + 1\n.",
            "E_OVERFLOW",
        ),
    ] {
        reject(source, code)
    }
}
#[test]
fn host_records_remain_bound_to_their_program() {
    let src = format!(
        "{TYPES}fn size() Size:\n\treturn Size()\n.\nfn width(s Size) Int:\n\treturn s.x\n."
    );
    let a = compile_source(&src).unwrap();
    let b = compile_source(&src).unwrap();
    let values = [a.run("size", &[], Vec::new()).unwrap()];
    assert_eq!(a.run("width", &values, Vec::new()).unwrap(), Int(20));
    assert_eq!(
        b.run("width", &values, Vec::new()).unwrap_err().code,
        "E_TYPE"
    );
}

#[test]
fn constant_defaults_are_values_not_shared_mutable_state() {
    let source = "const base Int = 4
let width = base * 2

struct Window:
	size Size = Size(y = 3)
.
struct Size:
	x Int = width
	y Int = 1
.
fn height(window Window = Window()) Int:
	return window.size.y
.
fn main():
	var first = Window()
	first.size.y = 42
	print(first.size.y)
	print(Window().size.x)
	print(height())
.
";
    let mut out = vec![];
    let p = compile_source(source).unwrap();
    p.run("main", &[], &mut out).unwrap();
    assert_eq!(out, b"42\n8\n3\n");
    assert_eq!(p.run("height", &[], Vec::new()).unwrap(), Int(3));
}
#[test]
fn constants_reject_dynamic_inputs() {
    reject("const x = f()\nfn f() Int:\n\treturn 1\n.", "E_DEFAULT");
    reject("struct S:\n\tx Int\n\ty Int = x\n.", "E_DEFAULT");
    reject("const x = 1\nfn main():\n\tx = 2\n.", "E_ASSIGN");
}
