use bija::{Session, Status, compile_source};

const COUNTER: &str = "struct Counter:
	n Int = 0

	fn get(self) Int:
		return self.n
	.
	fn inc(self!, amount Int = 1) Bool:
		self.n += amount
		return self.n > 0
	.
	fn finish(self#) Int:
		return self.get()
	.
.";
fn run(body: &str) -> String {
    let mut out = vec![];
    let src = format!("{COUNTER}\nfn main():\n\tvar c = Counter()\n\t{body}\n.");
    compile_source(&src)
        .unwrap()
        .run("main", &[], &mut out)
        .unwrap();
    String::from_utf8(out).unwrap()
}
#[test]
fn receiver_modes() {
    assert_eq!(
        run(
            "let ok = c!.inc()\n\tif ok:\n\t\tprint(c.get())\n\t.\n\tprint(c#.finish())\n\tprint(Counter(n = 3).finish())"
        ),
        "1\n1\n3\n"
    );
}
#[test]
fn mutation_reaches_caller() {
    let src = format!(
        "{COUNTER}
struct Panel:
	counter Counter = Counter()
.
fn incr(n Int!):
	n += 1
.
fn change(other Int!, c Counter!):
	c!.inc(2)
	incr(c.n!)
	other += c.n
.
fn pass_through(var c Counter#) Counter:
	c!.inc()
	return c#
.
fn main():
	var a = Panel()
	var b = 5
	change(c = a.counter!, other = b!)
	print(a.counter.get())
	print(b)
	var c = Counter(n = 7)
	let d = pass_through(c#)
	print(d.get())
	c = Counter()
	print(c.get())
."
    );
    let mut out = vec![];
    compile_source(&src)
        .unwrap()
        .run("main", &[], &mut out)
        .unwrap();
    assert_eq!(out, b"3\n8\n8\n0\n");
}
#[test]
fn invalid_borrows_and_moves() {
    for (body, code) in [
        ("c!.get()", "E_PASS"),
        ("c.inc()", "E_PASS"),
        ("c.finish()", "E_MOVE"),
        ("if c!.inc() and flag:\n\t\tprint(1)\n\t.", "E_CONDITION"),
        (
            "when:\n\t\tflag or c!.inc():\n\t\t\tprint(1)\n\t.",
            "E_CONDITION",
        ),
        ("for c!.inc() or flag:\n\t.", "E_CONDITION"),
        ("c!.inc(c.get())", "E_BORROW"),
        ("let a = Counter()\n\ta!.inc()", "E_BORROW"),
        ("let d = c#\n\tprint(c.get())", "E_MOVED"),
        ("let d = c#\n\tc.n = 3", "E_MOVED"),
        ("if flag:\n\t\tlet d = c#\n\t.\n\tprint(c.get())", "E_MOVED"),
        ("for flag:\n\t\tlet d = c#\n\t.", "E_MOVED"),
        ("both(c,c!)", "E_BORROW"),
        ("both(c!,c)", "E_PASS"),
        ("let b = flag\n\tlet y = b#", "E_MOVE"),
    ] {
        let src = format!(
            "{COUNTER}\nfn both(a Counter,b Counter!):\n.\nfn f(flag Bool):\n\tvar c = Counter()\n\t{body}\n."
        );
        assert_eq!(compile_source(&src).err().unwrap().code, code, "{body}");
    }
}
#[test]
fn invalid_signatures() {
    for src in [
        "struct S:\n\tfn foo():\n\t.\n.",
        "struct S:\n\tx Int\n\tfn x(self):\n\t.\n.",
        "struct S:\n\tfn foo(self):\n\t.\n\tx Int\n.",
        "struct S:\n\tx Int\n\tfn foo(self):\n\t\tself.x = 0\n\t.\n.",
        "fn f(x Int! = 1):\n.",
    ] {
        assert!(compile_source(src).is_err(), "{src}");
    }
}
#[test]
fn repl_moves_and_rollback() {
    let s = &mut Session::default();
    let mut eval = |line: &str| s.submit(line, Vec::new());
    eval(COUNTER).unwrap();
    eval("var c = Counter(n = 1)").unwrap();
    assert_eq!(
        eval("c!.inc(9223372036854775807)").unwrap_err().code,
        "R_OVERFLOW"
    );
    assert_eq!(eval("c.get()").unwrap(), Status::Display("1".into()));
    assert_eq!(
        eval("c#.finish() + 9223372036854775807").unwrap_err().code,
        "R_OVERFLOW"
    );
    eval("let d = c#").unwrap();
    assert_eq!(eval("c").unwrap_err().code, "E_MOVED");
    assert_eq!(eval("d.get()").unwrap(), Status::Display("1".into()));
    eval("c = Counter()").unwrap();
    eval("c!.inc()").unwrap();
    assert_eq!(eval("c.get()").unwrap(), Status::Display("1".into()));
}
