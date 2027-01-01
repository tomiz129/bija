use bija::{Session, Status, compile_source};

#[test]
fn first_match_only_and_no_fallthrough() {
    let source = "fn check(n Int) Bool:
	print(n)
	return n >= 2
.
fn main():
	var result = 0
	when:
		check(1):
			result = 10
		check(2):
			result = 20
		check(3):
			result = 30
		default:
			result = 40
	.
	when:
		false:
			result = 50
	.
	print(result)
.";
    let mut out = vec![];
    compile_source(source)
        .unwrap()
        .run("main", &[], &mut out)
        .unwrap();
    assert_eq!(out, b"1\n2\n20\n");
}

#[test]
fn nested_when_with_local_bindings() {
    let mut session = Session::default();
    let source = "var count = 0";
    session.submit(source, Vec::new()).unwrap();
    session
        .submit(
            "for count < 3:
	when:
		count == 0:
			let step = 1
			count += step
		default:
			let step = 2
			when:
				count == 1:
					count += step
			.
	.
.",
            Vec::new(),
        )
        .unwrap();
    assert_eq!(session.variables(), ["count Int = 3"]);
}

#[test]
fn old_arm_spelling_points_to_default() {
    for header in ["when:", "match false:"] {
        let source = format!("{header}\n\ttrue:\n\t\tprint(1)\n\telse:\n\t\tprint(0)\n.");
        let err = compile_source(&source).err().unwrap();
        assert_eq!((err.code, err.line), ("E_DEFAULT_ARM", 4));
        assert!(err.message.contains("default:"));
    }
    assert!(compile_source("let default = 1").is_err());
}

#[test]
fn branch_and_closing_dot_allow_free_indentation() {
    for src in [
        "when:\ntrue:\n\tprint(1)\n.",
        "when:\n\ttrue:\n\t\tprint(1)\n\t.",
    ] {
        let mut out = Vec::new();
        Session::default().submit(src, &mut out).unwrap();
        assert_eq!(out, b"1\n");
    }
}

#[test]
fn diagnostics() {
    for (body, code) in [
        ("when:\n.", "E_WHEN"),
        ("when:\n\tdefault:\n\t\tprint(0)\n.", "E_DEFAULT_ARM"),
        (
            "when:\n\ttrue:\n\t\tprint(1)\n\tdefault:\n\t\tprint(0)\n\tfalse:\n\t\tprint(2)\n.",
            "E_DEFAULT_ARM",
        ),
        (
            "when:\n\ttrue:\n\t\tprint(1)\n\tdefault:\n\t\tprint(0)\n\tdefault:\n\t\tprint(2)\n.",
            "E_DEFAULT_ARM",
        ),
        ("when:\n\t42:\n\t\tprint(1)\n.", "E_TYPE"),
        (
            "when:\n\ttrue:\n\t\tlet x = 1\n\tdefault:\n\t\tprint(x)\n.",
            "E_NAME",
        ),
        (
            "when:\n\ttrue:\n\t\tprint(1)\n\tdefault:\n\t\tprint(missing)\n.",
            "E_NAME",
        ),
    ] {
        let error = Session::default().submit(body, Vec::new()).unwrap_err();
        assert_eq!(error.code, code, "{body}: {error}");
    }
}

#[test]
fn incomplete_return_path_is_rejected() {
    for body in ["", "\t\tdefault:\n\t\t\tprint(0)\n"] {
        let source = format!("fn f(ok Bool) Int:\n\twhen:\n\t\tok:\n\t\t\treturn 1\n{body}\t.\n.");
        assert_eq!(compile_source(&source).err().unwrap().code, "E_TYPE");
    }
}

#[test]
fn repl_closes_blocks_not_arms() {
    let mut s = Session::default();
    let mut input = String::new();
    for (line, next, closing) in [
        ("when:", 1, 0),
        ("\ttrue:", 2, 0),
        ("\t\tif true:", 3, 2),
        ("\t\t\tprint(1)", 3, 2),
        ("\t\t.", 2, 0),
        ("\tdefault:", 2, 0),
        ("\t\tprint(0)", 2, 0),
    ] {
        input.push_str(line);
        input.push('\n');
        assert_eq!(s.submit(&input, Vec::new()).unwrap(), Status::Incomplete);
        assert_eq!(
            (s.continuation_indent(), s.closing_indent()),
            (next, closing)
        );
    }
    let mut out = Vec::new();
    assert_eq!(s.submit(&(input + "."), &mut out).unwrap(), Status::Done);
    assert_eq!(out, b"1\n");
}
