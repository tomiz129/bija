//! Keep scope cleanup beside control flow so every exit releases the right locals.
use super::{
    Binding, Compiler, Deferred, Instruction, Kind, LoopJumps, Mode, Parameter, Pass, Pos, Profile,
    Result, Stmt, Type, Value,
};

impl<'a> Compiler<'a> {
    pub(super) fn finish_loop(&mut self, next: usize) -> bool {
        let jumps = self.loops.pop().unwrap();
        for &pc in &jumps.breaks {
            self.code.ops[pc] = Instruction::Jump(self.code.ops.len());
        }
        for pc in jumps.continues {
            self.code.ops[pc] = Instruction::Jump(next);
        }
        jumps.breaks.is_empty()
    }

    fn dispose(&mut self, slot: usize, function: usize) {
        use Instruction::*;
        self.emit(TakeLive(slot, self.code.ops.len() + 3));
        self.emit(Call(function, vec![], self.code.at));
        self.emit(Drop);
    }
    pub(super) fn check_resource(&self, ty: Type, at: Pos) -> Result<()> {
        if self.env.destructor(ty).is_some()
            && !self
                .resource_target
                .is_some_and(|p| p.line == at.line && p.column == at.column)
        {
            return Err(at.error(
                "E_DROP",
                "破棄処理のある値は変数に受けるか、所有権を返してください",
            ));
        }
        Ok(())
    }
    // Resolve names in the registration scope but read their slots at each exit.
    pub(super) fn cleanup(&mut self, mark: usize) -> Result<()> {
        for i in (mark..self.cleanups.len()).rev() {
            let (locals, call) = match &self.cleanups[i] {
                Deferred::Explicit { locals, call } => (locals.clone(), *call),
                Deferred::Destructor(slot, function) => {
                    self.dispose(*slot, *function);
                    continue;
                }
            };
            let previous = std::mem::replace(&mut self.locals, locals);
            self.cleaning = true;
            let result = self.expr(call);
            self.cleaning = false;
            self.locals = previous;
            self.env.require(Type::Unit, result?.0, call.at)?;
            self.emit(Instruction::Drop);
        }
        Ok(())
    }

    pub(super) fn release_slots(&mut self, start: usize) {
        if self.code.slots > start {
            self.emit(Instruction::Release(start, self.code.slots));
        }
    }
    pub(super) fn scoped_block(&mut self, body: &'a [Stmt<'a>]) -> Result<bool> {
        let outer = self.locals.clone();
        let start = self.code.slots;
        let result = self.block(body);
        self.release_slots(start);
        self.locals = outer;
        result
    }

    pub(super) fn block(&mut self, body: &'a [Stmt<'a>]) -> Result<bool> {
        use Instruction::*;
        let mark = self.cleanups.len();
        let mut returned = false;
        for stmt in body {
            match stmt {
                Stmt::Unsafe(scope, reason, body) => {
                    if self.env.profile != Profile::System {
                        return Err(scope.pos.error("E_SYSTEM", "unsafe は System 専用です"));
                    }
                    self.code.audit.push((
                        self.current_name.clone(),
                        scope.pos.error(
                            if scope.text == "mmio" { "MMIO" } else { "CALL" },
                            reason.clone(),
                        ),
                    ));
                    let previous = self.permission.replace(scope.text);
                    let result = self.scoped_block(body);
                    self.permission = previous;
                    returned |= result?;
                }
                Stmt::Slice(name, owner, mutable, args) => {
                    self.slice(name, owner, *mutable, args)?
                }
                Stmt::Unpack(mode, names, value) => self.unpack(*mode, names, value)?,
                Stmt::Declare(mode, name, annotation, init) => {
                    if self.env.constants.contains_key(name.text) {
                        return Err(name
                            .pos
                            .error("E_DUP", "ファイル定数と名前が重複しています"));
                    }
                    let (ty, constant) = if let Some(init) = init {
                        self.resource_target = Some(Self::unmark(init).1.at);
                        let (ty, value) = if *mode == Mode::Let
                            && matches!(
                                init.kind,
                                Kind::Call(..)
                                    | Kind::Method(..)
                                    | Kind::Generic(..)
                                    | Kind::Imported(..)
                            ) {
                            // A returned slice is a fresh loan, never a copy of a binding.
                            self.borrows.destination = Some((init.at.line, init.at.column));
                            let result = self.contextual(init, *annotation)?;
                            self.borrows.destination = None;
                            if !matches!(result.0, Type::Slice(..) | Type::Exclusive(_)) {
                                self.pass(init, Pass::Read, Pass::Own, result.0, 0, &mut vec![])?;
                            }
                            result
                        } else {
                            self.owned(init, *annotation)?
                        };
                        self.resource_target = None;
                        if let Some(expected) = annotation {
                            self.env.require(*expected, ty, init.at)?
                        }
                        if ty == Type::Unit {
                            return Err(init.at.error("E_TYPE", "Unit は変数に格納できません"));
                        }
                        (ty, value)
                    } else {
                        (annotation.expect("typed let"), None)
                    };
                    if self.locals.contains_key(name.text) {
                        return Err(name.pos.error(
                            "E_DUP",
                            format!("{} は宣言済みです。別の名前を使ってください", name.text),
                        ));
                    }
                    let roots = if self.env.carries_view(ty) {
                        if let Some(init) = init {
                            // The VM keeps the backing bytes of an inline grapheme
                            // selection alive with the local Option, never past a return.
                            if matches!(&init.kind,Kind::Method(base,n,_) if n.text=="at" && matches!(base.kind,Kind::Call("String",_)))
                            {
                                vec![self.code.slots]
                            } else {
                                self.roots(init)?
                            }
                        } else {
                            vec![]
                        }
                    } else {
                        vec![]
                    };
                    if !roots.is_empty() && *mode == Mode::Var {
                        return Err(name
                            .pos
                            .error("E_LIFETIME", "借用結果は let で受けてください"));
                    }
                    let slot = self.code.slots;
                    self.code.slots += 1;
                    if let ([owner], Some(init)) = (roots.as_slice(), init) {
                        let key = (init.at.line, init.at.column);
                        let source = if let Kind::Method(base, name, _) = &init.kind
                            && matches!(name.text, "trim" | "at" | "get")
                            && !self.borrows.calls.contains_key(&key)
                        {
                            self.projection(base)?.map(|(i, p, _)| (i, p))
                        } else {
                            self.borrows.returned_fields.get(&key).cloned()
                        };
                        if let Some((root, path)) = source
                            && *owner == root
                        {
                            self.borrows.held_fields.insert(slot, path);
                        }
                    }
                    for &root in &roots {
                        if let Some((key, _)) = self.locals.iter().find(|(_, b)| b.slot == root) {
                            self.borrows.owners.insert(root, key.clone());
                        }
                    }
                    self.borrows.bind(slot, &roots, name.text, name.pos.line);
                    if let Some(dtor) = self.env.destructor(ty) {
                        self.cleanups.push(Deferred::Destructor(slot, dtor));
                    }
                    let alias = matches!(ty, Type::Exclusive(_));
                    if alias {
                        self.borrows.alias(slot, roots[0]);
                    }
                    if matches!(ty, Type::Slice(_, true)) {
                        self.borrows.exclusive(slot);
                    }
                    if self.env.collect_hints && annotation.is_none() && !self.generic {
                        let mut label = self.env.type_name(ty);
                        if roots.len() == 1
                            && let Some((owner, binding)) =
                                self.locals.iter().find(|(_, b)| b.slot == roots[0])
                        {
                            label.push_str(" from ");
                            label.push_str(owner);
                            if let Some(path) = self
                                .borrows
                                .paths
                                .get(&slot)
                                .or_else(|| self.borrows.held_fields.get(&slot))
                            {
                                let mut current = binding.ty;
                                for &index in path {
                                    let Type::Struct(id) = current else { break };
                                    let Some(field) = self.env.layouts[id].fields.get(index) else {
                                        break;
                                    };
                                    label.push('.');
                                    label.push_str(&field.name);
                                    current = field.ty;
                                }
                            }
                        }
                        self.code.hints.push((
                            Pos {
                                line: name.pos.line,
                                column: name.pos.column + name.text.chars().count(),
                            },
                            label,
                        ));
                    }
                    self.locals.insert(
                        name.text.to_owned(),
                        Binding {
                            slot,
                            roots,
                            ty: if alias { ty.target() } else { ty },
                            mode: if alias { Mode::MutableParam } else { *mode },
                            constant: if *mode == Mode::Var { None } else { constant },
                        },
                    );
                    self.emit(if init.is_some() {
                        Store(slot)
                    } else {
                        Uninit(slot)
                    });
                }
                Stmt::Assign(name, path, value) => {
                    if self.env.constants.contains_key(name.text) {
                        return Err(name.pos.error("E_ASSIGN", "ファイル定数は再代入できません"));
                    }
                    let b = self.locals.get(name.text).cloned().ok_or_else(|| {
                        name.pos
                            .error("E_NAME", format!("未宣言の名前 {}", name.text))
                    })?;

                    if self.env.destructor(b.ty).is_some() && path.is_empty() {
                        if b.mode == Mode::MutableParam {
                            return Err(name
                                .pos
                                .error("E_DROP", "借用中の資源全体は置き換えられません"));
                        }
                        self.resource_target = Some(Self::unmark(value).1.at);
                    }
                    if b.mode == Mode::Let && path.is_empty() {
                        let (ty, _) = self.owned(value, Some(b.ty))?;
                        if self.env.carries_view(ty) && !self.roots(value)?.is_empty() {
                            return Err(value
                                .at
                                .error("E_LIFETIME", "借用は宣言と同時に初期化してください"));
                        }
                        self.env.require(b.ty, ty, value.at)?;
                        self.resource_target = None;
                        self.emit(Init(b.slot, name.pos));
                        continue;
                    }
                    if !matches!(b.mode, Mode::Var | Mode::MutableParam) {
                        return Err(name.pos.error("E_ASSIGN", "再代入できるのは var だけです"));
                    }
                    let mut target = b.ty;
                    let mut fields = vec![];
                    for field in path {
                        let (i, next) = self.field(target, field.text, field.pos)?;
                        fields.push(i);
                        target = next;
                    }
                    let (ty, _) = self.owned(value, Some(target))?;
                    if self.env.carries_view(ty) && !self.roots(value)?.is_empty() {
                        return Err(value
                            .at
                            .error("E_LIFETIME", "借用結果は新しい let で受けてください"));
                    }
                    self.resource_target = None;
                    self.env.require(target, ty, value.at)?;
                    self.check_loan(b.slot, &fields, true, name.pos)?;
                    self.borrows.field_access(
                        self.code.ops.len(),
                        b.slot,
                        name.pos,
                        "E_BORROW",
                        &fields,
                    );
                    if fields.is_empty() && !self.borrows.aliases.contains_key(&b.slot) {
                        if let Some(dtor) = self.env.destructor(b.ty) {
                            self.dispose(b.slot, dtor);
                        }
                        self.emit(Store(b.slot))
                    } else {
                        self.emit(Update(b.slot, fields, name.pos))
                    }
                }
                Stmt::Defer(call) => {
                    if !matches!(
                        call.kind,
                        Kind::Call(..) | Kind::Generic(..) | Kind::Imported(..) | Kind::Method(..)
                    ) {
                        return Err(call.at.error(
                            "E_DEFER",
                            "defer の後に Unit を返す呼び出しを書いてください",
                        ));
                    }
                    self.cleanups.push(Deferred::Explicit {
                        locals: self.locals.clone(),
                        call,
                    });
                }
                Stmt::LoopControl(at, exit) => {
                    if let Some(jumps) = self.loops.last() {
                        let start = jumps.slot_mark;
                        self.cleanup(jumps.cleanup_mark)?;
                        self.release_slots(start);
                    }
                    let jumps = self.loops.last_mut().ok_or_else(|| {
                        at.error("E_LOOP", "break と continue は for の中で使ってください")
                    })?;
                    let list = if *exit {
                        &mut jumps.breaks
                    } else {
                        &mut jumps.continues
                    };
                    list.push(self.code.ops.len());
                    self.emit(Jump(0));
                }
                Stmt::Each(name, items, body) => self.each(name, items, body)?,
                Stmt::SetItem(name, index, path, operator, value) => {
                    self.set_item(name, index, path, *operator, value)?
                }
                Stmt::Range(name, args, body) => {
                    let at = name.pos;
                    if self.locals.contains_key(name.text)
                        || self.env.constants.contains_key(name.text)
                    {
                        return Err(at.error("E_DUP", "ループ変数の名前が重複しています"));
                    }
                    let params = ["start", "end", "step"].map(|key| Parameter {
                        name: key.into(),
                        ty: Type::Int,
                        pass: Pass::Read,
                        default: (key == "step").then_some(Value::Int(1)),
                    });
                    let previous = self.loans.len();
                    let args = self.arguments(&params, args, at, 0, &mut vec![])?;
                    self.loans.truncate(previous);
                    if args.is_some_and(|v| v[2] == Value::Int(0)) {
                        return Err(at.error("E_RANGE", "range の step に 0 は使えません"));
                    }
                    let slot = self.code.slots;
                    self.code.slots += 3;
                    let start = self.code.ops.len();
                    self.emit(RangeStart(slot, at, 0));
                    self.loops.push(LoopJumps {
                        cleanup_mark: self.cleanups.len(),
                        slot_mark: self.code.slots,
                        ..Default::default()
                    });
                    self.locals.insert(
                        name.text.into(),
                        Binding {
                            slot,
                            roots: vec![],
                            ty: Type::Int,
                            mode: Mode::LoopIndex,
                            constant: None,
                        },
                    );
                    self.scoped_block(body)?;
                    self.locals.remove(name.text);
                    let next = self.code.ops.len();
                    self.emit(RangeNext(slot, start + 1));
                    self.finish_loop(next);
                    self.code.ops[start] = RangeStart(slot, at, self.code.ops.len());
                    self.release_slots(slot);
                }
                Stmt::Branch {
                    at,
                    repeat,
                    condition,
                    body,
                } => {
                    let start = self.code.ops.len();
                    Type::Bool.require(self.condition_type(condition)?, *at)?;
                    let jump = self.code.ops.len();
                    self.emit(Unless(0));
                    if *repeat {
                        self.loops.push(LoopJumps {
                            cleanup_mark: self.cleanups.len(),
                            slot_mark: self.code.slots,
                            ..Default::default()
                        });
                    }
                    self.scoped_block(body)?;
                    let infinite = *repeat && matches!(condition.kind, Kind::Bool(true));
                    if *repeat {
                        self.emit(Jump(start));
                        let no_break = self.finish_loop(start);
                        returned |= infinite && no_break;
                    }
                    self.code.ops[jump] = if infinite {
                        Drop
                    } else {
                        Unless(self.code.ops.len())
                    };
                }
                Stmt::Match(subject, arms) => {
                    returned |= self.match_arms(subject, arms)?;
                }
                Stmt::When(arms) => {
                    let mut exits = Vec::new();
                    let mut all_return = arms.last().is_some_and(|arm| arm.condition.is_none());
                    for arm in arms {
                        let skip = if let Some(condition) = &arm.condition {
                            Type::Bool.require(self.condition_type(condition)?, condition.at)?;
                            let pos = self.code.ops.len();
                            self.emit(Unless(0));
                            Some(pos)
                        } else {
                            None
                        };
                        let returns = self.scoped_block(&arm.body)?;
                        all_return &= returns;
                        if let Some(pos) = skip {
                            if !returns {
                                exits.push(self.code.ops.len());
                                self.emit(Jump(0));
                            }
                            self.code.ops[pos] = Unless(self.code.ops.len());
                        }
                    }
                    for pos in exits {
                        self.code.ops[pos] = Jump(self.code.ops.len());
                    }
                    returned |= all_return;
                }
                Stmt::Return(at, value) => {
                    let start = self.borrows.returned.len();
                    let loans = self.loans.len();
                    if let Some(e) = value {
                        if matches!(self.result, Type::Exclusive(_)) {
                            let (marker, base) = Self::unmark(e);
                            let mut root = base;
                            let mut fields = vec![];
                            while let Kind::Field(parent, field) = &root.kind {
                                fields.push(field);
                                root = parent;
                            }
                            let Kind::Name(name) = root.kind else {
                                return Err(e.at.error(
                                    "E_LIFETIME",
                                    "可変引数を return 名前! の形で返してください",
                                ));
                            };
                            let ty = self.expr(base)?.0;
                            let Some(b) = self.locals.get(name) else {
                                return Err(e.at.error("E_LIFETIME", "可変引数が必要です"));
                            };
                            if marker != Pass::Mut
                                || b.mode != Mode::MutableParam
                                || b.slot >= self.code.params.len()
                            {
                                return Err(e.at.error(
                                    "E_LIFETIME",
                                    "可変引数を return 名前! の形で返してください",
                                ));
                            }
                            self.env.require(self.result.target(), ty, e.at)?;
                            let mut path = vec![];
                            let mut parent = b.ty;
                            for field in fields.into_iter().rev() {
                                if parent.borrowed() {
                                    return Err(e.at.error(
                                        "E_LIFETIME",
                                        "読み取り借用を通じて可変借用を返せません",
                                    ));
                                }
                                let (i, next) = self.field(parent, field.text, field.pos)?;
                                path.push(i);
                                parent = next;
                            }
                            if self
                                .borrows
                                .return_path
                                .replace(path.clone())
                                .is_some_and(|old| old != path)
                            {
                                return Err(e.at.error(
                                    "E_FROM",
                                    "すべての経路で同じフィールドを返してください",
                                ));
                            }
                            self.borrows.returned.push(b.slot);
                        } else if self.result.borrowed() {
                            let ty = if matches!(e.kind, Kind::Conditional(..)) {
                                self.contextual(e, Some(self.result))?.0
                            } else {
                                self.expr(e)?.0
                            };
                            self.env.require(self.result.target(), ty.target(), e.at)?;
                            let roots = if matches!(ty, Type::Slice(..))
                                && let Kind::Name(name) = e.kind
                            {
                                let b = &self.locals[name];
                                if b.roots.is_empty() {
                                    return Err(e
                                        .at
                                        .error("E_LIFETIME", "引数のスライス自体は返せません"));
                                }
                                self.loans.push((b.slot, false, vec![]));
                                b.roots.clone()
                            } else {
                                self.roots(e)?
                            };
                            self.borrows.returned.extend(roots);
                            if self.result == Type::StaticString {
                                self.emit(ReadText)
                            }
                        } else {
                            self.resource_target = Some(Self::unmark(e).1.at);
                            let (ty, _) = self.owned(e, Some(self.result))?;
                            self.resource_target = None;
                            self.env.require(self.result, ty, e.at)?;
                            if self.env.carries_view(ty) {
                                let roots = self.roots(e)?;
                                self.borrows.returned.extend(roots);
                            }
                        }
                    } else {
                        self.result.require(Type::Unit, *at)?;
                        self.emit(Push(Value::Unit))
                    }
                    self.loans.extend(
                        self.borrows.returned[start..]
                            .iter()
                            .map(|&i| (i, false, vec![])),
                    );
                    self.cleanup(0)?;
                    self.loans.truncate(loans);
                    self.emit(Return);
                    returned = true;
                }
                Stmt::Expr(e) => {
                    if let Type::Struct(id) = self.expr(e)?.0
                        && self.env.layouts[id].name.starts_with("Result{")
                    {
                        return Err(e.at.error(
                            "E_RESULT",
                            "Result は match または try で処理するか変数に保存してください",
                        ));
                    }
                    self.emit(Drop)
                }
            }
        }
        self.cleanup(mark)?;
        self.cleanups.truncate(mark);
        Ok(returned)
    }
}
