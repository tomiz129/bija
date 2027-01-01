use super::{
    Arg, Binding, Case, Compiler, Expr, Instruction::*, Kind, Mode, Pass, Result, Type, Value,
    constant,
};
use crate::{lexer::Token, parser::WhenArm};

impl Case {
    fn overlaps(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Int(a, b), Self::Int(c, d)) => a <= d && c <= b,
            _ => self == other,
        }
    }
}
impl super::Layout {
    pub(super) fn builtin(&self) -> bool {
        self.name.starts_with("Option{") || self.name.starts_with("Result{")
    }
}
impl<'a> Compiler<'a> {
    pub(super) fn propagate(&mut self, e: &Expr<'_>) -> Result<(Type, Option<Value>)> {
        if self.cleaning {
            return Err(e.at.error("E_DEFER", "後処理には try を使えません"));
        }
        let error = || {
            e.at.error(
                "E_TRY",
                "try には同じエラー型の Result を返す関数と式が必要です",
            )
        };
        let Type::Struct(out) = self.result else {
            return Err(error());
        };
        let (Type::Struct(input), _) = self.owned(e, None)? else {
            return Err(error());
        };
        let a = &self.env.layouts[input];
        let b = &self.env.layouts[out];
        if !a.name.starts_with("Result{")
            || !b.name.starts_with("Result{")
            || a.variants[1].1[0].ty != b.variants[1].1[0].ty
        {
            return Err(error());
        }
        let slot = self.code.slots;
        self.code.slots += 1;
        self.emit(Store(slot));
        let test = self.code.ops.len();
        self.emit(Test(slot, vec![Case::Variant(1)], 0));
        self.emit(Load(slot, e.at));
        self.emit(Field(0));
        self.emit(Variant(out, 1, 1));
        self.cleanup(0)?;
        self.emit(Return);
        self.code.ops[test] = Test(slot, vec![Case::Variant(1)], self.code.ops.len());
        self.emit(Load(slot, e.at));
        self.emit(Field(0));
        self.emit(Uninit(slot));
        Ok((a.variants[0].1[0].ty, None))
    }
    pub(super) fn enum_id(&self, e: &Expr<'_>) -> Option<usize> {
        if let Kind::Field(base, name) = &e.kind {
            let Kind::Name(module) = base.kind else {
                return None;
            };
            if self.locals.contains_key(module)
                || self.env.constants.contains_key(module)
                || self.env.constructors.contains_key(module)
            {
                return None;
            }
            return self
                .env
                .imported_types
                .get(&format!("{module}.{}", name.text))
                .copied()
                .filter(|id| !self.env.layouts[*id].variants.is_empty());
        }
        let Kind::Name(n) = e.kind else { return None };
        if self.locals.contains_key(n) {
            return None;
        }
        self.env
            .constructors
            .get(n)
            .copied()
            .filter(|id| !self.env.layouts[*id].variants.is_empty())
    }
    fn tag(&self, id: usize, name: &Token<'_>) -> Result<usize> {
        let layout = &self.env.layouts[id];
        layout
            .variants
            .iter()
            .position(|(n, _)| n == name.text)
            .ok_or_else(|| {
                name.pos.error(
                    "E_ENUM",
                    format!("{} に候補 {} はありません", layout.name, name.text),
                )
            })
    }
    pub(super) fn construct(
        &mut self,
        id: usize,
        name: &Token<'_>,
        args: &[Arg<'_>],
    ) -> Result<(Type, Option<Value>)> {
        let tag = self.tag(id, name)?;
        let params = &self.env.layouts[id].variants[tag].1;
        self.arguments(params, args, name.pos, 0, &mut vec![])?;
        if self.env.layouts[id].has_view {
            self.aggregate_roots(name.pos, params, args)?;
        }
        self.emit(Variant(id, tag, params.len()));
        Ok((Type::Struct(id), None))
    }
    fn literal_case(&self, ty: Type, e: &Expr<'_>, upper: Option<&Expr<'_>>) -> Result<Case> {
        let invalid = || {
            e.at.error("E_PATTERN", "照合対象と同じ型のリテラルを指定してください")
        };
        let number = |v: &Expr<'_>| -> Result<i128> {
            if !(matches!(v.kind, Kind::Number(_))
                || matches!(&v.kind,Kind::Neg(arg) if matches!(arg.kind,Kind::Number(_))))
            {
                return Err(invalid());
            }
            constant(self.env, v, Some(ty))?
                .integer()
                .ok_or_else(invalid)
        };
        if ty.bits().is_some() {
            let a = number(e)?;
            let b = upper.map(number).transpose()?.unwrap_or(a);
            return Ok(Case::Int(a.min(b), a.max(b)));
        }
        if upper.is_some() {
            return Err(invalid());
        }
        match (&e.kind, ty) {
            (Kind::Bool(b), Type::Bool) => Ok(Case::Bool(*b)),
            (Kind::Char(ch), Type::Char) => Ok(Case::Char(*ch)),
            (Kind::Text(s), t) if t.text() => Ok(Case::Text(s.clone())),
            _ => Err(invalid()),
        }
    }
    pub(super) fn match_arms(
        &mut self,
        subject: &Expr<'_>,
        arms: &'a [WhenArm<'a>],
    ) -> Result<bool> {
        let (mark, base) = Self::unmark(subject);
        let owns = mark == Pass::Own
            || matches!(
                base.kind,
                Kind::Call(..)
                    | Kind::Generic(..)
                    | Kind::Imported(..)
                    | Kind::Method(..)
                    | Kind::Try(_)
            );
        let loans = self.loans.len();
        let ty = if mark == Pass::Read {
            let ty = self.expr(subject)?.0;
            if matches!(ty, Type::Struct(_)) {
                self.pass(subject, mark, Pass::Read, ty, 0, &mut vec![])?;
            }
            ty
        } else {
            self.owned(subject, None)?.0
        };
        let subject_roots = if self.env.carries_view(ty) {
            self.roots(subject)?
        } else {
            vec![]
        };
        let owns = owns && !ty.borrowed();
        let ty = ty.target();
        let slot = self.code.slots;
        self.code.slots += 1;
        self.emit(Store(slot));
        let mut seen: Vec<Case> = vec![];
        let mut all_return = true;
        let mut exits = vec![];
        for (i, arm) in arms.iter().enumerate() {
            let mut bindings = vec![];
            let mut cases = vec![];
            for (e, upper) in &arm.patterns {
                let case = if let Type::Struct(id) = ty {
                    let (owner, name, args) = match &e.kind {
                        Kind::Field(base, n) => (self.enum_id(base), *n, &[][..]),
                        Kind::Method(base, n, args) => (self.enum_id(base), *n, args.as_slice()),
                        Kind::Name(n) if self.env.layouts[id].builtin() => {
                            (Some(id), Token { text: n, pos: e.at }, &[][..])
                        }
                        Kind::Call(n, args) if self.env.layouts[id].builtin() => {
                            (Some(id), Token { text: n, pos: e.at }, args.as_slice())
                        }
                        _ => return Err(e.at.error("E_PATTERN", "型名.候補 で指定してください")),
                    };
                    if owner != Some(id) || upper.is_some() {
                        return Err(e.at.error("E_PATTERN", "列挙型と候補が一致しません"));
                    }
                    let tag = self.tag(id, &name)?;
                    let params = &self.env.layouts[id].variants[tag].1;
                    if args.len() != params.len() || (!args.is_empty() && arm.patterns.len() > 1) {
                        return Err(e.at.error(
                            "E_PATTERN",
                            "データを受け取る候補は単独で、要素ごとに名前を指定してください",
                        ));
                    }
                    for (arg, p) in args.iter().zip(params) {
                        let Kind::Name(n) = arg.expr.kind else {
                            return Err(arg
                                .expr
                                .at
                                .error("E_PATTERN", "値を受け取る名前が必要です"));
                        };
                        if arg.name.is_some() {
                            return Err(arg
                                .expr
                                .at
                                .error("E_PATTERN", "パターンには名前だけを並べます"));
                        }
                        bindings.push((n, p.ty, arg.expr.at));
                    }
                    Case::Variant(tag)
                } else {
                    self.literal_case(ty, e, upper.as_ref())?
                };
                if seen.iter().any(|c| c.overlaps(&case)) {
                    return Err(e.at.error("E_PATTERN", "候補が重複しています"));
                }
                seen.push(case.clone());
                cases.push(case);
            }
            let branch = self.code.ops.len();
            if i + 1 < arms.len() {
                self.emit(Test(slot, cases, 0));
            } else if !cases.is_empty() {
                let covered = match ty {
                    Type::Bool => seen.len() == 2,
                    Type::Struct(id) => seen.len() == self.env.layouts[id].variants.len(),
                    t if t.bits().is_some() => {
                        seen.iter()
                            .map(|c| {
                                if let Case::Int(a, b) = c {
                                    *b - *a + 1
                                } else {
                                    0
                                }
                            })
                            .sum::<i128>()
                            == 1i128 << t.bits().unwrap()
                    }
                    _ => false,
                };
                if !covered {
                    return Err(subject.at.error(
                        "E_EXHAUSTIVE",
                        "match に未処理の候補があります。候補または default: を追加してください",
                    ));
                }
            }
            let outer = self.locals.clone();
            for (field, (name, ty, pos)) in bindings.into_iter().enumerate() {
                if self.locals.contains_key(name) || self.env.constants.contains_key(name) {
                    return Err(pos.error("E_DUP", "パターンの名前が重複しています"));
                }
                let local = self.code.slots;
                self.code.slots += 1;
                self.emit(Load(slot, pos));
                self.emit(Field(field));
                self.emit(Store(local));
                if self.env.carries_view(ty) {
                    self.borrows.bind(local, &subject_roots);
                }
                self.locals.insert(
                    name.into(),
                    Binding {
                        prior_types: vec![],
                        roots: if self.env.carries_view(ty) {
                            subject_roots.clone()
                        } else {
                            vec![]
                        },
                        ty,
                        slot: local,
                        mode: if owns { Mode::OwnedParam } else { Mode::Param },
                        constant: None,
                    },
                );
            }
            let returns = self.block(&arm.body)?;
            self.locals = outer;
            all_return &= returns;
            if i + 1 < arms.len() {
                if !returns {
                    exits.push(self.code.ops.len());
                    self.emit(Jump(0));
                }
                let next = self.code.ops.len();
                if let Test(_, _, miss) = &mut self.code.ops[branch] {
                    *miss = next;
                }
            }
        }
        for pc in exits {
            self.code.ops[pc] = Jump(self.code.ops.len());
        }
        self.release_slots(slot);
        self.loans.truncate(loans);
        Ok(all_return)
    }
}
