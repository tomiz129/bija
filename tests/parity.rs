// Shared cases have an independent expectation so two identical regressions also fail.
use bija::compile_source;

const FREE_LAYOUT: [&str; 2] = ["fn main():\n    print(1)\n.", "fn main():\nprint(1)\n."];

const REJECT: &[(&str, &str, usize, usize)] = &[
    ("const x = 1", "E_RESERVED", 1, 1),
    ("let x = 1\nlet x = true", "E_DUP", 2, 5),
    ("let x = 1\nif true:\n\tlet x = 2\n.", "E_DUP", 3, 6),
    ("fn main():\n\tlet default = 1\n.", "E_RESERVED", 2, 6),
    ("var   when = 1", "E_RESERVED", 1, 7),
    ("fn default():\n.", "E_RESERVED", 1, 4),
    ("let 123 = 1", "E_NAME", 1, 5),
    ("fn main():\n    let default = 1\n.", "E_RESERVED", 2, 9),
    ("fn main():\nlet default = 1\n.", "E_RESERVED", 2, 5),
    (include_str!("cases/missing_end.bija"), "E_END", 3, 1),
    (
        "when:\n\ttrue:\n\t\tprint(1)\n\telse:\n\t\tprint(0)\n.",
        "E_DEFAULT_ARM",
        4,
        2,
    ),
    (
        "match 1:\n\tdefault:\n\t\tprint(0)\n.",
        "E_DEFAULT_ARM",
        2,
        2,
    ),
    (
        "when:\n\ttrue:\n\t\tprint(1)\n\tdefault:\n\t\tprint(2)\n\tfalse:\n\t\tprint(3)\n.",
        "E_DEFAULT_ARM",
        6,
        2,
    ),
];

#[test]
fn frontend_diagnostics_agree() {
    let translator = compile_source(include_str!("../bootstrap/compiler.bija")).unwrap();
    for src in FREE_LAYOUT {
        let mut output = vec![];
        compile_source(src)
            .unwrap()
            .run("main", &[], &mut output)
            .unwrap();
        assert_eq!(output, b"1\n");
        let mut bytes = vec![];
        translator
            .run_with_input(&[], src.as_bytes(), &mut bytes)
            .unwrap();
        let cpp = String::from_utf8(bytes).unwrap();
        assert!(
            !cpp.lines().any(|line| line.starts_with("#error ")),
            "{cpp}"
        );
    }
    for &(src, code, line, column) in REJECT {
        let err = compile_source(src).err().expect(src);
        assert_eq!(
            (err.code, err.line, err.column),
            (code, line, column),
            "{src}"
        );
        let mut bytes = vec![];
        translator
            .run_with_input(&[], src.as_bytes(), &mut bytes)
            .unwrap();
        let cpp = String::from_utf8(bytes).unwrap();
        let diagnostic = cpp
            .lines()
            .find(|s| s.starts_with("#error "))
            .unwrap_or_else(|| panic!("{src}\n{cpp}"));
        assert!(
            diagnostic.starts_with(&format!("#error {code} {line} {column} ")),
            "{src}\n{diagnostic}"
        );
        if matches!(code, "E_RESERVED" | "E_NAME" | "E_INDENT" | "E_DEFAULT_ARM") {
            assert!(diagnostic.ends_with(&err.message), "{diagnostic}");
        }
    }
}

#[cfg(unix)]
#[test]
#[ignore = "requires a C++20 compiler and sh; runs in CI"]
fn native_cli_parity() {
    use std::{fs, process::Command};
    let dir = std::env::temp_dir().join(format!("bija parity {}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    // macOS may expose the same temp directory via /var and /private/var.
    let dir = dir.canonicalize().unwrap();
    let seed = dir.join("seed");
    let build = Command::new(std::env::var_os("CXX").unwrap_or_else(|| "clang++".into()))
        .args(["-std=gnu++20", "bootstrap/seed.cpp", "-o"])
        .arg(&seed)
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let input = dir.join("case.bija");
    let compare = |src: &str, action: &str, args: &[&str]| {
        fs::write(&input, src).unwrap();
        let mut rust = Command::new(env!("CARGO_BIN_EXE_bija"));
        let mut native = Command::new("sh");
        native.arg("tools/selfhost.sh").env("BIJA_BOOTSTRAP", &seed);
        [&mut rust, &mut native].map(|cmd| cmd.arg(action).arg(&input).args(args).output().unwrap())
    };
    for &(src, code, line, col) in REJECT {
        let [rust, native] = compare(src, "check", &[]);
        let prefix = format!("{}:{line}:{col} [{code}] ", input.display());
        for result in [&rust, &native] {
            assert_eq!(result.status.code(), Some(1), "{src}: {result:?}");
            assert!(result.stdout.is_empty());
            let err = String::from_utf8_lossy(&result.stderr);
            assert!(
                err.starts_with(&prefix) && !err.contains("program.cpp"),
                "{src}\n{err}"
            );
        }
        if matches!(code, "E_RESERVED" | "E_NAME" | "E_INDENT" | "E_DEFAULT_ARM") {
            assert_eq!(rust.stderr, native.stderr, "{src}");
        }
    }
    // Report the dependency, not the importer or the generated translation unit.
    let module = dir.join("math.bija");
    fs::write(
        &module,
        "pub fn value() Int:\n\tlet default = 1\n\treturn 1\n.\n",
    )
    .unwrap();
    let [rust, native] = compare(
        "import math\nfn main():\n\tprint(math.value())\n.\n",
        "check",
        &[],
    );
    assert!(!rust.status.success() && !native.status.success());
    assert_eq!(rust.stderr, native.stderr);
    assert!(
        String::from_utf8_lossy(&native.stderr)
            .starts_with(&format!("{}:2:6 [E_RESERVED]", module.display()))
    );

    // Editor input can differ from the saved file.
    let buffer = dir.join("unsaved");
    fs::write(&buffer, "let default = 1\n").unwrap();
    let editor = Command::new("sh")
        .args(["tools/selfhost.sh", "borrows", "--stdin"])
        .arg(&input)
        .env("BIJA_BOOTSTRAP", &seed)
        .stdin(fs::File::open(buffer).unwrap())
        .output()
        .unwrap();
    assert!(!editor.status.success());
    let err = String::from_utf8_lossy(&editor.stderr);
    assert!(
        err.starts_with(&format!("{}:1:5 [E_RESERVED]", input.display()))
            && err.ends_with("\nlet default = 1\n    ^\n"),
        "{err}"
    );

    for (src, args, expected) in [
        (
            "var n = 0\nprint(n == 0 ? 42 : 10 / n)\nprint(false ? 5 : 3 + 4)",
            &[][..],
            "42\n7\n",
        ),
        (FREE_LAYOUT[0], &[][..], "1\n"),
        (FREE_LAYOUT[1], &[], "1\n"),
        (
            include_str!("../examples/grade.bija"),
            &[][..],
            include_str!("../examples/grade.out"),
        ),
        (
            include_str!("../examples/status.bija"),
            &[],
            include_str!("../examples/status.out"),
        ),
        (
            include_str!("../examples/total.bija"),
            &["--", "1,2", "-4"],
            "合計 -1\n",
        ),
        (
            "let fallback = -9223372036854775808\nprint(fallback)",
            &[],
            "-9223372036854775808\n",
        ),
        (
            "print(\"default: #error E_NAME 1 1\")",
            &[],
            "default: #error E_NAME 1 1\n",
        ),
    ] {
        let [rust, native] = compare(src, "run", args);
        for result in [&rust, &native] {
            assert!(
                result.status.success() && result.stderr.is_empty(),
                "{src}: {result:?}"
            );
        }
        assert_eq!(rust.stdout, expected.as_bytes(), "{src}");
        assert_eq!(rust.stdout, native.stdout, "{src}");
    }
    // Keep arithmetic dynamic so the Rust frontend cannot fold it at check time.
    for (expr, n, code) in [
        ("n + 1", i64::MAX, "R_OVERFLOW"),
        ("5 / n", 0, "R_ZERO"),
        ("3 << n", -1, "R_SHIFT"),
        ("2 ** n", -1, "R_EXPONENT"),
    ] {
        let src =
            format!("fn compute(n Int):\n\tprint({expr})\n.\nfn main():\n\tcompute({n})\n.\n");
        for result in compare(&src, "run", &[]) {
            let stderr = String::from_utf8_lossy(&result.stderr);
            assert!(
                !result.status.success() && result.stdout.is_empty(),
                "{src}: {result:?}"
            );
            assert!(stderr.contains(&format!("[{code}]")), "{src}: {stderr}");
        }
    }
    fs::remove_dir_all(dir).unwrap();
}
