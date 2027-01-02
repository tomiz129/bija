use bija::compile_source;

const COMPILER: &str = include_str!("../bootstrap/compiler.bija");

#[test]
fn bootstrap_frontend_handles_source_and_faults() {
    let program = compile_source(COMPILER).unwrap();
    let translate = |source: &str| {
        let mut output = Vec::new();
        program
            .run_with_input(&[], source.as_bytes(), &mut output)
            .unwrap();
        String::from_utf8(output).unwrap()
    };
    let generated = translate("fn main():\n\tprint(2 + 3 * 4)\n.\n");
    assert!(
        generated.contains("f_print((Int{2} + (Int{3} * Int{4})));"),
        "{generated}"
    );
    assert!(!translate("fn main():\nprint(1)\n.").contains("#error"));
    let bump = "fn bump(n Int!) Bool:\n\tn += 1\n\treturn n < 3\n.\nfn main():\n\tvar n = 0\n";
    for (header, reject) in [
        ("if bump(n!)", false),
        ("for bump(n!)", false),
        ("if n != 1 and true", false),
        ("if false and bump(n!)", true),
        (r#"if "!" == "and" or false"#, false),
        (r#"if "${bump(n!)}" == "true" or false"#, true),
        ("for bump(n!) or true", true),
        ("when:\n\t\tbump(n!) and true", true),
        (
            "when:\n\t\tfalse:\n\t\t\tprint(n)\n\t\tbump(n!) or false",
            true,
        ),
        (
            "when:\n\t\tfalse and true:\n\t\t\tprint(n)\n\t\tbump(n!)",
            false,
        ),
    ] {
        let indent = if header.starts_with("when") { "\t" } else { "" };
        let generated = translate(&format!(
            "{bump}\t{header}:\n\t\t{indent}print(n)\n\t.\n.\n"
        ));
        if reject {
            assert!(
                generated.contains("#error E_CONDITION"),
                "{header}: {generated}"
            );
        } else {
            assert!(!generated.contains("#error"), "{header}: {generated}");
        }
    }
    for literal in ["-9223372036854775808", "-09223372036854775808"] {
        let generated = translate(&format!("print({literal})\n"));
        assert!(
            generated.contains("f_print(Int{std::numeric_limits<std::int64_t>::min()});"),
            "{literal}: {generated}"
        );
    }
    for (source, expected) in [
        (include_str!("../examples/grade.bija"), "} else {"),
        (include_str!("../examples/status.bija"), "default: {"),
        (
            "match parse_int(\"x\"):\n\tOk(n):\n\t\tprint(n)\n\tdefault:\n\t\tprint(0)\n.",
            "} else {",
        ),
    ] {
        let generated = translate(source);
        assert!(
            generated.contains(expected) && !generated.contains("#error"),
            "{generated}"
        );
        let legacy = translate(&source.replace("default:", "else:"));
        assert!(legacy.contains("#error E_DEFAULT_ARM"), "{legacy}");
    }
    for expr in ["true or false and true", "true and false or true"] {
        let generated = translate(&format!("print({expr})\n"));
        assert!(generated.contains("MIXED_LOGIC"), "{expr}: {generated}");
    }
    let grouped = translate("print(true or (false and false))\nprint((true or false) and false)\n");
    assert!(
        grouped.contains("f_print((true || (false && false)));"),
        "{grouped}"
    );
    assert!(
        grouped.contains("f_print(((true || false) && false));"),
        "{grouped}"
    );
    for src in [
        "fn main():\n\tif true:\n\t\tprint(1)\n.",
        "fn main():\n\tprint(1)\n",
        ".",
    ] {
        assert!(translate(src).contains("#error E_"), "{src}");
    }
}

#[cfg(unix)]
#[test]
#[ignore = "build successive native compilers with clang++"]
fn repeated_self_compilation() {
    use std::{fs, process::Command};
    let dir = std::env::temp_dir().join(format!("bija-bootstrap-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let mut snapshot = Vec::new();
    compile_source(COMPILER)
        .unwrap()
        .run_with_input(&[], COMPILER.as_bytes(), &mut snapshot)
        .unwrap();
    assert_eq!(
        String::from_utf8(snapshot).unwrap(),
        include_str!("../bootstrap/seed.cpp")
    );
    let compiler = dir.join("compiler");
    let status = Command::new("sh")
        .arg("tools/selfhost.sh")
        .arg(&compiler)
        .env_remove("BIJA_BOOTSTRAP")
        .status()
        .unwrap();
    assert!(status.success());
    let status = Command::new("sh")
        .arg("tools/selfhost.sh")
        .arg(dir.join("rebuilt"))
        .env("BIJA_BOOTSTRAP", &compiler)
        .status()
        .unwrap();
    assert!(status.success());
    let build = |source: &std::path::Path, target: &str| {
        Command::new("sh")
            .args(["tools/selfhost.sh", "build"])
            .arg(source)
            .arg(dir.join(target))
            .env("BIJA_BOOTSTRAP", dir.join("rebuilt"))
            .output()
            .unwrap()
    };
    // Exercise method calls on a mutable field, map/set operations, and
    // substring matching in the actual package resolver built by Bija.
    let built = build(std::path::Path::new("tools/package.bija"), "manager");
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let input = b"0\n2\napp demo 0.1.0\ndep calc 1.0.0 ../calc\n1\n1\nlib calc 1.0.0\n";
    let fixture = dir.join("manifests");
    fs::write(&fixture, input).unwrap();
    let native = Command::new(dir.join("manager"))
        .arg("tree")
        .stdin(fs::File::open(fixture).unwrap())
        .output()
        .unwrap();
    assert!(native.status.success());
    let mut expected = vec![];
    compile_source(include_str!("../tools/package.bija"))
        .unwrap()
        .run_with_input(&["tree".into()], &input[..], &mut expected)
        .unwrap();
    assert!(expected.ends_with(b"lock\tlib calc 1.0.0\nok\n"));
    assert_eq!(native.stdout, expected);
    let labeled = dir.join("named.bija");
    let source = r#"fn power named(base Int = 2, exponent Int = 2) Int:
	return base ** exponent
.
fn show{T} named(value T):
	print(value)
.
struct Rect:
	width Int
	fn resize named(self!, width Int):
		self.width = width
	.
.
fn main():
	print(power(exponent = 3, base = 2))
	print(power())
	show(value = 5)
	show{Int}(value = 7)
	var rect = Rect(width = 1)
	rect!.resize(width = 9)
	print(rect.width)
.
"#;
    fs::write(&labeled, source).unwrap();
    let built = build(&labeled, "named");
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let output = Command::new(dir.join("named")).output().unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, b"8\n4\n5\n7\n9\n");
    for (before, after) in [
        ("power(exponent = 3, base = 2)", "power(2, 3)"),
        ("power()", "2 |> power(exponent = 3)"),
        ("resize(width = 9)", "resize(9)"),
        ("show(value = 5)", "show(5)"),
    ] {
        fs::write(&labeled, source.replace(before, after)).unwrap();
        assert!(
            !build(&labeled, "invalid-named").status.success(),
            "{after}"
        );
    }
    let fields = dir.join("fields.bija");
    fs::write(&fields, "struct Point:\n\tx Int\n.\nfn recurse():\n\trecurse()\n.\nfn main():\n\tvar a List{Point} = [Point(x = 1)]\n\ta[0].x = 5\n\tprint(a[0].x)\n\trecurse()\n.").unwrap();
    let built = build(&fields, "fields");
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let run = Command::new(dir.join("fields")).output().unwrap();
    assert!(!run.status.success());
    assert_eq!(run.stdout, b"5\n");
    assert_eq!(run.stderr, b"R_STACK\n");
    let order = dir.join("order.bija");
    fs::write(&order,"fn mark(x Int) Int:\n\tprint(x)\n\treturn x\n.\nfn digits(a Int, b Int = 2, c Int = 3) Int:\n\treturn a * 100 + b * 10 + c\n.\nfn main():\n\tprint(digits(c = mark(3), a = mark(1), b = mark(2)))\n\tmark(4)\n\t\t|> digits(c = mark(5))\n\t\t|> print\n.").unwrap();
    let built = build(&order, "order");
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let order_out = Command::new(dir.join("order")).output().unwrap();
    assert_eq!(order_out.stdout, b"3\n1\n2\n123\n4\n5\n425\n");
    let library = dir.join("math.bija");
    let caller = dir.join("caller.bija");
    fs::write(
        &library,
        "fn hidden() Int:\n\treturn 41\n.\npub fn answer() Int:\n\treturn hidden() + 1\n.",
    )
    .unwrap();
    fs::write(
        &caller,
        "import math\nfn main():\n\tprint(math.hidden())\n.",
    )
    .unwrap();
    assert!(!build(&caller, "private-call").status.success());
    fs::write(
        &caller,
        "import math\nfn main():\n\tprint(math.answer())\n.",
    )
    .unwrap();
    assert!(build(&caller, "public-call").status.success());
    assert_eq!(
        Command::new(dir.join("public-call"))
            .output()
            .unwrap()
            .stdout,
        b"42\n"
    );
    let base = dir.join("base.bija");
    fs::write(&base, "pub fn inc(n Int) Int:\n\treturn n + 1\n.").unwrap();
    for name in ["left", "right"] {
        fs::write(
            dir.join(format!("{name}.bija")),
            "import base\npub fn number(n Int) Int:\n\treturn base.inc(n)\n.",
        )
        .unwrap();
    }
    fs::write(
        &caller,
        "import left\nimport right\nprint(left.number(1) + right.number(n = 2))",
    )
    .unwrap();
    assert!(build(&caller, "diamond").status.success());
    let result = Command::new(dir.join("diamond")).output().unwrap();
    assert_eq!(result.stdout, b"5\n");
    fs::write(&base, "import left\n").unwrap();
    let cycle = build(&caller, "cycle");
    assert!(!cycle.status.success());
    assert!(String::from_utf8_lossy(&cycle.stderr).contains("E_CYCLE"));
    fs::write(&caller, "import missing\nprint(1)").unwrap();
    let missing = build(&caller, "missing");
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("E_IMPORT"));
    let arrays = dir.join("arrays.bija");
    for (i, source) in [
        "var x = [1,2]\nlet v = x!.slice(1, 9223372036854775807)",
        "let x U8 = 255\nprint(x + 1)",
        "let x U16 = 1\nprint(x << 16)",
    ]
    .iter()
    .enumerate()
    {
        fs::write(&arrays, source).unwrap();
        let name = format!("checked{i}");
        let compiled = build(&arrays, &name);
        assert!(
            compiled.status.success(),
            "{}",
            String::from_utf8_lossy(&compiled.stderr)
        );
        let result = Command::new(dir.join(&name)).output().unwrap();
        assert!(!result.status.success());
    }
    let sales = std::path::Path::new("examples/sales/main.bija");
    assert!(build(sales, "sales").status.success());
    let input = dir.join("input.csv");
    for data in [
        "\"a,\"\"b\r\nc\",+123\r\nz,-3\n",
        "unfinished,\"",
        "a,9223372036854775807\nb,1\n",
        "a,9223372036854775808",
        "x,\"5\"bad",
    ] {
        fs::write(&input, data).unwrap();
        let actual = Command::new(dir.join("sales"))
            .stdin(fs::File::open(&input).unwrap())
            .output()
            .unwrap();
        let mut expected = Vec::new();
        compile_source(include_str!("../examples/sales/main.bija"))
            .unwrap()
            .run_with_input(&[], data.as_bytes(), &mut expected)
            .unwrap();
        assert!(actual.status.success());
        assert_eq!(actual.stdout, expected, "{data}");
    }
    assert!(
        build(std::path::Path::new("examples/total.bija"), "total")
            .status
            .success()
    );
    let total = Command::new(dir.join("total"))
        .args(["3,4", "　+5 "])
        .output()
        .unwrap();
    assert!(total.status.success());
    assert_eq!(total.stdout, "合計 12\n".as_bytes());
    let cli = |args: &[&str]| {
        Command::new("sh")
            .arg("tools/selfhost.sh")
            .args(args)
            .env("BIJA_BOOTSTRAP", dir.join("rebuilt"))
            .output()
            .unwrap()
    };
    for name in ["longer", "borrow", "slices"] {
        let src = format!("examples/{name}.bija");
        let actual = cli(&["borrows", &src]);
        let reference = Command::new(env!("CARGO_BIN_EXE_bija"))
            .args(["borrows", &src])
            .output()
            .unwrap();
        assert!(
            actual.status.success() && reference.status.success(),
            "{src}"
        );
        assert_eq!(actual.stdout, reference.stdout);
    }
    let dirty = dir.join("format me.bija");
    fs::write(&dirty, "print(1+2)").unwrap();
    let file = dirty.to_str().unwrap();
    assert!(!cli(&["fmt", "--check", file]).status.success());
    let formatted = cli(&["fmt", file]);
    assert!(formatted.status.success());
    assert_eq!(formatted.stdout, b"print(1 + 2)\n");
    assert_eq!(fs::read_to_string(&dirty).unwrap(), "print(1+2)");
    fs::write(&dirty, formatted.stdout).unwrap();
    assert!(cli(&["fmt", "--check", file]).status.success());
    for dir in [
        "examples",
        "examples/modules",
        "examples/sales",
        "examples/virt",
        "bootstrap",
    ] {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if matches!(path.extension().and_then(|s| s.to_str()), Some("bija")) {
                let result = cli(&["fmt", "--check", path.to_str().unwrap()]);
                assert!(
                    result.status.success(),
                    "{path:?} {}",
                    String::from_utf8_lossy(&result.stderr)
                );
            }
        }
    }
    let checked = cli(&["check", "examples/scores.bija"]);
    assert!(checked.status.success());
    assert!(checked.stdout.is_empty());
    let run = cli(&["run", "examples/total.bija", "--", "1,2", "3"]);
    assert!(run.status.success());
    assert_eq!(run.stdout, "合計 6\n".as_bytes());
    let src = dir.join("descending.bija");
    fs::write(
        &src,
        "for i in 3..1:\n\tprint(i)\n.\nfor j in 2..2:\n\tprint(j)\n.",
    )
    .unwrap();
    let result = build(&src, "count");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let output = Command::new(dir.join("count")).output().unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, b"3\n2\n1\n2\n");
    assert!(!build(&src, "count").status.success());
    fs::write(&src, "   if true:\nprint(1)\n \t .").unwrap();
    assert!(build(&src, "spaced").status.success());
    assert_eq!(
        Command::new(dir.join("spaced")).output().unwrap().stdout,
        b"1\n"
    );
    for invalid in [
        "if true:\nprint(1)\n",
        "print(not 42)",
        "let a String = \"s\"\nlet b = a#\nprint(a)",
        "var a = [1,2]\nlet part = a&.slice(0,1)\na[0] = 3\nprint(part[0])",
        "var a = [1,2]\nlet part = a!.slice(0,1)\nprint(a[0])\npart[0] = 3",
        "var a = [1,2]\nlet part = a!.slice(0,1)\npart[0] = a[0]",
        "var a = [1,2]\nlet part = a&.slice(0,1)\npart[0] = 3",
        "print(1",
        "match read_line():\n\tOk(value):\n\t\tprint(1)\n.",
        "match read_line():\n\tOk(x):\n\t\tprint(1)\n\tOk(y):\n\t\tprint(2)\n.",
        "fn inc(n Int!):\n\tn += 1\n.\nfn main():\n\tvar n = 0\n\tinc(n)\n.",
        "fn inc(n Int!):\n\tn += 1\n.\nfn main():\n\tlet n = 0\n\tinc(n!)\n.",
        "fn add(a Int!, b Int):\n\ta += b\n.\nfn main():\n\tvar n = 0\n\tadd(n!, n)\n.",
    ] {
        fs::write(&src, invalid).unwrap();
        assert!(!build(&src, "invalid").status.success(), "{invalid}");
        assert!(!dir.join("invalid").exists());
    }
    for (index, invalid) in [
        "print(9223372036854775807 + 1)",
        "print(1 / 0)",
        "print(3037000500 * 3037000500)",
    ]
    .iter()
    .enumerate()
    {
        fs::write(&src, invalid).unwrap();
        let name = format!("overflow{index}");
        assert!(build(&src, &name).status.success());
        let result = Command::new(dir.join(name)).output().unwrap();
        assert!(!result.status.success());
        assert!(result.stdout.is_empty());
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn native_formatter_agrees_with_reference_and_refuses_partial_output() {
    let program = compile_source(COMPILER).unwrap();
    let format = |input: &str| {
        let mut out = Vec::new();
        program
            .run_with_input(&["--fmt".into()], input.as_bytes(), &mut out)
            .unwrap();
        String::from_utf8(out).unwrap()
    };
    for src in [
        "when:\nfalse:\nprint(1)\ntrue and\ntrue:\nprint(2)\n.",
        "fn f():\n    print(3)\n   .",
        "fn f(\na Int\n):\n.",
        " fn main():\nwhen:\n true:\nif true:\nprint(1)\n.\ndefault:\n print(2)\n .\n.",
        "fn sum( a Int,b Int )Int:  \r\n\treturn a+b\r\n.\nfn main():\n\tprint( sum(-2, 4) ) // keep  me\n\tprint(`\n\tx  \n\t y\n\t`)\n\tprint(1 /* nested /* c */ */ +2)\n.",
        "let data=[1,2]\rlet v= data&.slice(0,1)\rprint( v[0] )",
        "let x=\"\"\"\n\t// not a comment\n\t  a+b\n\t\"\"\"\nprint(x)",
        "fn split(a Int,b Int)(Int,Int):\n\treturn(a/b,a%b)\n.",
        "var x=1\nx+=3**2\nx\n\t|> print\n",
        "print(1/*a*/+2) // a+b\n",
        "let msg=\"雪 // ${value}\"",
        "",
    ] {
        let expected = bija::format_source(src).unwrap();
        let result = format(src);
        assert_eq!(result, format!("OK\n{expected}"), "{src}");
        assert_eq!(format(&expected), result);
    }
    for (src, code) in [
        ("print(1)\nprint(\"unfinished)", "E_STRING"),
        ("/* open", "E_COMMENT"),
        ("print([1,2)", "E_SYNTAX"),
        ("let x = 1 |>", "E_PIPE"),
    ] {
        let actual = format(src);
        assert!(actual.starts_with(code), "{src}: {actual}");
        assert_eq!(actual.lines().count(), 1);
    }
}

#[test]
fn native_borrow_sources_and_conflicts() {
    let compiler = compile_source(COMPILER).unwrap();
    let check = |src: &str| {
        let mut bytes = Vec::new();
        compiler
            .run_with_input(&["--contracts".into()], src.as_bytes(), &mut bytes)
            .unwrap();
        String::from_utf8(bytes).unwrap()
    };
    let contract = "pub fn first(a String, b String) String& from a:\n\treturn a\n.\n";
    let use_value = "fn main():\n\tvar a String = \"one\"\n\tvar b String = \"two\"\n\tlet selected = first(b = b, a = a)\n\tb = \"ok\"\n\tprint(selected)\n\ta = \"ok\"\n.";
    let src = format!("{contract}{use_value}");
    let translated = check(&src);
    assert!(translated.contains("1:8 first  from a (明記)"));
    assert!(!translated.contains("#error"));
    for (fault, reason) in [
        (src.replace("from a:", "from b:"), "E_FROM"),
        (src.replace("from a:", "from a, a:"), "E_FROM"),
        (src.replace("from a:", "from missing:"), "E_FROM"),
        (src.replace(" from a:", " :"), "E_FROM"),
        (src.replace("b = \"ok\"", "a = \"bad\""), "E_BORROW"),
        (
            "fn bad(a String#) String&:\n\treturn a\n.".into(),
            "E_LIFETIME",
        ),
        (
            "fn bad() String&:\n\tlet temp String = \"x\"\n\treturn temp\n.".into(),
            "E_LIFETIME",
        ),
        ("fn bad(a Int) Int from a:\n\treturn a\n.".into(), "E_FROM"),
    ] {
        assert!(compile_source(&fault).is_err(), "{fault}");
        let result = check(&fault);
        assert!(
            result.contains("#error") && result.contains(reason),
            "{fault}\n{result}"
        );
    }
}
