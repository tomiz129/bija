use bija::compile_source;
const ID: &str = "fn id{T}(value #T) T:\n\treturn #value\n.\n";
#[test]
fn specializes_once_and_forwards_type_parameters() {
    let code = format!(
        "{ID}{}",
        r#"fn show{T, U}(a T, b U):
	print(a)
	print(b)
.
fn again{T}(input #T) T:
	return id{T}(#input)
.
fn main():
	let x String = "雪"
	show{Int, String}(42 |> id{Int}, again{String}(#x))
	print(id{I64}(7))
.
"#
    );
    let p = compile_source(&code).unwrap();
    let mut out = Vec::new();
    p.run("main", &[], &mut out).unwrap();
    assert_eq!(out, "42\n雪\n7\n".as_bytes());
}
#[test]
fn wrong_specializations_and_moves() {
    for (body, code) in [
        ("id{Int, Bool}(true)", "E_GENERIC"),
        ("id{Int}(false)", "E_TYPE"),
        ("missing{Int}(1)", "E_GENERIC"),
        ("let x String = \"a\"\n\tid{String}(x)", "E_MOVE"),
        (
            "let x String = \"a\"\n\tid{String}(#x)\n\tprint(x)",
            "E_MOVED",
        ),
    ] {
        let src = format!("{ID}fn main():\n\t{body}\n.");
        assert_eq!(compile_source(&src).err().unwrap().code, code, "{src}");
    }
    for bad in [
        "fn f{T,T}(x T):\n.",
        "fn f{T}(x T):\n\treturn +\n.",
        "fn f{T}(x T):",
    ] {
        assert!(compile_source(bad).is_err());
    }
}
#[test]
fn generic_structs_are_nominal_and_nested() {
    let src = r#"struct Pair{T}:
	first T
	second T
.
alias Points = Pair{Int}
fn sum(pair Points) Int:
	return pair.first + pair.second
.
fn main():
	let pair = Pair{Pair{I64}}(
		first = Pair{Int}(first = 1, second = 2)
		second = Pair{Int}(first = 3, second = 4)
	)
	print(sum(pair.first) + sum(pair.second))
."#;
    let mut out = vec![];
    compile_source(src)
        .unwrap()
        .run("main", &[], &mut out)
        .unwrap();
    assert_eq!(out, b"10\n");
}
#[test]
fn generic_struct_errors() {
    let def = "struct Pair{T}:\n\tfirst T\n\tsecond T\n.\n";
    for (decl, code) in [
        ("let p = Pair{Int}(first = 2, second = true)", "E_TYPE"),
        ("let p = Pair{Int}(1, 2)", "E_FIELD"),
        ("let p = Pair{Int}(first = 2)", "E_ARITY"),
        ("let p = Pair{Int, Int}(first = 2, second = 3)", "E_GENERIC"),
        (
            "let p Pair{Bool} = Pair{Int}(first = 2, second = 3)",
            "E_TYPE",
        ),
    ] {
        let src = format!("{def}fn main():\n\t{decl}\n.");
        assert_eq!(compile_source(&src).err().unwrap().code, code, "{decl}");
    }
    assert!(compile_source("struct Loop{T}:\n\tnext Loop{T}\n.\nfn bad(x Loop{Int}):\n.").is_err());
}

#[test]
fn constraints_on_functions_and_records() {
    let src = r#"alias Count = U16
struct Data{K Equatable, V Copy}:
	key K
	value V
.
fn twice{T Integer}(n T) T:
	return n + n
.
fn main():
	let d = Data{String, Count}(key = "a", value = 21)
	print(twice{Count}(d.value))
."#;
    let mut out = vec![];
    compile_source(src)
        .unwrap()
        .run("main", &[], &mut out)
        .unwrap();
    assert_eq!(out, b"42\n");
    for bad in [
        src.replace("twice{Count}(d.value)", "twice{Bool}(true)"),
        src.replace("String, Count", "String, String"),
        src.replace("String, Count", "List{Int}, Count"),
        src.replace("T Integer", "T Integre"),
        src.replace(
            "fn main():",
            "alias Invalid = Data{Bool, String}\nfn main():",
        ),
    ] {
        assert_eq!(
            compile_source(&bad).err().unwrap().code,
            "E_CONSTRAINT",
            "{bad}"
        );
    }
}

#[test]
fn inferred_calls_keep_concrete_context_and_evaluate_once() {
    let source = format!(
        "{ID}{}",
        r#"fn again{T}(item #T) T:
	return id(#item)
.
fn log() Int:
	print(99)
	return 12
.
fn add{T Integer}(a T, b T) T:
	return a + b
.
fn show{T, U}(a T, b U):
	print(a)
	print(b)
.
fn main():
	let s String = "雪"
	let n U16 = 41
	let result U16 = add(1, n)
	show(b = again(#s), a = again(log()))
	print(result |> id)
.
"#
    );
    let mut out = Vec::new();
    compile_source(&source)
        .unwrap()
        .run("main", &[], &mut out)
        .unwrap();
    assert_eq!(out, "99\n12\n雪\n42\n".as_bytes());
}

#[test]
fn inference_through_aliases_and_containers() {
    let source = r#"alias Maybe{T} = Option{T}
fn display{T}(values List{T}, fallback Maybe{T}):
	print(values[0])
.
fn main():
	let values List{Int} = [42]
	let fallback Option{Int} = None
	display(values, fallback)
	display(values, None)
.
"#;
    let mut out = Vec::new();
    compile_source(source)
        .unwrap()
        .run("main", &[], &mut out)
        .unwrap();
    assert_eq!(out, b"42\n42\n");
}

#[test]
fn inference_errors_and_explicit_fallback() {
    let defs = r#"fn same{T}(a T, b T):
.
fn count{T Integer}(x T):
.
fn empty{T}() Option{T}:
	return None
.
"#;
    for (body, code) in [
        ("same(true, 42)", "E_INFER"),
        ("count(true)", "E_CONSTRAINT"),
        ("let x = empty()", "E_INFER"),
        ("let x String = \"a\"\n\tid(x)", "E_MOVE"),
        ("let x String = \"a\"\n\tid(#x)\n\tprint(x)", "E_MOVED"),
        ("let n U8 = 1\n\tsame(n, 256)", "E_OVERFLOW"),
    ] {
        let src = format!("{ID}{defs}fn main():\n\t{body}\n.");
        assert_eq!(compile_source(&src).err().unwrap().code, code, "{src}");
    }
    compile_source(&format!("{defs}fn main():\n\tlet x = empty{{Int}}()\n.")).unwrap();
}

#[test]
fn infer_from_destination_and_defaults() {
    let src = r#"struct Boxed{T Integer}:
	value T = 7
.
fn empty{T}() Option{T}:
	return None
.
fn initial{T Integer}(n T = 3) T:
	return n
.
fn load() Option{Int}:
	return empty()
.
fn main():
	let x Boxed{U16} = Boxed()
	let y U16 = initial()
	let z Option{Int} = empty()
	print(x.value + y)
.
"#;
    let mut out = Vec::new();
    compile_source(src)
        .unwrap()
        .run("main", &[], &mut out)
        .unwrap();
    assert_eq!(out, b"10\n");
    for bad in [
        src.replace("x Boxed{U16}", "x"),
        src.replace("initial()", "initial(true)"),
    ] {
        assert_eq!(compile_source(&bad).err().unwrap().code, "E_INFER");
    }
}
