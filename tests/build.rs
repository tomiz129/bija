use std::{fs, process::Command};
#[test]
fn compiled_program_runs_without_source() {
    let root = std::env::temp_dir().join(format!("bija-test-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let src = root.join("input.bija");
    let exe = root.join(format!("standalone{}", std::env::consts::EXE_SUFFIX));
    let cli = env!("CARGO_BIN_EXE_bija");
    fs::write(&src, include_str!("../examples/scores.bija")).unwrap();
    let build = || {
        Command::new(cli)
            .arg("build")
            .arg(&src)
            .arg("-o")
            .arg(&exe)
            .output()
            .unwrap()
    };
    let result = build();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(!build().status.success());
    fs::remove_file(&src).unwrap();
    let output = Command::new(&exe).current_dir(&root).output().unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, include_bytes!("../examples/scores.out"));
    fs::remove_file(exe).unwrap();
    fs::remove_dir(root).unwrap();
}
#[test]
fn scripts_keep_source_positions() {
    let err = bija::compile_source("let x = 42\nprint(missing)")
        .err()
        .unwrap();
    assert_eq!((err.code, err.line, err.column), ("E_NAME", 2, 7));
}

#[test]
fn entry_point_cannot_silently_discard_failure() {
    for src in [
        "fn main() Result{Int, String}:\n\treturn Err(\"失敗\")\n.",
        "fn main(input Int):\n.",
        "fn main() Int:\n\treturn 1\n.",
    ] {
        assert_eq!(bija::compile_source(src).err().unwrap().code, "E_MAIN");
    }
    let p = bija::compile_source("fn main(n Int = 42):\n\tprint(n)\n.").unwrap();
    let mut out = vec![];
    p.run("main", &[], &mut out).unwrap();
    assert_eq!(out, b"42\n");
}

#[test]
fn system_host_build_checks_profile_and_reports_original_file() {
    let dir = std::env::temp_dir().join(format!("bija-profile-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let src = dir.join("app.bija");
    let module = dir.join("math.bija");
    let exe = dir.join(format!("check{}", std::env::consts::EXE_SUFFIX));
    let build = || {
        Command::new(env!("CARGO_BIN_EXE_bija"))
            .args(["build", "--profile", "system"])
            .arg(&src)
            .arg("-o")
            .arg(&exe)
            .output()
            .unwrap()
    };
    fs::write(&src, "let a List{Int} = []").unwrap();
    let denied = build();
    assert!(!denied.status.success());
    assert!(String::from_utf8_lossy(&denied.stderr).contains("E_SYSTEM"));
    assert!(!exe.exists());
    fs::write(&src, "import math\nprint(math.divide(0))").unwrap();
    fs::write(&module, "pub fn divide(n Int) Int:\n\treturn 3 / n\n.").unwrap();
    let success = build();
    assert!(
        success.status.success(),
        "{}",
        String::from_utf8_lossy(&success.stderr)
    );
    fs::remove_file(src).unwrap();
    fs::remove_file(module).unwrap();
    let out = Command::new(&exe).output().unwrap();
    let message = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2));
    assert!(
        message.starts_with("math.bija:2:") && message.contains("R_ZERO"),
        "{message}"
    );
    fs::remove_file(exe).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[test]
fn native_continuations_and_checked_arithmetic() {
    let source = r#"struct Counter:
	value Int
.
fn advance(n Int!, count Int):
	if count == 0:
		return
	.
	n += 1
	advance(n!, count - 1)
.
fn main(limit Int = 12000):
	var counter = Counter(value = 0)
	advance(counter.value!, limit)
	print(counter.value)
	print(false and limit / (limit - limit) == 0)
	print(9223372036854775807 + counter.value)
.
"#;
    let p = bija::compile_source(source).unwrap();
    let mut expected = Vec::new();
    let e = p.run("main", &[], &mut expected).unwrap_err();
    assert_eq!(e.code, "R_OVERFLOW");
    let exe = std::env::temp_dir().join(format!(
        "bija-native-{}{}",
        std::process::id(),
        std::env::consts::EXE_SUFFIX
    ));
    p.build(&exe).unwrap();
    let output = Command::new(&exe).output().unwrap();
    fs::remove_file(exe).unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(output.stdout, expected);
    assert_eq!(
        String::from_utf8_lossy(&output.stderr).trim_end(),
        e.to_string()
    );
}

#[test]
fn range_specialization_preserves_output_and_failure_sites() {
    let source = r#"struct Point:
	x Int
.
fn score(p Point, i Int) Int:
	return p.x * i
.
fn main():
	let p = Point(x = 3)
	let labels List{String} = ["　東 ", " café "]
	let data List{Int} = [3, 4]
	var total = 0
	for i in 0..100:
		let item = data[i % 2]
		let saved = total
		total += score(p, item)
		total += saved % 3
		total += labels[i % 2].trim().char_count()
		total += "x-${i}-${total}".byte_count()
	.
	print(total)
	for i in 9223372036854775806..9223372036854775807:
		total += i % 3
	.
	print(total)
	for i in 0..100:
		total += data[i]
	.
.
"#;
    let exe = std::env::temp_dir().join(format!(
        "bija-range-{}{}",
        std::process::id(),
        std::env::consts::EXE_SUFFIX
    ));
    for (stmt, code) in [
        ("data[i]", "R_INDEX"),
        ("score(p, 9223372036854775807)", "R_OVERFLOW"),
        ("score(p, 3 / i)", "R_ZERO"),
    ] {
        let src = source.replace("data[i]", stmt);
        let p = bija::compile_source(&src).unwrap();
        let mut expected = vec![];
        let e = p.run("main", &[], &mut expected).unwrap_err();
        assert_eq!(e.code, code);
        p.build(&exe).unwrap();
        let result = Command::new(&exe).output().unwrap();
        fs::remove_file(&exe).unwrap();
        assert_eq!(result.status.code(), Some(2));
        assert_eq!(result.stdout, expected);
        assert_eq!(
            String::from_utf8_lossy(&result.stderr).trim_end(),
            e.to_string()
        );
    }
}
