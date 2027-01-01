use super::{Compiler, Expr, Instruction, Kind, Mode, Pass, Result, Type, Value, WriteBack};

pub(super) fn overlaps(a: &[usize], b: &[usize]) -> bool {
    a.starts_with(b) || b.starts_with(a)
}

impl Compiler<'_> {
    pub(super) fn check_loan(
        &self,
        slot: usize,
        path: &[usize],
        write: bool,
        at: crate::Pos,
    ) -> Result<()> {
        if self
            .loans
            .iter()
            .any(|(i, mutable, other)| *i == slot && (write || *mutable) && overlaps(path, other))
        {
            return Err(at.error(
                "E_BORROW",
                "同じ領域または親子のフィールドを同時に可変借用できません。読み取り結果を先に別の値で受けてください",
            ));
        }
        Ok(())
    }
    // Resolve the complete projection before checking the root load. An index
    // keeps the entire containing sequence borrowed, including dynamic indices.
    pub(super) fn projection(&self, base: &Expr<'_>) -> Result<Option<(usize, Vec<usize>, Type)>> {
        let mut root = base;
        let mut fields = vec![];
        while let Kind::Field(parent, name) = &root.kind {
            fields.push(name);
            root = parent;
        }
        let Kind::Name(n) = root.kind else {
            return Ok(None);
        };
        let Some(b) = self.locals.get(n) else {
            return Ok(None);
        };
        let mut ty = b.ty;
        let mut path = Vec::new();
        for field in fields.into_iter().rev() {
            let (index, next) = self.field(ty, field.text, field.pos)?;
            path.push(index);
            ty = next;
        }
        Ok(Some((b.slot, path, ty)))
    }

    pub(super) fn condition_type(&mut self, e: &Expr<'_>) -> Result<Type> {
        // Inspect the whole condition before folding constants. A nested call
        // argument is part of this expression, but its function body is not.
        let mut mutable = None;
        let mut logical = false;
        visit_condition(e, &mut |node| match node.kind {
            Kind::Mark(Pass::Mut, _) => {
                mutable.get_or_insert(node.at);
            }
            Kind::Binary(crate::Op::And | crate::Op::Or, ..) => logical = true,
            _ => {}
        });
        if logical && let Some(at) = mutable {
            return Err(at.error("E_CONDITION", "同じ条件式で可変借用と and・or は併用できません。毎回変更するなら先に let で結果を受け、条件付きなら if の中で変更してください"));
        }
        self.expr(e).map(|(ty, _)| ty)
    }
    pub(super) fn unmark<'a, 's>(e: &'a Expr<'s>) -> (Pass, &'a Expr<'s>) {
        if let Kind::Mark(pass, base) = &e.kind {
            (*pass, base)
        } else {
            (Pass::Read, e)
        }
    }
    pub(super) fn owned(
        &mut self,
        e: &Expr<'_>,
        expected: Option<Type>,
    ) -> Result<(Type, Option<Value>)> {
        let (marker, base) = Self::unmark(e);
        let result = self.contextual(base, expected)?;
        self.pass(base, marker, Pass::Own, result.0, 0, &mut Vec::new())?;
        Ok(result)
    }
    pub(super) fn pass(
        &mut self,
        base: &Expr<'_>,
        marker: Pass,
        expected: Pass,
        ty: Type,
        param: usize,
        writes: &mut Vec<WriteBack>,
    ) -> Result<()> {
        let at = base.at;
        let mut root = base;
        let mut fields = vec![];
        let mut indexed = false;
        loop {
            match &root.kind {
                Kind::Field(inner, _) if self.enum_id(inner).is_some() => break,
                Kind::Field(inner, name) => {
                    fields.push(name);
                    root = inner;
                }
                Kind::Index(items, _) => {
                    indexed = true;
                    root = items;
                }
                _ => break,
            }
        }
        let binding = if let Kind::Name(name) = root.kind {
            self.locals.get(name)
        } else {
            None
        };
        let copy = ty.auto_copy();
        let path = if indexed {
            vec![]
        } else {
            self.projection(base)?
                .map(|(_, p, _)| p)
                .unwrap_or_default()
        };
        match expected {
            Pass::Read => {
                if let Some(b) = binding
                    && let Some(owner) = self.borrows.aliases.get(&b.slot)
                {
                    self.loans
                        .push((*owner, true, self.borrows.paths[&b.slot].clone()));
                }
                if marker != Pass::Read {
                    return Err(at.error(
                        "E_PASS",
                        "読み取りには ! や # を付けません。否定には not を使ってください",
                    ));
                }
                if self.env.carries_view(ty) {
                    for slot in self.roots(base)? {
                        self.loans.push((slot, false, vec![]));
                    }
                }
                if let Some(b) = binding {
                    self.loans.push((b.slot, false, path));
                }
            }
            Pass::Mut => {
                let window = matches!(ty, Type::Slice(_, true));
                if ty.borrowed() && !window {
                    return Err(at.error("E_BORROW", "読み取り借用は変更できません"));
                }
                if indexed {
                    return Err(at.error("E_BORROW", "添字で選んだ要素への可変借用は未対応です。要素やフィールドへの直接代入を使ってください"));
                }
                if marker != Pass::Mut {
                    return Err(at.error("E_PASS", "変更する対象の直後に ! を付けてください"));
                }
                let b = binding
                    .ok_or_else(|| at.error("E_BORROW", "可変借用する値を var で受けてください"))?;
                if !window && !matches!(b.mode, Mode::Var | Mode::MutableParam) {
                    return Err(at.error("E_BORROW", "変更できる値を排他的に借りる必要があります"));
                }
                self.check_loan(b.slot, &path, true, at)?;
                self.borrows
                    .field_access(self.code.ops.len(), b.slot, at, "E_BORROW", &path);
                self.loans.push((b.slot, true, path.clone()));
                if let Some(owner) = self.borrows.aliases.get(&b.slot) {
                    let mut source = self.borrows.paths[&b.slot].clone();
                    source.extend_from_slice(&path);
                    self.check_loan(*owner, &source, true, at)?;
                    self.loans.push((*owner, true, source));
                }
                let window_owner = if window {
                    b.roots.first().copied()
                } else {
                    None
                };
                if let Some(owner) = window_owner {
                    if self.loans.iter().any(|(slot, _, _)| *slot == owner) {
                        return Err(at.error("E_BORROW", "スライス元を同時に借用できません"));
                    }
                    self.loans.push((owner, true, vec![]));
                }
                writes.push(WriteBack {
                    window_owner,
                    param,
                    slot: b.slot,
                    path,
                });
            }
            Pass::Own | Pass::OwnMut => {
                self.check_resource(ty, at)?;
                if matches!(ty, Type::Slice(..)) {
                    return Err(at.error("E_SLICE", "スライスの所有や複製はできません"));
                }
                if marker == Pass::Mut {
                    return Err(at.error("E_PASS", "所有値が必要なため ! は使えません"));
                }
                if !copy
                    && (!fields.is_empty() || indexed)
                    && self
                        .borrows
                        .calls
                        .contains_key(&(root.at.line, root.at.column))
                {
                    return Err(
                        at.error("E_MOVE", "借用結果のフィールドから所有権を移動できません")
                    );
                }
                // A generic body may transfer an owned parameter by copying.
                if self.generic
                    && copy
                    && marker == Pass::Own
                    && fields.is_empty()
                    && !indexed
                    && binding.is_some_and(|b| b.mode == Mode::OwnedParam)
                {
                    return Ok(());
                }
                if copy
                    || matches!(root.kind, Kind::Name("None"))
                    || self.enum_id(root).is_some()
                    || !matches!(root.kind, Kind::Name(_))
                {
                    if marker != Pass::Read {
                        return Err(
                            at.error("E_MOVE", "コピー可能な値や一時的な所有値に # は不要です")
                        );
                    }
                    return Ok(());
                }
                if marker != Pass::Own {
                    if let Kind::Name(name) = base.kind
                        && binding
                            .is_some_and(|b| !matches!(b.mode, Mode::Param | Mode::MutableParam))
                    {
                        return Err(at.error("E_MOVE", format!("所有権を渡す場合は {name}# と書いてください。移動後は {name} を使えません")));
                    }
                    return Err(at.error(
                        "E_MOVE",
                        "この値は移動できません。所有値を作るか読み取りで渡してください",
                    ));
                }
                let b = binding
                    .ok_or_else(|| at.error("E_MOVE", "ファイル定数から所有権を移動できません"))?;
                if indexed || !fields.is_empty() {
                    return Err(at.error("E_MOVE", "フィールドだけの移動は未対応です"));
                }
                if matches!(b.mode, Mode::Param | Mode::MutableParam)
                    || self.loans.iter().any(|(i, _, _)| *i == b.slot)
                {
                    return Err(at.error("E_MOVE", "借用中の値から所有権を移動できません"));
                }
                self.borrows
                    .access(self.code.ops.len() - 1, b.slot, at, "E_MOVE");
                // The immediately preceding load becomes a consuming read.
                *self.code.ops.last_mut().expect("local load") = Instruction::Take(b.slot, at);
            }
        }
        Ok(())
    }
}

fn visit_condition(e: &Expr<'_>, visit: &mut impl FnMut(&Expr<'_>)) {
    use Kind::*;
    visit(e);
    match &e.kind {
        Unit | Text(_) | Char(_) | Number(_) | Bool(_) | Name(_) => {}
        Cast(x, _) | Try(x) | Field(x, _) | Mark(_, x) | Not(x) | Invert(x) | Neg(x) => {
            visit_condition(x, visit)
        }
        Binary(_, x, y) | Index(x, y) | Entry(x, y) => {
            visit_condition(x, visit);
            visit_condition(y, visit);
        }
        Sequence(xs) | Tuple(xs) | Interpolate(xs) => {
            for x in xs {
                visit_condition(x, visit);
            }
        }
        Method(_, _, args)
        | Imported(_, _, _, args)
        | New(_, args)
        | Generic(_, _, args)
        | Call(_, args) => {
            if let Method(receiver, ..) = &e.kind {
                visit_condition(receiver, visit);
            }
            for arg in args {
                visit_condition(&arg.expr, visit);
            }
        }
    }
}
