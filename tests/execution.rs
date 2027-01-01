use std::{fs, process::Command};

fn check_both(tag: &str, src: &str, expected: &str, failure: &str) {
    let dir = std::env::temp_dir().join(format!("bija-{tag}-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let file = dir.join("test.bija");
    let exe = dir.join(format!("test{}", std::env::consts::EXE_SUFFIX));
    fs::write(&file, src).unwrap();
    let cli = env!("CARGO_BIN_EXE_bija");
    let build = Command::new(cli)
        .arg("build")
        .arg(&file)
        .arg("-o")
        .arg(&exe)
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    for out in [
        Command::new(cli).arg("run").arg(&file).output().unwrap(),
        Command::new(&exe).output().unwrap(),
    ] {
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{err}");
        if tag == "range-bounds" {
            assert!(err.contains("R_INDEX"), "{err}");
        }
        if failure == "R_STACK" {
            assert!(err.contains("test.bija:5:"), "{err}");
        }
        assert!(err.contains(failure), "{err}");
        assert_eq!(out.stdout, expected.as_bytes());
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn recursion_limit_counts_active_frames_only() {
    check_both(
        "depth",
        "fn count(n Int) Int:
	if n == 0:
		return 1
	.
	return 1 + count(n - 1)
.
fn main():
	print(count(16382))
	print(count(16382))
	print(count(-1))
.",
        "16383\n16383\n",
        "R_STACK",
    );
}

#[test]
fn indexed_field_update_checks_index_once_and_preserves_neighbors() {
    check_both(
        "fields",
        "struct Point:
	x Int
	y Int
.
struct Row:
	point Point
.
fn index() Int:
	print(42)
	return 0
.
fn main():
	var a List{Row} = [Row(point = Point(x = 1, y = 2)), Row(point = Point(x = 3, y = 4))]
	a[index()].point.x = 5
	print(a[0].point.x)
	print(a[0].point.y)
	print(a[1].point.x)
	let part = !a.slice(1, 1)
	part[0].point.x = 7
	print(a[1].point.x)
	a[2].point.x = 0
.",
        "42\n5\n2\n3\n7\n",
        "R_INDEX",
    );
}

#[test]
fn indexed_field_assignment_reuses_type_and_borrow_checks() {
    let base = "struct Item:\n\tx Int\n.\nfn main():\n\tvar a = [Item(x = 1)]\n\ta[0].x = 5\n\tprint(a[0].x)\n.";
    let mut out = vec![];
    bija::compile_source(base)
        .unwrap()
        .run("main", &[], &mut out)
        .unwrap();
    assert_eq!(out, b"5\n");
    for (old, new, code) in [
        ("var a", "let a", "E_BORROW"),
        (".x = 5", ".missing = 5", "E_FIELD"),
        (".x = 5", ".x = true", "E_TYPE"),
        ("[0].x =", "[1].x =", "E_INDEX"),
        (
            "a[0].x = 5",
            "let part = &a.slice(0, 1)\n\ta[0].x = 5\n\tprint(part[0].x)",
            "E_BORROW",
        ),
    ] {
        assert_eq!(
            bija::compile_source(&base.replace(old, new))
                .err()
                .unwrap()
                .code,
            code,
            "{new}"
        );
    }
}

#[test]
fn recursive_arithmetic_retains_checked_operations() {
    check_both(
        "factorial",
        "fn fact(n Int) Int:
	if n <= 1:
		return 1
	.
	return n * fact(n - 1)
.
fn main():
	print(fact(10))
	print(fact(21))
.",
        "3628800\n",
        "R_OVERFLOW",
    );
}

#[test]
fn mutual_recursion_reports_call_site() {
    check_both(
        "mutual",
        "fn a(n Int) Int:
	if n == 0:
		return 42
	.
	return b(n - 1)
.
fn b(n Int) Int:
	return a(n)
.
fn main():
	print(a(7000))
	print(a(-1))
.",
        "42\n",
        "R_STACK",
    );
}

#[test]
fn optimized_integer_ranges_keep_safety_checks() {
    let src = "let data List{Int} = [3, 5]\nvar total = 0\nfor i in 0..1:\n\ttotal += data[i % 2]\n.\nprint(total)\nfor i in 0..2:\n\ttotal += data[i]\n.";
    check_both("range-bounds", src, "8\n", "test.bija:8:");
    check_both(
        "range-zero",
        &src.replace("data[i]", "i % (2 - i)"),
        "8\n",
        "R_ZERO",
    );
    check_both(
        "range-overflow",
        &src.replace("data[i]", "9223372036854775807"),
        "8\n",
        "R_OVERFLOW",
    );
}

#[test]
fn compound_fields_read_before_rhs_on_lists_arrays_and_slices() {
    let src = "struct Point:
	x Int
	y Int
.
fn index() Int:
	print(1)
	return 0
.
fn delta() Int:
	print(2)
	return 3
.
fn main():
	var a List{Point} = [Point(x = 1, y = 99)]
	var b = [Point(x = 4, y = 88)]
	a[0].x = 5
	a[index()].x += delta()
	b[0].x *= a[0].x
	b[0].x -= 2
	b[0].x /= 3
	let part = !b.slice(0, 1)
	part[0].x %= 6
	print(a[0].x)
	print(a[0].y)
	print(b[0].x)
	var i = 1
	b[i].x += delta()
.";
    check_both("compound", src, "1\n2\n8\n99\n4\n", "R_INDEX");
}

#[test]
fn compound_fields_reject_live_loans_and_wrong_types() {
    for ty in ["List{Point}", "Array{Point, 1}"] {
        for (body, code) in [
            ("for p in a:\n\t\ta[0].x += 1\n\t.", "E_BORROW"),
            (
                "let view = &a.slice(0, 1)\n\ta[0].x += 1\n\tprint(view[0].x)",
                "E_BORROW",
            ),
            ("a[0].x += true", "E_TYPE"),
            ("a[0].x /= 0", "E_ZERO"),
        ] {
            let src = format!(
                "struct Point:\n\tx Int\n.\nfn main():\n\tvar a {ty} = [Point(x = 2)]\n\t{body}\n."
            );
            assert_eq!(
                bija::compile_source(&src).err().unwrap().code,
                code,
                "{src}"
            );
        }
    }
}

#[test]
fn branching_recursion_checks_depth_near_expanded_leaves() {
    check_both(
        "branch-depth",
        "fn branch(n Int) Int:
	if n <= 2:
		return n
	.
	return branch(n - 1) - branch(n - 3)
.
fn main():
	print(branch(7))
	print(branch(16386))
.",
        "-4\n",
        "R_STACK",
    );
}

#[test]
fn expanded_leaves_check_overflow() {
    check_both(
        "branch-overflow",
        "fn branch(n Int) Int:
	if n <= 1:
		return n
	.
	return branch(n - 1) + branch(n - 2) * 9223372036854775807
.
fn main():
	print(branch(2))
	print(branch(3))
.",
        "1\n",
        "R_OVERFLOW",
    );
}
