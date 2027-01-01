use super::{
    Arg, Binding, Compiler, Expr, Instruction::*, LoopJumps, Mode, Pass, Stmt, Type, Value,
};
use crate::{Element, Op, Pos, Result, lexer::Token};
impl<'a> Compiler<'a> {
    pub(super) fn slice(
        &mut self,
        name: &Token<'_>,
        owner: &Token<'_>,
        mutable: bool,
        args: &[Arg<'_>],
    ) -> Result<()> {
        if self.locals.contains_key(name.text)
            || self.env.constants.contains_key(name.text)
            || super::builtin(name.text)
            || self.signatures.contains_key(name.text)
            || self.env.constructors.contains_key(name.text)
        {
            return Err(name
                .pos
                .error("E_DUP", "スライスには新しい名前を付けてください"));
        }
        let b = self
            .locals
            .get(owner.text)
            .ok_or_else(|| owner.pos.error("E_NAME", "スライス元が未定義です"))?;
        let Type::Sequence(item, _) = b.ty else {
            return Err(owner.pos.error("E_SLICE", "配列またはリストが必要です"));
        };
        let base = b.slot;
        if mutable && !matches!(b.mode, Mode::Var | Mode::MutableParam)
            || self
                .loans
                .iter()
                .any(|(i, m, _)| *i == base && (mutable || *m))
        {
            return Err(owner.pos.error("E_BORROW", "この値は可変借用できません"));
        }
        let pc = self.code.ops.len();
        if mutable {
            self.borrows.access(pc, base, owner.pos, "E_BORROW");
        } else {
            self.borrows.read(pc, base, owner.pos);
        }
        self.emit(Load(base, owner.pos));
        let loans = self.loans.len();
        self.loans.push((base, mutable, vec![]));
        let params = ["start", "count"].map(|s| super::Parameter {
            name: s.into(),
            ty: Type::Int,
            pass: Pass::Read,
            default: None,
        });
        self.arguments(&params, args, name.pos, 0, &mut vec![])?;
        self.loans.truncate(loans);
        self.emit(Window(mutable, owner.pos));
        let slot = self.code.slots;
        self.code.slots += 1;
        self.borrows.owners.insert(base, owner.text.into());
        self.borrows.bind(slot, &[base], name.text, name.pos.line);
        if mutable {
            self.borrows.exclusive(slot);
        }
        self.locals.insert(
            name.text.into(),
            Binding {
                slot,
                ty: Type::Slice(item, mutable),
                constant: None,
                roots: vec![base],
                mode: Mode::Let,
            },
        );
        self.emit(Store(slot));
        Ok(())
    }
    pub(super) fn sequence(
        &mut self,
        items: &[Expr<'_>],
        expected: Option<Type>,
        at: Pos,
    ) -> Result<(Type, Option<Value>)> {
        if let Some(ty @ Type::Keyed(..)) = expected {
            return self.keyed_literal(ty, items, at);
        }
        let (mut element, len) = match expected {
            Some(Type::Sequence(element, len)) => (Some(element), len),
            None => (None, Some(items.len())),
            _ => return Err(at.error("E_TYPE", "配列またはリストの型が必要です")),
        };
        if len.is_none() {
            self.env.allocation(at)?;
        }
        if let Some(n) = len
            && n != items.len()
        {
            return Err(at.error("E_LENGTH", format!("要素数は {n} 個です")));
        }
        for item in items {
            let (ty, _) = self.owned(item, element.map(Element::ty))?;
            self.storable(ty, item)?;
            if let Some(t) = element {
                self.env.require(t.ty(), ty, item.at)?;
            } else {
                element = Some(Element::from_type(ty, item.at)?);
            }
        }
        let ty = Type::Sequence(
            element
                .ok_or_else(|| at.error("E_INFER", "[] の型を指定してください。例 Array{Int, 0}、List{Int}、Set{Int}、Map{String, Int}"))?,
            len,
        );
        self.emit(Sequence(ty, items.len()));
        Ok((ty, None))
    }
    pub(super) fn index(&mut self, index: &Expr<'_>, len: Option<usize>) -> Result<()> {
        let (ty, value) = self.expr(index)?;
        Type::Int.require(ty, index.at)?;
        if let Some(Value::Int(i)) = value
            && (i < 0 || len.is_some_and(|n| i as usize >= n))
        {
            return Err(index.at.error("E_INDEX", "添字が範囲外です"));
        }
        Ok(())
    }
    fn item_value(
        &mut self,
        mut target: Type,
        slot: usize,
        at: Pos,
        path: &[Token<'_>],
        operator: Option<(Op, Pos)>,
        value: &Expr<'_>,
    ) -> Result<Vec<usize>> {
        let mut fields = Vec::new();
        for field in path {
            let (i, next) = self.field(target, field.text, field.pos)?;
            fields.push(i);
            target = next;
        }
        let (ty, _) = if let Some((op, pos)) = operator {
            // The index is already evaluated. Keep one copy for the store
            // and read the old field before evaluating the right operand.
            let saved = self.code.slots;
            self.code.slots += 1;
            self.emit(Store(saved));
            self.emit(Load(saved, at));
            self.emit(Load(slot, at));
            self.emit(Load(saved, at));
            self.emit(Index(at));
            for &field in &fields {
                self.emit(Field(field));
            }
            self.binary(pos, op, (target, None), value)?
        } else {
            self.owned(value, Some(target))?
        };
        self.env.require(target, ty, value.at)?;
        self.storable(ty, value)?;
        Ok(fields)
    }
    pub(super) fn set_item(
        &mut self,
        name: &Token<'_>,
        index: &Expr<'_>,
        path: &[Token<'_>],
        operator: Option<(Op, Pos)>,
        value: &Expr<'_>,
    ) -> Result<()> {
        let b = self
            .locals
            .get(name.text)
            .ok_or_else(|| name.pos.error("E_NAME", "未宣言の名前です"))?;
        if let Type::Slice(item, mutable) = b.ty {
            if !mutable || self.loans.iter().any(|(s, _, _)| *s == b.slot) {
                return Err(name
                    .pos
                    .error("E_BORROW", "読み取り専用または借用中のスライスです"));
            }
            let slot = b.slot;
            let owner = b.roots.first().copied();
            self.emit(Load(slot, name.pos));
            self.emit(Drop);
            let mark = self.loans.len();
            if let Some(owner) = owner {
                self.loans.push((owner, true, vec![]));
            }
            self.loans.push((slot, false, vec![]));
            self.index(index, None)?;
            let fields = self.item_value(item.ty(), slot, index.at, path, operator, value)?;
            self.loans.truncate(mark);
            self.borrows
                .access(self.code.ops.len(), slot, name.pos, "E_BORROW");
            self.emit(SetWindow(slot, owner.unwrap_or(slot), fields, index.at));
            return Ok(());
        }
        if let Type::Keyed(key, Some(element)) = b.ty {
            if operator.is_some() {
                return Err(name
                    .pos
                    .error("E_SYNTAX", "Map の更新には = を使ってください"));
            }
            if !path.is_empty() {
                return Err(name
                    .pos
                    .error("E_FIELD", "Map では値全体を更新してください"));
            }
            return self.map_update(name, index, value, key, element);
        }
        let Type::Sequence(element, len) = b.ty else {
            return Err(name.pos.error("E_INDEX", "配列またはリストが必要です"));
        };
        if !matches!(b.mode, Mode::Var | Mode::MutableParam)
            || self.loans.iter().any(|(s, _, _)| *s == b.slot)
        {
            return Err(name
                .pos
                .error("E_BORROW", "借用中または変更不可の要素は更新できません"));
        }
        let slot = b.slot;
        self.emit(Load(slot, name.pos));
        self.emit(Drop);
        self.loans.push((slot, false, vec![]));
        self.index(index, len)?;
        let fields = self.item_value(element.ty(), slot, index.at, path, operator, value)?;
        self.loans.pop();
        self.borrows
            .access(self.code.ops.len(), slot, index.at, "E_BORROW");
        self.emit(SetItem(slot, fields, index.at));
        Ok(())
    }
    pub(super) fn sequence_method(
        &mut self,
        base: &Expr<'_>,
        marker: Pass,
        element: Element,
        len: Option<usize>,
        name: &Token<'_>,
        args: &[Arg<'_>],
    ) -> Result<(Type, Option<Value>)> {
        let ty = Type::Sequence(element, len);
        let mut writes = vec![];
        match name.text {
            "get" | "pop" if name.text == "get" || len.is_none() => {
                let pop = name.text == "pop";
                let item = match (element.ty(), pop) {
                    (Type::String, false) => Type::StaticString,
                    (Type::Struct(id), false) => Type::View(id),
                    (ty, _) => ty,
                };
                let option = format!("Option{{{}}}", self.env.type_name(item));
                let id = self
                    .env
                    .layouts
                    .iter()
                    .position(|l| l.name == option)
                    .ok_or_else(|| {
                        name.pos.error(
                            "E_TYPE",
                            format!("戻り値の {option} を解決できません。型を明記してください"),
                        )
                    })?;
                if pop {
                    if !args.is_empty() {
                        return Err(name.pos.error("E_ARITY", "pop に引数は不要です"));
                    }
                    self.pass(base, marker, Pass::Mut, ty, 0, &mut writes)?;
                    self.emit(PopItem(id, writes.pop().unwrap()));
                } else {
                    self.pass(base, marker, Pass::Read, ty, 0, &mut writes)?;
                    let index = super::Parameter {
                        name: "index".into(),
                        ty: Type::Int,
                        pass: Pass::Read,
                        default: None,
                    };
                    self.arguments(&[index], args, name.pos, 0, &mut writes)?;
                    self.emit(GetItem(id));
                }
                Ok((Type::Struct(id), None))
            }
            "contains" => {
                if !element.ty().equatable() {
                    return Err(name.pos.error("E_TYPE", "要素を等値比較できません"));
                }
                self.pass(base, marker, Pass::Read, ty, 0, &mut writes)?;
                let value = super::Parameter {
                    name: "value".into(),
                    ty: element.ty().target(),
                    pass: Pass::Read,
                    default: None,
                };
                self.arguments(&[value], args, name.pos, 0, &mut writes)?;
                self.emit(Contains);
                Ok((Type::Bool, None))
            }
            "length" => {
                if !args.is_empty() {
                    return Err(name.pos.error("E_ARITY", "length に引数は不要です"));
                }
                self.pass(base, marker, Pass::Read, ty, 0, &mut writes)?;
                self.emit(Count);
                Ok((Type::Int, len.map(|n| Value::Int(n as i64))))
            }
            "append" if len.is_none() => {
                self.env.allocation(name.pos)?;
                if args.len() != 1 || args[0].name.is_some_and(|n| n.text != "value") {
                    return Err(name
                        .pos
                        .error("E_ARITY", "append には要素を一つ指定してください"));
                }
                self.pass(base, marker, Pass::Mut, ty, 0, &mut writes)?;
                let (actual, _) = self.owned(&args[0].expr, Some(element.ty()))?;
                self.env.require(element.ty(), actual, args[0].expr.at)?;
                self.storable(actual, &args[0].expr)?;
                self.emit(Append(writes.pop().unwrap()));
                Ok((Type::Unit, None))
            }
            _ => Err(name
                .pos
                .error("E_METHOD", "このコレクションでは使えないメソッドです")),
        }
    }
    pub(super) fn each(
        &mut self,
        name: &Token<'_>,
        items: &Expr<'_>,
        body: &'a [Stmt<'a>],
    ) -> Result<()> {
        if self.locals.contains_key(name.text) || self.env.constants.contains_key(name.text) {
            return Err(name.pos.error("E_DUP", "ループ変数の名前が重複しています"));
        }
        let loans = self.loans.len();
        let ty = self.expr(items)?.0;
        let (Type::Sequence(element, _) | Type::Slice(element, _) | Type::Keyed(element, _)) = ty
        else {
            return Err(items.at.error("E_TYPE", "反復できるコレクションが必要です"));
        };
        self.pass(items, Pass::Read, Pass::Read, ty, 0, &mut vec![])?;
        let slot = self.code.slots;
        self.code.slots += 3;
        self.emit(Store(slot));
        self.emit(Push(Value::Int(0)));
        self.emit(Store(slot + 1));
        let start = self.code.ops.len();
        self.emit(Each(slot, 0));
        self.loops.push(LoopJumps {
            cleanup_mark: self.cleanups.len(),
            slot_mark: self.code.slots,
            ..Default::default()
        });
        self.locals.insert(
            name.text.into(),
            Binding {
                roots: vec![],
                slot: slot + 2,
                ty: element.ty(),
                mode: Mode::Param,
                constant: None,
            },
        );
        self.scoped_block(body)?;
        self.locals.remove(name.text);
        self.emit(Jump(start));
        self.finish_loop(start);
        self.code.ops[start] = Each(slot, self.code.ops.len());
        self.release_slots(slot);
        self.loans.truncate(loans);
        Ok(())
    }
}
