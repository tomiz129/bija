use bija::{Session, compile_source};
fn reject(src: &str, code: &str) {
    let e = compile_source(src)
        .err()
        .unwrap_or_else(|| panic!("accepted {src}"));
    assert_eq!(e.code, code, "{src}\n{e}");
}
#[test]
fn declared_contracts_are_checked_on_all_paths() {
    for (src, code) in [
        (
            "pub fn first(a String, b String) String&:\n\treturn a\n.",
            "E_FROM",
        ),
        (
            "pub fn first(a String, b String) String& from a:\n\tif a == b:\n\t\treturn a\n\t.\n\treturn b\n.",
            "E_FROM",
        ),
        (
            "fn bad(a String) String& from missing:\n\treturn a\n.",
            "E_FROM",
        ),
        (
            "fn bad(a String) String& from a, a:\n\treturn a\n.",
            "E_FROM",
        ),
        ("fn bad(a Int) Int from a:\n\treturn a\n.", "E_FROM"),
        ("fn bad(a String#) String&:\n\treturn a\n.", "E_LIFETIME"),
        (
            "fn bad() String&:\n\tlet temp String = \"x\"\n\treturn temp\n.",
            "E_LIFETIME",
        ),
        ("fn bad() String&:\n\treturn String(\"x\")\n.", "E_LIFETIME"),
        (
            "fn looped(a String) String&:\n\treturn looped(a)\n.",
            "E_INFER_FROM",
        ),
    ] {
        reject(src, code);
    }
    compile_source("pub fn first(a String) String&:\n\treturn a\n.").unwrap();
    compile_source("fn looped(a String) String& from a:\n\treturn looped(a)\n.").unwrap();
}
#[test]
fn forwarding_tracks_only_the_actual_owner() {
    let source = r#"fn main():
	var a String = "left"
	var b String = "right"
	let part = relay(b = b, a = a)
	b = "other"
	print(part)
.
fn relay(a String, b String) String&:
	return first(a, b)
.
fn first(x String, y String) String&:
	return x.trim()
."#;
    let mut out = vec![];
    compile_source(source)
        .unwrap()
        .run("main", &[], &mut out)
        .unwrap();
    assert_eq!(out, b"left\n");
    reject(
        &source.replace("b = \"other\"", "a = \"other\""),
        "E_BORROW",
    );
    reject(&source.replace("b = \"other\"", "let x = a#"), "E_MOVE");
    reject(
        &source.replace(
            "first(x String, y String) String&:",
            "first(x String, y String) String& from x, y:",
        ),
        "E_BORROW",
    );
}
#[test]
fn borrowed_struct_and_method() {
    let src = r#"struct User:
	name String
	fn label(self) String&:
		return self.name
	.
.
fn view(user User) User&:
	return user
.
fn main():
	var person = User(name = "雪")
	let borrowed = view(person)
	print(borrowed.name)
	let label = borrowed.label()
	print(label)
."#;
    let mut out = vec![];
    compile_source(src)
        .unwrap()
        .run("main", &[], &mut out)
        .unwrap();
    assert_eq!(out, "雪\n雪\n".as_bytes());
    reject(
        &src.replace("print(label)", "person.name = \"別名\"\n\tprint(label)"),
        "E_BORROW",
    );
    reject(
        &src.replace("print(label)", "let copied User = borrowed"),
        "E_TYPE",
    );
    reject(
        &src.replace("view(person)", "view(User(name = \"x\"))"),
        "E_LIFETIME",
    );
}
#[test]
fn prompt_keeps_borrows_across_slot_reordering() {
    let mut s = Session::default();
    for line in [
        "fn view(x String) String&:\n\treturn x\n.",
        "var title String = \"text\"",
        "let borrowed = view(title)",
        "let n = 1",
        "let m = 2",
    ] {
        s.submit(line, Vec::new()).unwrap();
    }
    assert_eq!(
        s.submit("title = \"new\"", Vec::new()).unwrap_err().code,
        "E_BORROW"
    );
}
#[test]
fn option_and_transitive_calls_keep_the_source() {
    let src = "fn head(s String) Option{String&}:\n\treturn s.at(0)\n.\nfn main():\n\tvar x String = \"空\"\n\tlet part = head(x)\n\tx = \"青\"\n\tmatch part:\n\t\tSome(v):\n\t\t\tprint(v)\n\t\tNone:\n\t\t\tprint(0)\n\t.\n.";
    reject(src, "E_BORROW");
    reject(
        "fn bad() Option{String&}:\n\tlet x String = \"a\"\n\treturn x.at(0)\n.",
        "E_LIFETIME",
    );
    reject(
        "pub fn bad(a String, b String) Option{String&}:\n\treturn b.at(0)\n.",
        "E_FROM",
    );
    reject(
        "fn pick(a String) String&:\n\treturn a\n.\nfn main():\n\tvar a String = \"s\"\n\tlet b = pick(a)\n\ta = \"t\"\n\tprint(b)\n.",
        "E_BORROW",
    );
}
#[test]
fn constructors_do_not_hide_borrow_origins() {
    let src = "fn find(s String) Option{String&}:\n\treturn Some(s)\n.\nfn main():\n\tvar text String = \"test\"\n\tlet found = find(text)\n\ttext = \"changed\"\n\tmatch found:\n\t\tSome(v):\n\t\t\tprint(v)\n\t\tNone:\n\t\t\tprint(0)\n\t.\n.";
    reject(src, "E_BORROW");
    reject(
        "fn bad() Option{String&}:\n\tlet x String = \"a\"\n\treturn Some(x)\n.",
        "E_LIFETIME",
    );
    compile_source("fn fail() Result{String&, Int}:\n\treturn Err(1)\n.").unwrap();
}

#[test]
fn last_use_follows_control_flow() {
    let program = |body: &str| {
        format!(
            "fn read(s String) String&:\n\treturn s\n.\nfn edit(s String!):\n\ts = \"changed\"\n.\nfn f(flag Bool):\n\tvar s String = \"a\"\n\tlet r = read(s)\n\t{}\n.",
            body.replace('\n', "\n\t")
        )
    };
    for body in [
        "print(r)\ns = \"b\"",
        "print(r)\nedit(s!)",
        "print(r)\nlet end = s#",
        "s = String(r)",
        "when:\n\tflag:\n\t\tprint(r)\n\tdefault:\n\t\ts = \"b\"\n.",
        "for flag:\n\tprint(r)\n\tedit(s!)\n\tbreak\n.",
        "for flag:\n\tlet t = read(s)\n\tprint(t)\n\tedit(s!)\n.",
        "if flag:\n\ts = \"b\"\n\treturn\n.\nprint(r)",
    ] {
        compile_source(&program(body)).unwrap_or_else(|e| panic!("{body}: {e}"));
    }
    for body in [
        "edit(s!)\nprint(r)",
        "for flag:\n\tprint(r)\n\tedit(s!)\n.",
        "if flag:\n\ts = \"b\"\n.\nprint(r)",
        "let another = r\nprint(r)\nedit(s!)\nprint(another)",
        "let another = read(s)\nprint(r)\ns = \"b\"\nprint(another)",
        "if flag:\n\tlet other = 1\n\ts = \"b\"\n.\nprint(r)",
    ] {
        reject(&program(body), "E_BORROW");
    }
}

#[test]
fn nested_fields_and_all_variant_payloads_keep_their_owners() {
    let src = r#"struct Record:
	id Int
	label Option{String&}
.
enum Event:
	Found(id Int, item Record)
.
fn make(s String) Event:
	return Event.Found(1, Record(label = s.at(0), id = 1))
.
fn main():
	var text String = "春"
	let event = make(text)
	match event:
		Event.Found(id, item):
			print(id)
	.
	text = "夏"
.
"#;
    compile_source(src).unwrap();
    reject(
        &src.replace("match event:", "text = \"冬\"\n\tmatch event:"),
        "E_BORROW",
    );
    reject(
        &src.replace("fn make(s String) Event:", "fn make(s String#) Event:")
            .replace("make(text)", "make(text#)"),
        "E_LIFETIME",
    );
}
#[test]
fn containers_cannot_hide_a_local_borrow() {
    for body in [
        "let a = [s.trim()]",
        "let a = [s.at(0)]",
        "var a List{Option{String&}} = []\n\ta!.append(s.at(0))",
        "var a Map{Int, Option{String&}} = []\n\ta!.add(value = s.at(0), key = 1)",
    ] {
        reject(
            &format!("fn main():\n\tlet s String = \"春\"\n\t{body}\n."),
            "E_LIFETIME",
        );
    }
    compile_source(
        "pub fn first(items List{String}) Option{String&} from items:\n\treturn items.get(0)\n.",
    )
    .unwrap();
}
