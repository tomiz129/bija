use bija::{Session, Status, compile_source};
use std::process::Command;
const TOTAL: &str = include_str!("../examples/total.bija");
#[test]
fn arguments_are_explicit_and_scoped() {
    let p = compile_source(TOTAL).unwrap();
    for (items, expected) in [
        (vec!["120, 30", "-10"], "合計 140"),
        (vec!["　+1, 2", "3"], "合計 6"),
        (vec!["-9223372036854775808"], "合計 -9223372036854775808"),
        (vec!["9223372036854775808"], "入力エラー　Int の範囲外です"),
        (vec!["1,,2"], "入力エラー　10進整数が必要です"),
        (vec!["1,"], "入力エラー　10進整数が必要です"),
        (vec![], "合計 0"),
    ] {
        let mut out = vec![];
        p.run_cli(
            &items.into_iter().map(Into::into).collect::<Vec<_>>(),
            &mut out,
        )
        .unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), format!("{expected}\n"));
    }
    let mut out = vec![];
    p.run("main", &[], &mut out).unwrap();
    assert_eq!(out, include_bytes!("../examples/total.out"));
}
#[test]
fn interpreter_and_build_agree() {
    let cli = env!("CARGO_BIN_EXE_bija");
    let path = "examples/total.bija";
    let dir = std::env::temp_dir().join(format!("bija-total-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let exe = dir.join(format!("total{}", std::env::consts::EXE_SUFFIX));
    assert!(
        Command::new(cli)
            .args(["build", path, "-o"])
            .arg(&exe)
            .status()
            .unwrap()
            .success()
    );
    for values in [
        vec!["10, 15", "-3"],
        vec!["--profile", "system"],
        vec!["雪"],
        vec!["9223372036854775807,1"],
    ] {
        let a = Command::new(cli)
            .args(["run", "--profile", "application", path, "--"])
            .args(&values)
            .output()
            .unwrap();
        let b = Command::new(&exe).args(&values).output().unwrap();
        assert_eq!(a.status, b.status);
        assert_eq!(a.stdout, b.stdout);
        if values[0] == "10, 15" {
            assert_eq!(a.stdout, "合計 22\n".as_bytes());
        }
        if values[0] == "9223372036854775807,1" {
            assert!(a.status.success());
            assert_eq!(a.stdout, "入力エラー　合計が Int の範囲外です\n".as_bytes());
        }
    }
    std::fs::remove_file(exe).unwrap();
    std::fs::remove_dir(dir).unwrap();
}
#[test]
fn typing_and_repl() {
    let mut s = Session::default();
    for (input, expected) in [
        ("args()", "[]"),
        (
            r#"" １２ ".trim() |> parse_int"#,
            "Result{Int, String}.Err(10進整数が必要です)",
        ),
        (r#"parse_int(text = "+42")"#, "Result{Int, String}.Ok(42)"),
        (r#""  x　".trim().length()"#, "1"),
        (r#""   ".trim()"#, ""),
        (r#""a::b::".split(separator = "::").length()"#, "3"),
    ] {
        assert_eq!(
            s.submit(input, Vec::new()).unwrap(),
            Status::Display(expected.into())
        );
    }
    for (input, code) in [
        ("args(42)", "E_ARITY"),
        ("parse_int(true)", "E_TYPE"),
        (r#""a".split("")"#, "R_SEPARATOR"),
        (r#""x".trim(1)"#, "E_ARITY"),
        ("fn args():\n.", "E_DUP"),
    ] {
        assert_eq!(s.submit(input, Vec::new()).unwrap_err().code, code);
    }
}
#[cfg(unix)]
#[test]
fn invalid_utf8_is_diagnosed_when_accessed() {
    use std::os::unix::ffi::OsStringExt;
    let err = compile_source(TOTAL)
        .unwrap()
        .run_cli(&[std::ffi::OsString::from_vec(vec![0xff])], Vec::new())
        .unwrap_err();
    assert_eq!(err.code, "R_UTF8");
}
