use crate::parser::{Arg, Expr, Kind, Mode, Param, Pass, Stmt, parse};
use crate::{Op, Pos, Result, Type, Value};
use std::collections::HashMap;

include!("bytecode.rs");

mod addition;
mod arm64;
mod build;
mod calls;
mod expressions;
mod flow;
mod integer_loop;
mod keyed;
mod lifetimes;
mod modules;
mod ownership;
mod passes;
mod patterns;
mod rewrite;
mod sequences;
mod session;
mod statements;
mod tuples;

pub use modules::{BorrowHint, Sources};
use passes::compile_pass;
pub use session::{Session, Status};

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
            | "tcp_exchange"
            | "decode_utf8"
            | "parse_int"
            | "args"
            | "read_line"
            | "read_csv_row"
            | "checked_add"
            | "wrapping_add"
            | "saturating_add"
    )
}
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
