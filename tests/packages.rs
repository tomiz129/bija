use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

struct Project(PathBuf);
impl Project {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "bija packages {} {}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }
    fn package(&self, dir: &str, name: &str, lib: bool) -> PathBuf {
        let path = self.0.join(dir);
        fs::create_dir(&path).unwrap();
        let mut args = vec!["init", name];
        if lib {
            args.push("--lib");
        }
        ok(&path, &args);
        path
    }
}
impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn run(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_bija"))
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}
fn ok(dir: &Path, args: &[&str]) -> String {
    let out = run(dir, args);
    assert!(
        out.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}
fn reject(dir: &Path, args: &[&str], reason: &str) {
    let out = run(dir, args);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success() && stderr.contains(reason),
        "{args:?}: {stderr}"
    );
}
fn files(dir: &Path) -> [String; 2] {
    ["bija.pkg", "bija.lock"].map(|p| fs::read_to_string(dir.join(p)).unwrap())
}

#[test]
fn diamond_is_resolved_once_and_only_direct_dependencies_are_visible() {
    let temp = Project::new();
    let app = temp.package("app", "demo", false);
    let math = temp.package("math lib", "math", true);
    let twice = temp.package("twice", "twice", true);
    ok(&app, &["lock", "--check"]);
    assert_eq!(ok(&app, &["run"]), "Hello, World!\n");
    ok(&twice, &["add", "../math lib"]);
    fs::write(
        twice.join("src/lib.bija"),
        "import math\npub fn value() Int:\nreturn math.answer() * 2\n.",
    )
    .unwrap();
    ok(&twice, &["check"]);
    reject(&math, &["run"], "library");
    ok(&app, &["add", "../twice"]);
    fs::write(app.join("src/main.bija"),"import twice\nimport math\nfn main():\nprint(twice.value() + math.answer())\nprint(args()[0])\n.").unwrap();
    reject(&app, &["check"], "E_IMPORT");
    ok(&app, &["add", "../math lib"]);
    assert_eq!(files(&app)[1].matches("lib math 0.1.0").count(), 1);
    assert_eq!(
        ok(&app, &["tree"]),
        "demo 0.1.0\n  twice 0.1.0\n    math 0.1.0\n  math 0.1.0\n"
    );
    assert_eq!(ok(&app, &["run", "--", "種"]), "126\n種\n");
    ok(&app, &["check", "src/main.bija"]);
    ok(&app, &["hints", "src/main.bija"]);
    let exe = app.join(format!("demo{}", std::env::consts::EXE_SUFFIX));
    ok(&app, &["build", "-o", exe.to_str().unwrap()]);
    let built = Command::new(&exe).arg("種").output().unwrap();
    assert!(built.status.success());
    assert_eq!(built.stdout, "126\n種\n".as_bytes());
    ok(&app, &["remove", "math"]);
    ok(&app, &["lock", "--check"]);
    reject(&app, &["check"], "E_IMPORT");
}

#[test]
fn failing_edits_preserve_both_files() {
    let temp = Project::new();
    let app = temp.package("app", "demo", false);
    let lib = temp.package("lib", "foo", true);
    ok(&app, &["add", "../lib"]);
    let before = files(&app);
    for (args, reason) in [
        (vec!["add", "../lib"], "duplicate"),
        (vec!["add", "../absent"], "absent"),
        (vec!["remove", "missing"], "no direct"),
        (vec!["init", "new"], "already exists"),
        (vec!["add", "."], "cycle"),
        (vec!["add", lib.to_str().unwrap()], "relative"),
    ] {
        reject(&app, &args, reason);
        assert_eq!(files(&app), before);
    }
    fs::write(lib.join("bija.pkg"), "lib foo 0.1.1\n").unwrap();
    reject(&app, &["check"], "expected foo 0.1.0");
    ok(&app, &["remove", "foo"]);
    ok(&app, &["add", "../lib"]);
    fs::write(app.join("src/foo.bija"), "pub fn local():\n.").unwrap();
    reject(&app, &["check"], "conflicts");
}

#[test]
fn cycles_conflicting_sources_and_stale_graphs_fail_closed() {
    let temp = Project::new();
    let a = temp.package("a", "a", true);
    let b = temp.package("b", "b", true);
    temp.package("c", "c", true);
    temp.package("other", "c", true);
    ok(&a, &["add", "../b"]);
    let before = files(&b);
    reject(&b, &["add", "../a"], "cycle");
    assert_eq!(files(&b), before);
    ok(&b, &["add", "../c"]);
    reject(&a, &["lock", "--check"], "stale");
    reject(&a, &["check"], "stale");
    ok(&a, &["lock"]);
    ok(&a, &["check"]);
    let saved = files(&a);
    reject(&a, &["add", "../other"], "different directories");
    assert_eq!(files(&a), saved);
    fs::write(a.join("bija.lock"), "private data").unwrap();
    reject(&a, &["remove", "b"], "refusing");
    assert_eq!(files(&a), [saved[0].clone(), "private data".into()]);
}

#[test]
fn rejects_invalid_metadata_and_preserves_existing_sources() {
    let temp = Project::new();
    reject(&temp.0, &["init", "Bad-Name"], "lower_case");
    reject(&temp.0, &["init", "if"], "lower_case");
    let app = temp.package("app", "app", false);
    temp.package("other", "other", false);
    reject(&app, &["add", "../other"], "expected a library");
    for text in [
        "",
        "lib bad 1.2",
        "lib bad 01.2.3",
        "app bad 0.1.0\ndep bad",
        "app bad 0.1.0\nrun script",
    ] {
        fs::write(app.join("bija.pkg"), text).unwrap();
        reject(&app, &["tree"], "E_PACKAGE");
    }
    assert_eq!(
        fs::read_to_string(app.join("src/main.bija")).unwrap(),
        "fn main():\n\tprint(\"Hello, World!\")\n.\n"
    );
}

#[test]
fn read_only_manifest_does_not_publish_a_new_lock() {
    let temp = Project::new();
    let app = temp.package("app", "demo", false);
    temp.package("lib", "math", true);
    let path = app.join("bija.pkg");
    let before = files(&app);
    let original = fs::metadata(&path).unwrap().permissions();
    let mut mode = original.clone();
    mode.set_readonly(true);
    fs::set_permissions(&path, mode).unwrap();
    reject(&app, &["add", "../lib"], "read-only");
    fs::set_permissions(path, original).unwrap();
    assert_eq!(files(&app), before);
}
