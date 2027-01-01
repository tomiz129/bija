use bija::{Session, Status, compile_source};
#[test]
fn aggregate() {
    let s = &mut Session::default();
    for line in [
        "var items List{Int} = []",
        "for i in 1..3:\n\t!items.append(i)\n.",
        "items[1] = 10",
        "var sum = 0",
        "for item in items:\n\tsum += item\n.",
    ] {
        s.submit(line, Vec::new()).unwrap();
    }
    assert_eq!(
        s.submit("sum", Vec::new()).unwrap(),
        Status::Display("14".into())
    );
    assert_eq!(
        s.submit("items", Vec::new()).unwrap(),
        Status::Display("[1, 10, 3]".into())
    );
    assert_eq!(
        s.submit("items.length()", Vec::new()).unwrap(),
        Status::Display("3".into())
    );
}
#[test]
fn array_bounds_and_move() {
    let s = &mut Session::default();
    s.submit("var a = [1, 2, 3]", Vec::new()).unwrap();
    assert_eq!(s.variables(), ["a Array{Int, 3} = [1, 2, 3]"]);
    s.submit("var i = 3", Vec::new()).unwrap();
    for (line, code) in [
        ("a[3]", "E_INDEX"),
        ("a[-1]", "E_INDEX"),
        ("a[i]", "R_INDEX"),
        ("a[i] = 0", "R_INDEX"),
        ("a[1] = true", "E_TYPE"),
        ("let b = a", "E_MOVE"),
        ("let b Array{Int, 2} = [1]", "E_LENGTH"),
        ("let b = [1, true]", "E_TYPE"),
        ("for n in a:\n\ta[0] = n\n.", "E_BORROW"),
        ("!a.append(4)", "E_METHOD"),
    ] {
        assert_eq!(s.submit(line, Vec::new()).unwrap_err().code, code, "{line}");
    }
    s.submit("let b = #a", Vec::new()).unwrap();
    assert_eq!(s.submit("a[0]", Vec::new()).unwrap_err().code, "E_MOVED");
    assert_eq!(
        s.submit("b[2]", Vec::new()).unwrap(),
        Status::Display("3".into())
    );
}
#[test]
fn list_of_structs() {
    let src = "struct Item:
	price Int
.
fn add(items !List{Item}, item #Item):
	!items.append(#item)
.
fn main():
	var items List{Item} = []
	let a = Item(price = 8)
	add(!items, #a)
	print(items[0].price)
.";
    let mut out = vec![];
    compile_source(src)
        .unwrap()
        .run("main", &[], &mut out)
        .unwrap();
    assert_eq!(out, b"8\n");
}
#[test]
fn stress_limits() {
    for e in [
        format!("{}1{}", "(".repeat(30), ")".repeat(30)),
        format!("{}1", "1 + ".repeat(46)),
        format!("{}1{}", "id(".repeat(30), ")".repeat(30)),
    ] {
        let src = format!("fn id(x Int) Int:\n\treturn x\n.\nfn f() Int:\n\treturn {e}\n.");
        compile_source(&src).unwrap();
    }
}

#[test]
fn optional_access_and_pop() {
    let source = r#"fn show(item Option{Int}):
	match item:
		Some(n):
			print(n)
		None:
			print("empty")
	.
.
fn main():
	var a List{Int} = [10, 20]
	show(a.get(-1))
	show(a.get(index = 2))
	show(a.get(1))
	show(!a.pop())
	show(!a.pop())
	show(!a.pop())
	print(a.contains(10))
.
"#;
    let mut output = vec![];
    compile_source(source)
        .unwrap()
        .run("main", &[], &mut output)
        .unwrap();
    assert_eq!(output, b"empty\nempty\n20\n20\n10\nempty\nfalse\n");
    for (old, new, code) in [
        ("!a.pop()", "a.pop()", "E_PASS"),
        ("a.get(1)", "!a.get(1)", "E_PASS"),
        ("a.contains(10)", "a.contains(true)", "E_TYPE"),
    ] {
        assert_eq!(
            compile_source(&source.replace(old, new))
                .err()
                .unwrap()
                .code,
            code
        );
    }
}

#[test]
fn access_borrows_noncopy_elements() {
    let source = r#"struct Item:
	id Int
.
fn main():
	var a = [Item(id = 3)]
	let found Option{&Item} = a.get(0)
	match found:
		Some(item):
			print(item.id)
		None:
			print(0)
	.
	a[0] = Item(id = 4)
.
"#;
    let mut output = vec![];
    compile_source(source)
        .unwrap()
        .run("main", &[], &mut output)
        .unwrap();
    assert_eq!(output, b"3\n");
    let bad = source.replace("match found:", "a[0] = Item(id = 2)\n\tmatch found:");
    assert_eq!(compile_source(&bad).err().unwrap().code, "E_BORROW");
    let bad = include_str!("../examples/queue.bija").replace(
        "match names.get(0):",
        "let part = names.get(0)\n\t!names.pop()\n\tmatch part:",
    );
    assert_eq!(compile_source(&bad).err().unwrap().code, "E_BORROW");
}
