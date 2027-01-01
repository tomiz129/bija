use bija::{
    Value::{self, Bool, Int},
    compile_source,
};
use std::{fs, path::Path, process::Command};

fn eval(source: &str, name: &str) -> Value {
    compile_source(source)
        .unwrap()
        .run(name, &[], Vec::new())
        .unwrap()
}

#[test]
fn cli_fixtures() {
    let mut count = 0;
    for dir in ["examples", "tests/cases"] {
        for file in fs::read_dir(dir).unwrap() {
            let path = file.unwrap().path();
            if path.extension().is_none_or(|ext| ext != "bija") {
                continue;
            }
            count += 1;
            let invoke = |action: &str| {
                Command::new(env!("CARGO_BIN_EXE_bija"))
                    .arg(action)
                    .arg(&path)
                    .output()
                    .unwrap()
            };
            let expected = path.with_extension("err");
            let check = invoke("check");
            let run = invoke("run");
            assert!(check.stdout.is_empty());
            if expected.exists() {
                let data = fs::read_to_string(expected).unwrap();
                let parts: Vec<_> = data.split_whitespace().collect();
                let [code, line, col] = parts[..] else {
                    panic!("bad diagnostic fixture")
                };
                let runtime = code.starts_with("R_");
                assert_eq!(check.status.success(), runtime, "{path:?}");
                if !runtime {
                    assert_eq!(check.stderr, run.stderr)
                }
                assert_eq!(run.status.code(), Some(if runtime { 2 } else { 1 }));
                let stderr = String::from_utf8(run.stderr).unwrap();
                assert!(
                    stderr.starts_with(&format!("{}:{line}:{col} [{code}]", path.display())),
                    "{stderr}"
                );
                assert!(stderr.contains('^'));
            } else {
                assert!(check.status.success() && run.status.success(), "{path:?}");
                assert!(check.stderr.is_empty() && run.stderr.is_empty());
                assert_eq!(
                    run.stdout,
                    fs::read(path.with_extension("out")).unwrap(),
                    "{path:?}"
                )
            }
        }
    }
    assert!(count >= 7);
}

#[test]
fn host_call() {
    let p = compile_source(include_str!("cases/add.bija")).unwrap();
    let add = |a, b| p.run("add", &[a, b], Vec::new());
    for (a, b) in [(2, 3), (i64::MIN, 0), (i64::MAX, 0), (-7, 2)] {
        assert_eq!(add(Int(a), Int(b)).unwrap(), Int(a + b));
    }
    for (a, b) in [(i64::MAX, 1), (i64::MIN, -1)] {
        assert_eq!(add(Int(a), Int(b)).unwrap_err().code, "R_OVERFLOW");
    }
    assert_eq!(add(Bool(true), Int(1)).unwrap_err().code, "E_TYPE");
    assert_eq!(p.run("add", &[], Vec::new()).unwrap_err().code, "E_ARITY");
    assert_eq!(
        p.run("missing", &[], Vec::new()).unwrap_err().code,
        "E_ENTRY"
    );
}

#[test]
fn expressions() {
    for (expr, expected) in [
        ("2 + 3 * 4", Int(14)),
        ("(2 + 3) * 4", Int(20)),
        ("8 - 4 - 2", Int(2)),
        ("-9223372036854775808", Int(i64::MIN)),
        ("5 + // next\n\t\t2", Int(7)),
        ("1 /* 外 /* 内 */ 外 */ + 2", Int(3)),
        ("false == true", Bool(false)),
        ("-2 <= -1", Bool(true)),
        ("2 != 3", Bool(true)),
        ("7 >= 8", Bool(false)),
    ] {
        let ty = if matches!(expected, Bool(_)) {
            "Bool"
        } else {
            "Int"
        };
        assert_eq!(
            eval(&format!("fn test() {ty}:\n\treturn {expr}\n."), "test"),
            expected
        )
    }
}

fn reject(source: &str, code: &str) {
    let err = compile_source(source)
        .err()
        .unwrap_or_else(|| panic!("accepted {source}"));
    assert_eq!(err.code, code, "{source}: {err}");
}
#[test]
fn static_errors() {
    for (body, code) in [
        ("\tif 1:\n\t.", "E_TYPE"),
        ("\tprint(1,)", "E_SYNTAX"),
        ("\tprint(1 + true)", "E_TYPE"),
        ("\tprint(unknown())", "E_NAME"),
        ("\tmain(1)", "E_ARITY"),
        ("\t/*", "E_COMMENT"),
        ("\tprint(9223372036854775807 + 1)", "E_OVERFLOW"),
        ("\tprint(-9223372036854775808 - 1)", "E_OVERFLOW"),
        ("\tprint(9223372036854775808)", "E_OVERFLOW"),
        ("\tprint(3037000500 * 3037000500)", "E_OVERFLOW"),
        ("\tprint(1)\n\t- 2", "E_SYNTAX"),
    ] {
        reject(&format!("fn main():\n{body}\n."), code)
    }
}
#[test]
fn forward_calls_and_frames() {
    let source = "fn main():
	print(count(1500) + one())
.
fn one() Int:
	return 1
.
fn count(n Int) Int:
	if n == 0:
		return 0
	.
	return 1 + count(n - 1)
.
";
    let mut out = vec![];
    compile_source(source)
        .unwrap()
        .run("main", &[], &mut out)
        .unwrap();
    assert_eq!(out, b"1501\n")
}
#[test]
fn invalid_functions() {
    for (code, source) in [
        ("E_DUP", "fn f():\n.\nfn f():\n."),
        ("E_DUP", "fn f(x Int, x Bool):\n."),
        ("E_TYPE", "fn f() Int:\n\tif true:\n\t\treturn 1\n\t.\n."),
        ("E_SYNTAX", "fn f() Int {\n}"),
        ("E_NAME", "fn main():\n.\nfn bad():\n\tunknown()\n."),
        ("E_SYNTAX", ""),
        ("E_SYNTAX", "fn f():\n\tprint(1 +"),
    ] {
        reject(source, code)
    }
}

#[test]
fn bindings() {
    let source = "fn main():
	let value = 5
	if true:
		let positive = value > 2
		print(positive)
	.
	print(value)
	let frozen = identity(value)
	print(frozen)
	for:
		return
	.
.
fn identity(n Int) Int:
	return n
.
";
    let mut out = vec![];
    compile_source(source)
        .unwrap()
        .run("main", &[], &mut out)
        .unwrap();
    assert_eq!(out, b"true\n5\n5\n")
}

#[test]
fn binding_errors() {
    for (body, code) in [
        ("let a = 1\na = 2", "E_ASSIGN"),
        ("const a = 1\na = 2", "E_RESERVED"),
        ("var a = 1\na = true", "E_TYPE"),
        ("let a Bool = 1", "E_TYPE"),
        ("let a = 1\nlet a = 2", "E_DUP"),
        ("let a = 1\nlet a = false", "E_DUP"),
        ("var a = 1\nlet a = false", "E_DUP"),
        ("let a = 1\nvar a = false", "E_DUP"),
        ("if true:\n\tlet a = 1\n.\nprint(a)", "E_NAME"),
        ("a = 1", "E_NAME"),
        ("for 1:\n.", "E_TYPE"),
        ("let a = 9223372036854775807\nprint(a + 1)", "E_OVERFLOW"),
    ] {
        reject(
            &format!("fn main():\n\t{}\n.", body.replace('\n', "\n\t")),
            code,
        )
    }
}

#[test]
fn loop_equivalence() {
    let example = |file: &str| {
        compile_source(&fs::read_to_string(Path::new("examples").join(file)).unwrap()).unwrap()
    };
    let recursive = example("fibonacci.bija");
    let iterative = example("iterative.bija");
    let fib = |p: &bija::Program, n| p.run("fibonacci", &[Int(n)], Vec::new());
    for n in 0..=12 {
        assert_eq!(fib(&recursive, n).unwrap(), fib(&iterative, n).unwrap())
    }
    assert_eq!(fib(&iterative, 92).unwrap(), Int(7540113804746346429));
    assert_eq!(fib(&iterative, 93).unwrap_err().code, "R_OVERFLOW");
}
#[test]
fn compound_assignment() {
    let source = "fn f() Int:
	var i Int = 1
	i += 2
	i *= 3
	i -= 4
	return i
.
";
    assert_eq!(eval(source, "f"), Int(5));
    reject(&source.replace("var", "let"), "E_ASSIGN")
}

#[test]
fn excessive_nesting_is_diagnosed() {
    reject(
        &format!(
            "fn f() Int:\n\treturn {}1{}\n.",
            "(".repeat(200),
            ")".repeat(200)
        ),
        "E_SYNTAX",
    );
    reject(
        &format!("fn f() Int:\n\treturn {}1\n.", "1 + ".repeat(300)),
        "E_SYNTAX",
    );
}

#[test]
fn unicode_comment_columns() {
    let diagnostic = compile_source("fn f():\n\t/*あ*/ print(missing)\n.")
        .err()
        .unwrap();
    assert_eq!(
        (diagnostic.code, diagnostic.line, diagnostic.column),
        ("E_NAME", 2, 14)
    );
}
