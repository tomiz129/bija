// A call site belongs to one concrete function body. Different instances
// share token positions, but may infer different types at the same position.
use super::{Cursor, HashMap, Pos, Result, Templates, Type, Types};
use crate::parser::{Arg, Function, Struct, types::TypeExpr};
use std::cell::RefCell;

#[derive(Clone)]
pub(crate) enum Target {
    Record(usize),
    Function(Vec<Type>),
}
type Site = (usize, usize, usize);
pub(crate) type ExportedHeader = (String, usize, Vec<(String, Option<usize>)>);
pub(crate) struct Factory<'s> {
    templates: Templates<'s>,
    types: Types,
    base: usize,
    resolved: RefCell<HashMap<Site, Target>>,
}
impl<'s> Factory<'s> {
    pub(in crate::parser) fn new(templates: Templates<'s>, types: Types, base: usize) -> Self {
        Self {
            templates,
            types,
            base,
            resolved: RefCell::default(),
        }
    }
    // Only direct parameters can be inferred without transferring private layout IDs.
    pub(crate) fn exports(&self) -> Result<Vec<ExportedHeader>> {
        let mut exports = vec![];
        for t in self.templates.values().filter(|t| t.public) {
            let count = t.params.len();
            let params = self.parameters(t.name.text, None, &mut vec![None; count], t.name.pos)?;
            let labels = params
                .into_iter()
                .map(|(name, p)| {
                    (
                        name.into(),
                        if let TypeExpr::Parameter(i) = p {
                            Some(i)
                        } else {
                            None
                        },
                    )
                })
                .collect();
            exports.push((t.name.text.into(), count, labels));
        }
        Ok(exports)
    }
    pub(crate) fn check_interfaces(
        &self,
        mut check: impl FnMut(&crate::parser::interfaces::Interface, Type, Pos) -> Result<()>,
    ) -> Result<()> {
        for &(index, ty, at) in self.types.obligations.borrow().iter() {
            check(&self.types.interfaces[index], ty, at)?;
        }
        Ok(())
    }
    pub(crate) fn names(&self) -> impl Iterator<Item = crate::lexer::Token<'s>> + '_ {
        self.templates.values().map(|t| t.name)
    }
    pub(crate) fn contains(&self, name: &str) -> bool {
        self.templates.contains_key(name)
    }
    pub(crate) fn target(&self, function: usize, at: Pos) -> Option<Target> {
        self.resolved
            .borrow()
            .get(&(function, at.line, at.column))
            .cloned()
    }
    pub(crate) fn expand(
        &mut self,
        functions: &mut Vec<Function<'s>>,
        structs: &mut Vec<Struct<'s>>,
    ) -> Result<()> {
        super::specialize(&self.templates, &mut self.types, functions)?;
        structs.truncate(self.base);
        structs.extend(super::layouts(&self.templates, &mut self.types)?);
        Ok(())
    }
    fn parameters(
        &self,
        name: &str,
        expected: Option<Type>,
        bindings: &mut [Option<Type>],
        at: Pos,
    ) -> Result<Vec<(&'s str, TypeExpr)>> {
        let t = &self.templates[name];
        if self.types.records.contains_key(name) {
            if let Some(ty) = expected {
                let pattern = TypeExpr::Record(
                    name.into(),
                    (0..t.params.len()).map(TypeExpr::Parameter).collect(),
                );
                self.types.infer_type(&pattern, ty, bindings, at, &mut 64)?;
            }
            return t.body[..t.body.len() - 1]
                .iter()
                .map(|l| {
                    let mut c = Cursor::new(l.clone(), &self.types);
                    Ok((c.name()?.text, c.type_expr(0, &t.params)?))
                })
                .collect();
        }
        // Defaults may contain calls. Parse them in isolation so they don't
        // enqueue a second specialization while examining the signature.
        let scratch = self.types.clone();
        let mut c = Cursor::new(t.header.clone(), &scratch);
        c.expect("fn")?;
        c.name()?;
        let params = c.group(|c| {
            if c.peek().text == "var" {
                c.take()?;
            }
            let label = c.name()?.text;
            c.marker()?;
            let pattern = c.type_expr(0, &t.params)?;
            if c.peek().text == "=" {
                c.take()?;
                c.expr(1, 0)?;
            }
            Ok((label, pattern))
        })?;
        if let Some(ty) = expected
            && c.peek().text != ":"
        {
            if matches!(c.peek().text, "&" | "!") {
                c.take()?;
            }
            let result = c.type_expr(0, &t.params)?;
            self.types.infer_type(&result, ty, bindings, at, &mut 64)?;
        }
        Ok(params)
    }
    pub(crate) fn infer(
        &self,
        function: usize,
        name: &str,
        at: Pos,
        args: &[Arg<'_>],
        actual: &[(Option<Type>, bool)],
        expected: Option<Type>,
    ) -> Result<()> {
        let template = &self.templates[name];
        let mut bindings = vec![None; template.params.len()];
        let params = self.parameters(name, expected, &mut bindings, at)?;
        // Typed values determine the width before integer literals default to Int.
        let mut ordered = args.iter().zip(actual).enumerate().collect::<Vec<_>>();
        ordered.sort_by_key(|(_, (_, (_, literal)))| *literal);
        for (i, (arg, (ty, literal))) in ordered {
            let index = if let Some(n) = arg.name {
                params
                    .iter()
                    .position(|(label, _)| *label == n.text)
                    .ok_or_else(|| n.pos.error("E_ARG", format!("未定義の引数 {}", n.text)))?
            } else {
                i
            };
            let (_, pattern) = params
                .get(index)
                .ok_or_else(|| arg.expr.at.error("E_ARITY", "引数が多すぎます"))?;
            if *literal
                && let TypeExpr::Parameter(k) = pattern
                && bindings[*k].and_then(Type::bits).is_some()
            {
                continue;
            }
            if let Some(ty) = ty {
                self.types
                    .infer_type(pattern, *ty, &mut bindings, arg.expr.at, &mut 64)?;
            }
        }
        let concrete = bindings
            .into_iter()
            .zip(&template.params)
            .map(|(ty, p)| {
                ty.ok_or_else(|| {
                    at.error(
                        "E_INFER",
                        format!("{name} の {p} を推論できません。型引数を波括弧で明記してください"),
                    )
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let target = if self.types.records.contains_key(name) {
            let Type::Struct(id) = self.types.record(at, name, concrete)? else {
                unreachable!()
            };
            Target::Record(id)
        } else {
            self.types
                .calls
                .borrow_mut()
                .push((name.into(), concrete.clone(), at));
            Target::Function(concrete)
        };
        self.resolved
            .borrow_mut()
            .insert((function, at.line, at.column), target);
        Ok(())
    }
}
