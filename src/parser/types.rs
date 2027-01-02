use super::{Cursor, HashMap, Param, Pass, Pos, Result, Struct, Token, Type};
use std::cell::RefCell;

#[derive(Clone)]
struct Specialization {
    at: Pos,
    name: String,
    data: Instance,
}
#[derive(Clone)]
pub(crate) enum Instance {
    Boxed(usize),
    AllocError,
    Tuple(Vec<Type>),
    Builtin(Type, Option<Type>),
    Record(String, Vec<Type>),
}

// Intern concrete applications after the declared types. The same nominal
// indices are retained across submissions to the prompt.
#[derive(Clone, Default)]
pub(crate) struct Types {
    pub(super) interfaces: Vec<super::interfaces::Interface>,
    pub(super) obligations: RefCell<Vec<(usize, Type, Pos)>>,
    pub existing_instances: Vec<Option<Instance>>,
    pub named: Vec<String>,
    pub imported: HashMap<String, usize>,
    pub(super) records: HashMap<String, Vec<(String, Option<super::generics::Constraint>)>>,
    pub(super) substitutions: HashMap<String, Type>,
    pub(crate) calls: RefCell<Vec<(String, Vec<Type>, Pos)>>,
    pub aliases: HashMap<String, Alias>,
    pending: RefCell<Vec<Specialization>>,
}
impl Types {
    pub fn existing(named: Vec<String>, aliases: HashMap<String, Alias>) -> Self {
        Self {
            named,
            aliases,
            ..Self::default()
        }
    }
    pub(super) fn name(&self, ty: Type) -> String {
        match ty {
            Type::StaticString => "String&".into(),
            Type::View(id) => format!("{}&", self.name(Type::Struct(id))),
            Type::Struct(i) => self
                .named
                .get(i)
                .cloned()
                .unwrap_or_else(|| self.pending.borrow()[i - self.named.len()].name.clone()),
            _ => format!("{ty:?}"),
        }
    }
    fn boxed(&self, at: Pos, item: Type) -> Result<Type> {
        let Type::Struct(id) = item else {
            return Err(at.error("E_TYPE", "Box の中身は構造体または列挙型にしてください"));
        };
        let ty = self.intern(
            at,
            format!("Box{{{}}}", self.name(item)),
            Instance::Boxed(id),
        )?;
        let err = self.intern(at, "AllocError".into(), Instance::AllocError)?;
        self.application(at, ty, Some(err))?;
        Ok(ty)
    }
    pub(super) fn application(&self, at: Pos, success: Type, error: Option<Type>) -> Result<Type> {
        let first = self.name(success);
        let name = if let Some(e) = error {
            format!("Result{{{first}, {}}}", self.name(e))
        } else {
            format!("Option{{{first}}}")
        };
        self.intern(at, name, Instance::Builtin(success, error))
    }
    pub(super) fn record(&self, at: Pos, name: &str, args: Vec<Type>) -> Result<Type> {
        if self.records.get(name).map(Vec::len) != Some(args.len()) {
            return Err(at.error("E_GENERIC", "構造体の型引数の数が合いません"));
        }
        for ((param, bound), ty) in self.records[name].iter().zip(&args) {
            if let Some(bound) = bound {
                bound.check(param, *ty, self, at)?
            }
        }
        let list = args
            .iter()
            .map(|t| self.name(*t))
            .collect::<Vec<_>>()
            .join(", ");
        self.intern(
            at,
            format!("{name}{{{list}}}"),
            Instance::Record(name.into(), args),
        )
    }
    fn instance(&self, id: usize) -> Option<Instance> {
        if id < self.named.len() {
            return self.existing_instances.get(id)?.clone();
        }
        self.pending
            .borrow()
            .get(id - self.named.len())
            .map(|s| s.data.clone())
    }
    pub(super) fn record_at(&self, index: usize) -> Option<(String, Vec<Type>)> {
        let pending = self.pending.borrow();
        match &pending.get(index)?.data {
            Instance::Record(name, args) => Some((name.clone(), args.clone())),
            _ => None,
        }
    }
    pub(super) fn count(&self) -> usize {
        self.pending.borrow().len()
    }
    fn intern(&self, at: Pos, name: String, data: Instance) -> Result<Type> {
        if name.len() > 4096 {
            return Err(at.error("E_TYPE", "型の展開結果が大きすぎます"));
        }
        let mut pending = self.pending.borrow_mut();
        if let Some(i) = self
            .named
            .iter()
            .chain(pending.iter().map(|p| &p.name))
            .position(|n| n == &name)
        {
            return Ok(Type::Struct(i));
        }
        let id = self.named.len() + pending.len();
        pending.push(Specialization { at, name, data });
        Ok(Type::Struct(id))
    }
    // Called before type checking. Intern each possible result once so an
    // inferred call uses the same layout as an explicit annotation.
    pub(super) fn item_options(&self, at: Pos, pop: bool) -> Result<()> {
        for t in [
            Type::Int,
            Type::Bool,
            Type::Char,
            Type::I8,
            Type::I16,
            Type::I32,
            Type::Byte,
            Type::U16,
            Type::U32,
            Type::U64,
            Type::StaticString,
        ] {
            self.application(at, t, None)?;
        }
        if pop {
            self.application(at, Type::String, None)?;
        }
        for (id, n) in self.named.iter().enumerate() {
            if !n.contains('{') {
                self.application(
                    at,
                    if pop {
                        Type::Struct(id)
                    } else {
                        Type::View(id)
                    },
                    None,
                )?;
            }
        }
        Ok(())
    }
    pub(super) fn call_types(&self, name: &str, at: Pos) -> Result<()> {
        if matches!(name, "read_csv_row" | "read_line") {
            let data = if name == "read_line" {
                Type::String
            } else {
                Type::Sequence(crate::Element::String, None)
            };
            let option = self.application(at, data, None)?;
            self.application(at, option, Some(Type::String))?;
        } else if name == "box" {
            // As with item_options, make inferred result layouts available
            // before the type checker resolves the argument of the call.
            for (i, ty) in self.named.iter().enumerate() {
                if !ty.contains('{') && ty != "AllocError" {
                    self.boxed(at, Type::Struct(i))?;
                }
            }
        } else if name == "tcp_exchange" {
            self.application(
                at,
                Type::Sequence(crate::Element::Byte, None),
                Some(Type::String),
            )?;
        } else if name == "decode_utf8" {
            self.application(at, Type::String, Some(Type::String))?;
        } else if name == "parse_int" {
            self.application(at, Type::Int, Some(Type::String))?;
        } else if name == "checked_add" {
            for ty in [
                Type::Byte,
                Type::U16,
                Type::U32,
                Type::U64,
                Type::I8,
                Type::I16,
                Type::I32,
                Type::Int,
            ] {
                self.application(at, ty, None)?;
            }
        }
        Ok(())
    }
    pub fn generated(&self) -> Vec<Struct<'static>> {
        self.pending
            .take()
            .into_iter()
            .map(|s| {
                let token = |text| Token { text, pos: s.at };
                let payload = |ty| {
                    vec![Param {
                        name: token("value"),
                        ty,
                        pass: Pass::Own,
                        default: None,
                    }]
                };
                let instance = Some(s.data.clone());
                if let Instance::Tuple(types) = s.data {
                    const LABELS: [&str; 16] = [
                        "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13",
                        "14", "15",
                    ];
                    let fields = types
                        .into_iter()
                        .zip(LABELS)
                        .map(|(ty, label)| Param {
                            name: token(label),
                            ty,
                            pass: Pass::Own,
                            default: None,
                        })
                        .collect();
                    return Struct {
                        name: token(""),
                        fields,
                        variants: vec![],
                        public_fields: None,
                        instance,
                        generated: Some(s.name),
                    };
                }
                let Instance::Builtin(success, error) = s.data else {
                    return Struct {
                        name: token(""),
                        fields: vec![],
                        variants: vec![],
                        public_fields: None,
                        instance,
                        generated: Some(s.name),
                    };
                };
                let (kind, variants) = if let Some(error) = error {
                    (
                        "Result",
                        vec![
                            (token("Ok"), payload(success)),
                            (token("Err"), payload(error)),
                        ],
                    )
                } else {
                    (
                        "Option",
                        vec![(token("Some"), payload(success)), (token("None"), vec![])],
                    )
                };
                Struct {
                    name: token(kind),
                    fields: vec![],
                    variants,
                    public_fields: None,
                    instance,
                    generated: Some(s.name),
                }
            })
            .collect()
    }
}
// Retain the syntax tree of an alias, not strings to reparse or substitute.
// Alias references only point to earlier declarations, including in the REPL.
#[derive(Clone)]
pub(crate) struct Alias {
    arity: usize,
    body: TypeExpr,
}
#[derive(Clone)]
pub(super) enum TypeExpr {
    Boxed(Box<Self>),
    Tuple(Vec<Self>),
    Fixed(Type),
    Parameter(usize),
    Sequence(Box<Self>, Option<usize>),
    Keyed(Box<Self>, Option<Box<Self>>),
    Application(Box<Self>, Option<Box<Self>>),
    Alias(String, Vec<Self>),
    Record(String, Vec<Self>),
}
impl Types {
    fn resolve(
        &self,
        expr: &TypeExpr,
        args: &[Type],
        at: Pos,
        depth: usize,
        remaining: &mut usize,
    ) -> Result<Type> {
        *remaining = remaining
            .checked_sub(1)
            .ok_or_else(|| at.error("E_TYPE", "型の展開が大きすぎます"))?;
        if depth > 48 {
            return Err(at.error("E_TYPE", "型の展開が深すぎます"));
        }
        let mut resolve = |t: &TypeExpr| self.resolve(t, args, at, depth + 1, remaining);
        Ok(match expr {
            TypeExpr::Tuple(parts) => {
                let types = parts.iter().map(resolve).collect::<Result<Vec<_>>>()?;
                let name = format!(
                    "({})",
                    types
                        .iter()
                        .map(|t| self.name(*t))
                        .collect::<Vec<_>>()
                        .join(", ")
                );
                self.intern(at, name, Instance::Tuple(types))?
            }
            TypeExpr::Fixed(ty) => *ty,
            TypeExpr::Parameter(i) => args[*i],
            TypeExpr::Keyed(key, value) => {
                let key = resolve(key)?;
                if !key.equatable() || key.borrowed() {
                    return Err(at.error(
                        "E_TYPE",
                        "キーには整数、Bool、Char、所有する String を使ってください",
                    ));
                }
                let value = value
                    .as_deref()
                    .map(resolve)
                    .transpose()?
                    .map(|ty| crate::Element::from_type(ty, at))
                    .transpose()?;
                if value.is_some_and(|e| e.ty().borrowed()) {
                    return Err(at.error("E_TYPE", "Map の値は所有型にしてください"));
                }
                Type::Keyed(crate::Element::from_type(key, at)?, value)
            }
            TypeExpr::Sequence(item, len) => {
                Type::Sequence(crate::Element::from_type(resolve(item)?, at)?, *len)
            }
            TypeExpr::Boxed(inner) => self.boxed(at, resolve(inner)?)?,
            TypeExpr::Application(first, second) => self.application(
                at,
                resolve(first)?,
                second.as_deref().map(resolve).transpose()?,
            )?,
            TypeExpr::Record(name, params) => {
                let concrete = params.iter().map(resolve).collect::<Result<Vec<_>>>()?;
                self.record(at, name, concrete)?
            }
            TypeExpr::Alias(name, params) => {
                let concrete = params.iter().map(resolve).collect::<Result<Vec<_>>>()?;
                self.resolve(
                    &self.aliases[name].body,
                    &concrete,
                    at,
                    depth + 1,
                    remaining,
                )?
            }
        })
    }
}
impl Cursor<'_, '_> {
    pub(super) fn alias(&mut self) -> Result<Alias> {
        if let Some(mark) = self
            .tokens
            .as_slice()
            .iter()
            .find(|t| matches!(t.text, "&" | "!" | "#"))
        {
            return Err(mark
                .pos
                .error("E_TYPE", "alias の定義に借用や移動の記号は書けません"));
        }
        let mut names = vec![];
        if self.peek().text == "{" {
            self.take()?;
            loop {
                let param = self.name()?;
                if names.contains(&param.text) {
                    return Err(param.pos.error("E_DUP", "型引数の名前が重複しています"));
                }
                names.push(param.text);
                if self.peek().text != "," {
                    break;
                }
                self.take()?;
            }
            self.expect("}")?;
        }
        self.expect("=")?;
        let at = self.peek().pos;
        let mut body = self.type_expr(0, &names)?;
        if names.is_empty() {
            body = TypeExpr::Fixed(self.types.resolve(&body, &[], at, 0, &mut 4096)?);
        }
        Ok(Alias {
            arity: names.len(),
            body,
        })
    }
    pub(super) fn type_name(&mut self) -> Result<Type> {
        let at = self.peek().pos;
        let expr = self.type_expr(0, &[])?;
        self.types.resolve(&expr, &[], at, 0, &mut 4096)
    }
    pub(super) fn type_expr(&mut self, depth: usize, params: &[&str]) -> Result<TypeExpr> {
        let ty = self.type_atom(depth, params)?;
        if depth > 0 && self.peek().text == "&" {
            let at = self.take()?.pos;
            return match ty {
                TypeExpr::Fixed(Type::String) => Ok(TypeExpr::Fixed(Type::StaticString)),
                TypeExpr::Fixed(Type::Struct(id)) => Ok(TypeExpr::Fixed(Type::View(id))),
                _ => Err(at.error("E_TYPE", "借用型には String または構造体が必要です")),
            };
        }
        Ok(ty)
    }
    fn type_atom(&mut self, depth: usize, params: &[&str]) -> Result<TypeExpr> {
        let t = self.take()?;
        if depth > 32 {
            return Err(t.pos.error("E_TYPE", "型の入れ子が深すぎます"));
        }
        if self.peek().text == "." {
            self.take()?;
            let field = self.name()?;
            let key = format!("{}.{}", t.text, field.text);
            let id = self.types.imported.get(&key).ok_or_else(|| {
                t.pos
                    .error("E_PRIVATE", format!("{key} は公開されていません"))
            })?;
            return Ok(TypeExpr::Fixed(Type::Struct(*id)));
        }
        if let Some(i) = params.iter().position(|n| *n == t.text) {
            return Ok(TypeExpr::Parameter(i));
        }
        if let Some(ty) = self.types.substitutions.get(t.text) {
            return Ok(TypeExpr::Fixed(*ty));
        }
        Ok(match t.text {
            "(" => {
                let mut parts = vec![self.type_expr(depth + 1, params)?];
                while self.peek().text == "," {
                    self.take()?;
                    parts.push(self.type_expr(depth + 1, params)?);
                }
                self.expect(")")?;
                if !(2..=16).contains(&parts.len()) {
                    return Err(t.pos.error("E_TUPLE", "タプル型には2〜16個の型が必要です"));
                }
                TypeExpr::Tuple(parts)
            }
            "Int" | "I64" => TypeExpr::Fixed(Type::Int),
            "UInt" | "U64" => TypeExpr::Fixed(Type::U64),
            "I8" => TypeExpr::Fixed(Type::I8),
            "I16" => TypeExpr::Fixed(Type::I16),
            "I32" => TypeExpr::Fixed(Type::I32),
            "U16" => TypeExpr::Fixed(Type::U16),
            "U32" => TypeExpr::Fixed(Type::U32),
            "Char" => TypeExpr::Fixed(Type::Char),
            "Byte" | "U8" => TypeExpr::Fixed(Type::Byte),
            "String" => TypeExpr::Fixed(Type::String),
            "Bool" => TypeExpr::Fixed(Type::Bool),
            "Unit" if depth > 0 => TypeExpr::Fixed(Type::Unit),
            "Set" | "Map" => {
                self.expect("{")?;
                let key = self.type_expr(depth + 1, params)?;
                let value = if t.text == "Map" {
                    self.expect(",")?;
                    Some(Box::new(self.type_expr(depth + 1, params)?))
                } else {
                    None
                };
                self.expect("}")?;
                TypeExpr::Keyed(Box::new(key), value)
            }
            "Array" | "List" => {
                self.expect("{")?;
                let item = self.type_expr(depth + 1, params)?;
                let len = if t.text == "Array" {
                    self.expect(",")?;
                    let n = self.take()?;
                    Some(
                        n.text
                            .parse()
                            .map_err(|_| n.pos.error("E_TYPE", "配列長が必要です"))?,
                    )
                } else {
                    None
                };
                self.expect("}")?;
                TypeExpr::Sequence(Box::new(item), len)
            }
            "AllocError" => TypeExpr::Fixed(self.types.intern(
                t.pos,
                "AllocError".into(),
                Instance::AllocError,
            )?),
            "Box" => {
                self.expect("{")?;
                let inner = self.type_expr(depth + 1, params)?;
                self.expect("}")?;
                TypeExpr::Boxed(Box::new(inner))
            }
            "Result" | "Option" => {
                self.expect("{")?;
                let first = self.type_expr(depth + 1, params)?;
                let second = if t.text == "Result" {
                    self.expect(",")?;
                    Some(Box::new(self.type_expr(depth + 1, params)?))
                } else {
                    None
                };
                self.expect("}")?;
                TypeExpr::Application(Box::new(first), second)
            }
            name if self.types.records.contains_key(name) => {
                let args = self.type_list(|c| c.type_expr(depth + 1, params))?;
                if args.len() != self.types.records[name].len() {
                    return Err(t.pos.error("E_GENERIC", "構造体の型引数の数が合いません"));
                }
                TypeExpr::Record(name.into(), args)
            }
            name if self.types.aliases.contains_key(name) => {
                let arity = self.types.aliases[name].arity;
                let mut args = vec![];
                if arity != 0 {
                    self.expect("{")?;
                    for i in 0..arity {
                        if i != 0 {
                            self.expect(",")?;
                        }
                        args.push(self.type_expr(depth + 1, params)?);
                    }
                    self.expect("}")?;
                }
                TypeExpr::Alias(name.into(), args)
            }
            _ => TypeExpr::Fixed(
                self.types
                    .named
                    .iter()
                    .position(|n| n == t.text)
                    .map(Type::Struct)
                    .ok_or_else(|| t.pos.error("E_TYPE", format!("未定義の型 {}", t.text)))?,
            ),
        })
    }
}

// Match the shape of the formal type against the actual argument. Aliases
// are transparent, whereas two user records must have the same declaration.
impl Types {
    pub(super) fn infer_type(
        &self,
        pattern: &TypeExpr,
        actual: Type,
        bindings: &mut [Option<Type>],
        at: Pos,
        budget: &mut usize,
    ) -> Result<()> {
        *budget = budget
            .checked_sub(1)
            .ok_or_else(|| at.error("E_INFER", "型の推論が複雑すぎます"))?;
        let mismatch = || {
            at.error(
                "E_TYPE",
                format!("{} は引数の型と一致しません", self.name(actual)),
            )
        };
        match pattern {
            TypeExpr::Parameter(i) => {
                let actual = actual.target();
                if let Some(old) = bindings[*i]
                    && old != actual
                {
                    return Err(at.error(
                        "E_INFER",
                        format!(
                            "同じ型引数に {} と {} が指定されています",
                            self.name(old),
                            self.name(actual)
                        ),
                    ));
                }
                bindings[*i] = Some(actual);
            }
            TypeExpr::Tuple(parts) => {
                let Type::Struct(id) = actual else {
                    return Err(mismatch());
                };
                let data = self.instance(id);
                let Some(Instance::Tuple(types)) = data.as_ref() else {
                    return Err(mismatch());
                };
                if parts.len() != types.len() {
                    return Err(mismatch());
                }
                for (p, t) in parts.iter().zip(types) {
                    self.infer_type(p, *t, bindings, at, budget)?;
                }
            }
            TypeExpr::Fixed(_) => {} // checked by ordinary argument validation
            TypeExpr::Keyed(key, value) => {
                let Type::Keyed(k, v) = actual else {
                    return Err(mismatch());
                };
                if value.is_some() != v.is_some() {
                    return Err(mismatch());
                }
                self.infer_type(key, k.ty(), bindings, at, budget)?;
                if let (Some(p), Some(t)) = (value, v) {
                    self.infer_type(p, t.ty(), bindings, at, budget)?;
                }
            }
            TypeExpr::Sequence(item, len) => {
                let Type::Sequence(t, n) = actual else {
                    return Err(mismatch());
                };
                if n != *len {
                    return Err(mismatch());
                }
                self.infer_type(item, t.ty(), bindings, at, budget)?;
            }
            TypeExpr::Record(name, params) => {
                let Type::Struct(i) = actual.target() else {
                    return Err(mismatch());
                };
                let Some(Instance::Record(record, types)) = self.instance(i) else {
                    return Err(mismatch());
                };
                if record != *name {
                    return Err(mismatch());
                }
                for (p, t) in params.iter().zip(types) {
                    self.infer_type(p, t, bindings, at, budget)?;
                }
            }
            TypeExpr::Boxed(inner) => {
                let Type::Struct(id) = actual.target() else {
                    return Err(mismatch());
                };
                let Some(Instance::Boxed(item)) = self.instance(id) else {
                    return Err(mismatch());
                };
                self.infer_type(inner, Type::Struct(item), bindings, at, budget)?;
            }
            TypeExpr::Application(ok, err) => {
                let Type::Struct(i) = actual else {
                    return Err(mismatch());
                };
                let data = self.instance(i);
                let Some(Instance::Builtin(first, second)) = data.as_ref() else {
                    return Err(at.error("E_INFER", "型引数を明記してください"));
                };
                if err.is_some() != second.is_some() {
                    return Err(mismatch());
                }
                self.infer_type(ok, *first, bindings, at, budget)?;
                if let (Some(p), Some(t)) = (err, second) {
                    self.infer_type(p, *t, bindings, at, budget)?;
                }
            }
            TypeExpr::Alias(name, params) => {
                let alias = &self.aliases[name];
                let mut local = vec![None; alias.arity];
                self.infer_type(&alias.body, actual, &mut local, at, budget)?;
                for (p, t) in params.iter().zip(local) {
                    if let Some(t) = t {
                        self.infer_type(p, t, bindings, at, budget)?;
                    }
                }
            }
        }
        Ok(())
    }
}
