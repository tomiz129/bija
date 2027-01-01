use bija::{Session, Status, compile_source};

#[test]
fn boundaries_in_all_integer_widths() {
    for (ty, bits, signed) in [
        ("I8", 8, true),
        ("I16", 16, true),
        ("I32", 32, true),
        ("I64", 64, true),
        ("U8", 8, false),
        ("U16", 16, false),
        ("U32", 32, false),
        ("U64", 64, false),
    ] {
        let min = if signed { -(1i128 << (bits - 1)) } else { 0 };
        let max = min + (1i128 << bits) - 1;
        let mut s = Session::default();
        s.submit(&format!("var high {ty} = {max}"), Vec::new())
            .unwrap();
        s.submit(&format!("var low {ty} = {min}"), Vec::new())
            .unwrap();
        for (expr, expected) in [
            ("low", min.to_string()),
            ("high", max.to_string()),
            ("~low", max.to_string()),
            ("high > low", "true".into()),
            ("1 + low", (min + 1).to_string()),
            ("high >> 1", (max >> 1).to_string()),
            (
                "high << 1",
                if signed {
                    "-2".into()
                } else {
                    (max - 1).to_string()
                },
            ),
        ] {
            assert_eq!(
                s.submit(expr, Vec::new()).unwrap(),
                Status::Display(expected),
                "{ty} {expr}"
            );
        }
        for expr in ["high += 1", "low -= 1", "high * high", "high ** 2"] {
            assert_eq!(
                s.submit(expr, Vec::new()).unwrap_err().code,
                "R_OVERFLOW",
                "{ty} {expr}"
            );
        }
        assert_eq!(
            s.submit("high", Vec::new()).unwrap(),
            Status::Display(max.to_string())
        );
        for n in [min - 1, max + 1] {
            let decl = format!("let outside {ty} = {n}");
            assert_eq!(
                s.submit(&decl, Vec::new()).unwrap_err().code,
                "E_OVERFLOW",
                "{decl}"
            );
        }
        assert_eq!(
            s.submit(&format!("high << {bits}"), Vec::new())
                .unwrap_err()
                .code,
            "E_SHIFT"
        );
        if signed {
            for expr in ["low / -1", "low % -1", "-low"] {
                assert_eq!(s.submit(expr, Vec::new()).unwrap_err().code, "R_OVERFLOW");
            }
        }
    }
}
#[test]
fn explicit_conversions_only() {
    let p=compile_source("let x I32 = 100\nlet y I64 = x as I64\nlet z Int = y\nprint(z)\nlet a Byte = 200\nlet b U8 = a\nprint(b as UInt + 1)").unwrap();
    let mut out = vec![];
    p.run("main", &[], &mut out).unwrap();
    assert_eq!(out, b"100\n201\n");
    for (src, code) in [
        ("let x I32 = 1\nlet y I64 = x", "E_TYPE"),
        ("let x UInt = 1\nlet y Int = 2\nprint(x + y)", "E_TYPE"),
        ("let x I16 = 128 as I8", "E_OVERFLOW"),
        ("let x = -1 as U64", "E_OVERFLOW"),
        (
            "let x UInt = 18446744073709551615\nprint(x as Int)",
            "E_OVERFLOW",
        ),
        ("let x = true as Byte", "E_TYPE"),
        ("let x = 1 as String", "E_TYPE"),
        ("let x Int = 1\nlet x I64 = 2", "E_DUP"),
        ("let x U8 = 255 + 1", "E_OVERFLOW"),
        ("let x I8 = -128 % -1", "E_OVERFLOW"),
    ] {
        assert_eq!(compile_source(src).err().unwrap().code, code, "{src}");
    }
    let p = compile_source("var n = 256\nprint(n as Byte)").unwrap();
    assert_eq!(
        p.run("main", &[], Vec::new()).unwrap_err().code,
        "R_OVERFLOW"
    );
}
#[test]
fn exhaustive_byte_match_and_u64_patterns() {
    let source = "fn size(n UInt) Int:\n\tmatch n:\n\t\t0..18446744073709551614:\n\t\t\treturn 0\n\t\t18446744073709551615:\n\t\t\treturn 1\n\t.\n.\nfn main():\n\tprint(size(18446744073709551615))\n.";
    let mut out = vec![];
    compile_source(source)
        .unwrap()
        .run("main", &[], &mut out)
        .unwrap();
    assert_eq!(out, b"1\n");
    assert_eq!(
        compile_source("let b Byte = 0\nmatch b:\n\t0..254:\n\t\tprint(1)\n.")
            .err()
            .unwrap()
            .code,
        "E_EXHAUSTIVE"
    );
}
#[test]
fn explicit_addition_policies() {
    let mut s = Session::default();
    for declaration in [
        "let b Byte = 255",
        "let n I8 = -128",
        "let big U64 = 18446744073709551615",
    ] {
        s.submit(declaration, Vec::new()).unwrap();
    }
    for (src, want) in [
        ("wrapping_add(b, 1)", "0"),
        ("b |> saturating_add(delta = 1)", "255"),
        ("checked_add(b, 1)", "Option{Byte}.None"),
        (
            "checked_add(delta = 0, value = b)",
            "Option{Byte}.Some(255)",
        ),
        ("wrapping_add(n, -1)", "127"),
        ("saturating_add(n, -1)", "-128"),
        ("checked_add(n, -1)", "Option{I8}.None"),
        ("wrapping_add(big, big)", "18446744073709551614"),
        ("saturating_add(big, 1)", "18446744073709551615"),
        ("checked_add(1, big)", "Option{U64}.None"),
    ] {
        assert_eq!(
            s.submit(src, Vec::new()).unwrap(),
            Status::Display(want.into()),
            "{src}"
        );
    }
    for (src, code) in [
        ("checked_add(b,n)", "E_TYPE"),
        ("wrapping_add(false, true)", "E_TYPE"),
        ("checked_add(1, delta = 2)", "E_MIXED"),
        ("checked_add(value = 0, value = 1)", "E_DUP"),
        ("saturating_add(1)", "E_ARITY"),
        ("b + 1", "E_OVERFLOW"),
    ] {
        assert_eq!(s.submit(src, Vec::new()).unwrap_err().code, code);
    }
}
#[test]
fn both_profiles_preserve_argument_order() {
    let src = "fn first(n I8) I8:\n\tprint(n)\n\treturn n\n.\nfn main():\n\tlet r Option{I8} = checked_add(delta = first(100), value = first(50))\n\tmatch r:\n\t\tSome(x):\n\t\t\tprint(x)\n\t\tNone:\n\t\t\tprint(false)\n\t.\n.";
    for profile in [bija::Profile::Application, bija::Profile::System] {
        let p = bija::compile_with_profile(src, profile).unwrap();
        let mut out = vec![];
        p.run("main", &[], &mut out).unwrap();
        assert_eq!(out, b"100\n50\nfalse\n");
    }
}
