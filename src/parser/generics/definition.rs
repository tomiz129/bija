//! Checks independent of the template's eventual type arguments.
//! The scratch parser substitutes Int. Only trust a concrete result if
//! the original return annotation is independent of every parameter.
use super::{Template, Types};
use crate::parser::{Arg, Expr, Function, Global, Kind, Stmt};
use crate::{Op, Pos, Result, Type};
use std::collections::HashSet;

type Scope<'s> = HashSet<&'s str>;
pub(super) fn check(t: &Template, f: &Function, types: &Types, globals: &[Global]) -> Result<()> {
    let mut names: Scope = globals.iter().map(|g| g.name.text).collect();
    for p in &f.params {
        declare(&mut names, p.name.text, p.name.pos)?;
    }
    let tokens = &t.header.tokens;
    let end = tokens
        .iter()
        .rposition(|x| x.text == ")")
        .expect("parsed parameter list");
    let fixed = !tokens[end + 1..].iter().any(|x| t.params.contains(&x.text));
    let result = fixed.then_some(f.result);
    block(&f.body, names, types, result)?;
    if let Some(expected) = result
        && falls_through(&f.body)
    {
        expected.require(Type::Unit, f.name.pos)?;
    }
    Ok(())
}

// Reject only a clear route to the end. Leave loop exits and match
// exhaustiveness to the specialized control-flow checker.
fn falls_through(body: &[Stmt]) -> bool {
    body.iter().all(|stmt| match stmt {
        Stmt::Return(..) | Stmt::LoopControl(..) | Stmt::Branch { repeat: true, .. } => false,
        Stmt::Unsafe(_, _, inner) => falls_through(inner),
        Stmt::Match(_, arms) => arms.iter().any(|arm| falls_through(&arm.body)),
        Stmt::When(arms) => {
            arms.iter().any(|arm| falls_through(&arm.body))
                || arms.iter().all(|arm| arm.condition.is_some())
        }
        _ => true,
    })
}
fn declare<'s>(names: &mut Scope<'s>, name: &'s str, at: Pos) -> Result<()> {
    if !names.insert(name) {
        return Err(at.error(
            "E_DUP",
            format!("{name} は宣言済みです。別の名前を使ってください"),
        ));
    }
    Ok(())
}
fn lookup(names: &Scope, name: &str, at: Pos) -> Result<()> {
    if names.contains(name) {
        Ok(())
    } else {
        Err(at.error("E_NAME", format!("未宣言の名前 {name}")))
    }
}
fn args(xs: &[Arg], names: &Scope, types: &Types) -> Result<()> {
    for x in xs {
        expr(&x.expr, names, types)?;
    }
    Ok(())
}
fn expr(e: &Expr, names: &Scope, types: &Types) -> Result<Option<Type>> {
    use Kind::*;
    let child = |e: &Expr| expr(e, names, types);
    match &e.kind {
        Name("None") => (),
        Name(n) => lookup(names, n, e.at)?,
        Unit => return Ok(Some(Type::Unit)),
        Bool(_) => return Ok(Some(Type::Bool)),
        Char(_) => return Ok(Some(Type::Char)),
        Text(_) | Number(_) => (), // contextual literal
        Call(_, xs) | Generic(_, _, xs) | New(_, xs) | Imported(_, _, _, xs) => {
            args(xs, names, types)?
        }
        Field(base, _) | Method(base, _, _) => {
            if !matches!(base.kind,Name(n) if types.named.iter().any(|s| s==n)||types.imported.contains_key(n)||types.aliases.contains_key(n))
            {
                child(base)?;
            }
            if let Method(_, _, xs) = &e.kind {
                args(xs, names, types)?;
            }
        }
        Mark(_, x) | Try(x) | Neg(x) | Invert(x) | Cast(x, _) => {
            child(x)?;
        }
        Not(x) => {
            child(x)?;
            return Ok(Some(Type::Bool));
        }
        Sequence(xs) | Tuple(xs) | Interpolate(xs) => {
            for x in xs {
                child(x)?;
            }
        }
        Conditional(test, yes, no) => {
            if let Some(ty) = child(test)? {
                Type::Bool.require(ty, test.at)?;
            }
            let a = child(yes)?;
            let b = child(no)?;
            if let (Some(x), Some(y)) = (a, b) {
                x.require(y, no.at)?;
            }
            return Ok(a.or(b));
        }
        Binary(_, a, b) | Index(a, b) | Entry(a, b) => {
            child(a)?;
            child(b)?;
            if matches!(
                e.kind,
                Binary(
                    Op::Lt | Op::Le | Op::Gt | Op::Ge | Op::Eq | Op::Ne | Op::And | Op::Or,
                    ..
                )
            ) {
                return Ok(Some(Type::Bool));
            }
        }
    }
    Ok(None)
}
fn block<'s>(
    body: &[Stmt<'s>],
    mut names: Scope<'s>,
    types: &Types,
    result: Option<Type>,
) -> Result<()> {
    use Stmt::*;
    for stmt in body {
        let read = |e: &crate::parser::Expr| expr(e, &names, types);
        match stmt {
            Declare(_, name, _, init) => {
                if let Some(e) = init {
                    read(e)?;
                }
                declare(&mut names, name.text, name.pos)?;
            }
            Slice(name, base, _, xs) => {
                lookup(&names, base.text, base.pos)?;
                args(xs, &names, types)?;
                declare(&mut names, name.text, name.pos)?;
            }
            Unpack(_, ns, e) => {
                read(e)?;
                for n in ns {
                    declare(&mut names, n.text, n.pos)?;
                }
            }
            Assign(n, _, e) | SetItem(n, _, _, _, e) => {
                lookup(&names, n.text, n.pos)?;
                if let SetItem(_, i, ..) = stmt {
                    read(i)?;
                }
                read(e)?;
            }
            Expr(e) | Defer(e) => {
                read(e)?;
            }
            LoopControl(..) => (),
            Branch {
                condition, body, ..
            } => {
                read(condition)?;
                block(body, names.clone(), types, result)?;
            }
            Unsafe(_, _, body) => block(body, names.clone(), types, result)?,
            Each(n, _, body) | Range(n, _, body) => {
                if let Each(_, e, _) = stmt {
                    read(e)?;
                }
                if let Range(_, xs, _) = stmt {
                    args(xs, &names, types)?;
                }
                let mut inner = names.clone();
                declare(&mut inner, n.text, n.pos)?;
                block(body, inner, types, result)?;
            }
            When(arms) | Match(_, arms) => {
                if let Match(e, _) = stmt {
                    read(e)?;
                }
                for arm in arms {
                    if let Some(e) = &arm.condition {
                        read(e)?;
                    }
                    let mut inner = names.clone();
                    for (e, _) in &arm.patterns {
                        if let Kind::Call(_, xs)
                        | Kind::Method(_, _, xs)
                        | Kind::Imported(_, _, _, xs) = &e.kind
                        {
                            for x in xs {
                                if let Kind::Name(n) = x.expr.kind {
                                    declare(&mut inner, n, x.expr.at)?;
                                }
                            }
                        }
                    }
                    block(&arm.body, inner, types, result)?;
                }
            }
            Return(at, e) => {
                let actual = if let Some(x) = e {
                    read(x)?
                } else {
                    Some(Type::Unit)
                };
                if let (Some(expected), Some(x)) = (result, e) {
                    match x.kind {
                        Kind::Text(_) | Kind::Interpolate(_) if !expected.text() => {
                            expected.require(Type::String, x.at)?
                        }
                        Kind::Number(_) if expected.bits().is_none() => {
                            expected.require(Type::Int, x.at)?
                        }
                        _ => (),
                    }
                }
                if let (Some(expected), Some(got)) = (result, actual) {
                    expected.require(got, e.as_ref().map_or(*at, |x| x.at))?;
                }
            }
        }
    }
    Ok(())
}
