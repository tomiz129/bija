use super::{Binding, Compiler, Expr, Instruction::*, Kind, Mode, Type, Value};
use crate::{Pos, Result, lexer::Token};

impl Compiler<'_> {
    pub(super) fn tuple(
        &mut self,
        items: &[Expr<'_>],
        expected: Option<Type>,
        at: Pos,
    ) -> Result<(Type, Option<Value>)> {
        let Some(Type::Struct(id)) = expected else {
            return Err(at.error(
                "E_INFER",
                "タプルには (Int, Int) のように型を指定するか、その場で分割してください",
            ));
        };
        let layout = &self.env.layouts[id];
        if !layout.name.starts_with('(') || layout.fields.len() != items.len() {
            return Err(at.error("E_TUPLE", "タプルの型または要素数が一致しません"));
        }
        for (item, p) in items.iter().zip(&layout.fields) {
            let ty = self.owned(item, Some(p.ty))?.0;
            self.env.require(p.ty, ty, item.at)?;
        }
        self.emit(Make(id, items.len()));
        Ok((Type::Struct(id), None))
    }
    pub(super) fn unpack(
        &mut self,
        mode: Mode,
        names: &[Token<'_>],
        value: &Expr<'_>,
    ) -> Result<()> {
        let at = value.at;
        let mut types = vec![];
        // Evaluate the entire right side before any new name becomes visible.
        if let Kind::Tuple(items) = &value.kind {
            for item in items {
                let ty = self.owned(item, None)?.0;
                if ty == Type::Unit
                    || (self.env.carries_view(ty) && !matches!(item.kind, Kind::Text(_)))
                {
                    return Err(item.at.error("E_TUPLE", "借用や Unit を直接分割できません"));
                }
                types.push(ty);
            }
        } else {
            let Type::Struct(id) = self.owned(value, None)?.0 else {
                return Err(at.error("E_TUPLE", "タプルが必要です"));
            };
            let layout = &self.env.layouts[id];
            if !layout.name.starts_with('(') {
                return Err(at.error("E_TUPLE", "タプルが必要です"));
            }
            let stash = self.code.slots;
            self.code.slots += 1;
            self.emit(Store(stash));
            for (i, p) in layout.fields.iter().enumerate() {
                self.emit(Load(stash, at));
                self.emit(Field(i));
                types.push(p.ty);
            }
            self.emit(Uninit(stash));
        }
        if names.len() != types.len() || names.len() > 16 {
            return Err(at.error(
                "E_TUPLE",
                "タプルの要素数と名前の数を揃えてください（最大16個）",
            ));
        }
        for (name, ty) in names.iter().zip(types).rev() {
            if self.locals.contains_key(name.text)
                || self.env.constants.contains_key(name.text)
                || self.env.constructors.contains_key(name.text)
                || self.signatures.contains_key(name.text)
                || super::builtin(name.text)
            {
                return Err(name.pos.error("E_DUP", "分割先には新しい名前が必要です"));
            }
            let slot = self.code.slots;
            self.code.slots += 1;
            self.locals.insert(
                name.text.into(),
                Binding {
                    prior_types: vec![],
                    slot,
                    mode,
                    ty,
                    roots: vec![],
                    constant: None,
                },
            );
            self.emit(Store(slot));
        }
        Ok(())
    }
}
