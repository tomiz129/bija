use bija::{Session, Status, compile_source};

#[test]
fn returning_to_any_previous_type_is_an_error() {
    for (source, line, column) in [
        ("let x = 1\nlet x String = \"a\"\nlet x = 3", 3, 5),
        (
            "let x = 1\nlet x = true\nlet x = \"a\"\nlet x I64 = 3",
            4,
            5,
        ),
        ("let x = 1\nif true:\n\tlet x = false\n\tlet x = 2\n.", 4, 6),
        ("let x = 1\nlet x = false\nlet x Int\nx = 2", 3, 5),
    ] {
        let err = compile_source(source).err().expect(source);
        assert_eq!(
            (err.code, err.line, err.column),
            ("E_LET_REUSE", line, column),
            "{source}"
        );
    }
    let err = compile_source("let x = 1\nlet x = 2").err().unwrap();
    assert_eq!(err.code, "E_DUP");
}

#[test]
fn leaving_a_block_restores_the_outer_type_history() {
    let src = "let x = 1\nif true:\n\tlet x = false\n.\nlet x = x == 1\nprint(x)";
    let mut out = vec![];
    compile_source(src)
        .unwrap()
        .run("main", &[], &mut out)
        .unwrap();
    assert_eq!(out, b"true\n");
}

#[test]
fn repl_keeps_type_history_and_the_last_successful_value() {
    let mut session = Session::default();
    for src in ["let x = 1", "let x = false", "let y = 5"] {
        session.submit(src, vec![]).unwrap();
    }
    assert_eq!(
        session.submit("let x = 3", vec![]).unwrap_err().code,
        "E_LET_REUSE"
    );
    assert_eq!(
        session.submit("x", vec![]).unwrap(),
        Status::Display("false".into())
    );
}
