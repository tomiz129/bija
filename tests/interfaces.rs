use bija::{Session, Status, compile_source};
const SOURCE: &str = include_str!("../examples/counter.bija");

#[test]
fn methods_satisfy_structural_constraints() {
    for src in [
        SOURCE.to_owned(),
        SOURCE.replace("award(score!)", "award{Score}(score!)"),
    ] {
        let mut output = vec![];
        compile_source(&src)
            .unwrap()
            .run("main", &[], &mut output)
            .unwrap();
        assert_eq!(output, include_bytes!("../examples/counter.out"));
    }
}

#[test]
fn missing_or_incompatible_methods_fail_even_when_unused() {
    for (from, to) in [
        ("fn read(self) Int\n", "fn read(self) Bool\n"),
        ("fn add(self!, amount Int)\n", "fn add(self, amount Int)\n"),
        ("amount Int)\n", "delta Int)\n"),
        (
            "fn read(self) Int\n",
            "fn read(self) Int\n\tfn missing(self)\n",
        ),
    ] {
        let src = SOURCE.replace(from, to);
        let e = compile_source(&src)
            .err()
            .unwrap_or_else(|| panic!("accepted {src}"));
        assert_eq!(e.code, "E_CONSTRAINT", "{e}");
    }
    let s = "interface Size:\n\tfn count(self) Int\n.\nstruct Boxed{T Size}:\n\tvalue T\n.\nfn main():\n\tlet b = Boxed{Int}(value = 1)\n.";
    assert_eq!(compile_source(s).err().unwrap().code, "E_CONSTRAINT");
}

#[test]
fn interactive_constraints_survive_specialization_errors() {
    let mut s = Session::default();
    assert_eq!(
        s.submit("interface Counter:", vec![]).unwrap(),
        Status::Incomplete
    );
    for block in SOURCE.split("\n\n").take(3) {
        assert_eq!(s.submit(block, vec![]).unwrap(), Status::Done);
    }
    s.submit("var wrong = 1", vec![]).unwrap();
    assert_eq!(
        s.submit("award(wrong!)", vec![]).unwrap_err().code,
        "E_CONSTRAINT"
    );
    s.submit("var x = Score(points = 10)", vec![]).unwrap();
    assert_eq!(
        s.submit("award(x!)", vec![]).unwrap(),
        Status::Display("15".into())
    );
}
