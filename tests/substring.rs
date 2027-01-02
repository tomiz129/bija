use bija::compile_source;
#[test]
fn exact_substrings_on_owned_and_borrowed_text() {
    let src = r#"let s = String(" 東京Bija ")
print(s.trim().contains("京B"))
print(s.contains(""))
print("Bija".contains("bija"))
print("é".contains("é"))"#;
    let p = compile_source(src).unwrap();
    let mut out = vec![];
    p.run("main", &[], &mut out).unwrap();
    assert_eq!(out, b"true\ntrue\nfalse\nfalse\n");
    assert_eq!(
        compile_source("print(\"a\".contains(1))")
            .err()
            .unwrap()
            .code,
        "E_TYPE"
    );
}
