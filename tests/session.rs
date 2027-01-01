use Status::{Display, Done, Incomplete};
use bija::{Session, Status};

fn eval(session: &mut Session, source: &str) -> Status {
    session.submit(source, Vec::new()).unwrap()
}

#[test]
fn persistent_bindings_and_no_replay() {
    let s = &mut Session::default();
    let mut out = vec![];
    for line in [
        "let x = 10",
        "let y = 20",
        "print(x)",
        "var n = x + y",
        "n += 1",
    ] {
        assert_eq!(s.submit(line, &mut out).unwrap(), Done);
    }
    assert_eq!(out, b"10\n");
    assert_eq!(eval(s, "x + y"), Display("30".into()));
    assert_eq!(eval(s, "n"), Display("31".into()));
    assert_eq!(eval(s, "let n_ok = n == 31"), Done);
    assert_eq!(eval(s, "let x_less = x < y"), Done);
    assert_eq!(eval(s, "x_less"), Display("true".into()));
    assert_eq!(
        s.submit("x_less = false", Vec::new()).unwrap_err().code,
        "E_ASSIGN"
    );
    assert_eq!(
        s.variables(),
        [
            "n Int = 31",
            "n_ok Bool = true",
            "x Int = 10",
            "x_less Bool = true",
            "y Int = 20"
        ]
    );
}

#[test]
fn multiple_definitions_recursion_and_return_values() {
    let s = &mut Session::default();
    let def =
        "fn fib(n Int) Int:\n\tif n <= 1:\n\t\treturn n\n\t.\n\treturn fib(n - 1) + fib(n - 2)\n.";
    assert_eq!(eval(s, def), Done);
    assert_eq!(
        eval(s, "fn twice(x Int = 10) Int:\n\treturn fib(x) * 2\n."),
        Done
    );
    assert_eq!(eval(s, "twice()"), Display("110".into()));
    assert_eq!(s.submit(def, Vec::new()).unwrap_err().code, "E_DUP");
    assert_eq!(eval(s, "fib(n = 10)"), Display("55".into()));
    assert_eq!(eval(s, "twice(4)"), Display("6".into()));
}

#[test]
fn structure_values_and_rollback() {
    let s = &mut Session::default();
    eval(s, "struct Point:\n\tx Int = 4\n.");
    eval(s, "var p = Point()");
    eval(s, "struct Line:\n\tstart Point = Point()\n.");
    eval(s, "fn get(line Line) Int:\n\treturn line.start.x\n.");
    assert_eq!(
        s.submit("let a = Line(start = p)", Vec::new())
            .unwrap_err()
            .code,
        "E_MOVE"
    );
    eval(s, "let a = Line(start = Point(x = p.x))");
    eval(s, "p.x += 1");
    assert_eq!(eval(s, "get(a)"), Display("4".into()));
    assert_eq!(eval(s, "p"), Display("Point(x = 5)".into()));
    let err = s
        .submit(
            "if true:\n\tp.x = 9223372036854775807\n\tp.x += 1\n.",
            Vec::new(),
        )
        .unwrap_err();
    assert_eq!(err.code, "R_OVERFLOW");
    assert_eq!(eval(s, "p.x"), Display("5".into()));
    assert_eq!(
        s.submit("let bad = missing", Vec::new()).unwrap_err().code,
        "E_NAME"
    );
    assert_eq!(eval(s, "let bad = 2"), Done);
    assert_eq!(eval(s, "get(Line()) + bad"), Display("6".into()));
}

#[test]
fn continuation_and_block_scope() {
    let s = &mut Session::default();
    for input in [
        "fn add(a Int, b Int) Int:",
        "struct S:\n\tx Int",
        "/* /* */",
        "1 + // continue",
        "print(",
        "if true:\n\tif true:\n\t.",
    ] {
        assert_eq!(eval(s, input), Incomplete, "{input}");
    }
    assert_eq!(eval(s, "/* a /* b */ c */ 1 +\n\t2"), Display("3".into()));
    eval(s, "var count = 0");
    eval(s, "for count < 5:\n\tlet x = 1\n\tcount += x\n.");
    assert_eq!(eval(s, "count"), Display("5".into()));
    assert_eq!(s.submit("x", Vec::new()).unwrap_err().code, "E_NAME");
    assert_eq!(s.submit("return", Vec::new()).unwrap_err().code, "E_SYNTAX");
}

#[test]
fn prompt_indent_tracks_logical_lines() {
    let s = &mut Session::default();
    let mut input = String::new();
    for (line, depth) in [
        ("fn f(): // note", 1),
        ("\t// :", 1),
        ("\tif true: /* . */", 2),
        ("\t\tprint(3)", 2),
        ("\t.", 1),
        ("\t/* :", 1),
        ("\t*/", 1),
    ] {
        input.push_str(line);
        input.push('\n');
        assert_eq!(eval(s, &input), Incomplete);
        assert_eq!(s.continuation_indent(), depth);
    }
    assert_eq!(eval(s, &(input + ".")), Done);
}

#[test]
fn prompt_templates_persist_without_replaying_statements() {
    let s = &mut Session::default();
    assert_eq!(eval(s, "fn id{T}(v T#) T:"), Incomplete);
    assert_eq!(eval(s, "fn id{T}(v T#) T:\n\treturn v#\n."), Done);
    assert_eq!(eval(s, "id(5)"), Display("5".into()));
    assert_eq!(eval(s, "id{Int}(8)"), Display("8".into()));
    assert_eq!(eval(s, "fn yes() Bool:\n\treturn id(true)\n."), Done);
    assert_eq!(eval(s, "yes()"), Display("true".into()));
    assert_eq!(eval(s, "struct Pair{T}:\n\tx T\n\ty T\n."), Done);
    assert_eq!(eval(s, "let p = Pair(x = id(1), y = 2)"), Done);
    assert_eq!(eval(s, "let q Pair{Int} = id(p#)"), Done);
    assert_eq!(eval(s, "q.y"), Display("2".into()));
    assert_eq!(
        eval(s, "fn second{T Copy}(pair Pair{T}) T:\n\treturn pair.y\n."),
        Done
    );
    assert_eq!(eval(s, "second(q)"), Display("2".into()));
    assert_eq!(s.submit("p.x", Vec::new()).unwrap_err().code, "E_MOVED");
    assert_eq!(
        s.submit("let id = 3", Vec::new()).unwrap_err().code,
        "E_DUP"
    );
    assert_eq!(
        eval(s, "fn double{T Integer}(v T) T:\n\treturn v + v\n."),
        Done
    );
    assert_eq!(
        s.submit("double(false)", Vec::new()).unwrap_err().code,
        "E_CONSTRAINT"
    );
    assert_eq!(eval(s, "double(id(4))"), Display("8".into()));
    assert_eq!(eval(s, "var n = 0"), Done);
    assert_eq!(
        eval(s, "fn tick(n Int!) Int:\n\tn += 1\n\treturn n\n."),
        Done
    );
    assert_eq!(eval(s, "id(tick(n!))"), Display("1".into()));
    assert_eq!(eval(s, "n"), Display("1".into()));
}
