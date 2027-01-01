use std::io::Write;
use std::process::{Command, Output, Stdio};

fn repl(args: &[&str], source: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_bija"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(source.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn default_and_explicit_repl() {
    let source = "let x = 10
let y = 20
x + y
fn add(a Int, b Int) Int:
    return a + b
.
add(x, y)
print(true)
:vars
:quit
42
";
    for args in [&[][..], &["repl"][..]] {
        let output = repl(args, source);
        assert!(output.status.success());
        assert!(output.stderr.is_empty());
        assert_eq!(output.stdout, b"30\n30\ntrue\nx Int = 10\ny Int = 20\n");
    }
}

#[test]
fn multiline_and_cancel() {
    let source = "fn discarded():
:cancel
/* (
    /* ignored */
*/
fn scale(
    x Int
    factor Int = 2
) Int:
    return x * factor
.
scale(
    x = 10 +
        5
)
var count = 0
for count < 3:
    if count == 1:
        print(count)
    .
    count += 1
.
count
:reset
:vars
";
    let output = repl(&[], source);
    assert!(
        output.status.success(),
        "{:?}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stdout, b"30\n1\n3\n");
}
#[test]
fn error_diagnostics_and_recovery() {
    let output = repl(&[], "var x = 1\nx = true\nx\n:reset\nx\n42\n");
    assert_eq!(output.status.code(), Some(1));
    let err = String::from_utf8(output.stderr).unwrap();
    assert!(err.contains("E_TYPE") && err.contains("E_NAME"));
    assert_eq!(output.stdout, b"1\n42\n");
    let output = repl(
        &[],
        "fn plus(x Int) Int:\n\treturn x + 1\n.\nplus(9223372036854775807)\nplus(4)\n",
    );
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(output.stdout, b"5\n");
    let err = String::from_utf8(output.stderr).unwrap();
    assert!(
        err.contains("<definition>:2:11 [R_OVERFLOW]") && err.contains("return x + 1"),
        "{err}"
    );
}
#[test]
fn unfinished_input_never_executes() {
    for source in ["fn f():\n", "1 +\n", "print(\n", "/* comment"] {
        let output = repl(&[], source);
        assert!(!output.status.success());
        assert!(
            String::from_utf8(output.stderr)
                .unwrap()
                .contains("E_INCOMPLETE")
        );
        assert!(output.stdout.is_empty());
    }
}

#[test]
fn integer_power() {
    let output = repl(
        &[],
        "3**5
3 ** 5
2 * 3 ** 2 + 1
2 ** (3 ** 2)
(2 ** 3) ** 2
-(2 ** 2)
(-2) ** 63
0 ** 0
(-1) ** 9223372036854775807
fn power(n Int) Int:
    return 3 ** n
.
power(5)
",
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        output.stdout,
        b"243\n243\n19\n512\n64\n-4\n-9223372036854775808\n1\n-1\n243\n"
    );
}

#[test]
fn invalid_power() {
    for (input, code) in [
        ("-2 ** 2", "E_POWER"),
        ("2 ** 3 ** 2", "E_POWER"),
        ("2 ** true", "E_TYPE"),
        ("2 ** -1", "E_EXPONENT"),
        ("2 ** 63", "E_OVERFLOW"),
        ("var n = -1\n3 ** n", "R_EXPONENT"),
        ("var n = 4294967296\n2 ** n", "R_OVERFLOW"),
    ] {
        let output = repl(&[], input);
        assert!(!output.status.success());
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(code),
            "{input}"
        );
    }
}

#[test]
fn block_diagnostics_show_examples() {
    let output = repl(
        &[],
        "fn f():\nprint(1)\n.\nf()\nfn sum(a Int, b Int):\n    return a + b\n.\n42\n",
    );
    let err = String::from_utf8(output.stderr).unwrap();
    assert!(!err.contains("E_INDENT"), "{err}");
    assert!(
        err.contains("E_TYPE") && err.contains("fn sum(a Int, b Int) Int:"),
        "{err}"
    );
    assert_eq!(output.stdout, b"1\n42\n");
}

#[test]
fn if_default_points_to_when_and_repl_recovers() {
    let output = repl(
        &[],
        "fn f():\n\tif true:\n\t\tprint(1)\n\tdefault:\nwhen:\n\tfalse:\n\t\tprint(1)\n\tdefault:\n\t\tprint(2)\n.\n",
    );
    let err = String::from_utf8(output.stderr).unwrap();
    assert!(
        err.contains("<repl>:4:2 [E_DEFAULT_ARM]")
            && err.contains("when:")
            && err.contains("default:"),
        "{err}"
    );
    assert!(!err.contains("E_INDENT") && !err.contains("fn add"));
    assert_eq!(output.stdout, b"2\n");
}
#[test]
fn pipeline_input_is_committed_once() {
    let out = repl(
        &[],
        "fn double(n Int) Int:\n\treturn n * 2\n.\n:begin\nlet x = 10\n\t|> double\n\t|> double\n:end\nx\n",
    );
    assert!(out.status.success(), "{:?}", out.stderr);
    assert_eq!(out.stdout, b"40\n");
}

#[test]
fn generic_prompt_reuses_definitions_after_type_errors() {
    let output = repl(
        &["repl"],
        "fn echo{T Integer}(x T) T:\n    return x\n.\necho(false)\necho{U8}(42)\necho(5)\n:quit\n",
    );
    assert_eq!(output.stdout, b"42\n5\n");
    assert!(String::from_utf8_lossy(&output.stderr).contains("E_CONSTRAINT"));
}

#[test]
fn stack_error_allows_another_submission() {
    let out = repl(
        &["repl"],
        "fn f(n Int) Int:\n\treturn f(n + 1) + 1\n.\nf(0)\nprint(42)\n",
    );
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("<definition>:2:") && err.contains("[R_STACK]"),
        "{err}"
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("42"));
}
