// The rule file selects enabled rewrites. This table bounds the language
// to operations with a known neutral element, even for checked integers.
fn pattern(line: &str) -> Result<String, &'static str> {
    let words: Vec<_> = line.split_whitespace().collect();
    let (side, symbol, value) = match words.as_slice() {
        ["x", op, n, "=>", "x"] => ("Right", *op, *n),
        [n, op, "x", "=>", "x"] => ("Left", *op, *n),
        _ => return Err("expected 'x op number => x' or 'number op x => x'"),
    };
    let (op, neutral, symmetric) = match symbol {
        "+" => ("Add", "0", true),
        "-" => ("Sub", "0", false),
        "*" => ("Mul", "1", true),
        "/" => ("Div", "1", false),
        "**" => ("Pow", "1", false),
        "|" => ("BitOr", "0", true),
        "^" => ("Xor", "0", true),
        "<<" => ("Shl", "0", false),
        ">>" => ("Shr", "0", false),
        _ => return Err("unsupported integer operator"),
    };
    if value != neutral || (side == "Left" && !symmetric) {
        return Err("not a valid integer identity");
    }
    Ok(format!("(Op::{op}, Side::{side}, {neutral})"))
}

pub fn compile(source: &str) -> Result<String, String> {
    let mut patterns = std::collections::BTreeSet::new();
    for (index, line) in source.lines().enumerate() {
        let line = line.split("//").next().unwrap().trim();
        if line.is_empty() {
            continue;
        }
        let number = index + 1;
        let arm = pattern(line).map_err(|why| format!("{number}: {why}: {line}"))?;
        if !patterns.insert(arm) {
            return Err(format!("{number}: duplicate rule: {line}"));
        }
    }
    if patterns.is_empty() {
        return Err("1: no integer rules".into());
    }
    let arms = patterns.into_iter().collect::<Vec<_>>().join(" |\n");
    Ok(format!(
        "fn identity(op: Op, side: Side, n: i128) -> bool {{\n    matches!((op, side, n), {arms})\n}}\n"
    ))
}
