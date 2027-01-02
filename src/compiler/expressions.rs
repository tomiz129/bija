//! Propagate expected types while lowering expressions and folding constants.
use super::rewrite::{Side, neutral};
use super::{Compiler, Expr, Instruction, Kind, Op, Parameter, Pass, Pos, Result, Type, Value};

impl<'a> Compiler<'a> {
    pub(super) fn literal(&mut self, v: Value) -> (Type, Option<Value>) {
        self.emit(Instruction::Push(v.clone()));
        (v.ty(), Some(v))
    }
    fn integer_literal(e: &Expr<'_>, ty: Type) -> Result<Option<Value>> {
        let (word, negative) = match &e.kind {
            Kind::Number(s) => (*s, false),
            Kind::Neg(arg) => {
                if let Kind::Number(s) = arg.kind {
                    (s, true)
                } else {
                    return Ok(None);
                }
            }
            _ => return Ok(None),
        };
        let n = word.parse::<i128>().map_err(|_| {
            e.at.error("E_OVERFLOW", format!("{ty:?} の範囲を超えました"))
        })?;
        Value::checked(if negative { -n } else { n }, ty, e.at, "E_OVERFLOW").map(Some)
    }
    pub(super) fn contextual(
        &mut self,
        e: &Expr<'_>,
        expected: Option<Type>,
    ) -> Result<(Type, Option<Value>)> {
        if let Kind::Conditional(test, yes, no) = &e.kind {
            return self.choice(e.at, test, yes, no, expected);
        }
        if let Kind::Call(name, args) = &e.kind
            && !self.locals.contains_key(*name)
            && self
                .inference
                .is_some_and(|(factory, _)| factory.contains(name))
        {
            return self.infer_call(name, args, e.at, expected);
        }
        if let Some(t) = expected.filter(|t| t.bits().is_some()) {
            if let Some(v) = Self::integer_literal(e, t)? {
                return Ok(self.literal(v));
            }
            if let Kind::Binary(op, l, r) = &e.kind
                && !matches!(
                    op,
                    Op::Eq | Op::Ne | Op::Le | Op::Ge | Op::Lt | Op::Gt | Op::And | Op::Or
                )
            {
                if neutral(*op, Side::Left, l, t) {
                    let right = self.contextual(r, Some(t))?;
                    t.require(right.0, e.at)?;
                    return Ok(right);
                }
                let lhs = self.contextual(l, Some(t))?;
                return self.binary(e.at, *op, lhs, r);
            }
        }
        if let Kind::Tuple(items) = &e.kind {
            return self.tuple(items, expected, e.at);
        }
        if let Kind::Sequence(items) = &e.kind {
            return self.sequence(items, expected, e.at);
        }
        if let Some(Type::Struct(id)) = expected
            && self.env.layouts[id].builtin()
        {
            let (name, args) = match &e.kind {
                Kind::Name("None") => ("None", &[][..]),
                Kind::Call(n @ ("Ok" | "Err" | "Some"), args) => (*n, args.as_slice()),
                _ => return self.expr(e),
            };
            return self.construct(
                id,
                &crate::lexer::Token {
                    text: name,
                    pos: e.at,
                },
                args,
            );
        }
        if expected == Some(Type::StaticString) && matches!(e.kind, Kind::Name(_) | Kind::Field(..))
        {
            let (ty, v) = self.expr(e)?;
            if ty == Type::String {
                self.emit(Instruction::ReadText);
                return Ok((Type::StaticString, None));
            }
            return Ok((ty, v));
        }
        if expected == Some(Type::String)
            && let Kind::Text(data) = &e.kind
        {
            self.env.allocation(e.at)?;
            return Ok(self.literal(Value::String(crate::Text::new(data.clone()))));
        }
        self.expr(e)
    }
    pub(super) fn expr(&mut self, e: &Expr<'_>) -> Result<(Type, Option<Value>)> {
        use Instruction::*;
        let at = e.at;
        match &e.kind {
            Kind::Entry(..) => Err(at.error("E_TYPE", "キーと値の組には Map の型指定が必要です")),
            Kind::Tuple(items) => self.tuple(items, None, at),
            Kind::Sequence(items) => self.sequence(items, None, at),
            Kind::Index(items, index) => {
                let ty = self.expr(items)?.0;
                if let Type::Keyed(key, Some(value)) = ty {
                    self.key_arg(index, key)?;
                    self.emit(MapRead(None, at));
                    return Ok((value.ty(), None));
                }
                if let Type::Slice(element, _) = ty {
                    self.index(index, None)?;
                    self.emit(Index(at));
                    return Ok((element.ty(), None));
                }
                let Type::Sequence(element, len) = ty else {
                    return Err(at.error("E_INDEX", "添字は配列とリストに使えます"));
                };
                self.index(index, len)?;
                self.emit(Index(at));
                Ok((element.ty(), None))
            }
            Kind::Unit => Ok(self.literal(Value::Unit)),
            Kind::Try(value) => self.propagate(value),
            Kind::Cast(value, ty) => {
                let (source, constant) = self.expr(value)?;
                if source.bits().is_none() || ty.bits().is_none() {
                    return Err(at.error("E_TYPE", "as の変換元と変換先には整数型が必要です"));
                }
                self.emit(Cast(*ty, at));
                Ok((
                    *ty,
                    constant
                        .map(|v| Value::checked(v.integer().unwrap(), *ty, at, "E_OVERFLOW"))
                        .transpose()?,
                ))
            }
            Kind::Text(data) => Ok(self.literal(Value::Literal(crate::Text::new(data.clone())))),
            Kind::Char(ch) => Ok(self.literal(Value::Char(*ch))),
            Kind::Interpolate(parts) => {
                self.env.allocation(at)?;
                for p in parts {
                    if matches!(
                        self.expr(p)?.0,
                        Type::Unit
                            | Type::Struct(_)
                            | Type::View(_)
                            | Type::Slice(..)
                            | Type::Keyed(..)
                            | Type::Sequence(..)
                    ) {
                        return Err(p
                            .at
                            .error("E_TYPE", "補間に使える値は文字列、文字、整数、真偽値です"));
                    }
                }
                self.emit(Join(parts.len()));
                Ok((Type::String, None))
            }
            Kind::Bool(b) => Ok(self.literal(Value::Bool(*b))),
            Kind::Number(n) => {
                let n = n
                    .parse()
                    .map_err(|_| at.error("E_OVERFLOW", "Int の範囲を超えました"))?;
                Ok(self.literal(Value::Int(n)))
            }
            Kind::Name("None") | Kind::Call("Ok" | "Err" | "Some", _) => Err(at.error(
                "E_INFER",
                "Option または Result の型を宣言に指定してください",
            )),
            Kind::Name(name) => {
                if let Some(value) = self.env.constants.get(*name) {
                    return Ok(self.literal(value.clone()));
                }
                let b = self
                    .locals
                    .get(*name)
                    .cloned()
                    .ok_or_else(|| at.error("E_NAME", format!("未宣言の名前 {name}")))?;
                self.check_loan(b.slot, &[], false, at)?;
                self.borrows.read(self.code.ops.len(), b.slot, at);
                self.emit(Load(b.slot, at));
                if let Some(path) = self.borrows.paths.get(&b.slot) {
                    self.code.ops.extend(path.iter().copied().map(Field));
                }
                Ok((b.ty, b.constant))
            }
            Kind::Field(base, field) => {
                if let Some(id) = self.enum_id(base) {
                    return self.construct(id, field, &[]);
                }
                if let Some((slot, path, kind)) = self.projection(e)? {
                    self.check_loan(slot, &path, false, at)?;
                    self.borrows
                        .field_access(self.code.ops.len(), slot, at, "E_EXCLUSIVE", &path);
                    self.emit(Load(slot, at));
                    if let Some(prefix) = self.borrows.paths.get(&slot) {
                        self.code.ops.extend(prefix.iter().copied().map(Field));
                    }
                    let mut constant = self
                        .locals
                        .values()
                        .find(|b| b.slot == slot)
                        .and_then(|b| b.constant.clone());
                    for index in path {
                        self.emit(Field(index));
                        constant = match constant {
                            Some(Value::Struct(v)) => Some(v.fields[index].clone()),
                            _ => None,
                        };
                    }
                    return Ok((kind, constant));
                }
                let (ty, value) = self.expr(base)?;
                let (index, kind) = self.field(ty, field.text, at)?;
                self.emit(Field(index));
                let constant = match value {
                    Some(Value::Struct(v)) => Some(v.fields[index].clone()),
                    _ => None,
                };
                Ok((kind, constant))
            }
            Kind::Mark(..) => Err(at.error(
                "E_PASS",
                "! は可変借用、# は所有権の移動に使います。否定には not を使ってください",
            )),
            Kind::Imported(module, name, types, args) => {
                self.imported_call(module, name.text, Some(types), args, at)
            }
            Kind::Method(receiver, name, args) => {
                if let Kind::Name(module) = receiver.kind
                    && self.env.imports.contains_key(module)
                {
                    return self.imported_call(module, name.text, None, args, at);
                }
                if let Some(id) = self.enum_id(receiver) {
                    return self.construct(id, name, args);
                }
                let start = self.loans.len();
                let mut writes = Vec::new();
                let (marker, base) = Self::unmark(receiver);
                let (ty, _) = self.expr(base)?;
                if let Type::Struct(id) = ty.target()
                    && let Some(crate::parser::Instance::Boxed(item)) =
                        self.env.layouts[id].instance
                {
                    if name.text != "get" || !args.is_empty() {
                        return Err(at.error("E_METHOD", "Box は get() で読み取ります"));
                    }
                    self.pass(base, marker, Pass::Read, ty, 0, &mut writes)?;
                    self.loans.truncate(start);
                    self.emit(Field(0));
                    return Ok((Type::View(item), None));
                }
                if matches!(ty, Type::Keyed(..)) {
                    let result = self.keyed_method(base, marker, ty, name, args);
                    self.loans.truncate(start);
                    return result;
                }
                if let Type::Slice(element, _) = ty {
                    if !matches!(name.text, "get" | "contains" | "length") {
                        return Err(at.error("E_METHOD", "スライスの長さは変更できません"));
                    }
                    let result = self.sequence_method(base, marker, element, None, name, args);
                    self.loans.truncate(start);
                    return result;
                }
                if let Type::Sequence(element, len) = ty {
                    let result = self.sequence_method(base, marker, element, len, name, args);
                    self.loans.truncate(start);
                    return result;
                }
                if ty.text() {
                    use crate::vm::Measure;
                    if matches!(name.text, "trim" | "split" | "contains") {
                        self.pass(base, marker, Pass::Read, ty, 0, &mut writes)?;
                        if name.text == "trim" {
                            if !args.is_empty() {
                                return Err(at.error("E_ARITY", "trim に引数は不要です"));
                            }
                            self.loans.truncate(start);
                            self.emit(Trim);
                            return Ok((Type::StaticString, None));
                        }
                        if name.text == "contains" {
                            let needle = Parameter {
                                pass: Pass::Read,
                                name: "needle".into(),
                                ty: Type::String,
                                default: None,
                            };
                            self.arguments(&[needle], args, at, 0, &mut writes)?;
                            self.loans.truncate(start);
                            self.emit(Contains);
                            return Ok((Type::Bool, None));
                        }
                        self.env.allocation(at)?;
                        let separator = Parameter {
                            pass: Pass::Read,
                            name: "separator".into(),
                            ty: Type::String,
                            default: None,
                        };
                        self.arguments(&[separator], args, at, 0, &mut writes)?;
                        self.loans.truncate(start);
                        self.emit(Split(at));
                        return Ok((Type::Sequence(crate::Element::String, None), None));
                    }
                    if let Some(unit) = Measure::access(name.text) {
                        if args.len() != 1 || args[0].name.is_some_and(|n| n.text != "index") {
                            return Err(
                                at.error("E_ARITY", "位置を示す index を一つ指定してください")
                            );
                        }
                        self.pass(base, marker, Pass::Read, ty, 0, &mut writes)?;
                        Type::Int.require(self.expr(&args[0].expr)?.0, args[0].expr.at)?;
                        self.loans.truncate(start);
                        let option = format!("Option{{{}}}", self.env.type_name(unit.element()));
                        let id = self
                            .env
                            .layouts
                            .iter()
                            .position(|l| l.name == option)
                            .ok_or_else(|| {
                                at.error("E_TYPE", "取得結果の Option 型を解決できません")
                            })?;
                        self.emit(TextAt(unit, id));
                        return Ok((Type::Struct(id), None));
                    }
                    let measure = match name.text {
                        "length" => Measure::Graphemes,
                        "char_count" => Measure::Chars,
                        "byte_count" => Measure::Bytes,
                        _ => return Err(at.error("E_METHOD", "未定義の文字列メソッドです")),
                    };
                    self.pass(base, marker, Pass::Read, ty, 0, &mut writes)?;
                    self.loans.truncate(start);
                    if !args.is_empty() {
                        return Err(at.error("E_ARITY", "長さの取得に引数は不要です"));
                    }
                    self.emit(Length(measure));
                    return Ok((Type::Int, None));
                }
                if name.text == "drop" && self.env.destructor(ty.target()).is_some() {
                    return Err(at.error("E_DROP", "drop はスコープ終了時に自動で呼び出されます"));
                }
                let key = format!("{}.{}", self.env.type_name(ty.target()), name.text);
                let sig = self
                    .signatures
                    .get(&key)
                    .or_else(|| match ty.target() {
                        Type::Struct(id) => self.env.imported_methods.get(&id)?.get(name.text),
                        _ => None,
                    })
                    .ok_or_else(|| at.error("E_METHOD", format!("未定義のメソッド {key}")))?;
                self.pass(base, marker, sig.params[0].pass, ty, 0, &mut writes)?;
                self.call_arguments(sig, args, at, 1, &mut writes)?;
                self.loans.truncate(start);
                self.record_call(at, sig, Some(base), args)?;
                self.emit(Call(sig.index, writes, at));
                Ok((sig.result, None))
            }
            Kind::New(id, args) => self.make_record(*id, args, at),
            Kind::Generic(name, types, args) => self.generic_call(name, types, args, at),
            Kind::Call(name, args) => {
                if self.locals.contains_key(*name) {
                    return Err(at.error("E_TYPE", format!("{name} は呼び出せません")));
                }
                if self
                    .inference
                    .is_some_and(|(factory, _)| factory.contains(name))
                {
                    return self.infer_call(name, args, at, None);
                }
                if matches!(*name, "checked_add" | "saturating_add" | "wrapping_add") {
                    return self.addition(name, args, at);
                }
                if matches!(*name, "read_csv_row" | "read_line") {
                    self.env.allocation(at)?;
                    if !args.is_empty() {
                        return Err(at.error("E_ARITY", format!("{name} に引数は不要です")));
                    }
                    let csv = *name == "read_csv_row";
                    let data = if csv {
                        Type::Sequence(crate::Element::String, None)
                    } else {
                        Type::String
                    };
                    let find = |prefix: &str, ty| {
                        self.env
                            .layouts
                            .iter()
                            .position(|l| {
                                l.name.starts_with(prefix)
                                    && l.variants[0].1[0].ty == ty
                                    && (prefix == "Option{"
                                        || l.variants[1].1[0].ty == Type::String)
                            })
                            .ok_or_else(|| at.error("E_TYPE", "入力の結果型を解決できません"))
                    };
                    let option = find("Option{", data)?;
                    let result = find("Result{", Type::Struct(option))?;
                    self.emit(ReadInput {
                        csv,
                        option,
                        result,
                    });
                    return Ok((Type::Struct(result), None));
                }
                if *name == "args" {
                    self.env.allocation(at)?;
                    if !args.is_empty() {
                        return Err(at.error("E_ARITY", "args に引数は不要です"));
                    }
                    self.emit(Arguments(at));
                    return Ok((Type::Sequence(crate::Element::String, None), None));
                }
                if matches!(*name, "box" | "unbox") {
                    self.env.allocation(at)?;
                    if args.len() != 1 || args[0].name.is_some() {
                        return Err(at.error("E_ARITY", "所有値を一つ渡してください"));
                    }
                    let (ty, _) = self.owned(&args[0].expr, None)?;
                    if *name == "unbox" {
                        if let Type::Struct(id) = ty
                            && let Some(crate::parser::Instance::Boxed(inner)) =
                                self.env.layouts[id].instance
                        {
                            self.emit(Field(0));
                            return Ok((Type::Struct(inner), None));
                        }
                        return Err(at.error("E_TYPE", "unbox には Box が必要です"));
                    }
                    let layouts = &self.env.layouts;
                    let invalid =
                        || at.error("E_TYPE", "box には所有する構造体または列挙型が必要です");
                    let Type::Struct(inner) = ty else {
                        return Err(invalid());
                    };
                    if layouts[inner].has_view || layouts[inner].destructor.is_some() {
                        return Err(at.error(
                            "E_TYPE",
                            "借用または独自の破棄処理を持つ値は Box に格納できません",
                        ));
                    }
                    use crate::parser::Instance;
                    let id = layouts
                        .iter()
                        .position(|l| matches!(l.instance, Some(Instance::Boxed(i)) if i==inner))
                        .ok_or_else(invalid)?;
                    let err = layouts
                        .iter()
                        .position(|l| matches!(l.instance, Some(Instance::AllocError)))
                        .ok_or_else(invalid)?;
                    let result = layouts.iter().position(|l| {
                        matches!(l.instance,Some(Instance::Builtin(Type::Struct(i),Some(Type::Struct(e)))) if i==id && e==err)
                    }).ok_or_else(invalid)?;
                    self.emit(BoxValue(id, err, result));
                    return Ok((Type::Struct(result), None));
                }
                if matches!(*name, "mmio_read_u32" | "mmio_write_u32") {
                    self.require_permission("mmio", at)?;
                    let write = *name == "mmio_write_u32";
                    let params =
                        [("address", Type::U64), ("value", Type::U32)].map(|(n, ty)| Parameter {
                            pass: Pass::Read,
                            name: n.into(),
                            ty,
                            default: None,
                        });
                    let start = self.loans.len();
                    self.arguments(&params[..1 + usize::from(write)], args, at, 0, &mut vec![])?;
                    self.loans.truncate(start);
                    self.emit(Mmio(write, at));
                    return Ok((if write { Type::Unit } else { Type::U32 }, None));
                }
                if matches!(*name, "tcp_exchange" | "decode_utf8") {
                    self.env.allocation(at)?;
                    let bytes = Type::Sequence(crate::Element::Byte, None);
                    let text = Type::String;
                    let network = *name == "tcp_exchange";
                    let (fields, success) = if network {
                        (
                            [("host", text), ("port", Type::Int), ("request", text)],
                            bytes,
                        )
                    } else {
                        (
                            [("bytes", bytes), ("start", Type::Int), ("count", Type::Int)],
                            text,
                        )
                    };
                    let params = fields.map(|(name, ty)| Parameter {
                        pass: Pass::Read,
                        name: name.into(),
                        ty,
                        default: None,
                    });
                    let start = self.loans.len();
                    self.arguments(&params, args, at, 0, &mut vec![])?;
                    self.loans.truncate(start);
                    let id = self
                        .env
                        .layouts
                        .iter()
                        .position(|l| {
                            l.name.starts_with("Result{")
                                && l.variants[0].1[0].ty == success
                                && l.variants[1].1[0].ty == text
                        })
                        .ok_or_else(|| at.error("E_TYPE", "結果型が見つかりません"))?;
                    self.emit(if network {
                        TcpExchange(id)
                    } else {
                        DecodeUtf8(id)
                    });
                    return Ok((Type::Struct(id), None));
                }
                if *name == "parse_int" {
                    self.env.allocation(at)?;
                    let param = Parameter {
                        pass: Pass::Read,
                        name: "text".into(),
                        ty: Type::String,
                        default: None,
                    };
                    let start = self.loans.len();
                    self.arguments(&[param], args, at, 0, &mut vec![])?;
                    self.loans.truncate(start);
                    let id = self
                        .env
                        .layouts
                        .iter()
                        .position(|l| l.name == "Result{Int, String}")
                        .ok_or_else(|| at.error("E_TYPE", "整数変換の結果型がありません"))?;
                    self.emit(ParseInt(id));
                    return Ok((Type::Struct(id), None));
                }
                if *name == "String" {
                    self.env.allocation(at)?;
                    if args.len() != 1 || args[0].name.is_some() {
                        return Err(at.error("E_ARITY", "String には文字列を一つ渡してください"));
                    }
                    if !self.expr(&args[0].expr)?.0.text() {
                        return Err(at.error("E_TYPE", "String には文字列が必要です"));
                    }
                    self.emit(Join(1));
                    return Ok((Type::String, None));
                }
                if *name == "print" {
                    if args.len() != 1 {
                        return Err(at.error("E_ARITY", "print の引数は1個です"));
                    }
                    if let Some(label) = args[0].name
                        && label.text != "value"
                    {
                        return Err(label.pos.error("E_ARG", "print の引数名は value です"));
                    }
                    if matches!(
                        self.expr(&args[0].expr)?.0,
                        Type::Unit
                            | Type::Struct(_)
                            | Type::View(_)
                            | Type::Slice(..)
                            | Type::Keyed(..)
                            | Type::Sequence(..)
                    ) {
                        return Err(at.error(
                            "E_TYPE",
                            "print には文字列、文字、整数、真偽値を渡してください",
                        ));
                    }
                    self.emit(Print);
                    return Ok((Type::Unit, None));
                }
                if let Some(&id) = self.env.constructors.get(*name) {
                    return self.make_record(id, args, at);
                }
                let sig = self
                    .signatures
                    .get(*name)
                    .ok_or_else(|| at.error("E_NAME", format!("未定義の関数 {name}")))?;
                let start = self.loans.len();
                let mut writes = Vec::new();
                self.call_arguments(sig, args, at, 0, &mut writes)?;
                self.loans.truncate(start);
                self.record_call(at, sig, None, args)?;
                self.emit(Call(sig.index, writes, at));
                Ok((sig.result, None))
            }
            Kind::Not(arg) | Kind::Invert(arg) => {
                let negation = matches!(e.kind, Kind::Not(_));
                let (ty, v) = self.expr(arg)?;
                let (op, other) = if negation {
                    Type::Bool.require(ty, at)?;
                    (Op::Eq, Value::Bool(false))
                } else {
                    let bits = ty
                        .bits()
                        .ok_or_else(|| at.error("E_TYPE", "ビット反転には整数が必要です"))?;
                    (
                        Op::Xor,
                        Value::checked(
                            if ty.signed() { -1 } else { (1i128 << bits) - 1 },
                            ty,
                            at,
                            "E_OVERFLOW",
                        )?,
                    )
                };
                self.emit(Push(other.clone()));
                self.emit(Apply(op, at));
                Ok((
                    ty,
                    v.map(|x| op.apply(x, other, at, "E_OVERFLOW"))
                        .transpose()?,
                ))
            }
            Kind::Neg(arg) => {
                // The magnitude of i64::MIN is not a positive Int.
                if let Kind::Number(n) = arg.kind
                    && n.trim_start_matches('0') == "9223372036854775808"
                {
                    return Ok(self.literal(Value::Int(i64::MIN)));
                }
                let (ty, value) = self.expr(arg)?;
                if !ty.signed() {
                    return Err(at.error("E_TYPE", "負号には符号付き整数が必要です"));
                }
                let zero = Value::checked(0, ty, at, "E_OVERFLOW")?;
                self.emit(Push(zero.clone()));
                self.emit(Swap(1, 2));
                self.apply_binary(at, Op::Sub, (ty, Some(zero)), (ty, value))
            }
            Kind::Conditional(test, yes, no) => self.choice(at, test, yes, no, None),
            Kind::Binary(op, lhs, rhs) => {
                if matches!(lhs.kind, Kind::Number(_))
                    || matches!(&lhs.kind,Kind::Neg(x) if matches!(x.kind,Kind::Number(_)))
                {
                    let right = self.expr(rhs)?;
                    if right.0.bits().is_none() {
                        return Err(at.error("E_TYPE", "数値と比較・演算できるのは数値だけです"));
                    }
                    if neutral(*op, Side::Left, lhs, right.0) {
                        return Ok(right);
                    }
                    let left = self.contextual(lhs, Some(right.0))?;
                    self.emit(Swap(1, 2));
                    return self.apply_binary(at, *op, left, right);
                }
                let left = self.expr(lhs)?;
                if matches!(op, Op::And | Op::Or) {
                    Type::Bool.require(left.0, at)?;
                    let stop = matches!(op, Op::Or);
                    let branch = self.code.ops.len();
                    self.emit(ShortCircuit(stop, 0));
                    let right = self.expr(rhs)?;
                    Type::Bool.require(right.0, rhs.at)?;
                    self.code.ops[branch] = ShortCircuit(stop, self.code.ops.len());
                    let constant = match (left.1, right.1) {
                        (Some(Value::Bool(a)), Some(Value::Bool(b))) => {
                            Some(Value::Bool(if stop { a || b } else { a && b }))
                        }
                        _ => None,
                    };
                    Ok((Type::Bool, constant))
                } else {
                    self.binary(at, *op, left, rhs)
                }
            }
        }
    }
    fn choice(
        &mut self,
        at: Pos,
        test: &Expr<'_>,
        yes: &Expr<'_>,
        no: &Expr<'_>,
        expected: Option<Type>,
    ) -> Result<(Type, Option<Value>)> {
        use Instruction::{Jump, Unless};
        let (ty, condition) = self.condition(test)?;
        Type::Bool.require(ty, test.at)?;
        // Both paths leave exactly one value on the stack. Use ordinary edges
        // so move checking and last-use analysis see both possible successors.
        let branch = self.code.ops.len();
        self.emit(Unless(0));
        let target = self.resource_target;
        let arm = |this: &mut Self, value: &Expr<'_>| {
            if target.is_some_and(|p| (p.line, p.column) == (at.line, at.column)) {
                this.resource_target = Some(Self::unmark(value).1.at);
            }
            // A borrowed result selects a source, without moving its owner.
            let result = if expected.is_some_and(|ty| ty.borrowed()) {
                this.contextual(value, expected)
            } else {
                this.owned(value, expected)
            };
            this.resource_target = target;
            result
        };
        let (a, x) = arm(self, yes)?;
        let end = self.code.ops.len();
        self.emit(Jump(0));
        self.code.ops[branch] = Unless(self.code.ops.len());
        let (b, y) = arm(self, no)?;
        self.env.require(a, b, no.at)?;
        self.code.ops[end] = Jump(self.code.ops.len());
        let constant = match (condition, x, y) {
            (Some(Value::Bool(c)), Some(x), Some(y)) => Some(if c { x } else { y }),
            _ => None,
        };
        Ok((a, constant))
    }
    pub(super) fn binary(
        &mut self,
        at: Pos,
        op: Op,
        (ty, a): (Type, Option<Value>),
        rhs: &Expr<'_>,
    ) -> Result<(Type, Option<Value>)> {
        if neutral(op, Side::Right, rhs, ty) {
            return Ok((ty, a));
        }
        let right = self.contextual(rhs, Some(ty).filter(|t| t.bits().is_some()))?;
        self.apply_binary(at, op, (ty, a), right)
    }
    fn apply_binary(
        &mut self,
        at: Pos,
        op: Op,
        (ty, a): (Type, Option<Value>),
        (other, b): (Type, Option<Value>),
    ) -> Result<(Type, Option<Value>)> {
        if matches!(op, Op::And | Op::Or) {
            return Err(at.error("E_TYPE", "論理演算には Bool が必要です"));
        }
        if matches!(op, Op::Eq | Op::Ne) && ty.text() && other.text() {
            // Both owned and static strings compare by Unicode content.
        } else {
            if ty.bits().is_none() && !(matches!(op, Op::Eq | Op::Ne) && ty.equatable()) {
                return Err(at.error("E_TYPE", "この型には指定した演算子を使えません"));
            }
            ty.require(other, at)?;
        }
        let number = b.as_ref().and_then(Value::integer);
        if matches!(op, Op::Pow) && number.is_some_and(|n| n < 0) {
            return Err(at.error("E_EXPONENT", "Int の累乗には 0 以上の指数が必要です"));
        }
        if matches!(op, Op::Div | Op::Rem) && number == Some(0) {
            return Err(at.error("E_ZERO", "0 では割れません"));
        }
        if matches!(op, Op::Shl | Op::Shr)
            && number.is_some_and(|n| !(0..i128::from(ty.bits().unwrap())).contains(&n))
        {
            return Err(at.error("E_SHIFT", "シフト量は 0 以上かつ整数のビット幅未満です"));
        }
        let result = if matches!(op, Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge) {
            Type::Bool
        } else {
            ty
        };
        let constant = a
            .zip(b)
            .map(|(x, y)| op.apply(x, y, at, "E_OVERFLOW"))
            .transpose()?;
        self.emit(Instruction::Apply(op, at));
        Ok((result, constant))
    }
}
