// Lower checked Bija blocks to host Rust without embedding an interpreter.
use super::{Case, Instruction, Program, Value, WriteBack};
use crate::Type;
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::Command,
};

// Limit generated code to 31 copies of a short binary recurrence.
const LEVELS: i64 = 5;

fn leaf_bound(ops: &[Instruction]) -> Option<i64> {
    use crate::Op::{Le, Sub};
    use Instruction::*;
    let [
        Load(0, _),
        Push(Value::Int(base)),
        Apply(Le, _),
        Unless(6),
        Load(0, _),
        Return,
        rest @ ..,
        Return,
    ] = ops
    else {
        return None;
    };
    if rest.len() > 20 {
        return None;
    }
    // The straight-line suffix must decrease the argument at every call.
    // Thus n <= base + k needs at most k calls along any path.
    let mut calls = 0;
    for (i, op) in rest.iter().enumerate() {
        match op {
            Unless(_) | Return => return None,
            Call(..) => {
                if !matches!(&rest[..i], [.., Load(0,_),Push(Value::Int(step)),Apply(Sub,_)] if *step>0)
                {
                    return None;
                }
                calls += 1;
            }
            _ => {}
        }
    }
    if calls != 2 {
        return None;
    }
    base.checked_add(LEVELS)
}

fn collection<T>(values: &[T], emit: impl Fn(&T) -> String) -> String {
    format!(
        "vec![{}]",
        values.iter().map(emit).collect::<Vec<_>>().join(",")
    )
}
fn ty(t: Type) -> String {
    match t {
        Type::Keyed(k, v) => format!(
            "Type::Keyed(Element::{k:?},{})",
            v.map_or("None".into(), |v| format!("Some(Element::{v:?})"))
        ),
        Type::Sequence(item, len) => format!("Type::Sequence(Element::{item:?},{len:?})"),
        _ => format!("Type::{t:?}"),
    }
}
fn value(v: &Value) -> String {
    match v {
        Value::Int(n) => format!("Value::Int({n})"),
        Value::I8(n) => format!("Value::I8({n})"),
        Value::I16(n) => format!("Value::I16({n})"),
        Value::I32(n) => format!("Value::I32({n})"),
        Value::U16(n) => format!("Value::U16({n})"),
        Value::U32(n) => format!("Value::U32({n})"),
        Value::U64(n) => format!("Value::U64({n})"),
        Value::Byte(b) => format!("Value::Byte({b})"),
        Value::Char(c) => format!("Value::Char({c:?})"),
        Value::Bool(b) => format!("Value::Bool({b})"),
        Value::Unit => "Value::Unit".into(),
        Value::String(s) => format!("Value::String(Text::new({:?}.into()))", s.as_str()),
        Value::Literal(s) => format!("Value::Literal(Text::new({:?}.into()))", s.as_str()),
        Value::Struct(r) => format!(
            "Value::record(&identity,{}, {})",
            r.id,
            collection(&r.fields, value)
        ),
        Value::Window(..) | Value::Items(_) => unreachable!("sequences use a runtime instruction"),
    }
}
fn write_back(w: &WriteBack) -> String {
    format!(
        "WriteBack{{param:{},slot:{},path:vec!{:?},window_owner:None}}",
        w.param, w.slot, w.path
    )
}
fn pattern(c: &Case) -> String {
    match c {
        Case::Text(t) => format!("Case::Text({t:?}.into())"),
        Case::Int(a, b) => format!("Case::Int({a},{b})"),
        Case::Char(c) => format!("Case::Char({c:?})"),
        Case::Bool(b) => format!("Case::Bool({b})"),
        Case::Variant(i) => format!("Case::Variant({i})"),
    }
}
// Labels are numeric and scoped to a function. A source identifier is never
// interpolated as Rust syntax. Text literals use the Rust Debug escape rules.
fn successor(function: usize, target: usize) -> String {
    format!("return Ok(Some(Next(b{function}_{target})));")
}

impl Program {
    fn native_step(&self, function: usize, pc: usize) -> String {
        use Instruction::*;
        let code = &self.functions[function];
        let go = |target| successor(function, target);
        match &code.ops[pc] {
            Push(v) => format!("stack.push({});", value(v)),
            Load(i, _) => format!("stack.push(stack[base+{i}].clone());"),
            Store(i) | Init(i, _) => format!("stack[base+{i}]=stack.pop().unwrap();"),
            TakeLive(i, end) => format!(
                "let v=std::mem::replace(&mut stack[base+{i}],Value::Unit);if v==Value::Unit{{{}}}stack.push(v);",
                go(*end)
            ),
            Take(i, _) => {
                format!("let v=std::mem::replace(&mut stack[base+{i}],Value::Unit);stack.push(v);")
            }
            Release(lo, hi) => format!("runtime::release(stack,base+{lo},base+{hi});"),
            Uninit(i) => format!("stack[base+{i}]=Value::Unit;"),
            Drop => "stack.pop();".into(),
            Swap(a, b) => format!("let n=stack.len();stack.swap(n-{a},n-{b});"),
            Jump(i) => go(*i),
            Unless(i) => format!("if stack.pop()==Some(Value::Bool(false)){{{}}}", go(*i)),
            ShortCircuit(stop, i) => format!(
                "if stack.last()==Some(&Value::Bool({stop})){{{}}}stack.pop();",
                go(*i)
            ),
            Test(slot, cases, miss) => format!(
                "if !{}.iter().any(|c|c.accepts(&stack[base+{slot}])){{{}}}",
                collection(cases, pattern),
                go(*miss)
            ),
            RangeStart(slot, at, end) => {
                let exit = go(*end);
                let fast = super::integer_loop::lower(self, &code.ops, pc, *slot, *end, &exit)
                    .unwrap_or_default();
                format!("if p.op_range_start(stack,base,{slot},{at:?})?{{{exit}}}{fast}")
            }
            RangeNext(slot, body) => {
                format!("if p.op_range_next(stack,base,{slot})?{{{}}}", go(*body))
            }
            Each(slot, end) => format!("if p.op_each(stack,base,{slot})?{{{}}}", go(*end)),
            Call(target, writes, at) => {
                let callee = &self.functions[*target];
                let mut commit = String::new();
                for w in writes {
                    let WriteBack {
                        param,
                        slot,
                        path,
                        window_owner,
                    } = w;
                    commit.push_str(&format!("let v=std::mem::replace(&mut stack[to+{param}],Value::Unit);runtime::commit_argument(stack,from,{slot},&{path:?},{window_owner:?},v);"));
                }
                format!(
                    "runtime::check_call_depth(s.callers.len(),{:?})?;s.callers.push(Caller{{base,resume:Next(b{function}_{}),commit:|stack,from,to|{{{commit}}}}});s.base=stack.len()-{};stack.resize(s.base+{},Value::Unit);return Ok(Some(Next(b{target}_0)));",
                    at,
                    pc + 1,
                    callee.params.len(),
                    callee.slots
                )
            }
            Return => "return s.finish();".into(),
            Sequence(t, n) => format!("p.op_sequence(stack,{},{n});", ty(*t)),
            Keyed(t, n, at) => format!("p.op_keyed(stack,{},{n},{at:?})?;", ty(*t)),
            Cast(t, at) => format!("p.op_cast(stack,{},{at:?})?;", ty(*t)),
            Update(slot, path, _) => format!("p.op_update(stack,base,{slot},&{path:?});"),
            MapRead(id, at) => format!("p.op_map_read(stack,{id:?},{at:?})?;"),
            MapUpdate(slot, at) => format!("p.op_map_update(stack,base,{slot},{at:?})?;"),
            PopItem(id, w) => format!("p.op_pop_item(stack,base,{id},&{});", write_back(w)),
            Append(w) => format!("p.op_append(stack,base,&{});", write_back(w)),
            EditKeys(w, add, map) => {
                format!("p.op_edit_keys(stack,base,&{},{add},{map});", write_back(w))
            }
            Combine(op) => format!("p.op_combine(stack,compiler::SetOp::{op:?});"),
            Contains => "p.op_contains(stack);".into(),
            Count => "p.op_count(stack);".into(),
            Index(at) => format!("p.op_index(stack,{at:?})?;"),
            Window(m, at) => format!("p.op_window(stack,{m},{at:?})?;"),
            SetWindow(i, j, path, at) => {
                format!("p.op_set_window(stack,base,{i},{j},&{path:?},{at:?})?;")
            }
            SetItem(i, path, at) => format!("p.op_set_item(stack,base,{i},&{path:?},{at:?})?;"),
            GetItem(id) => format!("p.op_get_item(stack,{id});"),
            Variant(id, tag, n) => format!("p.op_variant(stack,{id},{tag},{n});"),
            Make(id, n) => format!("p.op_make(stack,{id},{n});"),
            Field(i) => format!("p.op_field(stack,{i});"),
            AddWith(mode, at) => {
                format!("p.op_add_with(stack,compiler::Addition::{mode:?},{at:?})?;")
            }
            Apply(op, at) => format!("p.op_apply(stack,Op::{op:?},{at:?})?;"),
            Join(n) => format!("p.op_join(stack,{n});"),
            Length(m) => format!("p.op_length(stack,Measure::{m:?});"),
            TextAt(m, id) => format!("p.op_text_at(stack,Measure::{m:?},{id});"),
            Trim => "p.op_trim(stack);".into(),
            Split(at) => format!("p.op_split(stack,{at:?})?;"),
            Arguments(at) => format!("p.op_arguments(stack,{at:?},&s.values)?;"),
            ReadInput {
                csv,
                result,
                option,
            } => format!("p.op_read_input(stack,{csv},{result},{option},s.input);"),
            BoxValue(id, err, result) => format!("p.op_box(stack,{id},{err},{result});"),
            TcpExchange(id) => format!("p.op_tcp_exchange(stack,{id});"),
            DecodeUtf8(id) => format!("p.op_decode_utf8(stack,{id});"),
            ParseInt(id) => format!("p.op_parse_int(stack,{id});"),
            ReadText => "p.op_read_text(stack);".into(),
            Mmio(write, at) => format!("p.op_mmio(stack,{write},{at:?},s.output)?;"),
            Print => format!("p.op_print(stack,s.output,{:?})?;", code.at),
        }
    }
    // A closed recursive function with only Int operands can keep untagged
    // values and continuations locally. No recursion on the host stack.
    fn integer_recursion(&self, f: usize) -> Option<String> {
        use crate::Op::*;
        use Instruction::*;
        let c = &self.functions[f];
        if c.slots != 1
            || !matches!(c.params.as_slice(), [(_, Type::Int, _)])
            || !self
                .signatures
                .values()
                .any(|s| s.index == f && s.result == Type::Int)
            || !c.ops.iter().any(|op| matches!(op,Call(i,..) if *i==f))
        {
            return None;
        }
        // Operand height is static inside this subset. Save a small register
        // array only at calls, instead of pushing and popping each operand.
        let mut height = 0usize;
        let mut width = 1;
        let mut targets = vec![false; c.ops.len() + 1];
        for op in &c.ops {
            match op {
                Load(0, _) | Push(Value::Int(_)) => height += 1,
                Apply(..) if height >= 2 => height -= 1,
                Unless(j) if height == 1 => {
                    targets[*j] = true;
                    height = 0;
                }
                Return if height == 1 => height = 0,
                Call(t, w, _) if *t == f && w.is_empty() && height > 0 => {}
                _ => return None,
            }
            width = width.max(height + 1);
        }
        if width > 8 || height != 0 {
            return None;
        }
        let bound = leaf_bound(&c.ops);
        const FINISH: &str = "result=r[1];if let Some(frame)=frames.pop(){(r,pc)=frame;continue;}s.stack.push(Value::Int(result));return s.finish();";
        let mut leaf = String::new();
        let mut body = format!(
            "fn b{f}_0(s:&mut State<'_>)->Result<Option<Next>>{{
            let Value::Int(arg)=s.stack[s.base] else {{ unreachable!() }};
            let mut r=[0i64;{width}]; r[0]=arg;
            let mut frames=Vec::<([i64;{width}],usize)>::new();
            let mut result=0i64;let mut pc=0usize;
            loop{{match pc{{0=>{{"
        );
        for (i, op) in c.ops.iter().enumerate() {
            if targets[i] {
                if height != 0 || i == 0 {
                    return None;
                }
                if !matches!(c.ops[i - 1], Return) {
                    body.push_str(&format!("pc={i};continue;"));
                }
                body.push_str(&format!("}},{i}=>{{"));
            }
            if let Some(limit) = bound
                && i == 6
            {
                body.push_str(&format!(
                    "if r[0]<={limit} && s.callers.len()+frames.len()+{LEVELS}<runtime::CALL_LIMIT {{
                        r[1]=leaf{LEVELS}(r[0])?;{FINISH}
                    }}"
                ));
            }
            let line = match op {
                Load(0, _) => {
                    height += 1;
                    format!("r[{height}]=r[0];")
                }
                Push(Value::Int(n)) => {
                    height += 1;
                    format!("r[{height}]={n};")
                }
                Apply(op, at) => {
                    height -= 1;
                    let expr = match op {
                        Add | Sub | Mul => {
                            let method = match op {
                                Add => "checked_add",
                                Sub => "checked_sub",
                                _ => "checked_mul",
                            };
                            format!(
                                "a.{method}(b).ok_or_else(||({at:?}).error(\"R_OVERFLOW\",\"Int の範囲を超えました\"))?"
                            )
                        }
                        Lt | Le | Gt | Ge | Eq | Ne => {
                            let sign = match op {
                                Lt => "<",
                                Le => "<=",
                                Gt => ">",
                                Ge => ">=",
                                Eq => "==",
                                _ => "!=",
                            };
                            format!("i64::from(a{sign}b)")
                        }
                        _ => return None,
                    };
                    format!(
                        "let a=r[{height}];let b=r[{}];r[{height}]={expr};",
                        height + 1
                    )
                }
                Unless(j) => {
                    height = 0;
                    format!("if r[1]==0{{pc={j};continue;}}")
                }
                Call(_, _, at) => {
                    let next = i + 1;
                    if bound.is_some() {
                        leaf.push_str(&format!("r[{height}]=child(r[{height}])?;"));
                    }
                    format!(
                        "runtime::check_call_depth(s.callers.len()+frames.len(),{at:?})?;frames.push((r,{next}));r[0]=r[{height}];pc=0;continue;}},{next}=>{{r[{height}]=result;"
                    )
                }
                Return => {
                    height = 0;
                    FINISH.into()
                }
                _ => return None,
            };
            if bound.is_some() && i >= 6 && !matches!(op, Call(..) | Return) {
                leaf.push_str(&line);
            }
            body.push_str(&line);
        }
        body.push_str("},_=>unreachable!()}}");
        if let Some(limit) = bound {
            body.push_str("fn leaf0(x:i64)->Result<i64>{Ok(x)}");
            for k in 1..=LEVELS {
                body.push_str(&format!(
                    "#[inline(always)] fn leaf{k}(x:i64)->Result<i64>{{
                        if x<={}{{return Ok(x)}}
                        let child=leaf{};
                        let mut r=[0i64;{width}];r[0]=x;{leaf}Ok(r[1])
                    }}",
                    limit - LEVELS,
                    k - 1
                ));
            }
        }
        body.push_str("}\n");
        Some(body)
    }
    fn image(&self, entry: usize) -> String {
        use Instruction::*;
        let mut source = include_str!("host.rs.in").to_owned();
        let main = &self.functions[entry];
        let defaults = collection(&main.params, |(_, _, v)| value(v.as_ref().unwrap()));
        source.push_str(&format!("const ENTRY:Next=Next(b{entry}_0);const SLOTS:usize={};const FILES:&[(usize,&str)]=&{:?};fn defaults(identity:&Arc<()>)->Vec<Value>{{{defaults}}}\n",main.slots,self.files));
        // Branch targets and return continuations begin new blocks. Other
        // operations fall through directly, including conditional fallthrough.
        for (f, code) in self.functions.iter().enumerate() {
            if let Some(body) = self.integer_recursion(f) {
                source.push_str(&body);
                continue;
            }
            let mut starts = std::collections::BTreeSet::from([0]);
            for (i, op) in code.ops.iter().enumerate() {
                match op {
                    Jump(j)
                    | TakeLive(_, j)
                    | Unless(j)
                    | ShortCircuit(_, j)
                    | RangeStart(_, _, j)
                    | RangeNext(_, j)
                    | Each(_, j)
                    | Test(_, _, j) => {
                        starts.insert(*j);
                    }
                    Call(..) => {
                        starts.insert(i + 1);
                    }
                    _ => {}
                }
            }
            for &start in &starts {
                source.push_str(&format!("fn b{f}_{start}(s:&mut State<'_>)->Result<Option<Next>>{{\nlet p=&s.program;let identity=p.identity();let stack=&mut s.stack;let base=s.base;\n"));
                let mut terminated = false;
                for (pc, op) in code.ops.iter().enumerate().skip(start) {
                    if pc != start && starts.contains(&pc) {
                        source.push_str(&successor(f, pc));
                        terminated = true;
                        break;
                    }
                    source.push_str(&self.native_step(f, pc));
                    source.push('\n');
                    if matches!(op, Jump(_) | Call(..) | Return) {
                        terminated = true;
                        break;
                    }
                }
                if !terminated {
                    source.push_str("unreachable!()");
                }
                source.push_str("}\n");
            }
        }
        source
    }
}
pub(super) struct Scratch(pub(super) PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
impl Scratch {
    pub(super) fn new() -> io::Result<Self> {
        for i in 0..128 {
            let path = std::env::temp_dir().join(format!("bija-build-{}-{i}", std::process::id()));
            let mut dir = fs::DirBuilder::new();
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                dir.mode(0o700);
            }
            match dir.create(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(io::Error::other("一時ディレクトリを作成できません"))
    }
}

impl Program {
    /// Build an application for this host. Never overwrite an existing output.
    pub fn build(&self, output: &Path) -> io::Result<()> {
        if output.try_exists()? {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "出力先が既に存在します",
            ));
        }
        let entry = self
            .function_index("main")
            .ok_or_else(|| io::Error::other("main が必要です"))?;
        if self.functions[entry].params.iter().any(|p| p.2.is_none()) {
            return Err(io::Error::other("main に必須引数は指定できません"));
        }
        let scratch = Scratch::new()?;
        let dir = &scratch.0;
        let src = dir.join("src");
        fs::create_dir(&src)?;
        fs::write(
            dir.join("Cargo.toml"),
            r#"[workspace]
[package]
name = "bija_program"
version = "0.0.0"
edition = "2024"
[dependencies]
unicode-segmentation = "=1.14.0"
[profile.release]
strip = true
"#,
        )?;
        fs::write(src.join("main.rs"), self.image(entry))?;
        fs::write(src.join("types.rs"), include_str!("../types.rs"))?;
        fs::write(src.join("tcp.rs"), include_str!("../tcp.rs"))?;
        fs::write(src.join("input.rs"), include_str!("../input.rs"))?;
        fs::write(src.join("runtime.rs"), include_str!("../runtime.rs"))?;
        fs::write(src.join("operations.rs"), include_str!("../operations.rs"))?;
        let target = dir.join("target");
        let result = Command::new("cargo")
            .current_dir(dir)
            .args(["build", "--release", "--offline", "--quiet", "--target-dir"])
            .arg(&target)
            .output()?;
        if !result.status.success() {
            return Err(io::Error::other(
                String::from_utf8_lossy(&result.stderr).into_owned(),
            ));
        }
        let binary = target
            .join("release")
            .join(format!("bija_program{}", std::env::consts::EXE_SUFFIX));
        let mut file = fs::File::open(&binary)?;
        let mut destination = fs::File::create_new(output)?;
        io::copy(&mut file, &mut destination)?;
        destination.flush()?;
        destination.set_permissions(file.metadata()?.permissions())
    }
}
