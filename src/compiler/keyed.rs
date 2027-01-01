use super::{Arg, Compiler, Expr, Instruction::*, Kind, Mode, Parameter, Pass, SetOp, Type, Value};
use crate::{Element, Pos, Result, lexer::Token};

impl Compiler<'_> {
    pub(super) fn keyed_literal(
        &mut self,
        ty: Type,
        items: &[Expr<'_>],
        at: Pos,
    ) -> Result<(Type, Option<Value>)> {
        let Type::Keyed(k, v) = ty else {
            unreachable!()
        };
        self.env.allocation(at)?;
        let mut seen = vec![];
        for item in items {
            let (key, value) = match (&item.kind, v) {
                (Kind::Entry(key, value), Some(t)) => (key.as_ref(), Some((value, t))),
                (_, Some(_)) => {
                    return Err(item.at.error("E_TYPE", "Map には キー = 値 の組が必要です"));
                }
                (_, None) => (item, None),
            };
            let (actual, constant) = self.owned(key, Some(k.ty()))?;
            self.env.require(k.ty(), actual, key.at)?;
            if let Some(c) = constant {
                if seen.contains(&c) {
                    return Err(key.at.error("E_DUP", "初期値のキーが重複しています"));
                }
                seen.push(c);
            }
            if let Some((value, t)) = value {
                let actual = self.owned(value, Some(t.ty()))?.0;
                self.env.require(t.ty(), actual, value.at)?;
                self.storable(actual, value)?;
            }
        }
        self.emit(Keyed(ty, items.len(), at));
        Ok((ty, None))
    }
    pub(super) fn key_arg(&mut self, e: &Expr<'_>, key: Element) -> Result<()> {
        let ty = self
            .contextual(e, (key.ty() != Type::String).then_some(key.ty()))?
            .0;
        self.env.require(key.ty(), ty.target(), e.at)
    }
    pub(super) fn map_update(
        &mut self,
        name: &Token<'_>,
        index: &Expr<'_>,
        value: &Expr<'_>,
        key: Element,
        element: Element,
    ) -> Result<()> {
        let b = &self.locals[name.text];
        let slot = b.slot;
        if !matches!(b.mode, Mode::Var | Mode::MutableParam)
            || self.loans.iter().any(|(i, _, _)| *i == slot)
        {
            return Err(name
                .pos
                .error("E_BORROW", "借用中または変更不可の Map は更新できません"));
        }
        self.emit(Load(slot, name.pos));
        self.emit(Drop);
        self.loans.push((slot, false, vec![]));
        self.key_arg(index, key)?;
        let actual = self.owned(value, Some(element.ty()))?.0;
        self.env.require(element.ty(), actual, value.at)?;
        self.storable(actual, value)?;
        self.loans.pop();
        self.borrows
            .access(self.code.ops.len(), slot, index.at, "E_BORROW");
        self.emit(MapUpdate(slot, index.at));
        Ok(())
    }
    pub(super) fn keyed_method(
        &mut self,
        base: &Expr<'_>,
        marker: Pass,
        ty: Type,
        name: &Token<'_>,
        args: &[Arg<'_>],
    ) -> Result<(Type, Option<Value>)> {
        let Type::Keyed(k, v) = ty else {
            unreachable!()
        };
        let mut writes = vec![];
        let at = name.pos;
        let edit = matches!(name.text, "add" | "remove");
        self.pass(
            base,
            marker,
            if edit { Pass::Mut } else { Pass::Read },
            ty,
            0,
            &mut writes,
        )?;
        let param = |name: &str, ty, pass| Parameter {
            name: name.into(),
            ty,
            pass,
            default: None,
        };
        let add = name.text == "add";
        let key = param(
            if v.is_some() { "key" } else { "value" },
            k.ty(),
            if add { Pass::Own } else { Pass::Read },
        );
        let result = match (name.text, v) {
            ("length", _) => {
                if !args.is_empty() {
                    return Err(at.error("E_ARITY", "length に引数は不要です"));
                }
                self.emit(Count);
                Type::Int
            }
            ("contains", _) => {
                self.arguments(&[key], args, at, 0, &mut writes)?;
                self.emit(Contains);
                Type::Bool
            }
            ("get", Some(t)) => {
                self.arguments(&[key], args, at, 0, &mut writes)?;
                let item = match t.ty() {
                    Type::String => Type::StaticString,
                    Type::Struct(i) => Type::View(i),
                    t => t,
                };
                let option = format!("Option{{{}}}", self.env.type_name(item));
                let id = self
                    .env
                    .layouts
                    .iter()
                    .position(|l| l.name == option)
                    .ok_or_else(|| at.error("E_TYPE", "get の戻り値の型を指定してください"))?;
                self.emit(MapRead(Some(id), at));
                Type::Struct(id)
            }
            ("add" | "remove", _) => {
                let mut params = vec![key];
                if add {
                    self.env.allocation(at)?;
                    if let Some(t) = v {
                        params.push(param("value", t.ty(), Pass::Own));
                    }
                }
                self.arguments(&params, args, at, 0, &mut vec![])?;
                if add && let Some(item) = v {
                    let index = args
                        .iter()
                        .position(|a| a.name.is_some_and(|n| n.text == "value"))
                        .unwrap_or(1);
                    self.storable(item.ty(), &args[index].expr)?;
                }
                self.emit(EditKeys(writes.pop().unwrap(), add, v.is_some()));
                Type::Bool
            }
            ("union" | "intersection" | "difference", None) => {
                self.env.allocation(at)?;
                self.arguments(&[param("other", ty, Pass::Read)], args, at, 0, &mut writes)?;
                self.emit(Combine(match name.text {
                    "union" => SetOp::Union,
                    "intersection" => SetOp::Intersection,
                    _ => SetOp::Difference,
                }));
                ty
            }
            _ => return Err(at.error("E_METHOD", "この型で使えないメソッドです")),
        };
        Ok((result, None))
    }
}
