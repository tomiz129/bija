use bija::compile_source;
#[test]
fn warn_only_on_return_to_visible_type() {
    let src = "let x = 1\nlet x = \"a\"\nlet x = 3\nprint(x)";
    let p = compile_source(src).unwrap();
    assert_eq!(
        p.warnings().map(|w| (w.code, w.line)).collect::<Vec<_>>(),
        [("W_LET_REUSE", 3)]
    );
    let mut out = vec![];
    p.run("main", &[], &mut out).unwrap();
    assert_eq!(out, b"3\n");
    let p = compile_source("let x = 1\nif true:\n\tlet x = false\n.\nlet x = false").unwrap();
    assert_eq!(p.warnings().count(), 0);
}
