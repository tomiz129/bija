use crate::parser::{Arg, Expr, Kind, Mode, Param, Pass, Stmt, parse};
use crate::{Op, Pos, Result, Type, Value};
use std::collections::HashMap;

include!("bytecode.rs");
mod arm64;
mod build;
mod integer_loop;
mod lifetimes;
mod modules;
pub use modules::{BorrowHint, Sources};
#[derive(Default)]
pub struct Program {
    files: Vec<(usize, String)>,
    env: Environment,
    signatures: HashMap<String, Signature>,
    pub(crate) functions: Vec<Code>,
}

#[derive(Clone)]
struct Parameter {
    pass: Pass,
    name: String,
    ty: Type,
    default: Option<Value>,
}
#[derive(Clone)]
struct Signature {
    named_only: bool,
    restricted: bool,
    path: Option<Vec<usize>>,
    sources: Option<Vec<usize>>,
    index: usize,
    params: Vec<Parameter>,
    result: Type,
}
#[derive(Clone)]
struct Binding {
    roots: Vec<usize>,
    slot: usize,
    mode: Mode,
    ty: Type,
    constant: Option<Value>,
}

#[derive(Clone)]
struct Layout {
    destructor: Option<usize>,
    instance: Option<crate::parser::Instance>,
    hidden: Vec<String>,
    has_view: bool,
    name: String,
    fields: Vec<Parameter>,
    variants: Vec<(String, Vec<Parameter>)>,
}
#[derive(Default, Clone)]
struct Environment {
    collect_hints: bool,
    profile: Profile,
    offset: usize,
    imports: HashMap<String, HashMap<String, Signature>>,
    generic_imports: HashMap<String, modules::Export>,
    request: modules::Pending,
    imported_types: HashMap<String, usize>,
    imported_methods: HashMap<usize, HashMap<String, Signature>>,
    identity: std::sync::Arc<()>,
    layouts: Vec<Layout>,
    aliases: HashMap<String, crate::parser::Alias>,
    constructors: HashMap<String, usize>,
    constants: HashMap<String, Value>,
}

fn builtin(name: &str) -> bool {
    matches!(
        name,
        "print"
            | "box"
            | "unbox"
            | "mmio_read_u32"
            | "mmio_write_u32"
            | "parse_int"
            | "args"
            | "read_line"
            | "read_csv_row"
            | "checked_add"
            | "wrapping_add"
            | "saturating_add"
    )
}
mod addition;
mod keyed;
mod tuples;
impl Environment {
    fn allocation(&self, at: Pos) -> Result<()> {
        if self.profile == Profile::System {
            Err(at.error(
                "E_SYSTEM",
                "System では暗黙にメモリを確保する処理を使えません",
            ))
        } else {
            Ok(())
        }
    }
    // One routine per concrete layout avoids duplicating a whole tree at
    // every exit. Layouts are visited after all of their by-value children.
    fn drop_fields(&self, id: usize, at: Pos) -> Result<Option<Code>> {
        use Instruction::*;
        let layout = &self.layouts[id];
        if layout
            .variants
            .iter()
            .flat_map(|(_, v)| v)
            .any(|p| self.destructor(p.ty).is_some())
        {
            return Err(at.error("E_DROP", "列挙型に破棄処理のある値を格納できません"));
        }
        let fields = layout
            .fields
            .iter()
            .enumerate()
            .rev()
            .filter_map(|(i, p)| self.destructor(p.ty).map(|drop| (i, drop)))
            .collect::<Vec<_>>();
        if fields.is_empty() {
            return Ok(None);
        }
        if layout.name.starts_with('(') {
            return Err(at.error("E_DROP", "タプルに破棄処理のある値を格納できません"));
        }
        let mut ops = vec![];
        if let Some(dtor) = layout.destructor {
            ops.extend([
                Load(0, at),
                Call(
                    dtor,
                    vec![WriteBack {
                        window_owner: None,
                        param: 0,
                        slot: 0,
                        path: vec![],
                    }],
                    at,
                ),
                Drop,
            ]);
        }
        for (i, dtor) in fields {
            ops.extend([Load(0, at), Field(i), Call(dtor, vec![], at), Drop]);
        }
        ops.extend([Push(Value::Unit), Return]);
        Ok(Some(Code {
            audit: vec![],
            hints: vec![],
            warnings: vec![],
            at,
            params: vec![(at, Type::Struct(id), None)],
            slots: 1,
            ops,
        }))
    }

    fn destructor(&self, ty: Type) -> Option<usize> {
        if let Type::Struct(id) = ty {
            self.layouts[id].destructor
        } else {
            None
        }
    }
    fn type_name(&self, ty: Type) -> String {
        match ty {
            Type::Exclusive(item) => format!("{}!", self.type_name(item.ty())),
            Type::View(i) => format!("{}&", self.layouts[i].name),
            Type::StaticString => "String&".into(),
            Type::Struct(id) => self.layouts[id].name.clone(),
            Type::Slice(element, mutable) => format!(
                "Slice{{{}}}{}",
                self.type_name(element.ty()),
                if mutable { "!" } else { "&" }
            ),
            Type::Keyed(k, v) => match v {
                Some(v) => format!(
                    "Map{{{}, {}}}",
                    self.type_name(k.ty()),
                    self.type_name(v.ty())
                ),
                None => format!("Set{{{}}}", self.type_name(k.ty())),
            },
            Type::Sequence(element, len) => {
                let name = self.type_name(element.ty());
                match len {
                    Some(n) => format!("Array{{{name}, {n}}}"),
                    None => format!("List{{{name}}}"),
                }
            }
            _ => format!("{ty:?}"),
        }
    }
    fn require(&self, expected: Type, actual: Type, at: Pos) -> Result<()> {
        if expected != actual {
            return Err(at.error(
                "E_TYPE",
                format!(
                    "期待型 {}、実際の型 {}",
                    self.type_name(expected),
                    self.type_name(actual)
                ),
            ));
        }
        Ok(())
    }
}

#[derive(Default)]
struct LoopJumps {
    cleanup_mark: usize,
    slot_mark: usize,
    breaks: Vec<usize>,
    continues: Vec<usize>,
}

enum Deferred<'a> {
    Explicit {
        locals: HashMap<String, Binding>,
        call: &'a Expr<'a>,
    },
    Destructor(usize, usize),
}
struct Compiler<'a> {
    resource_target: Option<Pos>,
    cleanups: Vec<Deferred<'a>>,
    permission: Option<&'a str>,
    current_name: String,
    cleaning: bool,
    import_instances: HashMap<(usize, usize), Vec<Type>>,
    loops: Vec<LoopJumps>,
    loans: Vec<(usize, bool, Vec<usize>)>,
    borrows: lifetimes::Borrows,
    generic: bool,
    inference: Option<(&'a crate::parser::Factory<'a>, usize)>,
    env: &'a Environment,
    signatures: &'a HashMap<String, Signature>,
    locals: HashMap<String, Binding>,
    code: Code,
    result: Type,
}

impl<'a> Compiler<'a> {
    fn require_permission(&self, kind: &str, at: Pos) -> Result<()> {
        if self.env.profile != Profile::System || self.permission != Some(kind) || self.cleaning {
            return Err(at.error(
                "E_UNSAFE",
                format!("この操作は unsafe({kind}, 理由) 内で直接行ってください"),
            ));
        }
        Ok(())
    }
    fn emit(&mut self, op: Instruction) {
        self.code.ops.push(op)
    }
    fn field(&self, ty: Type, name: &str, pos: Pos) -> Result<(usize, Type)> {
        let Type::Struct(id) = ty.target() else {
            return Err(pos.error("E_FIELD", "フィールド参照には構造体が必要です"));
        };
        let layout = &self.env.layouts[id];
        if layout.hidden.iter().any(|n| n == name) {
            return Err(pos.error("E_PRIVATE", format!("{name} は非公開フィールドです")));
        }
        layout
            .fields
            .iter()
            .enumerate()
            .find(|(_, p)| p.name == name)
            .map(|(i, p)| (i, p.ty))
            .ok_or_else(|| {
                pos.error(
                    "E_FIELD",
                    format!("{} にフィールド {name} がありません", layout.name),
                )
            })
    }
    fn literal(&mut self, v: Value) -> (Type, Option<Value>) {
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
    fn contextual(
        &mut self,
        e: &Expr<'_>,
        expected: Option<Type>,
    ) -> Result<(Type, Option<Value>)> {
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
    fn make_record(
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
    fn generic_call(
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
    fn infer_call(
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
    fn expr(&mut self, e: &Expr<'_>) -> Result<(Type, Option<Value>)> {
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
            Kind::Binary(op, lhs, rhs) => {
                if matches!(lhs.kind, Kind::Number(_))
                    || matches!(&lhs.kind,Kind::Neg(x) if matches!(x.kind,Kind::Number(_)))
                {
                    let right = self.expr(rhs)?;
                    if right.0.bits().is_none() {
                        return Err(at.error("E_TYPE", "数値と比較・演算できるのは数値だけです"));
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
    // A receiver is supplied by method syntax. A pipeline, in contrast,
    // supplies an unlabeled first parameter and cannot satisfy this contract.
    fn call_arguments(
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
    fn arguments(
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
    fn binary(
        &mut self,
        at: Pos,
        op: Op,
        (ty, a): (Type, Option<Value>),
        rhs: &Expr<'_>,
    ) -> Result<(Type, Option<Value>)> {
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

    fn finish_loop(&mut self, next: usize) -> bool {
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
    fn check_resource(&self, ty: Type, at: Pos) -> Result<()> {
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
    fn cleanup(&mut self, mark: usize) -> Result<()> {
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

    fn release_slots(&mut self, start: usize) {
        if self.code.slots > start {
            self.emit(Instruction::Release(start, self.code.slots));
        }
    }
    fn scoped_block(&mut self, body: &'a [Stmt<'a>]) -> Result<bool> {
        let outer = self.locals.clone();
        let start = self.code.slots;
        let result = self.block(body);
        self.release_slots(start);
        self.locals = outer;
        result
    }

    fn block(&mut self, body: &'a [Stmt<'a>]) -> Result<bool> {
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
                            let ty = self.expr(e)?.0;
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

// Constant expressions share the ordinary type checker but cannot resolve functions or locals.
fn constant(env: &Environment, expr: &Expr<'_>, expected: Option<Type>) -> Result<Value> {
    let at = expr.at;
    let empty = HashMap::new();
    let mut evaluator = Compiler {
        loops: vec![],
        resource_target: None,
        cleanups: vec![],
        permission: None,
        current_name: String::new(),
        cleaning: false,
        import_instances: Default::default(),
        loans: vec![],
        borrows: Default::default(),
        generic: false,
        inference: None,
        env,
        signatures: &empty,
        locals: HashMap::new(),
        result: Type::Unit,
        code: Code {
            audit: vec![],
            hints: vec![],
            warnings: vec![],
            at,
            params: vec![],
            slots: 0,
            ops: vec![],
        },
    };
    let (_, value) = evaluator.contextual(expr, expected).map_err(|err| {
        if err.code == "E_NAME" {
            at.error(
                "E_DEFAULT",
                "定数式が必要です。通常の関数や他の引数は参照できません",
            )
        } else {
            err
        }
    })?;
    value.ok_or_else(|| at.error("E_DEFAULT", "定数式が必要です"))
}
fn parameters(env: &Environment, params: &[Param<'_>], ordered: bool) -> Result<Vec<Parameter>> {
    let mut seen = std::collections::HashSet::new();
    let mut optional = false;
    let mut result = vec![];
    for p in params {
        if !seen.insert(p.name.text) {
            return Err(p
                .name
                .pos
                .error("E_DUP", format!("{} が重複しています", p.name.text)));
        }
        let default = if let Some(expr) = &p.default {
            optional = true;
            let value = constant(env, expr, Some(p.ty))?;
            env.require(p.ty, value.ty(), expr.at)?;
            Some(value)
        } else {
            if ordered && optional {
                return Err(p.name.pos.error(
                    "E_DEFAULT",
                    "必須引数は既定値付き引数より先に指定してください",
                ));
            }
            None
        };
        if p.pass == Pass::Mut && default.is_some() {
            return Err(p
                .name
                .pos
                .error("E_DEFAULT", "可変借用に既定値は指定できません"));
        }
        result.push(Parameter {
            pass: p.pass,
            name: p.name.text.into(),
            ty: p.ty,
            default,
        })
    }
    Ok(result)
}

/// Resolve signatures before compiling bodies, allowing forward calls and recursion.
pub fn compile_source(source: &str) -> Result<Program> {
    compile_with_profile(source, Profile::Application)
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum Profile {
    #[default]
    Application,
    System,
}

/// System currently checks the common subset on the host VM.
pub fn compile_with_profile(source: &str, profile: Profile) -> Result<Program> {
    compile_module(
        parse(source, profile)?,
        Environment {
            profile,
            ..Environment::default()
        },
        HashMap::new(),
    )
}

// Compile only new definitions. Existing layout and function indices stay stable.
fn compile_module(
    mut module: crate::parser::Module<'_>,
    env: Environment,
    signatures: HashMap<String, Signature>,
) -> Result<Program> {
    compile_prepared(&mut module, env, signatures)
}
fn compile_prepared(
    module: &mut crate::parser::Module<'_>,
    env: Environment,
    signatures: HashMap<String, Signature>,
) -> Result<Program> {
    if module.factory.is_none() {
        return compile_pass(module, env, signatures);
    }
    loop {
        // An interactive session may have compiled some instances earlier.
        module
            .functions
            .retain(|f| f.specialization.is_empty() || !signatures.contains_key(&function_key(f)));
        match compile_pass(module, env.clone(), signatures.clone()) {
            Err(e) if e.code == "E_SPECIALIZE" => {
                module
                    .factory
                    .as_mut()
                    .unwrap()
                    .expand(&mut module.functions, &mut module.structs)?;
            }
            result => return result,
        }
    }
}
fn compile_pass(
    module: &crate::parser::Module<'_>,
    mut env: Environment,
    mut signatures: HashMap<String, Signature>,
) -> Result<Program> {
    for (name, ty) in &module.aliases {
        env.aliases.insert(name.text.into(), ty.clone());
    }
    let ast = &module.functions;
    let base = env.layouts.len();
    let function_base = env.offset + signatures.len();
    for def in &module.structs {
        if builtin(def.name.text)
            || signatures.contains_key(def.name.text)
            || env.constants.contains_key(def.name.text)
        {
            return Err(def
                .name
                .pos
                .error("E_DUP", "構造体名が既存の名前と重複しています"));
        }
        env.layouts.push(Layout {
            destructor: None,
            instance: def.instance.clone(),
            hidden: vec![],
            has_view: false,
            name: def
                .generated
                .clone()
                .unwrap_or_else(|| def.name.text.into()),
            fields: vec![],
            variants: vec![],
        });
    }
    for (idx, f) in ast.iter().enumerate() {
        if let Some(owner) = f.owner
            && f.name.text == "drop"
        {
            if f.public
                || f.params.len() != 1
                || f.params[0].pass != Pass::Mut
                || f.result != Type::Unit
            {
                return Err(f.name.pos.error(
                    "E_DROP",
                    "破棄処理は fn drop(self!): の形で定義してください",
                ));
            }
            let id = env.layouts[base..]
                .iter()
                .position(|l| l.name == owner)
                .unwrap();
            env.layouts[base + id].destructor = Some(function_base + idx);
        }
    }
    for global in &module.constants {
        let name = global.name;
        let value = constant(&env, &global.value, global.annotation)?;
        if let Some(ty) = global.annotation {
            ty.require(value.ty(), global.value.at)?
        }
        if builtin(name.text)
            || module.structs.iter().any(|d| d.name.text == name.text)
            || env.constants.insert(name.text.into(), value).is_some()
        {
            return Err(name.pos.error("E_DUP", "ファイル定数名が重複しています"));
        }
    }
    // A by-value field cycle would require an infinitely large value.
    fn visit(
        base: usize,
        order: &mut Vec<usize>,
        id: usize,
        defs: &[crate::parser::Struct],
        state: &mut [u8],
        depth: usize,
    ) -> Result<()> {
        if depth > 128 {
            return Err(defs[id]
                .name
                .pos
                .error("E_TYPE", "構造体の入れ子が深すぎます"));
        }
        if state[id] == 2 {
            return Ok(());
        }
        state[id] = 1;
        for field in defs[id]
            .fields
            .iter()
            .chain(defs[id].variants.iter().flat_map(|(_, p)| p))
        {
            if let Type::Struct(index) | Type::Sequence(crate::Element::Struct(index), Some(_)) =
                field.ty
                && index >= base
            {
                let next = index - base;
                if state[next] == 1 {
                    return Err(field
                        .name
                        .pos
                        .error("E_TYPE", "構造体または列挙型が直接循環しています。再帰部分に Box{T} を使ってください"));
                }
                visit(base, order, next, defs, state, depth + 1)?;
            }
        }
        state[id] = 2;
        order.push(id);
        Ok(())
    }
    let mut order = vec![];
    let mut state = vec![0; module.structs.len()];
    for id in 0..module.structs.len() {
        visit(base, &mut order, id, &module.structs, &mut state, 0)?
    }

    let mut glue = vec![];
    for id in order {
        let def = &module.structs[id];
        for (name, payload) in &def.variants {
            if env.layouts[base + id]
                .variants
                .iter()
                .any(|(n, _)| n == name.text)
            {
                return Err(name.pos.error("E_DUP", "列挙型の候補が重複しています"));
            }
            if payload.iter().any(|p| p.default.is_some()) {
                return Err(name
                    .pos
                    .error("E_DEFAULT", "列挙型の候補に既定値は指定できません"));
            }
            let params = parameters(&env, payload, false)?;
            env.layouts[base + id]
                .variants
                .push((name.text.into(), params));
        }
        env.layouts[base + id].fields = parameters(&env, &def.fields, false)?;
        if env.layouts[base + id].name.starts_with('(')
            && def
                .fields
                .iter()
                .any(|p| env.carries_view(p.ty) || p.ty == Type::Unit)
        {
            return Err(def.name.pos.error(
                "E_TUPLE",
                "タプルには所有値またはコピー可能な基本型を指定してください",
            ));
        }
        let layout = &env.layouts[base + id];
        env.layouts[base + id].has_view = layout
            .fields
            .iter()
            .chain(layout.variants.iter().flat_map(|(_, v)| v))
            .any(|p| env.carries_view(p.ty));
        if let Some(code) = env.drop_fields(base + id, def.name.pos)? {
            env.layouts[base + id].destructor = Some(function_base + ast.len() + glue.len());
            glue.push(code);
        }
        if def.generated.is_none() {
            env.constructors.insert(def.name.text.into(), base + id);
        }
    }

    for (id, def) in module.structs.iter().enumerate() {
        if matches!(
            env.layouts[base + id].instance,
            Some(crate::parser::Instance::Boxed(_))
        ) {
            env.allocation(def.name.pos)?;
        }
        if env.layouts[base + id].destructor.is_some() && env.layouts[base + id].has_view {
            return Err(def
                .name
                .pos
                .error("E_DROP", "借用を含む構造体に drop は定義できません"));
        }
    }
    modules::check_api(module, &env, base)?;
    for (index, f) in ast.iter().enumerate() {
        if f.owner.is_some()
            && f.params[0].pass == Pass::Own
            && env.destructor(f.params[0].ty).is_some()
        {
            return Err(f.name.pos.error(
                "E_DROP",
                "破棄処理のある型は self または self! で受けてください",
            ));
        }
        let sig = Signature {
            named_only: f.named_only,
            restricted: f.restricted,
            path: None,
            sources: lifetimes::contract(f, &env)?,
            index: function_base + index,
            result: f.result,
            params: parameters(&env, &f.params, true)?,
        };
        let key = function_key(f);
        if key == "main"
            && (sig.result != Type::Unit || sig.params.iter().any(|p| p.default.is_none()))
        {
            return Err(f.name.pos.error("E_MAIN", "main は必須引数なしで Unit を返してください。Result は main の中で match してください"));
        }
        if let Some(owner) = f.owner
            && env.layouts[env.constructors[owner]]
                .fields
                .iter()
                .any(|p| p.name == f.name.text)
        {
            return Err(f
                .name
                .pos
                .error("E_DUP", "フィールド名とメソッド名が重複しています"));
        }
        if builtin(&key)
            || env.constants.contains_key(&key)
            || env.constructors.contains_key(&key)
            || signatures.insert(key, sig).is_some()
        {
            return Err(f.name.pos.error("E_DUP", "関数名が重複しています"));
        }
    }
    if let Some(factory) = &module.factory {
        factory.check_interfaces(|interface,ty,at|{
            for method in &interface.methods{
                let key=format!("{}.{}",env.type_name(ty),method.name);
                let signature=signatures.get(&key).or_else(||match ty{
                    Type::Struct(id)=>env.imported_methods.get(&id)?.get(&method.name),
                    _=>None
                });
                let matches=signature.is_some_and(|sig|{
                    sig.named_only == method.named_only && sig.result==method.result && sig.params.len()==method.params.len()+1
                    && sig.params[0].ty==ty && sig.params[0].pass==method.receiver
                    && sig.params[1..].iter().zip(&method.params).all(|(p,(label,pass,ty))|p.name==*label && p.pass==*pass && p.ty==*ty)
                });
                if !matches{return Err(at.error("E_CONSTRAINT",format!("{} の条件を満たす {} が必要です。named の有無、引数名、借用方法、型を確認してください",interface.name,key)));}
            }
            Ok(())
        })?;
    }
    let mut functions: Vec<Option<Code>> = (0..ast.len()).map(|_| None).collect();
    let mut pending: Vec<_> = (0..ast.len()).collect();
    // A call can precede its declaration. Defer only functions whose callees
    // still have an unknown return origin. Explicit contracts break cycles.
    while !pending.is_empty() {
        let count = pending.len();
        let mut pending_error = None;
        let mut retry = vec![];
        for i in pending {
            let f = &ast[i];
            match compile_body(f, &env, &signatures, module.factory.as_ref()) {
                Err(e) if e.code == "E_INFER_FROM" => {
                    retry.push(i);
                    pending_error = Some(e);
                }
                Err(e) => return Err(e),
                Ok((code, roots, path)) => {
                    let signature = signatures.get_mut(&function_key(f)).unwrap();
                    lifetimes::verify(f, signature, roots)?;
                    signature.path = path;
                    functions[i] = Some(code);
                }
            }
        }
        if retry.len() == count {
            return Err(pending_error.unwrap());
        }
        pending = retry;
    }
    // Generated destructors have code indices but no source-level name.
    env.offset += glue.len();
    Ok(Program {
        files: vec![],
        env,
        signatures,
        functions: functions.into_iter().flatten().chain(glue).collect(),
    })
}
type CompiledBody = (Code, Vec<usize>, Option<Vec<usize>>);
fn compile_body(
    f: &crate::parser::Function<'_>,
    env: &Environment,
    signatures: &HashMap<String, Signature>,
    factory: Option<&crate::parser::Factory<'_>>,
) -> Result<CompiledBody> {
    let mut locals = HashMap::new();
    for (slot, param) in f.params.iter().enumerate() {
        let name = param.name;
        let b = Binding {
            roots: vec![],
            slot,
            ty: param.ty,
            mode: match param.pass {
                Pass::Read => Mode::Param,
                Pass::Mut => Mode::MutableParam,
                Pass::Own => Mode::OwnedParam,
                Pass::OwnMut => Mode::Var,
            },
            constant: None,
        };
        if env.constants.contains_key(name.text) || locals.insert(name.text.to_owned(), b).is_some()
        {
            return Err(name.pos.error("E_DUP", "引数名が重複しています"));
        }
    }
    let code = Code {
        audit: vec![],
        hints: vec![],
        warnings: vec![],
        at: f.name.pos,
        params: f
            .params
            .iter()
            .zip(&signatures[&function_key(f)].params)
            .map(|(p, info)| (p.name.pos, p.ty, info.default.clone()))
            .collect(),
        slots: f.params.len(),
        ops: vec![],
    };
    let mut c = Compiler {
        loops: vec![],
        resource_target: None,
        cleanups: vec![],
        current_name: function_key(f),
        permission: None,
        cleaning: false,
        import_instances: Default::default(),
        loans: vec![],
        borrows: Default::default(),
        generic: !f.specialization.is_empty(),
        inference: factory.map(|factory| (factory, signatures[&function_key(f)].index)),
        env,
        signatures,
        locals,
        code,
        result: f.result,
    };
    for (i, p) in f.params.iter().enumerate() {
        if matches!(p.pass, Pass::Own | Pass::OwnMut)
            && let Some(dtor) = env.destructor(p.ty)
        {
            c.cleanups.push(Deferred::Destructor(i, dtor));
        }
    }
    if !c.block(&f.body)? {
        c.cleanup(0)?;
        env.require(f.result, Type::Unit, f.name.pos)?;
        c.emit(Instruction::Push(Value::Unit));
        c.emit(Instruction::Return);
    }
    c.borrows.check(&c.code, &[])?;
    c.code.verify(&[], &[])?;
    c.borrows.lower_aliases(&mut c.code);
    Ok((c.code, c.borrows.returned, c.borrows.return_path))
}
impl Program {
    pub fn warnings(&self) -> impl Iterator<Item = &crate::Diagnostic> {
        let mut seen = std::collections::HashSet::new();
        self.functions
            .iter()
            .flat_map(|c| &c.warnings)
            .filter(move |w| seen.insert((w.line, w.column, w.code)))
    }
    pub fn unsafe_sites(&self) -> impl Iterator<Item = (&str, &crate::Diagnostic)> {
        self.functions
            .iter()
            .flat_map(|code| code.audit.iter().map(|(name, d)| (name.as_str(), d)))
    }
    pub(crate) fn function_index(&self, name: &str) -> Option<usize> {
        if name.contains('.') {
            return None;
        }
        self.signatures
            .get(name)
            .filter(|s| !s.restricted)
            .map(|s| s.index)
    }
    pub(crate) fn identity(&self) -> &std::sync::Arc<()> {
        &self.env.identity
    }
}

fn function_key(f: &crate::parser::Function<'_>) -> String {
    match f.owner {
        Some(owner) => format!("{owner}.{}", f.name.text),
        None if !f.specialization.is_empty() => format!("{}{:?}", f.name.text, f.specialization),
        None => f.name.text.into(),
    }
}
mod flow;
mod ownership;
mod patterns;
mod sequences;
mod session;
pub use session::{Session, Status};
