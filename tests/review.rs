use bija::compile_source;
fn reject(src: &str, code: &str) -> String {
    let err = compile_source(src).err().expect(src);
    assert_eq!(err.code, code, "{src}: {err}");
    err.message
}
#[test]
fn unused_templates_check_independent_facts() {
    for (body, code) in [
        ("return false", "E_TYPE"),
        (r#"return "wrong""#, "E_TYPE"),
        ("return absent", "E_NAME"),
        ("return v == v", "E_TYPE"),
        ("let v = 4\nreturn v", "E_DUP"),
        ("return", "E_TYPE"),
        ("print(v)", "E_TYPE"),
    ] {
        reject(
            &format!("pub fn wrong{{T}}(v T) Int:\n{body}\n.\nfn main():\nprint(1)\n."),
            code,
        );
    }
    compile_source(
        "let limit = 3\nfn f{T}(v T) T:\nreturn false\n.\nfn read{T}(v T) Int:\nreturn limit\n.",
    )
    .unwrap();
    reject("pub interface A:\nfn x(self) Int\n.", "E_IMPORT");
    reject(
        "struct A{T}:\nx T\nfn get(self) T:\nreturn self.x\n.\n.",
        "E_GENERIC",
    );
}
#[test]
fn actionable_errors() {
    let message = reject("let x = []", "E_INFER");
    for name in ["Array", "List", "Set", "Map"] {
        assert!(message.contains(name));
    }
    assert!(reject("let name = String(\"a\")\nlet b = name", "E_MOVE").contains("name#"));
    let message = reject(
        "var ids Set{Int} = []\nif true and ids!.add(1):\nprint(1)\n.",
        "E_CONDITION",
    );
    assert!(message.contains("let") && message.contains("if"));
}
#[test]
fn getter_protects_the_returned_field() {
    let translator = compile_source(include_str!("../bootstrap/compiler.bija")).unwrap();
    for (action, ok) in [
        ("game.away.points += 1", true),
        ("print(game.away.points)", true),
        ("game.away!.add(2)", true),
        ("print(game.home.points)", false),
        ("game.home.points += 1", false),
        ("game.away.points = game.home.points", false),
    ] {
        let src = include_str!("../examples/borrow.bija")
            .replace("current!.add(3)", &format!("{action}\n\tcurrent!.add(3)"));
        let mut cpp = vec![];
        translator
            .run_with_input(&[], src.as_bytes(), &mut cpp)
            .unwrap();
        let cpp = String::from_utf8(cpp).unwrap();
        assert_eq!(!cpp.contains("#error"), ok, "{action}");
        if ok {
            let mut out = vec![];
            compile_source(&src)
                .unwrap()
                .run("main", &[], &mut out)
                .unwrap();
            assert!(out.ends_with(b"15\n"));
        } else {
            let err = compile_source(&src).err().expect(action);
            assert_eq!(err.code, "E_BORROW");
            assert!(
                err.message.contains("game")
                    && err.message.contains("current")
                    && !err.message.contains("スライス"),
                "{err}"
            );
        }
    }
}

#[test]
fn structure_and_checked_hints() {
    let src = "struct A:\nfn f(self):\nwhen:\ntrue:\nmatch 1:\n1:\nprint(\".:\")\ndefault:\nprint(1)\n. // match\ndefault:\nprint(2)\n. /* when */\n. // f\n. // A";
    let ranges = vec![(1, 15), (2, 14), (3, 13), (5, 10)];
    assert_eq!(bija::block_ranges(src).unwrap(), ranges);
    let formatted = bija::format_source(src).unwrap();
    assert_eq!(bija::block_ranges(&formatted).unwrap(), ranges);
    assert_eq!(formatted, bija::format_source(&formatted).unwrap());
    compile_source(&formatted).unwrap();
    let hints = bija::Sources::default()
        .editor_hints(
            std::path::Path::new("examples/borrow.bija"),
            bija::Profile::Application,
        )
        .unwrap();
    assert!(hints.contains(&(18, 13, "Score! from game.home".to_owned())));
    assert!(hints.contains(&(11, 0, "from self".to_owned())));
}
