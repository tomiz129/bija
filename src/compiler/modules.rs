// Each unit sees only its direct imports. Code and layout indices are global
// to the build, but function, alias and constant names are local to each file.
use super::{
    Arg, Compiler, Environment, Instruction::Call, Profile, Program, Signature, Type, Value,
    compile_prepared,
};
use crate::{
    Diagnostic, Pos, Result,
    lexer::lex,
    parser::{Types, parse_lines},
};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

#[derive(Default)]
pub struct Sources {
    // A package sees only its direct dependencies. No global search path.
    packages: HashMap<PathBuf, HashMap<String, PathBuf>>,
    hints: Vec<BorrowHint>,
    files: Vec<(usize, PathBuf, Arc<str>)>,
    lines: usize,
}
/// One checked return contract. Coordinates are one-based Unicode scalar positions.
#[derive(Debug)]
pub struct BorrowHint {
    pub path: PathBuf,
    pub line: usize,
    pub column: usize,
    pub function: String,
    pub explicit: bool,
    pub origins: Vec<String>,
}
pub(super) struct Request {
    path: PathBuf,
    name: String,
    types: Vec<Type>,
    at: Pos,
}
pub(super) type Pending = Arc<std::sync::OnceLock<Request>>;
#[derive(Clone)]
pub(super) struct Export {
    path: PathBuf,
    count: usize,
    labels: Vec<(String, Option<usize>)>,
}
#[derive(Default)]
struct Linker {
    headers: HashMap<PathBuf, HashMap<String, Export>>,
    pending: Pending,
    requests: Vec<Request>,
    files: HashMap<PathBuf, usize>,
    program: Program,
    active: HashSet<PathBuf>,
    exports: HashMap<PathBuf, HashMap<String, Signature>>,
    records: HashMap<PathBuf, HashMap<String, usize>>,
}
impl Sources {
    /// Register a manifest edge between canonical source directories.
    pub fn dependency(&mut self, dir: PathBuf, name: String, target: PathBuf) {
        self.packages.entry(dir).or_default().insert(name, target);
    }
    pub fn borrow_hints(&self) -> &[BorrowHint] {
        &self.hints
    }
    /// Translate a diagnostic from the combined line space once, before display.
    pub fn locate(&self, e: &mut Diagnostic) -> (Option<&Path>, &str) {
        let Some((offset, path, source)) = self.files.iter().rev().find(|(n, _, _)| *n < e.line)
        else {
            return (None, "");
        };
        e.line -= offset;
        (
            Some(path),
            source.split('\n').nth(e.line - 1).unwrap_or_default(),
        )
    }
    pub fn compile(&mut self, path: &Path, profile: Profile) -> Result<Program> {
        self.load_program(path, profile, false)
    }
    /// Saved root file only. One-based scalar positions, never execute user code.
    pub fn editor_hints(
        &mut self,
        path: &Path,
        profile: Profile,
    ) -> Result<Vec<(usize, usize, String)>> {
        let program = self.load_program(path, profile, true)?;
        let mut hints = vec![];
        for (at, label) in program.functions.iter().flat_map(|c| &c.hints) {
            let mut d = at.error("", "");
            if self.locate(&mut d).0 == Some(path) {
                hints.push((d.line, d.column, label.clone()));
            }
        }
        for h in &self.hints {
            if h.path == path && !h.explicit && !h.origins.is_empty() && !h.function.contains('{') {
                hints.push((h.line, 0, format!("from {}", h.origins.join(", "))));
            }
        }
        hints.sort();
        hints.dedup();
        Ok(hints)
    }
    fn load_program(
        &mut self,
        path: &Path,
        profile: Profile,
        collect_hints: bool,
    ) -> Result<Program> {
        self.files.clear();
        self.lines = 0;
        self.hints.clear();
        let mut linker = Linker::default();
        linker.program.env.profile = profile;
        let at = Pos { line: 1, column: 1 };
        let key = path
            .canonicalize()
            .map_err(|e| at.error("E_FILE", e.to_string()))?;
        // A specialization belongs to the defining module. Replay from the
        // same source snapshot so its private helpers and type IDs stay local.
        loop {
            linker.program.env.collect_hints = collect_hints;
            self.hints.clear();
            match linker.load(self, path, &key, at) {
                Err(e) if e.code == "E_IMPORT_INSTANCE" => {
                    let request = linker.pending.get().unwrap();
                    if linker.requests.len() >= 128 {
                        return Err(request
                            .at
                            .error("E_GENERIC", "モジュール間の型の組み合わせが多すぎます"));
                    }
                    linker.requests.push(Request {
                        path: request.path.clone(),
                        name: request.name.clone(),
                        types: request.types.clone(),
                        at: request.at,
                    });
                    linker = Linker {
                        files: linker.files,
                        requests: linker.requests,
                        ..Default::default()
                    };
                    linker.program.env.profile = profile;
                }
                result => {
                    result?;
                    break;
                }
            }
        }
        // Keep only the basename and line offset in stand-alone builds.
        linker.program.files = self
            .files
            .iter()
            .map(|(offset, path, _)| {
                (
                    *offset,
                    path.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                )
            })
            .collect();
        self.hints.sort_by(|a, b| {
            (&a.path, a.line, a.column, &a.function).cmp(&(&b.path, b.line, b.column, &b.function))
        });
        Ok(linker.program)
    }
}
impl Linker {
    fn load(&mut self, sources: &mut Sources, path: &Path, key: &Path, at: Pos) -> Result<()> {
        if self.exports.contains_key(key) {
            return Ok(());
        }
        let root = self.active.is_empty();
        if !self.active.insert(key.to_owned()) {
            return Err(at.error(
                "E_CYCLE",
                format!("{} を循環参照しています", path.display()),
            ));
        }
        if self.active.len() > 48 || (sources.files.len() >= 256 && !self.files.contains_key(key)) {
            return Err(at.error("E_IMPORT", "モジュールの読み込み上限を超えました"));
        }
        let (offset, source) = if let Some(&i) = self.files.get(key) {
            let (offset, _, source) = &sources.files[i];
            (*offset, source.clone())
        } else {
            let source: Arc<str> = fs::read_to_string(key)
                .map_err(|e| at.error("E_FILE", e.to_string()))?
                .replace("\r\n", "\n")
                .replace('\r', "\n")
                .into();
            self.files.insert(key.to_owned(), sources.files.len());
            let offset = sources.lines;
            sources.lines += source.split('\n').count() + 1;
            sources
                .files
                .push((offset, path.to_owned(), source.clone()));
            (offset, source)
        };
        let mut lines = lex(&source).map_err(|mut e| {
            e.line += offset;
            e
        })?;
        let mut generic_imports = HashMap::new();
        let mut imports = HashMap::new();
        let mut imported_types = HashMap::new();
        let mut imported_methods: HashMap<usize, HashMap<String, Signature>> = HashMap::new();
        let mut count = 0;
        for (i, line) in lines.iter_mut().enumerate() {
            for token in &mut line.tokens {
                token.pos.line += offset;
            }
            let first = line.tokens[0];
            if first.text != "import" {
                continue;
            }
            if i != count || line.depth != 0 || line.tokens.len() != 3 {
                return Err(first
                    .pos
                    .error("E_IMPORT", "import 名前 をファイルの先頭に書いてください"));
            }
            let name = line.tokens[1];
            if !name.text.starts_with(|c: char| c.is_ascii_lowercase())
                || !name
                    .text
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
            {
                return Err(name
                    .pos
                    .error("E_IMPORT", "モジュール名は小文字で始まるスネークケースです"));
            }
            if imports.contains_key(name.text) {
                return Err(name
                    .pos
                    .error("E_DUP", "同じモジュールの取り込みが重複しています"));
            }
            let dir = key.parent().unwrap();
            let local = dir.join(format!("{}.bija", name.text));
            let (base, file) = if let Some(target) = sources
                .packages
                .get(dir)
                .and_then(|deps| deps.get(name.text))
            {
                if local.try_exists().unwrap_or(true) {
                    return Err(name.pos.error(
                        "E_IMPORT",
                        format!("{} が同名の依存パッケージと重複しています", local.display()),
                    ));
                }
                (target.as_path(), target.join("lib.bija"))
            } else {
                (dir, local)
            };
            let dep = file.canonicalize().map_err(|_| {
                name.pos
                    .error("E_IMPORT", format!("{}.bija が見つかりません", name.text))
            })?;
            if dep.parent() != Some(base) || !dep.is_file() {
                return Err(name.pos.error(
                    "E_IMPORT",
                    "同じディレクトリの通常ファイルを指定してください",
                ));
            }
            self.load(sources, &file, &dep, name.pos)?;
            for (ty, id) in &self.records[&dep] {
                imported_types.insert(format!("{}.{ty}", name.text), *id);
            }
            for (n, header) in &self.headers[&dep] {
                generic_imports.insert(format!("{}.{n}", name.text), header.clone());
            }
            let mut functions = HashMap::new();
            for (key, sig) in &self.exports[&dep] {
                if let Some((owner, method)) = key.split_once('.') {
                    let id = self.records[&dep][owner];
                    imported_methods
                        .entry(id)
                        .or_default()
                        .insert(method.into(), sig.clone());
                } else {
                    functions.insert(key.clone(), sig.clone());
                }
            }
            imports.insert(name.text.to_owned(), functions);
            count += 1;
        }
        crate::parser::check_profile(&lines, self.program.env.profile)?;
        lines.drain(..count);
        if !root
            && !lines
                .iter()
                .any(|l| l.depth == 0 && matches!(l.tokens[0].text, "fn" | "pub" | "unsafe"))
        {
            return Err(lines[0].tokens[0]
                .pos
                .error("E_IMPORT", "読み込むファイルには関数定義が必要です"));
        }
        let old = std::mem::take(&mut self.program.env);
        let env = Environment {
            imports,
            generic_imports,
            request: self.pending.clone(),
            imported_types,
            imported_methods,
            offset: self.program.functions.len(),
            layouts: old.layouts,
            identity: old.identity,
            collect_hints: old.collect_hints,
            profile: old.profile,
            ..Default::default()
        };
        let mut types = Types::existing(
            env.layouts.iter().map(|l| l.name.clone()).collect(),
            HashMap::new(),
        );
        types.existing_instances = env.layouts.iter().map(|l| l.instance.clone()).collect();
        types.imported.clone_from(&env.imported_types);
        let base = env.layouts.len();
        for req in self.requests.iter().filter(|r| r.path == key) {
            types
                .calls
                .get_mut()
                .push((req.name.clone(), req.types.clone(), req.at));
        }
        let mut module = parse_lines(lines, types)?;
        let mut headers = HashMap::new();
        if let Some(factory) = &module.factory {
            for (name, count, labels) in factory.exports()? {
                headers.insert(
                    name,
                    Export {
                        path: key.to_owned(),
                        count,
                        labels,
                    },
                );
            }
        }
        self.headers.insert(key.to_owned(), headers);
        let mut public = vec![];
        for f in &module.functions {
            if !root && f.owner.is_none() && f.name.text == "main" {
                return Err(f
                    .name
                    .pos
                    .error("E_IMPORT", "読み込む側だけに main を定義してください"));
            }
            if f.public {
                public.push(super::function_key(f));
            }
        }
        let mut records = HashMap::new();
        let mut hidden = vec![];

        for (i, def) in module.structs.iter().enumerate() {
            if let Some(visible) = &def.public_fields {
                records.insert(def.name.text.to_owned(), base + i);
                for field in &def.fields {
                    if !visible.contains(&field.name.text) {
                        hidden.push((base + i, field.name.text.to_owned()));
                    }
                }
            }
        }
        let mut program = compile_prepared(&mut module, env, HashMap::new())?;
        for f in &module.functions {
            let sig = &program.signatures[&super::function_key(f)];
            if !program.env.carries_view(sig.result) {
                continue;
            }
            let mut function = match f.owner {
                Some(owner) => format!("{owner}.{}", f.name.text),
                None => f.name.text.to_owned(),
            };
            if !f.specialization.is_empty() {
                let names = f
                    .specialization
                    .iter()
                    .map(|t| program.env.type_name(*t))
                    .collect::<Vec<_>>();
                function.push_str(&format!("{{{}}}", names.join(", ")));
            }
            sources.hints.push(BorrowHint {
                path: path.to_owned(),
                line: f.name.pos.line - offset,
                column: f.name.pos.column,
                function,
                explicit: !f.origins.is_empty(),
                origins: sig
                    .sources
                    .iter()
                    .flatten()
                    .map(|&i| sig.params[i].name.clone())
                    .collect(),
            });
        }
        if !root {
            for (id, n) in hidden {
                program.env.layouts[id].hidden.push(n);
            }
            qualify(
                &mut program.env,
                base,
                key.file_stem().unwrap().to_string_lossy().as_ref(),
            );
        }
        self.records.insert(key.to_owned(), records);
        let exports = public
            .into_iter()
            .map(|n| (n.clone(), program.signatures[&n].clone()))
            .collect();
        self.exports.insert(key.to_owned(), exports);
        self.program.functions.extend(program.functions);
        self.program.env = program.env;
        self.program.signatures = program.signatures;
        self.active.remove(key);
        Ok(())
    }
}

// Check through built-in containers. A public record may encapsulate private
// state, so only its explicitly public fields enter the API check above.
fn visible_type(env: &Environment, ty: crate::Type, allowed: &mut HashSet<usize>) -> bool {
    use crate::Type;
    match ty.target() {
        Type::Slice(item, _) | Type::Keyed(_, Some(item)) | Type::Sequence(item, _) => {
            visible_type(env, item.ty(), allowed)
        }
        Type::Struct(id) if !allowed.contains(&id) => {
            let layout = &env.layouts[id];
            match layout.instance {
                Some(crate::parser::Instance::Boxed(inner)) => {
                    allowed.insert(id);
                    return visible_type(env, Type::Struct(inner), allowed);
                }
                Some(crate::parser::Instance::AllocError) => return true,
                _ => {}
            }
            if layout.name.starts_with('(') {
                allowed.insert(id);
                return layout
                    .fields
                    .iter()
                    .all(|p| visible_type(env, p.ty, allowed));
            }
            if !layout.builtin() {
                return false;
            }
            allowed.insert(id);
            layout
                .variants
                .iter()
                .flat_map(|(_, fields)| fields)
                .all(|p| visible_type(env, p.ty, allowed))
        }
        _ => true,
    }
}

// Keep nominal identities distinct even when two dependencies declare Point.
// Builtins are interned by name, so qualify local names inside them as well.
fn qualify(env: &mut Environment, base: usize, module: &str) {
    let local: HashSet<_> = env.layouts[base..]
        .iter()
        .filter(|l| {
            !l.builtin()
                && !l.name.starts_with('(')
                && !matches!(
                    l.instance,
                    Some(crate::parser::Instance::Boxed(_) | crate::parser::Instance::AllocError)
                )
        })
        .map(|l| l.name.split('{').next().unwrap().to_owned())
        .collect();
    for layout in &mut env.layouts[base..] {
        let mut result = String::new();
        for part in layout
            .name
            .split_inclusive(['{', '}', ',', ' ', '&', '(', ')'])
        {
            let word = part.trim_end_matches(['{', '}', ',', ' ', '&', '(', ')']);
            if local.contains(word) {
                result.push_str(module);
                result.push('.');
            }
            result.push_str(part);
        }
        layout.name = result;
    }
}

pub(super) fn check_api(
    module: &crate::parser::Module<'_>,
    env: &Environment,
    base: usize,
) -> Result<()> {
    let mut allowed: HashSet<_> = env.imported_types.values().copied().collect();
    let mut api = vec![];
    for (i, def) in module.structs.iter().enumerate() {
        if let Some(visible) = &def.public_fields {
            allowed.insert(base + i);
            api.extend(
                def.variants
                    .iter()
                    .flat_map(|(_, payload)| payload)
                    .map(|p| (p.ty, p.name.pos)),
            );
            api.extend(
                def.fields
                    .iter()
                    .filter(|f| visible.contains(&f.name.text))
                    .map(|f| (f.ty, f.name.pos)),
            );
        }
    }
    for f in module.functions.iter().filter(|f| f.public) {
        api.push((f.result, f.name.pos));
        api.extend(f.params.iter().map(|p| (p.ty, p.name.pos)));
    }
    for (ty, at) in api {
        if !visible_type(env, ty, &mut allowed) {
            return Err(at.error("E_PRIVATE", "公開する型や関数に非公開の型は使えません"));
        }
    }
    Ok(())
}

impl Compiler<'_> {
    pub(super) fn imported_call(
        &mut self,
        module: &str,
        name: &str,
        explicit: Option<&[Type]>,
        args: &[Arg<'_>],
        at: Pos,
    ) -> Result<(Type, Option<Value>)> {
        let exports = self
            .env
            .imports
            .get(module)
            .ok_or_else(|| at.error("E_IMPORT", "取り込んだモジュール名が必要です"))?;
        if self.locals.contains_key(module)
            || self.env.constants.contains_key(module)
            || self.env.constructors.contains_key(module)
        {
            return Err(at.error("E_IMPORT", "モジュール名と値または型の名前が重複しています"));
        }
        if explicit.is_none()
            && let Some(&id) = self.env.imported_types.get(&format!("{module}.{}", name))
        {
            if !self.env.layouts[id].hidden.is_empty() {
                return Err(at.error(
                    "E_PRIVATE",
                    "非公開フィールドがあるため公開関数で生成してください",
                ));
            }
            return self.make_record(id, args, at);
        }

        let sig = if let Some(header) = self.env.generic_imports.get(&format!("{module}.{name}")) {
            let types = if let Some(t) = explicit {
                t.to_vec()
            } else {
                let key = (at.line, at.column);
                if let Some(types) = self.import_instances.get(&key) {
                    types.clone()
                } else {
                    let types = self.infer_import(header, args, at)?;
                    self.import_instances.insert(key, types.clone());
                    types
                }
            };
            if types.len() != header.count {
                return Err(at.error("E_GENERIC", "型引数の数が一致しません"));
            }
            if types.iter().any(|t| !portable(*t)) {
                return Err(at.error(
                    "E_GENERIC",
                    "別ファイルの総称関数に利用者定義型や借用型を型引数として渡すことはできません",
                ));
            }
            let Some(sig) = exports.get(&format!("{name}{types:?}")) else {
                self.env.request.get_or_init(|| Request {
                    path: header.path.clone(),
                    name: name.to_owned(),
                    types,
                    at,
                });
                return Err(at.error("E_IMPORT_INSTANCE", "公開総称関数を具体化します"));
            };
            sig
        } else {
            let sig = exports.get(name).ok_or_else(|| {
                at.error(
                    "E_PRIVATE",
                    format!("{module} には公開関数 {name} がありません"),
                )
            })?;
            if explicit.is_some() {
                return Err(at.error("E_GENERIC", "通常関数に型引数は指定できません"));
            }
            sig
        };
        let start = self.loans.len();
        let mut writes = vec![];
        self.call_arguments(sig, args, at, 0, &mut writes)?;
        self.loans.truncate(start);
        self.record_call(at, sig, None, args)?;
        self.emit(Call(sig.index, writes, at));
        Ok((sig.result, None))
    }

    fn infer_import(&mut self, header: &Export, args: &[Arg<'_>], at: Pos) -> Result<Vec<Type>> {
        let mut types = vec![None; header.count];
        let mut literals = vec![];
        // Probe argument types without leaving loads, moves or borrow records.
        let start = self.code.ops.len();
        let slots = self.code.slots;
        let loans = self.loans.clone();
        let borrows = self.borrows.clone();
        for (i, arg) in args.iter().enumerate() {
            let param = if let Some(n) = arg.name {
                header.labels.iter().find(|(label, _)| label == n.text)
            } else {
                header.labels.get(i)
            };
            let Some((_, Some(index))) = param else {
                continue;
            };
            let (_, e) = Self::unmark(&arg.expr);
            if matches!(e.kind, super::Kind::Number(_))
                || matches!(&e.kind,super::Kind::Neg(x) if matches!(x.kind,super::Kind::Number(_)))
            {
                literals.push(*index);
            } else {
                types[*index] = Some(self.expr(e)?.0.target());
            }
        }
        self.code.ops.truncate(start);
        self.code.slots = slots;
        self.loans = loans;
        self.borrows = borrows;
        for index in literals {
            types[index].get_or_insert(Type::Int);
        }
        types
            .into_iter()
            .map(|t| {
                t.ok_or_else(|| at.error("E_INFER", "総称関数の型引数を波括弧で指定してください"))
            })
            .collect()
    }
}
fn portable(ty: Type) -> bool {
    match ty {
        Type::Struct(_) | Type::View(_) | Type::Slice(..) | Type::StaticString => false,
        Type::Sequence(e, _) => portable(e.ty()),
        Type::Keyed(k, v) => portable(k.ty()) && v.is_none_or(|e| portable(e.ty())),
        _ => true,
    }
}
