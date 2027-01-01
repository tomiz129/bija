use bija::{Session, Status, compile_source};
#[test]
fn nested_option_and_alias() {
    let src = "alias Maybe = Option{String}
alias Lookup = Result{Maybe, Int}
fn find(found Bool) Lookup:
	if found:
		return Ok(Some(\"Bija\"))
	.
	return Ok(None)
.
fn main():
	match find(true):
		Ok(option):
			match #option:
				Some(name):
					print(name)
				None:
					print(0)
			.
		Err(code):
			print(code)
	.
.";
    let mut out = vec![];
    compile_source(src)
        .unwrap()
        .run("main", &[], &mut out)
        .unwrap();
    assert_eq!(out, "Bija\n".as_bytes());
}
#[test]
fn prompt_type_indices() {
    let s = &mut Session::default();
    for src in [
        "alias Maybe = Option{Int}",
        "let a Maybe = Some(42)",
        "struct Point:\n\tx Int\n.",
        "let b Option{Point} = Some(Point(x = 3))",
        "fn take(m Option{Int}) Int:\n\tmatch m:\n\t\tSome(x):\n\t\t\treturn x\n\t\tNone:\n\t\t\treturn 0\n\t.\n.",
    ] {
        s.submit(src, Vec::new()).unwrap();
    }
    assert_eq!(
        s.submit("take(a)", Vec::new()).unwrap(),
        Status::Display("42".into())
    );
    assert_eq!(
        s.submit("take(None)", Vec::new()).unwrap(),
        Status::Display("0".into())
    );
    assert_eq!(s.submit("take(b)", Vec::new()).unwrap_err().code, "E_TYPE");
}
#[test]
fn try_rejects_incompatible_errors() {
    let source = "fn source() Result{Int, Bool}:\n\treturn Err(false)\n.\n";
    for (body, code) in [
        (
            "fn f() Result{Int, Int}:\n\tlet x = try source()\n\treturn Ok(x)\n.",
            "E_TRY",
        ),
        ("fn f():\n\tsource()\n.", "E_RESULT"),
        ("fn f():\n\tlet x = Some(1)\n.", "E_INFER"),
        ("fn f() Result{Int, Bool}:\n\treturn Err(1)\n.", "E_TYPE"),
    ] {
        assert_eq!(
            compile_source(&format!("{source}{body}"))
                .err()
                .unwrap()
                .code,
            code
        );
    }
}

#[test]
fn layered_aliases() {
    let mut s = Session::default();
    for src in [
        "alias Checked{T} = Result{T, String}",
        "alias Lookup{T} = Checked{Option{T}}",
        "fn find() Lookup{Int}:\n\treturn Ok(Some(3))\n.",
        "let answer Result{Option{Int}, String} = find()",
    ] {
        s.submit(src, Vec::new()).unwrap();
    }
    for src in [
        "alias Hidden{T} = Option{!T}",
        "alias Hidden{T} = Option{&T}",
        "alias Bad{T,T} = Option{T}",
        "alias Circular{T} = Circular{T}",
        "let x Lookup = find()",
        "let y Lookup{String} = find()",
    ] {
        assert!(s.submit(src, Vec::new()).is_err(), "{src}");
    }
}
