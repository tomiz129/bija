//! Lower straight-line integer range bodies to a local loop. Guard the
//! operand types once and keep the existing blocks for every other case.
use super::Instruction::{self, *};
use crate::{Op, Value};
use std::collections::BTreeSet;
use std::fmt::Write;

enum Operand {
    Slot(usize),
    Temp(usize),
}

impl Operand {
    fn scalar(self, inputs: &mut BTreeSet<usize>) -> String {
        match self {
            Self::Slot(i) => {
                inputs.insert(i);
                format!("v{i}")
            }
            Self::Temp(i) => format!("t{i}"),
        }
    }
}

pub(super) fn lower(
    ops: &[Instruction],
    pc: usize,
    index: usize,
    end: usize,
    exit: &str,
) -> Option<String> {
    let (RangeNext(slot, target), body) = ops.get(pc + 1..end)?.split_last()? else {
        return None;
    };
    if *slot != index || *target != pc + 1 {
        return None;
    }
    let mut inputs = BTreeSet::new();
    let mut arrays = BTreeSet::new();
    let mut outputs = BTreeSet::new();
    let mut expr = vec![];
    let mut code = String::new();
    for (k, op) in body.iter().enumerate() {
        let rhs = match op {
            Load(i, _) => {
                expr.push(Operand::Slot(*i));
                continue;
            }
            Push(Value::Int(n)) => format!("{n}i64"),
            Apply(op, at) => {
                let b = expr.pop()?.scalar(&mut inputs);
                let a = expr.pop()?.scalar(&mut inputs);
                let method = match op {
                    Op::Add => "checked_add",
                    Op::Sub => "checked_sub",
                    Op::Mul => "checked_mul",
                    Op::Div => "checked_div",
                    Op::Rem => "checked_rem",
                    _ => return None,
                };
                if matches!(op, Op::Div | Op::Rem) {
                    writeln!(code, "if {b}==0 {{ return Err(({at:?}).error(\"R_ZERO\",\"0 では割れません\")); }}").ok()?;
                }
                format!(
                    "{a}.{method}({b}).ok_or_else(||({at:?}).error(\"R_OVERFLOW\",\"Int の範囲を超えました\"))?"
                )
            }
            Index(at) => {
                let i = expr.pop()?.scalar(&mut inputs);
                let Operand::Slot(a) = expr.pop()? else {
                    return None;
                };
                arrays.insert(a);
                format!("runtime::int_at(a{a}, {i}, {at:?})?")
            }
            Store(i) if *i < index && expr.len() == 1 => {
                let v = expr.pop()?.scalar(&mut inputs);
                outputs.insert(*i);
                inputs.insert(*i);
                writeln!(code, "v{i}={v};").ok()?;
                continue;
            }
            _ => return None,
        };
        writeln!(code, "let t{k}={rhs};").ok()?;
        expr.push(Operand::Temp(k));
    }
    if outputs.is_empty() || !expr.is_empty() || !arrays.is_disjoint(&inputs) {
        return None;
    }
    inputs.remove(&index);
    let mut guard = format!("matches!(stack[base+{}],Value::Int(1))", index + 2);
    let mut setup = String::new();
    for i in inputs {
        write!(guard, " && let Value::Int(mut v{i})=stack[base+{i}]").ok()?;
    }
    for i in arrays {
        write!(
            guard,
            " && matches!(stack[base+{i}].ty(),Type::Sequence(Element::Int,_))"
        )
        .ok()?;
        writeln!(setup, "let a{i}=stack[base+{i}].elements();").ok()?;
    }
    let mut finish = String::new();
    for i in outputs {
        writeln!(finish, "stack[base+{i}]=Value::Int(v{i});").ok()?;
    }
    // op_range_start has already checked the step and the empty range.
    Some(format!(
        "if {guard} {{
        let Value::Int(first)=stack[base+{index}] else {{ unreachable!() }};
        let Value::Int(last)=stack[base+{}] else {{ unreachable!() }};
        {setup}
        for v{index} in first..=last {{ {code} }}
        {finish}
        {exit}
    }}",
        index + 1
    ))
}
