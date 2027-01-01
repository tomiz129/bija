// Full, opt-in parity test. Each invocation builds a fresh executable so
// running this for every example in the default test suite would be slow.
use std::{
    fs,
    path::Path,
    process::{Command, Stdio},
};

fn run(command: &mut Command, input: Option<&Path>, expected: &[u8]) {
    let stdin = input
        .map(|p| Stdio::from(fs::File::open(p).unwrap()))
        .unwrap_or_else(Stdio::null);
    let output = command.stdin(stdin).output().unwrap();
    assert!(
        output.status.success(),
        "{command:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stdout, expected, "{command:?}");
    assert!(
        output.stderr.is_empty(),
        "{command:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
#[ignore = "全サンプルの実行ファイルを作成し、出力を照合する"]
fn examples_agree_with_build() {
    let cli = env!("CARGO_BIN_EXE_bija");
    let mut examples = fs::read_dir("examples")
        .unwrap()
        .map(|f| f.unwrap().path())
        .filter(|f| matches!(f.extension().and_then(|s| s.to_str()), Some("bija")))
        .collect::<Vec<_>>();
    examples.sort();
    let dir = std::env::temp_dir().join(format!("bija-parity-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let exe = dir.join(format!("example{}", std::env::consts::EXE_SUFFIX));
    let verify = |src: &Path, input: Option<&Path>, expected: &[u8], system: bool| {
        let profile = if system { "system" } else { "application" };
        run(
            Command::new(cli)
                .args(["run", "--profile", profile])
                .arg(src),
            input,
            expected,
        );
        run(
            Command::new(cli)
                .args(["build", "--profile", profile])
                .arg(src)
                .arg("-o")
                .arg(&exe),
            None,
            b"",
        );
        run(Command::new(&exe).current_dir(&dir), input, expected);
        fs::remove_file(&exe).unwrap();
        println!("{} ({profile})", src.display());
    };
    verify(Path::new("examples/virt/uart.bija"), None, b"Atrue\n", true);
    for path in &examples {
        let expected = fs::read(path.with_extension("out")).unwrap();
        verify(path, None, &expected, false);
        if matches!(
            path.file_stem().unwrap().to_str(),
            Some("bytes" | "slices" | "divide")
        ) {
            verify(path, None, &expected, true);
        }
    }
    verify(
        Path::new("examples/modules/main.bija"),
        None,
        b"25\n",
        false,
    );
    verify(
        Path::new("examples/sales/main.bija"),
        Some(Path::new("examples/sales/sales.csv")),
        "合計 140\n".as_bytes(),
        false,
    );
    fs::remove_dir(dir).unwrap();
}
