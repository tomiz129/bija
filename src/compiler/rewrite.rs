//! Only remove literal operands. A computed constant may still have effects,
//! and deleting already-emitted code would invalidate branch and loan offsets.
use super::{Expr, Kind, Op, Type};

pub(super) enum Side {
    Left,
    Right,
}

include!(concat!(env!("OUT_DIR"), "/integer_rules.rs"));

pub(super) fn neutral(op: Op, side: Side, expr: &Expr<'_>, ty: Type) -> bool {
    // The generator admits only 0 and 1, which fit every integer width.
    // Everything else goes through normal literal checking and diagnostics.
    let Kind::Number(word) = expr.kind else {
        return false;
    };
    ty.bits().is_some() && word.parse().is_ok_and(|n| identity(op, side, n))
}

#[cfg(test)]
mod tests {
    use crate::{compile_source, compiler::Instruction::*};

    #[test]
    fn rules_remove_the_operator_and_literal_across_widths() {
        for line in include_str!("../../rules/integers.rules").lines() {
            let rule = line.split("//").next().unwrap().trim();
            if rule.is_empty() {
                continue;
            }
            let (expr, _) = rule.split_once("=>").unwrap();
            for ty in ["I8", "I16", "I32", "Int", "U8", "U16", "U32", "U64"] {
                let src = format!("fn keep(x {ty}) {ty}:\n\treturn {expr}\n.");
                let program = compile_source(&src).unwrap_or_else(|e| panic!("{src}: {e}"));
                let ops = &program.functions[program.function_index("keep").unwrap()].ops;
                assert!(matches!(ops.as_slice(), [Load(0, _), Return]), "{src}");
            }
        }
    }

    // A parameter in place of the literal forces the ordinary checked path.
    #[test]
    fn compare_every_byte_with_an_unoptimized_expression() {
        use crate::Value;
        for line in include_str!("../../rules/integers.rules").lines() {
            let Some((expr, _)) = line.split("//").next().unwrap().split_once("=>") else {
                continue;
            };
            let digit = expr.chars().find(char::is_ascii_digit).unwrap();
            let dynamic = expr.replace(digit, "n");
            for ty in ["I8", "U8"] {
                let value = |raw: u8| {
                    if ty == "I8" {
                        Value::I8(raw as i8)
                    } else {
                        Value::Byte(raw)
                    }
                };
                let src = format!(
                    "fn fast(x {ty}) {ty}:\n\treturn {expr}\n.\nfn normal(x {ty}, n {ty}) {ty}:\n\treturn {dynamic}\n."
                );
                let p = compile_source(&src).unwrap();
                for raw in 0..=255 {
                    let a = p.run("fast", &[value(raw)], std::io::sink()).unwrap();
                    let b = p
                        .run(
                            "normal",
                            &[value(raw), value(digit as u8 - b'0')],
                            std::io::sink(),
                        )
                        .unwrap();
                    assert_eq!(a, b, "{ty} {expr} {raw}");
                }
            }
        }
    }

    #[test]
    fn preserve_non_identities_and_direction() {
        for expr in [
            "x * 0", "x / 2", "0 - x", "1 / x", "0 << x", "1 ** x", "x + 1",
        ] {
            let src = format!("fn keep(x Int) Int:\n\treturn {expr}\n.");
            let program = compile_source(&src).unwrap();
            assert!(
                program.functions[0]
                    .ops
                    .iter()
                    .any(|i| matches!(i, Apply(..))),
                "{src}"
            );
        }
    }
}
