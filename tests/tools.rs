use bija::{compile_source, format_source};
use std::{fs, process::Command};

#[test]
fn format_preserves_literals_and_comments() {
    let code = "fn sum( a Int,b Int )Int:  \r\n\treturn a+b\r\n.\nfn main():\n\tprint( sum(-2, 4) ) // keep  me\n\tprint(`\n\tx  \n\t y\n\t`)\n\tprint(1 /* nested /* c */ */ +2)\n.";
    let expected = "fn sum(a Int, b Int) Int:\n\treturn a + b\n.\n\nfn main():\n\tprint(sum(-2, 4)) // keep  me\n\tprint(`\n\tx  \n\t y\n\t`)\n\tprint(1 /* nested /* c */ */ + 2)\n.\n";
    assert_eq!(format_source(code).unwrap(), expected);
    assert_eq!(format_source(expected).unwrap(), expected);
    let mut out = vec![];
    compile_source(expected)
        .unwrap()
        .run("main", &[], &mut out)
        .unwrap();
    assert_eq!(out, b"2\nx  \n y\n3\n");
}

#[test]
fn examples_are_stable() {
    for dir in [
        "examples",
        "examples/modules",
        "examples/sales",
        "examples/virt",
    ] {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if matches!(path.extension().and_then(|e| e.to_str()), Some("bija")) {
                let src = fs::read_to_string(&path).unwrap();
                assert_eq!(format_source(&src).unwrap(), src, "{}", path.display());
            }
        }
    }
}

#[test]
fn cli_reports_contracts_and_does_not_modify_source() {
    let path = std::env::temp_dir().join(format!("bija-tools-{}.bija", std::process::id()));
    let src = "pub fn take(a String,b String) &String from b:\n\treturn b\n.\nfn inferred(x String) &String:\n\treturn x\n.";
    fs::write(&path, src).unwrap();
    let invoke = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_bija"))
            .args(args)
            .arg(&path)
            .output()
            .unwrap()
    };
    let out = invoke(&["borrows"]);
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains(":1:8 take  from b"), "{text}");
    assert!(text.contains(":4:4 inferred  from x"), "{text}");
    assert!(!invoke(&["fmt", "--check"]).status.success());
    let out = invoke(&["fmt"]);
    assert!(out.status.success());
    assert_eq!(out.stdout, format_source(src).unwrap().as_bytes());
    assert_eq!(fs::read_to_string(&path).unwrap(), src);
    fs::write(&path, out.stdout).unwrap();
    assert!(invoke(&["fmt", "--check"]).status.success());
    fs::remove_file(path).unwrap();
}
