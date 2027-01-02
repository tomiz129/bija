//! Lower straight-line integer range bodies to a local loop. Guard the
//! operand types once and keep the existing blocks for every other case.
//! Only integer accumulators may outlive the loop. This makes it safe to
//! borrow text views and reuse each non-escaping interpolation buffer.
use super::Instruction::{self, *};
use crate::{Op, Value};
use std::collections::BTreeSet;
use std::fmt::Write;

#[derive(Clone)]
enum Operand {
    Text(String),
    Slot(usize),
    Temp(usize),
}

impl Operand {
    fn scalar(self, inputs: &mut BTreeSet<usize>) -> Option<String> {
        Some(match self {
            Self::Slot(i) => {
                inputs.insert(i);
                format!("v{i}")
            }
            Self::Temp(i) => format!("t{i}"),
            Self::Text(_) => return None,
        })
    }
}

pub(super) fn lower(
    program: &super::Program,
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
    let mut extra = String::new();
    let mut text_arrays = BTreeSet::new();
    let mut scratch = String::new();
    if body.len() > 512 {
        return None;
    }
    // Only expand short leaf calls. Keep argument evaluation in source order
    // and reject writes, nested calls, cleanup or any other control flow.
    let mut stream = vec![];
    for op in body {
        stream.push(op);
        if let Call(target, writes, _) = op {
            let (Return, leaf) = program.functions.get(*target)?.ops.split_last()? else {
                return None;
            };
            if !writes.is_empty()
                || leaf.len() > 32
                || leaf
                    .iter()
                    .any(|op| !matches!(op, Load(..) | Field(_) | Push(Value::Int(_)) | Apply(..)))
            {
                return None;
            }
            if stream.len() + leaf.len() > 512 {
                return None;
            }
            stream.extend(leaf);
            stream.push(&Instruction::Return);
        }
    }
    // Slots allocated inside this range never escape a straight-line body.
    // Materialize snapshots so later accumulator writes cannot change a let.
    let mut locals = std::collections::BTreeMap::<usize, Operand>::new();
    let mut args: Option<Vec<Operand>> = None;
    for (k, &op) in stream.iter().enumerate() {
        let rhs = match op {
            Load(i, _) => {
                expr.push(if let Some(values) = &args {
                    values.get(*i)?.clone()
                } else if *i >= index + 3 {
                    locals.get(i)?.clone()
                } else {
                    Operand::Slot(*i)
                });
                continue;
            }
            Call(target, _, at) => {
                let n = program.functions[*target].params.len();
                args = Some(expr.split_off(expr.len().checked_sub(n)?));
                writeln!(code, "runtime::check_call_depth(s.callers.len(),{at:?})?;").ok()?;
                continue;
            }
            Return => {
                args.take()?;
                continue;
            }
            Field(field) => {
                let Operand::Slot(slot) = expr.pop()? else {
                    return None;
                };
                write!(extra," && let Value::Struct(r{k})=&stack[base+{slot}] && let Some(Value::Int(t{k}))=r{k}.fields.get({field}).cloned()").ok()?;
                expr.push(Operand::Temp(k));
                continue;
            }
            Push(Value::String(s) | Value::Literal(s)) => {
                expr.push(Operand::Text(format!("{:?}", s.as_str())));
                continue;
            }
            Join(n) => {
                let parts = expr.split_off(expr.len().checked_sub(*n)?);
                writeln!(scratch, "let mut buf{k}=String::new();").ok()?;
                writeln!(code, "buf{k}.clear();").ok()?;
                for part in parts {
                    match part {
                        Operand::Text(t) => writeln!(code, "buf{k}.push_str({t});").ok()?,
                        other => {
                            let v = other.scalar(&mut inputs)?;
                            writeln!(code,"std::fmt::Write::write_fmt(&mut buf{k},format_args!(\"{{}}\",{v})).unwrap();").ok()?;
                        }
                    }
                }
                expr.push(Operand::Text(format!("buf{k}.as_str()")));
                continue;
            }
            Trim => {
                let Operand::Text(t) = expr.pop()? else {
                    return None;
                };
                expr.push(Operand::Text(format!("{t}.trim()")));
                continue;
            }
            Length(m) => {
                let Operand::Text(t) = expr.pop()? else {
                    return None;
                };
                match m {
                    crate::vm::Measure::Bytes => format!("{t}.len() as i64"),
                    crate::vm::Measure::Chars => format!("{t}.chars().count() as i64"),
                    _ => return None,
                }
            }
            Push(Value::Int(n)) => format!("{n}i64"),
            Apply(op, at) => {
                let b = expr.pop()?.scalar(&mut inputs)?;
                let a = expr.pop()?.scalar(&mut inputs)?;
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
                let i = expr.pop()?.scalar(&mut inputs)?;
                let Operand::Slot(a) = expr.pop()? else {
                    return None;
                };
                if matches!(stream.get(k + 1), Some(Trim | Length(_))) {
                    text_arrays.insert(a);
                    writeln!(code,"let (Value::String(t{k})|Value::Literal(t{k}))=runtime::item_at(a{a},{i},{at:?})? else {{unreachable!()}};").ok()?;
                    expr.push(Operand::Text(format!("t{k}.as_str()")));
                    continue;
                }
                arrays.insert(a);
                format!("runtime::item_at(a{a}, {i}, {at:?})?.int()")
            }
            Store(i) if *i >= index + 3 && expr.len() == 1 => {
                let mut value = expr.pop()?;
                if let Operand::Slot(slot) = value {
                    inputs.insert(slot);
                    writeln!(code, "let t{k}=v{slot};").ok()?;
                    value = Operand::Temp(k);
                }
                if locals.insert(*i, value).is_some() {
                    return None;
                }
                continue;
            }
            Release(lo, hi) if *lo >= index + 3 => {
                locals.retain(|i, _| i < lo || i >= hi);
                continue;
            }
            Store(i) if *i < index && expr.len() == 1 => {
                let v = expr.pop()?.scalar(&mut inputs)?;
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
    if !locals.is_empty() || outputs.is_empty() || !expr.is_empty() || !arrays.is_disjoint(&inputs)
    {
        return None;
    }
    inputs.remove(&index);
    let mut guard = format!("matches!(stack[base+{}],Value::Int(1))", index + 2);
    let mut setup = String::new();
    for i in inputs {
        write!(guard, " && let Value::Int(mut v{i})=stack[base+{i}]").ok()?;
    }
    guard.push_str(&extra);
    for i in text_arrays {
        write!(guard," && matches!(stack[base+{i}].ty(),Type::Sequence(Element::String|Element::StaticString,_))").ok()?;
        writeln!(setup, "let a{i}=stack[base+{i}].elements();").ok()?;
    }
    for &i in &arrays {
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
    // Compact a frequently reused table only when scans will amortize it.
    // Keep a separate general loop to avoid a representation branch per read.
    let mut run = format!(
        "let mut v{index}=first; loop {{ {code} if v{index}==last {{break;}} v{index}+=1; }}"
    );
    if arrays.len() == 1 && stream.len() <= 64 {
        let i = arrays.first()?;
        run = format!(
            "if let Some(ref a{i})=pack_ints(a{i},first.abs_diff(last)) {{ {run} }} else {{ {run} }}"
        );
    }
    // op_range_start has already checked the step and the empty range.
    Some(format!(
        "if {guard} {{
        let Value::Int(first)=stack[base+{index}] else {{ unreachable!() }};
        let Value::Int(last)=stack[base+{}] else {{ unreachable!() }};
        {setup}
        {scratch}
        {run}
        {finish}
        {exit}
    }}",
        index + 1
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn specializes(source: &str) -> bool {
        let program = crate::compile_source(source).unwrap();
        program.functions.iter().any(|function| {
            function.ops.iter().enumerate().any(|(pc, op)| {
                let RangeStart(index, _, end) = op else {
                    return false;
                };
                lower(&program, &function.ops, pc, *index, *end, "").is_some()
            })
        })
    }

    #[test]
    fn lower_read_only_work_and_keep_effectful_calls() {
        for source in [
            include_str!("../../benches/host/text.bija"),
            include_str!("../../benches/host/point.bija"),
            include_str!("../../benches/host/list.bija"),
            include_str!("../../benches/host/format.bija"),
            "var n = 1\nfor i in 0..9:\nlet old = n\nn += i\nn += old\n.\nprint(n)",
        ] {
            assert!(specializes(source), "{source}");
        }
        let source = include_str!("../../benches/host/point.bija")
            .replace("return p.x", "print(factor)\n\treturn p.x");
        assert!(!specializes(&source));
    }
}
