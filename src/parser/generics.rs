// Reparse only generic definitions requested by a concrete call. Substitution
// is scoped to type positions, never identifiers in expressions or literals.
use super::{Cursor, Function, HashMap, Line, Pos, Result, Token, Type, Types, function};

#[derive(Clone, Copy, Debug)]
pub(super) enum Constraint {
    Integer,
    Equatable,
    Interface(usize),
    Copy,
}
impl Constraint {
    fn parse(token: Token<'_>, types: &Types) -> Result<Self> {
        match token.text {
            "Integer" => Ok(Self::Integer),
            "Equatable" => Ok(Self::Equatable),
            "Copy" => Ok(Self::Copy),
            other=>types.interfaces.iter().position(|i|i.name==other).map(Self::Interface).ok_or_else(||token.pos.error(
                "E_CONSTRAINT",format!("未知の型制約 {other} です。組み込み制約または interface 名を指定してください")
            )),
        }
    }
    pub(super) fn check(self, param: &str, ty: Type, types: &Types, at: Pos) -> Result<()> {
        let ok = match self {
            Self::Interface(i) => {
                types.obligations.borrow_mut().push((i, ty, at));
                true
            }
            Self::Integer => ty.bits().is_some(),
            Self::Equatable => ty.equatable(),
            Self::Copy => ty.auto_copy(),
        };
        if ok {
            Ok(())
        } else {
            Err(at.error(
                "E_CONSTRAINT",
                format!(
                    "{param} に指定した {} は {self:?} を満たしません",
                    types.name(ty)
                ),
            ))
        }
    }
}
pub(super) struct Template<'s> {
    public: bool,
    bounds: Vec<Option<Constraint>>,
    name: Token<'s>,
    params: Vec<&'s str>,
    header: Line<'s>,
    body: Vec<Line<'s>>,
}
type Templates<'s> = HashMap<&'s str, Template<'s>>;
impl Cursor<'_, '_> {
    pub(super) fn type_list<T>(
        &mut self,
        mut read: impl FnMut(&mut Self) -> Result<T>,
    ) -> Result<Vec<T>> {
        self.expect("{")?;
        let mut args = vec![];
        loop {
            args.push(read(self)?);
            if self.peek().text != "," {
                break;
            }
            self.take()?;
        }
        self.expect("}")?;
        Ok(args)
    }
    pub(super) fn type_arguments(&mut self, name: &str, at: Pos) -> Result<Vec<Type>> {
        let args = self.type_list(|c| c.type_name())?;
        self.types
            .calls
            .borrow_mut()
            .push((name.to_owned(), args.clone(), at));
        Ok(args)
    }
}
pub(super) fn collect<'s>(
    input: Vec<Line<'s>>,
    types: &mut Types,
) -> Result<(Vec<Line<'s>>, Templates<'s>)> {
    let mut plain = Vec::new();
    let mut templates = HashMap::new();
    let mut lines = input.into_iter();
    while let Some(mut line) = lines.next() {
        let public = line.depth == 0
            && line.tokens[0].text == "pub"
            && line.tokens[1].text == "fn"
            && line.tokens.get(3).is_some_and(|t| t.text == "{");
        if public {
            line.tokens.remove(0);
        }
        if line.depth != 0
            || !matches!(line.tokens[0].text, "fn" | "struct")
            || line.tokens.get(2).is_none_or(|t| t.text != "{")
        {
            plain.push(line);
            continue;
        }
        let mut row = Cursor::new(line.clone(), types);
        row.take()?;
        let name = row.name()?;
        if name.text == "main"
            || templates.contains_key(name.text)
            || types.named.iter().any(|n| n == name.text)
        {
            return Err(name.pos.error("E_DUP", "この関数名は使えません"));
        }
        let mut names = vec![];
        let bounds = row.type_list(|c| {
            let p = c.name()?;
            if names.contains(&p.text) {
                return Err(p.pos.error("E_DUP", "型引数が重複しています"));
            }
            names.push(p.text);
            if matches!(c.peek().text, "," | "}") {
                Ok(None)
            } else {
                Constraint::parse(c.take()?, c.types).map(Some)
            }
        })?;
        let end = line.tokens.len() - row.tokens.len() - 1;
        line.tokens.drain(2..end);
        let mut body = Vec::new();
        loop {
            let part = lines
                .next()
                .ok_or_else(|| name.pos.error("E_END", "関数の終端が必要です"))?;
            let first = part.tokens[0];
            if first.text.is_empty() {
                return Err(first.pos.error("E_END", "関数の終端が必要です"));
            }
            let done = part.depth == 0 && first.text == ".";
            if done && part.tokens.len() != 2 {
                return Err(first
                    .pos
                    .error("E_END", "終端の . は単独行に書いてください"));
            }
            body.push(part);
            if done {
                break;
            }
        }
        if line.tokens[0].text == "struct" {
            types.records.insert(
                name.text.into(),
                names
                    .iter()
                    .zip(&bounds)
                    .map(|(n, b)| (n.to_string(), *b))
                    .collect(),
            );
        }
        templates.insert(
            name.text,
            Template {
                public,
                name,
                params: names,
                bounds,
                header: line,
                body,
            },
        );
    }
    Ok((plain, templates))
}
pub(super) fn specialize<'s>(
    templates: &Templates<'s>,
    types: &mut Types,
    functions: &mut Vec<Function<'s>>,
) -> Result<()> {
    for f in functions.iter() {
        if f.owner.is_none() && f.specialization.is_empty() && templates.contains_key(f.name.text) {
            return Err(f.name.pos.error("E_DUP", "通常関数と総称関数が同名です"));
        }
    }
    let existing = functions.iter().filter(|f| !f.specialization.is_empty());
    let mut seen = existing
        .map(|f| format!("{}{:?}", f.name.text, f.specialization))
        .collect::<std::collections::HashSet<_>>();
    let mut index = 0;
    loop {
        let Some((name, args, at)) = types.calls.borrow().get(index).cloned() else {
            break;
        };
        index += 1;
        let template = templates
            .get(name.as_str())
            .ok_or_else(|| at.error("E_GENERIC", format!("総称関数 {name} がありません")))?;
        if types.records.contains_key(&name) {
            return Err(at.error("E_GENERIC", "構造体は関数として呼べません"));
        }
        if args.len() != template.params.len() {
            return Err(at.error(
                "E_GENERIC",
                format!("{name} の型引数は{}個です", template.params.len()),
            ));
        }
        for ((n, bound), ty) in template.params.iter().zip(&template.bounds).zip(&args) {
            if let Some(bound) = bound {
                bound.check(n, *ty, types, at)?
            }
        }
        if !seen.insert(format!("{name}{args:?}")) {
            continue;
        }
        if seen.len() > 256 {
            return Err(at.error("E_GENERIC", "型の組み合わせが多すぎます"));
        }
        let mut f = template.instantiate(types, &args)?;
        f.public = template.public;
        f.specialization = args;
        functions.push(f);
    }
    Ok(())
}
pub(super) fn validate(
    templates: &Templates,
    types: &Types,
    functions: &[Function],
    constants: &[super::Global],
) -> Result<()> {
    // Never publish scratch layouts or use placeholder types to infer a bound.
    let mut unused = templates
        .values()
        .filter(|t| {
            !functions
                .iter()
                .any(|f| f.owner.is_none() && f.name.text == t.name.text)
        })
        .collect::<Vec<_>>();
    unused.sort_by_key(|t| t.name.pos.line);
    for t in unused {
        let mut scratch = types.clone();
        let args = vec![Type::Int; t.params.len()];
        if types.records.contains_key(t.name.text) {
            t.fields(&mut scratch, &args)?;
        } else {
            let body = t.instantiate(&mut scratch, &args)?;
            definition::check(t, &body, types, constants)?;
        }
    }
    Ok(())
}
impl<'s> Template<'s> {
    fn instantiate(&self, types: &mut Types, args: &[Type]) -> Result<Function<'s>> {
        types.substitutions = self
            .params
            .iter()
            .zip(args)
            .map(|(name, t)| (name.to_string(), *t))
            .collect();
        let mut lines = self.body.clone();
        lines.push(Line {
            depth: 0,
            tokens: vec![Token {
                pos: self.name.pos,
                text: "",
            }],
        });
        let f = function(
            Cursor::new(self.header.clone(), types),
            &mut lines.into_iter(),
            None,
        );
        types.substitutions.clear();
        f
    }
}
impl<'s> Template<'s> {
    fn fields(&self, types: &mut Types, args: &[Type]) -> Result<Vec<super::Param<'s>>> {
        let mut header = Cursor::new(self.header.clone(), types);
        header.expect("struct")?;
        header.name()?;
        header.expect(":")?;
        header.finish()?;
        types.substitutions = self
            .params
            .iter()
            .zip(args)
            .map(|(n, t)| (n.to_string(), *t))
            .collect();
        let mut fields = vec![];
        for line in &self.body[..self.body.len() - 1] {
            if line.tokens[0].text == "fn" {
                return Err(line.tokens[0].pos.error(
                    "E_GENERIC",
                    "総称構造体のメソッドは未対応です。構造体を第1引数に取る総称関数を使ってください",
                ));
            }
            let mut field = Cursor::new(line.clone(), types);
            let param = field.param(true)?;
            let name = param.name;
            if fields
                .iter()
                .any(|p: &super::Param<'_>| p.name.text == name.text)
            {
                return Err(name.pos.error("E_DUP", "フィールド名が重複しています"));
            }
            field.finish()?;
            fields.push(param);
        }
        types.substitutions.clear();
        Ok(fields)
    }
}
pub(super) fn layouts<'s>(
    templates: &Templates<'s>,
    types: &mut Types,
) -> Result<Vec<super::Struct<'s>>> {
    let mut records = vec![];
    let mut index = 0;
    while index < types.count() {
        if let Some((name, args)) = types.record_at(index) {
            let t = &templates[name.as_str()];
            if records.len() >= 256 {
                return Err(t
                    .name
                    .pos
                    .error("E_GENERIC", "構造体の型の展開が多すぎます"));
            }
            records.push((index, t.name, t.fields(types, &args)?));
        }
        index += 1;
    }
    let mut result: Vec<super::Struct<'s>> = types.clone().generated();
    for (index, name, fields) in records {
        result[index].name = name;
        result[index].fields = fields;
    }
    Ok(result)
}

mod definition;
mod inference;
pub(crate) use inference::{Factory, Target};
