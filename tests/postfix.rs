use bija::{compile_source, format_source};

#[test]
fn markers_bind_to_the_complete_type_or_place() {
    let source = r#"fn head(
	values Slice{Int}&
	mask Int
) Int:
	return values[0] & mask
.

fn main():
	var values List{Int} = []
	values!.append(7)
	let part = values&.slice(0, 1)
	print(head(part, 3) != 0)
.
"#;
    assert_eq!(format_source(source).unwrap(), source);
    let mut out = vec![];
    compile_source(source)
        .unwrap()
        .run("main", &[], &mut out)
        .unwrap();
    assert_eq!(out, b"true\n");
}

#[test]
fn prefix_spellings_and_stacked_markers_are_rejected() {
    for src in [
        "fn f(x !Int):\n.",
        "fn f(x #String):\n.",
        "fn f(x String) &String:\nreturn x\n.",
        "var a List{Int} = []\n!a.append(1)",
        "let a = [1]\nlet v = &a.slice(0,1)",
        "let x String = \"a\"\nlet y = #x",
        "var a List{Int} = []\na!!.append(1)",
    ] {
        assert!(compile_source(src).is_err(), "{src}");
    }
}

#[test]
fn formatter_distinguishes_bit_and_and_postfix_borrows() {
    let code = "fn f(n Int=7&3)Int:\nreturn n\n.\nfn main():\nvar a List{Int}=[]\na !.append(f())\nlet v=a &.slice(0,1)\nprint(v[0]!=0)\n.";
    let formatted = format_source(code).unwrap();
    assert!(formatted.contains("n Int = 7 & 3"));
    assert!(formatted.contains("a!.append"));
    assert!(formatted.contains("a&.slice"));
    assert!(formatted.contains("v[0] != 0"));
    assert_eq!(format_source(&formatted).unwrap(), formatted);
}
