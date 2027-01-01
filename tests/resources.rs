use bija::compile_source;
const TYPE: &str = "struct Handle:\n\tid Int\n\tfn drop(self!):\n\t\tprint(self.id)\n\t.\n.\n";
fn run(src: &str, expected: &str) {
    let mut output = vec![];
    compile_source(src)
        .unwrap()
        .run("main", &[], &mut output)
        .unwrap();
    assert_eq!(String::from_utf8(output).unwrap(), expected);
}
#[test]
fn destruction_follows_ownership() {
    run(
        include_str!("../examples/resource.bija"),
        include_str!("../examples/resource.out"),
    );
    run(
        &format!(
            "{TYPE}{}",
            r#"fn make() Handle:
	let h = Handle(id = 3)
	return h#
.
fn main():
	var a = Handle(id = 1)
	a = Handle(id = 2)
	let b = a#
	let c = make()
."#
        ),
        "1\n3\n2\n",
    );
}
#[test]
fn only_initialized_slots_are_destroyed() {
    run(
        &format!(
            "{TYPE}{}",
            r#"fn check(x String) Result{Int,String}:
	let a = Handle(id = 7)
	let b Handle
	let n = try parse_int(x)
	b = Handle(id = n)
	return Ok(n)
.
fn main():
	for i in 1..3:
		let h = Handle(id = i)
		if i == 1:
			continue
		.
		break
	.
	let failed = check("x")
	let good = check("42")
."#
        ),
        "1\n2\n7\n42\n7\n",
    );
}
#[test]
fn invalid_drop_and_unsupported_uses_are_diagnosed() {
    for src in [
        TYPE.replace("self!", "self"),
        format!("{TYPE}fn main():\n\tlet h = Handle(id = 1)\n\th!.drop()\n."),
        format!("{TYPE}fn main():\n\tlet h = Handle(id = 1)\n\tlet a = [h#]\n."),
        format!("{TYPE}fn main():\n\tHandle(id = 1)\n."),
        format!("{TYPE}enum Container:\n\tSomeHandle(h Handle)\n."),
    ] {
        let err = compile_source(&src)
            .err()
            .unwrap_or_else(|| panic!("accepted {src}"));
        assert_eq!(err.code, "E_DROP", "{src}: {err}");
    }
}

#[test]
fn partial_construction_rolls_back_in_reverse_evaluation_order() {
    run(
        include_str!("../examples/cleanup.bija"),
        include_str!("../examples/cleanup.out"),
    );
    run(
        &format!(
            "{TYPE}{}",
            r#"fn take(h Handle#,n Int):
	print(n)
.
fn attempt(text String) Result{Int,String}:
	let h = Handle(id = 3)
	take(h#,try parse_int(text))
	return Ok(0)
.
fn main():
	let failed = attempt("x")
	let ok = attempt("7")
."#
        ),
        "3\n7\n3\n",
    );
}
#[test]
fn nested_fields_drop_after_parent_with_latest_values() {
    run(
        &format!(
            "{TYPE}{}",
            r#"struct Parent:
	child Handle
	fn drop(self!):
		self.child.id += 1
		print(42)
	.
.
struct Outer:
	parent Parent
.
fn main():
	let outer = Outer(parent = Parent(child = Handle(id = 2)))
	let moved = outer#
."#
        ),
        "42\n3\n",
    );
}

#[test]
fn prompt_generated_cleanup_keeps_function_indices_stable() {
    let mut s = bija::Session::default();
    let mut out = vec![];
    for line in [
        TYPE,
        "struct Pair:\n\ta Handle\n\tb Handle\n.",
        "fn use_pair():\n\tlet pair = Pair(a = Handle(id = 1),b = Handle(id = 2))\n.",
        "use_pair()",
        "fn next():\n\tprint(5)\n.",
        "next()",
    ] {
        s.submit(line, &mut out).unwrap();
    }
    assert_eq!(out, b"2\n1\n5\n");
}
