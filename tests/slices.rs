use bija::{Profile, Session, Status, compile_source, compile_with_profile};

#[test]
fn slices_read_and_write_through() {
    for profile in [Profile::Application, Profile::System] {
        let mut out = vec![];
        compile_with_profile(include_str!("../examples/slices.bija"), profile)
            .unwrap()
            .run("main", &[], &mut out)
            .unwrap();
        assert_eq!(out, include_bytes!("../examples/slices.out"));
    }
    let src = "var a List{Int} = [3,4]\nlet b = &a.slice(2,0)\nprint(b.length())\nlet c = !a.slice(count = 2,start = 0)\nc[1] = c[0]\nprint(c.contains(3))\n!a.append(5)\nprint(a[1])";
    let mut out = vec![];
    compile_source(src)
        .unwrap()
        .run("main", &[], &mut out)
        .unwrap();
    assert_eq!(out, b"0\ntrue\n3\n");
}
#[test]
fn slices_protect_their_owners() {
    for (body, code) in [
        ("let v = &a.slice(0,1)\nv[0] = 2", "E_BORROW"),
        ("let v = &a.slice(0,1)\na[0] = 2\nprint(v[0])", "E_BORROW"),
        ("let v = !a.slice(0,1)\nprint(a[0])\nv[0] = 2", "E_BORROW"),
        ("let v = !a.slice(0,1)\nv[0] = a[0]", "E_BORROW"),
        (
            "let v = !a.slice(0,1)\nlet w = &a.slice(0,1)\nv[0] = 2",
            "E_BORROW",
        ),
        (
            "let v = &a.slice(0,1)\nlet w = !a.slice(0,1)\nprint(v[0])",
            "E_BORROW",
        ),
        ("let v = !a.slice(0,1)\nlet w = v", "E_SLICE"),
        ("let v = !a.slice(0,1)\n!v.append(2)", "E_METHOD"),
    ] {
        let src = format!("var a = [1,2]\n{body}");
        assert_eq!(compile_source(&src).err().unwrap().code, code, "{body}");
    }
}
#[test]
fn slice_errors_rollback_in_prompt() {
    let mut s = Session::default();
    s.submit("var a = [3,4]", vec![]).unwrap();
    for bounds in ["-1,1", "0,-1", "1,2", "1,9223372036854775807"] {
        assert_eq!(
            s.submit(&format!("let bad = &a.slice({bounds})"), vec![])
                .unwrap_err()
                .code,
            "R_SLICE"
        );
    }
    s.submit("let v = !a.slice(1,1)", vec![]).unwrap();
    s.submit("let other = 42", vec![]).unwrap();
    s.submit("v[0] = 7", vec![]).unwrap();
    assert_eq!(s.submit("v[1] = 5", vec![]).unwrap_err().code, "R_INDEX");
    assert_eq!(
        s.submit("v", vec![]).unwrap(),
        Status::Display("[7]".into())
    );
    assert_eq!(s.submit("a[0]", vec![]).unwrap_err().code, "E_BORROW");
}

const HELPERS: &str = r#"fn head(v &Slice{Int}) Int:
	return v[0]
.
fn inc(v !Slice{Int}, delta Int = 1):
	v[0] = head(v) + delta
.
fn twice(v !Slice{Int}):
	defer inc(!v)
	inc(!v, 2)
.
fn overlap(x !Slice{Int}, y &Slice{Int}):
	x[0] = y[0]
.
"#;

#[test]
fn slice_arguments_forward_updates_and_release_owners() {
    let mut out = vec![];
    compile_source(&format!("{HELPERS}fn main():\n\tvar a List{{Int}} = [4,7]\n\tlet w = !a.slice(1,1)\n\ttwice(!w)\n\tprint(head(w))\n\t!a.append(2)\n\tprint(a[1])\n.")).unwrap().run("main",&[],&mut out).unwrap();
    assert_eq!(out, b"10\n10\n");
}
#[test]
fn slice_arguments_deny_aliases_and_escapes() {
    for (call, code) in [
        ("inc(w)", "E_PASS"),
        ("inc(!w, a[0])", "E_BORROW"),
        ("overlap(!w,w)", "E_BORROW"),
        ("overlap(y = w, x = !w)", "E_BORROW"),
        ("let other = w", "E_SLICE"),
        ("head(!w)", "E_PASS"),
        ("let r = &a.slice(0,1)\n\tinc(!r)", "E_TYPE"),
    ] {
        let src =
            format!("{HELPERS}fn main():\n\tvar a = [1,2]\n\tlet w = !a.slice(0,2)\n\t{call}\n.");
        let e = compile_source(&src)
            .err()
            .unwrap_or_else(|| panic!("accepted {call}"));
        assert_eq!(e.code, code, "{call}: {e}");
    }
    for src in [
        "fn f(v Slice{Int}):\n.",
        "fn f(v #Slice{Int}):\n.",
        "fn f(v &Slice{Int}):\n\tv[0] = 1\n.",
    ] {
        assert!(compile_source(src).is_err());
    }
}

const WINDOW: &str = r#"fn window(a !List{Int}) !Slice{Int}:
	let w = !a.slice(1,1)
	return w
.
fn first(a List{Int}) &Slice{Int}:
	let w = &a.slice(0,1)
	return w
.
"#;

#[test]
fn returned_views_keep_the_original_owner_live() {
    let source =
        |body: &str| format!("{WINDOW}fn main():\n\tvar a List{{Int}} = [1,2]\n\t{body}\n.");
    let good = source("let r = first(a)\n\tlet w = window(!a)\n\tw[0] = 5\n\tprint(a[1])");
    let mut out = vec![];
    compile_source(&good)
        .unwrap()
        .run("main", &[], &mut out)
        .unwrap();
    assert_eq!(out, b"5\n");
    for body in [
        "let w = window(!a)\n\tprint(a[1])\n\tw[0] = 5",
        "let r = first(a)\n\tlet w = window(!a)\n\tprint(r[0])",
        "let r = first(a)\n\t!a.append(42)\n\tprint(r[0])",
        "let w = window(!a)\n\tlet b = #a\n\tprint(w[0])",
    ] {
        let err = compile_source(&source(body))
            .err()
            .unwrap_or_else(|| panic!("{body}"));
        assert!(matches!(err.code, "E_BORROW" | "E_MOVE"), "{body} {err}");
    }
}

#[test]
fn returned_slice_needs_a_valid_unique_source() {
    for (src, code) in [
        (
            "fn bad() &Slice{Int}:\n\tlet a = [1]\n\tlet w = &a.slice(0,1)\n\treturn w\n.",
            "E_LIFETIME",
        ),
        (
            "fn bad(a #List{Int}) &Slice{Int}:\n\tlet w = &a.slice(0,1)\n\treturn w\n.",
            "E_LIFETIME",
        ),
        (
            "fn bad(a !List{Int}, b !List{Int}, x Bool) !Slice{Int}:\n\tif x:\n\t\tlet w = !a.slice(0,1)\n\t\treturn w\n\t.\n\tlet w = !b.slice(0,1)\n\treturn w\n.",
            "E_FROM",
        ),
        (
            "fn bad(a List{Int}, b List{Int}) &Slice{Int} from b:\n\tlet w = &a.slice(0,1)\n\treturn w\n.",
            "E_FROM",
        ),
        (
            "fn bad(a !Slice{Int}) !Slice{Int}:\n\treturn a\n.",
            "E_LIFETIME",
        ),
    ] {
        let err = compile_source(src).err().unwrap_or_else(|| panic!("{src}"));
        assert_eq!(err.code, code, "{src} {err}");
    }
}

#[test]
fn host_cannot_supply_a_foreign_or_out_of_bounds_window() {
    use bija::Value;
    let src = "fn make() List{Int}:\n\tlet a List{Int} = [10]\n\treturn #a\n.\nfn read(w &Slice{Int}) Int:\n\treturn w[0]\n.";
    let a = compile_source(src).unwrap();
    let b = compile_source(src).unwrap();
    let Value::Items(items) = a.run("make", &[], vec![]).unwrap() else {
        panic!()
    };
    let read = |program: &bija::Program, end| {
        program.run(
            "read",
            &[Value::Window(items.clone(), 0..end, false)],
            vec![],
        )
    };
    assert_eq!(read(&a, 1).unwrap(), Value::Int(10));
    assert_eq!(read(&a, 2).unwrap_err().code, "E_SLICE");
    assert_eq!(read(&b, 1).unwrap_err().code, "E_SLICE");
}
