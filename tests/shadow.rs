use bija::{Session, Status, compile_source};

#[test]
fn no_redeclaration_while_visible() {
    for source in [
        "let x = 1\nlet x = true",
        "let x = 1\nif true:\nlet x = 3\n.",
        "fn f(x Int):\nlet x = false\n.",
        "let x Int\nlet x = 3",
    ] {
        let e = compile_source(source).err().expect(source);
        assert_eq!(e.code, "E_DUP", "{source}");
    }
}

#[test]
fn leaving_a_block_frees_the_name() {
    let src = "if true:\nlet x = false\n.\nlet x = true\nprint(x)";
    let mut out = vec![];
    compile_source(src)
        .unwrap()
        .run("main", &[], &mut out)
        .unwrap();
    assert_eq!(out, b"true\n");
}

#[test]
fn repl_keeps_the_last_successful_value() {
    let mut session = Session::default();
    for src in ["let x = false", "let y = 5"] {
        session.submit(src, vec![]).unwrap();
    }
    assert_eq!(
        session.submit("let x = 3", vec![]).unwrap_err().code,
        "E_DUP"
    );
    assert_eq!(
        session.submit("x", vec![]).unwrap(),
        Status::Display("false".into())
    );
}
