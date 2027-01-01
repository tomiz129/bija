use bija::{
    Profile::{Application, System},
    Value::Int,
    compile_with_profile,
};
#[test]
fn common_semantics() {
    for profile in [Application, System] {
        let p = compile_with_profile(include_str!("cases/add.bija"), profile).unwrap();
        assert_eq!(p.run("add", &[Int(2), Int(3)], Vec::new()).unwrap(), Int(5));
        assert_eq!(
            p.run("add", &[Int(i64::MAX), Int(1)], Vec::new())
                .unwrap_err()
                .code,
            "R_OVERFLOW"
        );
        for (src, code) in [
            ("fn f() Int:\n\treturn missing\n.", "E_NAME"),
            ("fn f() Bool:\n\treturn 1\n.", "E_TYPE"),
            ("fn f() Int:\n\treturn 1", "E_END"),
            (
                "fn f() Int:\n\treturn 9223372036854775807 + 1\n.",
                "E_OVERFLOW",
            ),
        ] {
            let error = compile_with_profile(src, profile).err().unwrap();
            assert_eq!(error.code, code);
            let reference = compile_with_profile(src, Application).err().unwrap();
            assert_eq!(
                (error.line, error.column),
                (reference.line, reference.column)
            );
        }
    }
}
#[test]
fn system_rejects_implicit_allocation() {
    for src in [
        "let s = String(\"a\")",
        "let s String = \"abc\"",
        "print(\"x=${42}\")",
        "let items List{Int} = []",
        "let input = args()",
        r#"let fields = "a,b".split(",")"#,
        r#"let number = parse_int("12")"#,
        "fn add(items List{Int}!):\n\titems!.append(1)\n.",
    ] {
        assert!(compile_with_profile(src, Application).is_ok(), "{src}");
        assert_eq!(
            compile_with_profile(src, System).err().unwrap().code,
            "E_SYSTEM"
        );
    }
}
#[test]
fn invalid_constant_does_not_panic() {
    let src = "const bad Point = 1\nstruct Point:\n\tx Int\n.";
    assert_eq!(
        compile_with_profile(src, Application).err().unwrap().code,
        "E_TYPE"
    );
}

#[test]
fn byte_operations_agree_in_both_profiles() {
    for profile in [Application, System] {
        let p = compile_with_profile(include_str!("../examples/bytes.bija"), profile).unwrap();
        let mut out = vec![];
        p.run("main", &[], &mut out).unwrap();
        assert_eq!(out, include_bytes!("../examples/bytes.out"));
    }
}
