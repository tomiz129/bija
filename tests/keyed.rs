use bija::{Profile, Session, Status, compile_source, compile_with_profile};

fn output(src: &str) -> String {
    let mut out = vec![];
    compile_source(src)
        .unwrap()
        .run("main", &[], &mut out)
        .unwrap();
    String::from_utf8(out).unwrap()
}
#[test]
fn map_insert_update_remove_and_access() {
    let src = r#"fn main():
	var scores Map{String, Int} = ["a" = 1, "b" = 2]
	print(scores!.add("a", 100))
	print(scores["a"])
	print(scores!.add(value = 4, key = "d"))
	print(scores.contains("d"))
	scores["d"] = 5
	print(scores["d"])
	print(scores!.remove("d"))
	print(scores!.remove("d"))
	print(scores.length())
.
"#;
    assert_eq!(output(src), "false\n1\ntrue\ntrue\n5\ntrue\nfalse\n2\n");
    assert_eq!(
        output(include_str!("../examples/grades.bija")),
        include_str!("../examples/grades.out")
    );
}
#[test]
fn set_algebra_and_inference() {
    let src = r#"fn size{T Equatable}(values Set{T}) Int:
	return values.length()
.
fn main():
	var a Set{Int} = [10, 20]
	let b Set{Int} = [20, 30]
	print(size(a.union(b)))
	print(a.intersection(b).contains(20))
	print(a.difference(b).contains(30))
	print(a!.add(20))
	print(a!.remove(10))
	print(a.length())
.
"#;
    assert_eq!(output(src), "3\ntrue\nfalse\nfalse\ntrue\n1\n");
}
#[test]
fn keyed_failures_and_rollback() {
    for (src, code) in [
        ("var a Set{Int} = [1, 1]", "E_DUP"),
        ("let a Map{Int, Int} = [2 = 7, 2 = 1]", "E_DUP"),
        ("let a Map{Int, Int} = [1]", "E_TYPE"),
        ("var a Set{Int} = []\nprint(a[0])", "E_INDEX"),
        (
            "var a Set{Int} = []\nif true and a!.add(1):\n\tprint(1)\n.",
            "E_CONDITION",
        ),
        (
            "var a Set{Int} = [2]\nfor i in a:\n\ta!.remove(i)\n.",
            "E_BORROW",
        ),
        (
            "var a Map{Int, String} = [0 = \"x\"]\nlet r = a.get(0)\na!.remove(0)\nmatch r:\n\tSome(v):\n\t\tprint(v)\n\tNone:\n\t\tprint(0)\n.",
            "E_BORROW",
        ),
    ] {
        assert_eq!(compile_source(src).err().unwrap().code, code, "{src}");
    }
    let mut s = Session::default();
    s.submit("var m Map{Int, Int} = [1 = 7]", vec![]).unwrap();
    for src in ["m[2] = 1", "m[2]"] {
        assert_eq!(s.submit(src, vec![]).unwrap_err().code, "R_KEY");
    }
    assert_eq!(
        s.submit("m", vec![]).unwrap(),
        Status::Display("[1 = 7]".into())
    );
    assert_eq!(
        compile_with_profile("let s Set{Bool} = []", Profile::System)
            .err()
            .unwrap()
            .code,
        "E_SYSTEM"
    );
}
#[test]
fn map_iteration_reads_keys_and_locks_the_collection() {
    let code = r#"var costs Map{String, Int} = ["a" = 4, "b" = 5]
var sum = 0
for key in costs:
	sum += costs[key]
.
print(sum)"#;
    assert_eq!(output(code), "9\n");
    for stmt in ["costs!.remove(key)", "costs[key] = 0"] {
        assert_eq!(
            compile_source(&code.replace("sum += costs[key]", stmt))
                .err()
                .unwrap()
                .code,
            "E_BORROW"
        );
    }
}

#[test]
fn mutating_conditions_update_the_owner_once_per_test() {
    assert_eq!(
        output(
            r#"var ids Set{Int} = []
if ids!.add(40):
	print(1)
.
when:
	false and ids.contains(40):
		print(0)
	not ids!.add(40):
		print(2)
.
for ids!.remove(40):
	print(3)
.
print(ids.length())
"#
        ),
        "1\n2\n3\n0\n"
    );
}

#[test]
fn short_circuit_operators_anywhere_in_a_mutating_condition_are_rejected() {
    let prefix = "fn bump(n Int!, ok Bool = true) Bool:\n\tn += 1\n\treturn ok\n.\nfn main():\n\tvar n = 0\n";
    for expr in [
        "false and bump(n!)",
        "true or (bump(n!))",
        "not bump(n!) and true",
        "bump(n!, true or false)",
        "(n! |> bump) or false",
        r#""${bump(n!)}" == "true" or false"#,
    ] {
        let src = format!("{prefix}\tif {expr}:\n\t\tprint(n)\n\t.\n.");
        assert_eq!(
            compile_source(&src).err().unwrap().code,
            "E_CONDITION",
            "{expr}"
        );
    }
    assert_eq!(
        output(&format!("{prefix}\tif n! |> bump:\n\t\tprint(n)\n\t.\n.")),
        "1\n"
    );
}
