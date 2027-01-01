use bija::compile_source;

const PRE: &str = "struct Point:
	x Int
	y Int
	fn add(self!, n Int):
		self.x += n
	.
.
struct Pair:
	p Point
	q Point
.
fn inc(a Int!, b Int):
	a += b
.
fn swap(a Int!, b Int!):
	let temp = a
	a = b
	b = temp
.
fn read_first(a Int, b Int!):
	b += a
.
fn whole(a Point!, b Int):
	a.x += b
.
fn main():
	var g = Pair(p = Point(x = 1, y = 2), q = Point(x = 3, y = 4))
	";

#[test]
fn writes_to_siblings_are_not_lost() {
    let src = format!(
        "{PRE}inc(g.p.x!, g.p.y)
	swap(g.p.x!, g.q.y!)
	read_first(g.p.x, g.p.y!)
	g.q!.add(g.p.y)
	print(g.p.x)
	print(g.q.y)
	print(g.q.x)
."
    );
    let p = compile_source(&src).unwrap();
    let mut out = vec![];
    p.run("main", &[], &mut out).unwrap();
    assert_eq!(out, b"4\n3\n9\n");
    let exe = std::env::temp_dir().join(format!(
        "fields-{}{}",
        std::process::id(),
        std::env::consts::EXE_SUFFIX
    ));
    p.build(&exe).unwrap();
    let result = std::process::Command::new(&exe).output().unwrap();
    std::fs::remove_file(exe).unwrap();
    assert!(result.status.success());
    assert_eq!(result.stdout, out);
}

#[test]
fn parents_methods_and_indices_still_conflict() {
    for call in [
        "inc(g.p.x!,g.p.x)",
        "swap(g.q.x!,g.q.x!)",
        "read_first(g.p.x,g.p.x!)",
        "whole(g.p!,g.p.y)",
        "g.p!.add(g.p.y)",
        "var a = [1, 2]\n\tinc(a[0]!,a[1])",
    ] {
        assert_eq!(
            compile_source(&format!("{PRE}{call}\n."))
                .err()
                .expect(call)
                .code,
            "E_BORROW",
            "{call}"
        );
    }
}

#[test]
fn borrowed_field_remains_live_across_sibling_update() {
    let src = "struct Names:\n\ta String\n\tb String\n.\nfn main():\n\tvar names = Names(a = String(\"A\"), b = String(\"B\"))\n\tlet view = names.a.trim()\n\tnames.b = String(\"C\")\n\tprint(view)\n.";
    compile_source(src).unwrap();
    assert_eq!(
        compile_source(&src.replace("names.b =", "names.a ="))
            .err()
            .unwrap()
            .code,
        "E_BORROW"
    );
}
