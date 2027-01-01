use bija::{Session, Status, compile_source};

#[test]
fn unicode_and_interpolation() {
    let mut s = Session::default();
    for (src, expected) in [
        (r#""e\u{301}👨‍👦".length()"#, "2"),
        (r#""e\u{301}".char_count()"#, "2"),
        (r#""あ".byte_count()"#, "3"),
        (r#""a//b/*""#, "a//b/*"),
        (r#""あ${3 + 4} ${true} ${'字'}""#, "あ7 true 字"),
        (r#"'\u{1F600}'"#, "😀"),
        (r#""${1}${2}""#, "12"),
        (r#""\\\t\n\r\0\"\'\$${1}""#, "\\\t\n\r\0\"'$1"),
        (r#"`C:\Windows\\${name}`"#, r#"C:\Windows\\${name}"#),
        (r#"String("雪") == "雪""#, "true"),
        (r#""e\u{301}" == "é""#, "false"),
    ] {
        assert_eq!(
            s.submit(src, Vec::new()).unwrap(),
            Status::Display(expected.into()),
            "{src}"
        );
    }
}
#[test]
fn multiline() {
    let mut s = Session::default();
    s.submit("let event = \"会議\"", Vec::new()).unwrap();
    assert_eq!(
        s.submit("\"\"\"\n\t予定", Vec::new()).unwrap(),
        Status::Incomplete
    );
    assert_eq!(
        s.submit("\"\"\"\n\t予定\n\t\t${event}\n\t\"\"\"", Vec::new())
            .unwrap(),
        Status::Display("予定\n\t会議".into())
    );
    assert_eq!(
        s.submit("`\n\t\\n\n\t${event}\n\t`", Vec::new()).unwrap(),
        Status::Display("\\n\n${event}".into())
    );
}
#[test]
fn ownership() {
    let mut s = Session::default();
    let mut eval = |v: &str| s.submit(v, Vec::new());
    eval("let a = \"雪\"").unwrap();
    eval("let b = a").unwrap();
    eval("let c = String(a)").unwrap();
    assert_eq!(eval("let d = c").unwrap_err().code, "E_MOVE");
    eval("let d = #c").unwrap();
    assert_eq!(eval("c.length()").unwrap_err().code, "E_MOVED");
    assert_eq!(eval("a == d").unwrap(), Status::Display("true".into()));
    assert_eq!(
        s.variables(),
        [
            "a &String = 雪",
            "b &String = 雪",
            "c String = 移動済み",
            "d String = 雪"
        ]
    );
}
#[test]
fn defaults_and_diagnostics() {
    let p=compile_source("struct A:\n\tname String = \"種\"\n.\nfn hello(name String = \"Bija\"):\n\tprint(\"こんにちは、${name}\")\n.\nfn main():\n\thello()\n\thello(A().name)\n.").unwrap();
    let mut out = vec![];
    p.run("main", &[], &mut out).unwrap();
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "こんにちは、Bija\nこんにちは、種\n"
    );
    for (src, code) in [
        (r#""x" < "y""#, "E_TYPE"),
        (r#""x" + "y""#, "E_TYPE"),
        (r#""\q""#, "E_ESCAPE"),
        (r#""\u{D800}""#, "E_ESCAPE"),
        ("'ab'", "E_CHAR"),
        (r#""$name""#, "E_STRING"),
        (r#""${}""#, "E_STRING"),
        (r#""${lost}""#, "E_NAME"),
    ] {
        assert_eq!(
            Session::default().submit(src, Vec::new()).unwrap_err().code,
            code,
            "{src}"
        );
    }
}
#[test]
fn text_access_returns_typed_options() {
    let mut s = Session::default();
    for (expr, expected) in [
        (
            r#""e\u{301}x".at(index = 0)"#,
            "Option{&String}.Some(e\u{301})",
        ),
        (r#""雪".byte_at(2)"#, "Option{Byte}.Some(170)"),
        (r#""ab".char_at(1)"#, "Option{Char}.Some(b)"),
        (r#""ab".char_at(2)"#, "Option{Char}.None"),
        (r#""".at(0)"#, "Option{&String}.None"),
        (r#""雪".byte_at(-1)"#, "Option{Byte}.None"),
        (r#""雪".at(9223372036854775807)"#, "Option{&String}.None"),
    ] {
        assert_eq!(
            s.submit(expr, Vec::new()).unwrap(),
            Status::Display(expected.into())
        );
    }
    for (src, code) in [
        (r#""abc".at(false)"#, "E_TYPE"),
        (r#""abc".at()"#, "E_ARITY"),
        (r#""abc"[0]"#, "E_INDEX"),
        ("alias Hidden = Option{&String}", "E_TYPE"),
        (r#"let x Option{Int} = "a".byte_at(0)"#, "E_TYPE"),
    ] {
        assert_eq!(s.submit(src, Vec::new()).unwrap_err().code, code);
    }
}
#[test]
fn views_measure_only_the_selected_range() {
    let p = compile_source(
        r#"let item Option{&String} = String("aa👨‍👦b").at(2)
match item:
	Some(part):
		print("${part} ${part.length()} ${part.byte_count()}")
		match part.at(0):
			Some(g):
				print(g == "👨‍👦")
			None:
				print(false)
		.
	None:
		print(false)
.
let b Option{U8} = "a".byte_at(0)"#,
    )
    .unwrap();
    let mut out = Vec::new();
    p.run("main", &[], &mut out).unwrap();
    assert_eq!(out, "👨‍👦 1 11\ntrue\n".as_bytes());
}
