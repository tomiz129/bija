use bija::compile_source;

const TREE: &str = include_str!("../examples/recursive/tree.bija");

#[test]
fn recursive_values_and_iterative_drop() {
    for (src, expected) in [
        (TREE, "42\n"),
        (
            include_str!("../examples/recursive/chain.bija"),
            "100000\n99999\n",
        ),
    ] {
        let p = compile_source(src).unwrap();
        let mut out = Vec::new();
        p.run("main", &[], &mut out).unwrap();
        assert_eq!(out, expected.as_bytes());
    }
}

#[test]
fn only_indirect_cycles_and_owned_transfers() {
    let src =
        "enum A:\n\tEnd\n\tNext(b B)\n.\nenum B:\n\tNext(a Box{A})\n.\nfn main():\n\tprint(1)\n.";
    compile_source(src).unwrap();
    assert_eq!(
        compile_source(&src.replace("Box{A}", "A"))
            .err()
            .unwrap()
            .code,
        "E_TYPE"
    );
    for (line, code) in [
        ("let other = left", "E_MOVE"),
        ("let item = unbox(left#)", "E_MOVED"),
        (
            "let view = left.get()\n\tlet item = unbox(left#)\n\tprint(sum_nodes(view))",
            "E_MOVE",
        ),
        ("let item = unbox(Tree.Leaf(0))", "E_TYPE"),
        ("let item = box(left.get())", "E_TYPE"),
    ] {
        let src = TREE.replace("let right =", &format!("{line}\n\tlet right ="));
        let e = compile_source(&src).err().expect(line);
        assert_eq!(e.code, code, "{line}: {e}");
    }
}

#[test]
fn inferred_box_without_recursive_field() {
    let mut out = vec![];
    compile_source("struct Point:\n\tx Int\n.\nfn main():\n\tmatch box(Point(x = 7)):\n\t\tOk(item):\n\t\t\tprint(item.get().x)\n\t\tErr(error):\n\t\t\tprint(0)\n\t.\n.").unwrap().run("main",&[],&mut out).unwrap();
    assert_eq!(out, b"7\n");
}

#[test]
fn fixed_storage_and_box_programs_build() {
    use bija::{Profile, Sources};
    for (case, profile, expected) in [
        ("fixed/main", Profile::System, "18\n18\n-1\n-1\n8\n"),
        ("tree", Profile::Application, "42\n"),
        ("chain", Profile::Application, "100000\n99999\n"),
    ] {
        let path = format!("examples/recursive/{case}.bija");
        let program = Sources::default()
            .compile(std::path::Path::new(&path), profile)
            .unwrap();
        let mut output = vec![];
        program.run("main", &[], &mut output).unwrap();
        assert_eq!(output, expected.as_bytes());
        let exe = std::env::temp_dir().join(format!(
            "bija-box-{}{}",
            std::process::id(),
            std::env::consts::EXE_SUFFIX
        ));
        program.build(&exe).unwrap();
        let out = std::process::Command::new(&exe).output().unwrap();
        std::fs::remove_file(exe).unwrap();
        assert!(out.status.success());
        assert_eq!(out.stdout, output);
    }
    assert_eq!(
        bija::compile_with_profile(TREE, Profile::System)
            .err()
            .unwrap()
            .code,
        "E_SYSTEM"
    );
}
