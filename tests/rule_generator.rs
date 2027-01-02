#[path = "../rules/generate.rs"]
mod generate;

#[test]
fn rule_order_and_comments_do_not_change_generated_code() {
    let first = generate::compile("x + 0 => x\n1 * x => x").unwrap();
    let second = generate::compile("// a comment\n1 * x => x // note\nx + 0 => x").unwrap();
    assert_eq!(first, second);
    assert_ne!(first, generate::compile("x + 0 => x").unwrap());
}

#[test]
fn invalid_rules_fail_at_the_source_line() {
    for bad in [
        "x * 0 => x",
        "0 - x => x",
        "1 / x => x",
        "x + 0 => x",
        "x + 0 => 0",
        "x % 1 => x",
        "x + 0 => x;",
    ] {
        let err = generate::compile(&format!("x + 0 => x\n\n{bad}")).unwrap_err();
        assert!(err.starts_with("3:"), "{err}");
    }
    assert!(generate::compile("// empty").is_err());
}
