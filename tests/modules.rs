use std::{fs, process::Command};
#[test]
fn qualified_imports_and_diagnostics() {
    let dir = std::env::temp_dir().join(format!("bija-modules-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let write = |name: &str, src: &str| fs::write(dir.join(format!("{name}.bija")), src).unwrap();
    let run = |src: &str| {
        write("app", src);
        Command::new(env!("CARGO_BIN_EXE_bija"))
            .current_dir(&dir)
            .args(["run", "app.bija"])
            .output()
            .unwrap()
    };
    write(
        "base",
        "fn private(n Int) Int:\n\treturn n + 1\n.\npub fn inc(x Int) Int:\n\treturn private(x)\n.",
    );
    write("labels", "pub fn inc named(n Int) Int:\n\treturn n + 1\n.");
    assert_eq!(
        run("import labels\nprint(labels.inc(n = 3))").stdout,
        b"4\n"
    );
    for name in ["left", "right"] {
        write(
            name,
            "import base\npub fn number(n Int) Int:\n\treturn base.inc(n)\n.",
        );
    }
    let output = run("import left\nimport right\nprint(left.number(1) + right.number(n = 2))");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stdout, b"5\n");
    for (src, err) in [
        ("import labels\nlabels.inc(3)", "E_NAMED"),
        ("import base\nbase.private(1)", "E_PRIVATE"),
        ("import left\nbase.inc(1)", "E_NAME"),
        ("import base\ninc(1)", "E_NAME"),
        ("import absent\nprint(1)", "E_IMPORT"),
        ("import base\nimport base\nprint(1)", "E_DUP"),
        ("import ../base\nprint(1)", "E_IMPORT"),
        ("import base\nbase.inc(false)", "E_TYPE"),
    ] {
        let output = run(src);
        assert!(!output.status.success());
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(err),
            "{src} {:?}",
            output.stderr
        );
    }
    write("base", "import left\npub fn inc(n Int) Int:\n\treturn n\n.");
    assert!(String::from_utf8_lossy(&run("import left\nprint(0)").stderr).contains("E_CYCLE"));
    write("base", "pub fn inc(n Int) Int:\n\treturn missing\n.");
    assert!(String::from_utf8_lossy(&run("import left\nprint(0)").stderr).contains("base.bija:2:"));
    write("base", "pub fn inc(n Int) Int:\n\treturn 5 / n\n.");
    assert!(
        String::from_utf8_lossy(&run("import left\nprint(left.number(0))").stderr)
            .contains("base.bija:2:")
    );
    for name in ["base", "left", "right", "app", "labels"] {
        fs::remove_file(dir.join(format!("{name}.bija"))).unwrap();
    }
    fs::remove_dir(dir).unwrap();
}
#[test]
fn compiled_imports_are_self_contained() {
    let exe = std::env::temp_dir().join(format!(
        "bija-geometry-{}{}",
        std::process::id(),
        std::env::consts::EXE_SUFFIX
    ));
    let status = Command::new(env!("CARGO_BIN_EXE_bija"))
        .args(["build", "examples/modules/main.bija", "-o"])
        .arg(&exe)
        .status()
        .unwrap();
    assert!(status.success());
    let output = Command::new(&exe)
        .current_dir(std::env::temp_dir())
        .output()
        .unwrap();
    assert_eq!(output.stdout, b"25\n");
    fs::remove_file(exe).unwrap();
}
#[test]
fn imported_borrow_contract() {
    let dir = std::env::temp_dir().join(format!("bija-borrow-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let lib = dir.join("names.bija");
    let entry = dir.join("main.bija");
    fs::write(
        &lib,
        "pub fn first(a String, b String) String& from a:\n\treturn a\n.",
    )
    .unwrap();
    for (name, ok) in [("b", true), ("a", false)] {
        fs::write(&entry,format!("import names\nvar a String = \"left\"\nvar b String = \"right\"\nlet part = names.first(a,b)\n{name} = \"new\"\nprint(part)")).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_bija"))
            .arg("run")
            .arg(&entry)
            .output()
            .unwrap();
        assert_eq!(
            out.status.success(),
            ok,
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        if ok {
            assert_eq!(out.stdout, b"left\n");
        } else {
            assert!(String::from_utf8_lossy(&out.stderr).contains("E_BORROW"));
        }
    }
    fs::remove_file(lib).unwrap();
    fs::remove_file(entry).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[test]
fn public_records_have_nominal_identity_and_private_state() {
    use bija::{Profile, Sources};
    let dir = std::env::temp_dir().join(format!("bija-types-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("main.bija");
    let compile = |source: &str| {
        fs::write(&path, source).unwrap();
        Sources::default().compile(&path, Profile::Application)
    };
    let lib = r#"pub struct Point:
	pub x Int
.
struct State:
	value Int
.
pub struct Account:
	pub id Int
	state State
	pub fn increase(self!, delta Int = 1):
		self.state.value += delta
	.
	fn hidden(self) Int:
		return self.state.value
	.
	pub fn value(self) Int:
		return self.hidden()
	.
	pub fn finish(self#) Int:
		return self.id
	.
.
pub enum Event:
	Empty
	Change(amount Int)
.
pub fn create() Account:
	return Account(id = 7, state = State(value = 4))
.
pub fn read(p Point) Int:
	return p.x
.
pub fn find() Option{Point}:
	return Some(Point(x = 5))
.
"#;
    for name in ["left", "right"] {
        fs::write(dir.join(format!("{name}.bija")), lib).unwrap();
    }
    let good = r#"import left
import right
struct Point:
	x Int
.
fn main():
	let p left.Point = left.Point(x = 2)
	var a = right.create()
	let found Option{left.Point} = left.find()
	print(left.read(p) + a.id)
	let empty left.Event = left.Event.Empty
	let event left.Event = left.Event.Change(3)
	match event:
		left.Event.Empty:
			return
		left.Event.Change(n):
			a!.increase(n)
	.
	print(a.value())
	print(a#.finish())
.
"#;
    let mut output = vec![];
    compile(good)
        .unwrap()
        .run("main", &[], &mut output)
        .unwrap();
    assert_eq!(output, b"9\n7\n7\n");
    for (from, to, err) in [
        ("a.id", "a.state.value", "E_PRIVATE"),
        ("a.value()", "a.hidden()", "E_METHOD"),
        ("a!.increase", "a.increase", "E_PASS"),
        ("left.Event.Empty:", "right.Event.Empty:", "E_PATTERN"),
        ("left.Event.Empty\n", "right.Event.Empty\n", "E_TYPE"),
        ("right.create()", "right.Account(id = 2)", "E_PRIVATE"),
        ("left.read(p)", "right.read(p)", "E_TYPE"),
        ("left.Point(x = 2)", "Point(x = 2)", "E_TYPE"),
        ("left.Point =", "left.State =", "E_PRIVATE"),
        ("left.find()", "right.find()", "E_TYPE"),
    ] {
        assert_eq!(
            compile(&good.replace(from, to)).err().unwrap().code,
            err,
            "{to}"
        );
    }
    fs::write(
        dir.join("left.bija"),
        format!("{lib}pub fn leak() Option{{State}}:\n\treturn None\n."),
    )
    .unwrap();
    assert_eq!(compile(good).err().unwrap().code, "E_PRIVATE");
    for leak in [
        "pub enum Bad:\n\tExpose(state State)\n.",
        "struct Hidden:\n\tpub fn get(self) Int:\n\t\treturn 1\n\t.\n.",
    ] {
        fs::write(dir.join("left.bija"), format!("{lib}{leak}")).unwrap();
        assert_eq!(compile(good).err().unwrap().code, "E_PRIVATE");
    }
    for name in ["left", "right", "main"] {
        fs::remove_file(dir.join(format!("{name}.bija"))).unwrap();
    }
    fs::remove_dir(dir).unwrap();
}

#[test]
fn public_templates_resolve_helpers_at_definition_and_check_calls_at_use() {
    use bija::{Profile, Sources};
    let dir = std::env::temp_dir().join(format!("bija-public-generic-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    fs::write(
        dir.join("lib.bija"),
        r#"fn private(n Int) Int:
	return n + 1
.
pub fn id{T}(x T#) T:
	return x#
.
pub fn inc{T Integer}(x T) Int:
	return private(x as Int)
.
fn hidden{T}(x T):
	print(x)
.
"#,
    )
    .unwrap();
    fs::write(
        dir.join("helper.bija"),
        "import lib\npub fn get() Bool:\n\treturn lib.id(true)\n.",
    )
    .unwrap();
    let path = dir.join("app.bija");
    let compile = |body: &str| {
        fs::write(&path, format!("import lib\nimport helper\n{body}")).unwrap();
        Sources::default().compile(&path, Profile::Application)
    };
    let p = compile(
        r#"fn private(n Int) Int:
	return 0
.
fn main():
	let x String = "go"
	print(lib.id(x#))
	print(lib.inc{U8}(4))
	print(lib.id(x = lib.id(3)))
	print(helper.get())
.
"#,
    )
    .unwrap();
    let mut out = vec![];
    p.run("main", &[], &mut out).unwrap();
    assert_eq!(out, b"go\n5\n3\ntrue\n");
    for (src, code) in [
        ("lib.inc(true)", "E_CONSTRAINT"),
        ("lib.id{Bool}(1)", "E_TYPE"),
        ("lib.id{Int, Int}(1)", "E_GENERIC"),
        ("lib.hidden{Int}(1)", "E_PRIVATE"),
        ("let x String = \"x\"\nlib.id(x#)\nprint(x)", "E_MOVED"),
        (
            "struct Item:\n\tn Int\n.\nfn main():\n\tlib.id(Item(n = 1))\n.",
            "E_GENERIC",
        ),
    ] {
        let e = compile(src)
            .err()
            .unwrap_or_else(|| panic!("accepted {src}"));
        assert_eq!(e.code, code, "{src}: {e}");
    }
    for n in ["app", "helper", "lib"] {
        fs::remove_file(dir.join(format!("{n}.bija"))).unwrap();
    }
    fs::remove_dir(dir).unwrap();
}
