//! Incremental prompt compilation. Only definitions and live bindings survive an entry.
use super::{Binding, Code, Compiler, Instruction, Program, compile_module};
use crate::{
    Pos, Result, Type, Value, lexer,
    parser::{self, Stmt},
};
use std::{collections::HashMap, io::Write};

#[derive(Debug, PartialEq, Eq)]
pub enum Status {
    Incomplete,
    Done,
    Display(String),
}

#[derive(Default)]
pub struct Session {
    indent: usize,
    closing_indent: usize,
    program: Program,
    bindings: HashMap<String, Binding>,
    slots: Vec<Value>,
    moved: Vec<bool>,
    // Assign source lines only to saved definitions; a runtime error can then
    // point to an earlier function rather than the line that called it.
    definitions: Vec<String>,
    paths: HashMap<usize, Vec<usize>>,
    templates: Vec<(usize, String)>,
}

impl Session {
    /// Suggested tab count for the next line after Status::Incomplete.
    pub fn continuation_indent(&self) -> usize {
        self.indent
    }

    /// Tab count for the dot closing the innermost block. An arm is not a block.
    pub fn closing_indent(&self) -> usize {
        self.closing_indent
    }

    pub fn definition_lines(&self) -> &[String] {
        &self.definitions
    }

    pub fn variables(&self) -> Vec<String> {
        let mut entries: Vec<_> = self
            .bindings
            .iter()
            .map(|(name, b)| {
                format!(
                    "{name} {} = {}",
                    self.program.env.type_name(b.ty),
                    if self.moved[b.slot] {
                        "移動済み".into()
                    } else if self.slots[b.slot] == Value::Unit {
                        "未初期化".into()
                    } else {
                        self.display(&self.slots[b.slot])
                    }
                )
            })
            .collect();
        entries.sort();
        entries
    }

    fn display(&self, value: &Value) -> String {
        match value {
            Value::Int(n) => n.to_string(),
            Value::I8(n) => n.to_string(),
            Value::I16(n) => n.to_string(),
            Value::I32(n) => n.to_string(),
            Value::U16(n) => n.to_string(),
            Value::U32(n) => n.to_string(),
            Value::U64(n) => n.to_string(),
            Value::Bool(b) => b.to_string(),
            Value::String(_) | Value::Literal(_) | Value::Char(_) | Value::Byte(_) => {
                value.render()
            }
            Value::Unit => String::new(),
            Value::Window(..) => format!(
                "[{}]",
                value
                    .elements()
                    .iter()
                    .map(|v| self.display(v))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Value::Items(a) if matches!(value.ty(), Type::Keyed(_, Some(_))) => format!(
                "[{}]",
                a.items
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|p| format!("{} = {}", self.display(&p[0]), self.display(&p[1])))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Value::Items(a) => format!(
                "[{}]",
                a.items
                    .iter()
                    .map(|v| self.display(v))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Value::Struct(r) => {
                let layout = &self.program.env.layouts[r.id];
                if layout.name.starts_with('(') {
                    return format!(
                        "({})",
                        r.fields
                            .iter()
                            .map(|v| self.display(v))
                            .collect::<Vec<_>>()
                            .join(", ")
                    );
                }
                if let Some(tag) = r.tag {
                    let (name, _) = &layout.variants[tag];
                    let args = if r.fields.is_empty() {
                        String::new()
                    } else {
                        format!(
                            "({})",
                            r.fields
                                .iter()
                                .map(|v| self.display(v))
                                .collect::<Vec<_>>()
                                .join(", ")
                        )
                    };
                    return format!("{}.{name}{args}", layout.name);
                }
                let fields = layout
                    .fields
                    .iter()
                    .zip(&r.fields)
                    .map(|(f, v)| format!("{} = {}", f.name, self.display(v)))
                    .collect::<Vec<_>>();
                format!("{}({})", layout.name, fields.join(", "))
            }
        }
    }

    /// Submit a complete entry, or retry with more lines on Incomplete.
    pub fn submit(&mut self, source: &str, output: impl Write) -> Result<Status> {
        let offset = self.definitions.len();
        self.indent = 0;
        self.closing_indent = 0;
        let Some(mut input) = lexer::scan(source, Some(&mut self.indent)).map_err(|mut e| {
            e.line += offset;
            e
        })?
        else {
            return Ok(Status::Incomplete);
        };
        parser::check_profile(&input, crate::Profile::Application)?;
        // Only block openers own a dot. In particular, the colon after a
        // when condition must not count as a separate level here.
        let mut open = Vec::new();
        for line in &input {
            match line.tokens[0].text {
                "fn" if !line.tokens.iter().any(|t| t.text == ":") => {}
                "interface" | "fn" | "struct" | "enum" | "if" | "for" | "when" | "match" => {
                    open.push(line.depth)
                }
                "." => {
                    open.pop();
                }
                _ => {}
            }
        }
        self.closing_indent = open.last().copied().unwrap_or(0);
        for t in input.iter_mut().flat_map(|l| &mut l.tokens) {
            t.pos.line += offset;
        }
        let first = input[0].tokens[0];
        if first.text.is_empty() {
            return Ok(Status::Done);
        }
        let mut types = parser::Types::existing(
            self.program
                .env
                .layouts
                .iter()
                .map(|l| l.name.clone())
                .collect(),
            self.program.env.aliases.clone(),
        );
        types.existing_instances = self
            .program
            .env
            .layouts
            .iter()
            .map(|l| l.instance.clone())
            .collect();
        let eof = input.last().unwrap().tokens[0].pos;
        let incomplete = |e: &crate::Diagnostic| {
            e.code == "E_END" && e.line == eof.line && e.column == eof.column
        };
        // Replay only template definitions, preserving original diagnostic lines.
        let saved = self.templates.clone();
        let mut templates = vec![];
        for (line, text) in &saved {
            let mut lines = lexer::lex(text)?;
            lines.pop();
            for token in lines.iter_mut().flat_map(|l| &mut l.tokens) {
                token.pos.line += line;
            }
            templates.extend(lines);
        }
        if matches!(first.text, "interface" | "fn" | "struct" | "enum" | "alias") {
            templates.extend(input);
            let module = match parser::module(templates, types) {
                Err(e) if incomplete(&e) => return Ok(Status::Incomplete),
                result => result?,
            };
            let mut top = module
                .functions
                .iter()
                .filter(|f| f.owner.is_none() && f.specialization.is_empty());
            let new_templates = module
                .factory
                .iter()
                .flat_map(|f| f.names())
                .chain(module.interface_names.iter().copied())
                .filter(|t| t.pos.line > offset)
                .collect::<Vec<_>>();
            if top.clone().count()
                + new_templates.len()
                + module.aliases.len()
                + module
                    .structs
                    .iter()
                    .filter(|d| d.generated.is_none())
                    .count()
                != 1
                || !module.constants.is_empty()
            {
                return Err(first
                    .pos
                    .error("E_SYNTAX", "一度に一つの定義を入力してください"));
            }
            let name = top
                .next()
                .map(|f| f.name)
                .or_else(|| new_templates.first().copied())
                .or_else(|| module.aliases.first().map(|a| a.0))
                .unwrap_or_else(|| module.structs[0].name);
            if self.bindings.contains_key(name.text) {
                return Err(name.pos.error("E_DUP", "変数名と重複しています"));
            }
            if !new_templates.is_empty()
                && (self.program.signatures.contains_key(name.text)
                    || self.program.env.aliases.contains_key(name.text)
                    || super::builtin(name.text))
            {
                return Err(name.pos.error("E_DUP", "既存の定義と名前が重複しています"));
            }
            let mut next = compile_module(
                module,
                self.program.env.clone(),
                self.program.signatures.clone(),
            )?;
            self.program.env = next.env;
            self.program.signatures = next.signatures;
            self.program.functions.append(&mut next.functions);
            if !new_templates.is_empty() {
                self.templates.push((offset, source.into()));
            }
            self.definitions.extend(source.lines().map(str::to_owned));
            return Ok(Status::Done);
        }

        let (stmt, mut module) = match parser::prompt_module(templates, input, types) {
            Err(e) if incomplete(&e) => return Ok(Status::Incomplete),
            result => result?,
        };
        let mut output = output;
        if module.factory.is_none() && module.structs.is_empty() {
            return self.evaluate(&stmt, first.pos, &mut output, None);
        }
        loop {
            let mut next = super::compile_prepared(
                &mut module,
                self.program.env.clone(),
                self.program.signatures.clone(),
            )?;
            let count = self.program.functions.len();
            self.program.functions.append(&mut next.functions);
            std::mem::swap(&mut self.program.env, &mut next.env);
            std::mem::swap(&mut self.program.signatures, &mut next.signatures);
            let result = self.evaluate(&stmt, first.pos, &mut output, module.factory.as_ref());
            if result.is_ok() {
                return result;
            }
            self.program.functions.truncate(count);
            self.program.env = next.env;
            self.program.signatures = next.signatures;
            if !matches!(&result,Err(e) if e.code=="E_SPECIALIZE") {
                return result;
            }
            module
                .factory
                .as_mut()
                .unwrap()
                .expand(&mut module.functions, &mut module.structs)?;
        }
    }

    fn evaluate(
        &mut self,
        stmt: &Stmt<'_>,
        at: Pos,
        output: impl Write,
        factory: Option<&parser::Factory<'_>>,
    ) -> Result<Status> {
        use Instruction::*;
        if let Stmt::Declare(_, name, ..) = stmt
            && (self.program.signatures.contains_key(name.text)
                || self.program.env.constructors.contains_key(name.text)
                || factory.is_some_and(|f| f.contains(name.text))
                || super::builtin(name.text))
        {
            return Err(name
                .pos
                .error("E_DUP", "既存の関数または型と名前が重複しています"));
        }
        let mut compiler = Compiler {
            declarations: HashMap::new(),
            loops: vec![],
            resource_target: None,
            cleanups: vec![],
            permission: None,
            current_name: String::new(),
            cleaning: false,
            import_instances: Default::default(),
            loans: vec![],
            borrows: Default::default(),
            condition: false,
            generic: false,
            inference: factory.map(|f| (f, usize::MAX)),
            env: &self.program.env,
            signatures: &self.program.signatures,
            locals: self.bindings.clone(),
            result: Type::Unit,
            code: Code {
                audit: vec![],
                warnings: vec![],
                at,
                params: vec![],
                slots: self.slots.len(),
                ops: vec![],
            },
        };
        for b in self.bindings.values() {
            compiler.borrows.bind(b.slot, &b.roots);
            if b.mode == super::Mode::MutableParam {
                compiler.borrows.destination_path = self.paths[&b.slot].clone();
                compiler.borrows.alias(b.slot, b.roots[0]);
            }
            if matches!(b.ty, Type::Slice(_, true)) {
                compiler.borrows.exclusive(b.slot);
            }
        }
        if let Stmt::Expr(expr) = stmt {
            compiler.expr(expr)?;
        } else {
            compiler.block(std::slice::from_ref(stmt))?;
            if compiler.code.ops.iter().any(|op| matches!(op, Return)) {
                return Err(at.error("E_SYNTAX", "return は関数内で使ってください"));
            }
            if compiler
                .locals
                .values()
                .any(|b| compiler.env.destructor(b.ty).is_some())
            {
                return Err(at.error(
                    "E_DROP",
                    "REPL では破棄処理のある値を関数内で使用してください",
                ));
            }
            compiler.emit(Push(Value::Unit));
        }
        compiler.emit(Return);
        // Future prompt inputs may still read every displayed name.
        let retained = compiler.locals.values().map(|b| b.slot).collect::<Vec<_>>();
        compiler.borrows.check(&compiler.code, &retained)?;
        compiler.code.verify(&self.slots, &self.moved)?;
        compiler.borrows.lower_aliases(&mut compiler.code);
        let mut locals = compiler.locals;
        let entry = self.program.functions.len();
        self.program.functions.push(compiler.code);
        // A failed evaluation must not commit any assignments or new names.
        let mut stack = self.slots.clone();
        let mut moved = self.moved.clone();
        let result = self.program.execute(
            entry,
            &mut stack,
            output,
            &mut moved,
            &[],
            &mut std::io::empty(),
        );
        self.program.functions.pop();
        let value = result?;
        for (alias, root) in compiler.borrows.aliases {
            // A block-local owner may have been released or never initialized.
            if !retained.contains(&alias) {
                continue;
            }
            let mut value = &stack[root];
            for &i in &compiler.borrows.paths[&alias] {
                let Value::Struct(record) = value else {
                    unreachable!()
                };
                value = &record.fields[i];
            }
            stack[alias] = value.clone();
        }
        self.slots.clear();
        self.moved.clear();
        let remap = locals
            .values()
            .enumerate()
            .map(|(new, b)| (b.slot, new))
            .collect::<HashMap<_, _>>();
        self.paths = compiler
            .borrows
            .paths
            .into_iter()
            .filter_map(|(slot, path)| Some((*remap.get(&slot)?, path)))
            .collect();
        for b in locals.values_mut() {
            for slot in &mut b.roots {
                *slot = remap[slot];
            }
            let current = std::mem::replace(&mut stack[b.slot], Value::Unit);
            self.moved
                .push(current == Value::Unit && moved.get(b.slot) == Some(&true));
            b.slot = self.slots.len();
            self.slots.push(current);
        }
        self.bindings = locals;
        Ok(if value == Value::Unit {
            Status::Done
        } else {
            Status::Display(self.display(&value))
        })
    }
}
