//! Share argument ordering, inference and write-back rules across call sites.
use super::{
    Arg, Compiler, Deferred, Instruction, Kind, Parameter, Pass, Pos, Result, Signature, Type,
    Value, WriteBack,
};

impl<'a> Compiler<'a> {
    pub(super) fn make_record(
        &mut self,
        id: usize,
        args: &[Arg<'_>],
        at: Pos,
    ) -> Result<(Type, Option<Value>)> {
        use Instruction::Make;
        self.check_resource(Type::Struct(id), at)?;
        let layout = &self.env.layouts[id];
        if !layout.variants.is_empty() {
            return Err(at.error("E_ENUM", "列挙型は型名.候補で生成してください"));
        }
        if let Some(arg) = args.iter().find(|a| a.name.is_none()) {
            return Err(arg
                .expr
                .at
                .error("E_FIELD", "構造体の生成にはフィールド名が必要です"));
        }
        let fields = self.arguments(&layout.fields, args, at, 0, &mut Vec::new())?;
        if layout.has_view {
            self.aggregate_roots(at, &layout.fields, args)?;
        }
        self.emit(Make(id, layout.fields.len()));
        Ok((
            Type::Struct(id),
            fields.map(|v| Value::record(&self.env.identity, id, v)),
        ))
    }
    pub(super) fn generic_call(
        &mut self,
        name: &str,
        types: &[Type],
        args: &[Arg<'_>],
        at: Pos,
    ) -> Result<(Type, Option<Value>)> {
        use Instruction::Call;
        let key = format!("{name}{types:?}");
        let sig = self
            .signatures
            .get(&key)
            .ok_or_else(|| at.error("E_GENERIC", format!("{name} の型引数を確認してください")))?;
        let start = self.loans.len();
        let mut writes = vec![];
        self.call_arguments(sig, args, at, 0, &mut writes)?;
        self.loans.truncate(start);
        self.record_call(at, sig, None, args)?;
        self.emit(Call(sig.index, writes, at));
        Ok((sig.result, None))
    }
    pub(super) fn infer_call(
        &mut self,
        name: &str,
        args: &[Arg<'_>],
        at: Pos,
        expected: Option<Type>,
    ) -> Result<(Type, Option<Value>)> {
        use crate::parser::Target;
        let (factory, function) = self.inference.unwrap();
        if let Some(target) = factory.target(function, at) {
            return match target {
                Target::Record(id) => self.make_record(id, args, at),
                Target::Function(types) => self.generic_call(name, &types, args, at),
            };
        }
        // This pass will be discarded, including its bytecode. No expression
        // is executed while discovering types, even for nested calls.
        let mut actual = Vec::new();
        for arg in args {
            let (_, e) = Self::unmark(&arg.expr);
            let number = matches!(e.kind, Kind::Number(_))
                || matches!(&e.kind,Kind::Neg(x) if matches!(x.kind,Kind::Number(_)));
            let ty = match &e.kind {
                _ if number => Some(Type::Int),
                Kind::Name("None") | Kind::Call("Some" | "Ok" | "Err", _) => None,
                Kind::Sequence(v) if v.is_empty() => None,
                _ => Some(self.expr(e)?.0),
            };
            if matches!(ty, Some(Type::Slice(..))) {
                return Err(e
                    .at
                    .error("E_SLICE", "スライスを型引数にすることはできません"));
            }
            actual.push((ty, number));
        }
        factory.infer(function, name, at, args, &actual, expected)?;
        Err(at.error("E_SPECIALIZE", "型引数を具体化します"))
    }
    // A receiver is supplied by method syntax. A pipeline, in contrast,
    // supplies an unlabeled first parameter and cannot satisfy this contract.
    pub(super) fn call_arguments(
        &mut self,
        sig: &Signature,
        args: &[Arg<'_>],
        at: Pos,
        offset: usize,
        writes: &mut Vec<WriteBack>,
    ) -> Result<()> {
        let params = &sig.params[offset..];
        if sig.named_only
            && let Some(arg) = args.iter().find(|arg| arg.name.is_none())
        {
            if arg.piped {
                return Err(at.error(
                    "E_NAMED",
                    "named の関数にはパイプラインで渡せません。引数名を指定して呼び出してください",
                ));
            }
            if args.iter().all(|a| a.name.is_none())
                && let Some(first) = params.first()
            {
                return Err(arg.expr.at.error("E_NAMED", format!("この呼び出しではすべての引数に名前が必要です。{} = 値 のように指定してください", first.name)));
            }
        }
        self.arguments(params, args, at, offset, writes)?;
        Ok(())
    }

    // Evaluate explicit arguments in source order, then permute the VM stack.
    pub(super) fn arguments(
        &mut self,
        params: &[Parameter],
        args: &[Arg<'_>],
        at: Pos,
        offset: usize,
        writes: &mut Vec<WriteBack>,
    ) -> Result<Option<Vec<Value>>> {
        let guard_mark = self.cleanups.len();
        let mut constants = vec![None; params.len()];
        let mut positions = vec![None; params.len()];
        let named = args
            .iter()
            .find(|a| !a.piped)
            .is_some_and(|a| a.name.is_some());
        for (i, arg) in args.iter().enumerate() {
            let pos = arg.name.map_or(arg.expr.at, |t| t.pos);
            if !arg.piped && named != arg.name.is_some() {
                return Err(pos.error("E_MIXED", "位置引数と名前付き引数は混在できません"));
            }
            let slot = if let Some(label) = arg.name {
                params
                    .iter()
                    .position(|p| p.name == label.text)
                    .ok_or_else(|| {
                        pos.error(
                            "E_ARG",
                            format!("未定義の引数名またはフィールド名 {}", label.text),
                        )
                    })?
            } else if i >= params.len() {
                return Err(pos.error("E_ARITY", "引数が多すぎます"));
            } else {
                i
            };
            if let Some(previous) = positions[slot].replace(i) {
                let first = &args[previous];
                let origin = first.name.map_or(first.expr.at, |t| t.pos);
                return Err(pos.error(
                    "E_DUP",
                    format!(
                        "{} が重複しています（最初の指定は {}行{}列）",
                        params[slot].name, origin.line, origin.column
                    ),
                ));
            }
            let (marker, base) = Self::unmark(&arg.expr);
            let param = &params[slot];
            let saved = self.resource_target;
            let transfer = matches!(param.pass, Pass::Own | Pass::OwnMut)
                && self.env.destructor(param.ty).is_some();
            if transfer {
                self.resource_target = Some(base.at);
            }
            let (ty, value) = self.contextual(
                base,
                if param.pass == Pass::Read && param.ty == Type::String {
                    None
                } else {
                    Some(param.ty)
                },
            )?;
            let shared_slice =
                matches!((param.ty,ty),(Type::Slice(a,false),Type::Slice(b,true)) if a==b);
            if !shared_slice && !(param.pass == Pass::Read && param.ty == ty.target()) {
                self.env.require(param.ty, ty, arg.expr.at)?;
            }
            self.pass(base, marker, params[slot].pass, ty, slot + offset, writes)?;
            self.resource_target = saved;
            // Until the last argument succeeds this frame owns the evaluated
            // resources. An early try exit must dispose them in evaluation order reversed.
            if transfer && i + 1 < args.len() {
                let guard = self.code.slots;
                self.code.slots += 1;
                self.emit(Instruction::Store(guard));
                self.emit(Instruction::Load(guard, pos));
                self.cleanups.push(Deferred::Destructor(
                    guard,
                    self.env.destructor(param.ty).unwrap(),
                ));
            }
            constants[slot] = value;
        }
        while self.cleanups.len() > guard_mark {
            let Some(Deferred::Destructor(slot, _)) = self.cleanups.pop() else {
                unreachable!()
            };
            self.emit(Instruction::Uninit(slot));
        }
        let mut next = args.len();
        for (i, (param, slot)) in params.iter().zip(&mut positions).enumerate() {
            if slot.is_none() {
                let value = param.default.clone().ok_or_else(|| {
                    at.error("E_ARITY", format!("{} の指定が必要です", param.name))
                })?;
                constants[i] = Some(value.clone());
                self.emit(Instruction::Push(value));
                *slot = Some(next);
                next += 1;
            }
        }
        // positions[dest] is the source index. Undo the permutation in reverse.
        let mut swaps = vec![];
        for i in 0..positions.len() {
            while positions[i] != Some(i) {
                let j = positions[i].unwrap();
                positions.swap(i, j);
                swaps.push((i, j));
            }
        }
        for (i, j) in swaps.into_iter().rev() {
            self.emit(Instruction::Swap(params.len() - i, params.len() - j));
        }
        Ok(constants.into_iter().collect())
    }
}
