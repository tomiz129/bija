use crate::compiler::Instruction;
include!("runtime.rs");
struct Frame {
    function: usize,
    pc: usize,
    base: usize,
}

impl Program {
    /// Run a function with typed host arguments, writing print output to the supplied sink.
    pub fn run(&self, entry: &str, args: &[Value], output: impl Write) -> Result<Value> {
        self.invoke(entry, args, output, &[], &mut std::io::empty())
    }
    /// Only these explicitly supplied values are visible to args().
    pub fn run_cli(&self, values: &[std::ffi::OsString], output: impl Write) -> Result<Value> {
        self.run_with_input(values, std::io::empty(), output)
    }
    /// The host grants input explicitly. Evaluation never opens a path.
    pub fn run_with_input(
        &self,
        values: &[std::ffi::OsString],
        mut input: impl std::io::BufRead,
        output: impl Write,
    ) -> Result<Value> {
        self.invoke("main", &[], output, values, &mut input)
    }
    fn invoke(
        &self,
        entry: &str,
        args: &[Value],
        output: impl Write,
        values: &[std::ffi::OsString],
        input: &mut dyn std::io::BufRead,
    ) -> Result<Value> {
        let function = self.function_index(entry).ok_or_else(|| {
            Pos { line: 1, column: 1 }.error("E_ENTRY", format!("関数 {entry} が必要です"))
        })?;
        let code = &self.functions[function];
        if args.len() > code.params.len() {
            return Err(code.at.error(
                "E_ARITY",
                format!("{entry} の引数は{}個です", code.params.len()),
            ));
        }
        for (v, (at, ty, _)) in args.iter().zip(&code.params) {
            if let Value::Window(items, range, _) = v
                && (!Arc::ptr_eq(&items.owner, self.identity())
                    || !matches!(items.ty, crate::Type::Sequence(..))
                    || items.items.get(range.clone()).is_none())
            {
                return Err(at.error("E_SLICE", "スライス元または範囲が不正です"));
            }
            if let Value::Items(items) = v
                && !Arc::ptr_eq(&items.owner, self.identity())
            {
                return Err(at.error("E_TYPE", "別のプログラムの配列は渡せません"));
            }
            if let Value::Struct(r) = v
                && !Arc::ptr_eq(&r.owner, self.identity())
            {
                return Err(at.error("E_TYPE", "別のプログラムの構造体は渡せません"));
            }
            ty.require(v.ty(), *at)?
        }
        // Each frame owns its arguments, local slots and expression operands in that order.
        let mut stack = args.to_vec();
        for (at, _, default) in &code.params[args.len()..] {
            stack.push(
                default
                    .clone()
                    .ok_or_else(|| at.error("E_ARITY", "必須引数が不足しています"))?,
            );
        }
        self.execute(function, &mut stack, output, &mut [], values, input)
    }
    pub(crate) fn execute(
        &self,
        function: usize,
        stack: &mut Vec<Value>,
        mut output: impl Write,
        moved: &mut [bool],
        values: &[std::ffi::OsString],
        input: &mut dyn std::io::BufRead,
    ) -> Result<Value> {
        stack.resize(self.functions[function].slots, Value::Unit);
        let mut frames = Vec::new();
        let mut frame = Frame {
            function,
            pc: 0,
            base: 0,
        };
        loop {
            use Instruction::*;
            let code = &self.functions[frame.function];
            let instruction = &code.ops[frame.pc];
            frame.pc += 1;
            match *instruction {
                Push(ref v) => stack.push(v.clone()),
                Sequence(ty, count) => self.op_sequence(stack, ty, count),
                GetItem(id) => self.op_get_item(stack, id),
                PopItem(id, ref write) => self.op_pop_item(stack, frame.base, id, write),
                Keyed(ty, count, at) => self.op_keyed(stack, ty, count, at)?,
                MapRead(option, at) => self.op_map_read(stack, option, at)?,
                MapUpdate(slot, at) => self.op_map_update(stack, frame.base, slot, at)?,
                EditKeys(ref write, add, map) => {
                    self.op_edit_keys(stack, frame.base, write, add, map)
                }
                Combine(op) => self.op_combine(stack, op),
                Contains => self.op_contains(stack),
                Count => self.op_count(stack),
                Window(mutable, at) => self.op_window(stack, mutable, at)?,
                SetWindow(slot, owner, ref path, at) => {
                    self.op_set_window(stack, frame.base, slot, owner, path, at)?
                }
                Index(at) => self.op_index(stack, at)?,
                SetItem(slot, ref path, at) => {
                    self.op_set_item(stack, frame.base, slot, path, at)?
                }
                Append(ref write) => self.op_append(stack, frame.base, write),
                Each(slot, end) => {
                    if self.op_each(stack, frame.base, slot)? {
                        frame.pc = end;
                    }
                }
                Variant(id, tag, count) => self.op_variant(stack, id, tag, count),
                Test(slot, ref cases, miss) => {
                    if !cases.iter().any(|c| c.accepts(&stack[frame.base + slot])) {
                        frame.pc = miss;
                    }
                }
                Make(id, count) => self.op_make(stack, id, count),
                Field(i) => self.op_field(stack, i),
                Update(slot, ref path, _) => self.op_update(stack, frame.base, slot, path),
                TakeLive(slot, end) => {
                    let value = std::mem::replace(&mut stack[frame.base + slot], Value::Unit);
                    if value == Value::Unit {
                        frame.pc = end;
                    } else {
                        stack.push(value);
                    }
                }
                Take(slot, _) => {
                    if frames.is_empty() && slot < moved.len() {
                        moved[slot] = true;
                    }
                    let value = std::mem::replace(&mut stack[frame.base + slot], Value::Unit);
                    stack.push(value);
                }
                Swap(a, b) => {
                    let len = stack.len();
                    stack.swap(len - a, len - b);
                }
                Release(lo, hi) => release(stack, frame.base + lo, frame.base + hi),
                Uninit(i) => stack[frame.base + i] = Value::Unit,
                Load(i, _) => stack.push(stack[frame.base + i].clone()),
                Store(i) | Init(i, _) => stack[frame.base + i] = stack.pop().unwrap(),
                Drop => {
                    stack.pop();
                }
                Jump(i) => frame.pc = i,
                ShortCircuit(stop, i) => {
                    if stack.last() == Some(&Value::Bool(stop)) {
                        frame.pc = i;
                    } else {
                        stack.pop();
                    }
                }
                RangeStart(slot, at, end_pc) => {
                    if self.op_range_start(stack, frame.base, slot, at)? {
                        frame.pc = end_pc;
                    }
                }
                RangeNext(slot, body) => {
                    if self.op_range_next(stack, frame.base, slot)? {
                        frame.pc = body;
                    }
                }
                Unless(i) => {
                    if stack.pop() == Some(Value::Bool(false)) {
                        frame.pc = i
                    }
                }
                AddWith(mode, at) => self.op_add_with(stack, mode, at)?,
                Cast(ty, at) => self.op_cast(stack, ty, at)?,
                Apply(op, at) => self.op_apply(stack, op, at)?,
                Join(count) => self.op_join(stack, count),
                TextAt(unit, id) => self.op_text_at(stack, unit, id),
                Length(measure) => self.op_length(stack, measure),
                Arguments(at) => self.op_arguments(stack, at, values)?,
                Trim => self.op_trim(stack),
                Split(at) => self.op_split(stack, at)?,
                ReadInput {
                    csv,
                    result,
                    option,
                } => self.op_read_input(stack, csv, result, option, input),
                BoxValue(id, err, result) => self.op_box(stack, id, err, result),
                TcpExchange(id) => self.op_tcp_exchange(stack, id),
                DecodeUtf8(id) => self.op_decode_utf8(stack, id),
                ParseInt(id) => self.op_parse_int(stack, id),
                ReadText => self.op_read_text(stack),
                Mmio(write, at) => self.op_mmio(stack, write, at, &mut output)?,
                Print => self.op_print(stack, &mut output, code.at)?,
                Call(function, _, at) => {
                    let callee = &self.functions[function];
                    check_call_depth(frames.len(), at)?;
                    let base = stack.len() - callee.params.len();
                    stack.resize(base + callee.slots, Value::Unit);
                    frames.push(frame);
                    frame = Frame {
                        function,
                        pc: 0,
                        base,
                    };
                }
                Return => {
                    let value = stack.pop().unwrap();
                    let Some(caller) = frames.pop() else {
                        return Ok(value);
                    };
                    let Call(_, writes, _) = &self.functions[caller.function].ops[caller.pc - 1]
                    else {
                        unreachable!()
                    };
                    for write in writes {
                        let value =
                            std::mem::replace(&mut stack[frame.base + write.param], Value::Unit);
                        commit_argument(
                            stack,
                            caller.base,
                            write.slot,
                            &write.path,
                            write.window_owner,
                            value,
                        );
                    }
                    stack.truncate(frame.base);
                    stack.push(value);
                    frame = caller;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{Value, compile_source};

    #[test]
    fn inner_slots_are_clear_while_outer_bindings_survive() {
        let src = r#"fn main():
	let outer = String("keep")
	if true:
		let inner = String("inner")
		defer print(inner)
	.
	for i in 1..3:
		let label = String("loop")
		defer print(label)
		if i == 1:
			continue
		.
		break
	.
	for word in ["one", "two"]:
		let contents = String(word)
		defer print(contents)
		break
	.
	match parse_int("42"):
		Ok(n):
			let payload = String("matched")
			print(n)
		Err(reason):
			print(reason)
	.
	print(outer)
."#;
        let p = compile_source(src).unwrap();
        let mut slots = vec![];
        let mut output = vec![];
        p.execute(
            0,
            &mut slots,
            &mut output,
            &mut [],
            &[],
            &mut std::io::empty(),
        )
        .unwrap();
        assert_eq!(output, b"inner\nloop\nloop\none\n42\nkeep\n");
        assert!(matches!(slots[0], Value::String(_)));
        assert!(slots[1..].iter().all(|v| v == &Value::Unit), "{slots:?}");
    }
}
