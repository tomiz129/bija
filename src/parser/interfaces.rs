use super::{Cursor, Line, Pass, Result, Token, Type, Types};

#[derive(Clone)]
pub(crate) struct Interface {
    pub name: String,
    pub methods: Vec<Requirement>,
}
#[derive(Clone)]
pub(crate) struct Requirement {
    pub name: String,
    pub named_only: bool,
    pub receiver: Pass,
    pub params: Vec<(String, Pass, Type)>,
    pub result: Type,
}

// Interfaces describe method signatures only. There is no runtime dispatch table.
pub(super) fn collect<'s>(
    input: Vec<Line<'s>>,
    types: &mut Types,
) -> Result<(Vec<Line<'s>>, Vec<Token<'s>>)> {
    let mut ordinary = vec![];
    let mut names = vec![];
    let mut lines = input.into_iter();
    while let Some(line) = lines.next() {
        if line.depth != 0 || line.tokens[0].text != "interface" {
            ordinary.push(line);
            continue;
        }
        let mut row = Cursor::new(line, types);
        row.take()?;
        let name = row.name()?;
        row.expect(":")?;
        row.finish()?;
        if matches!(name.text, "Integer" | "Equatable" | "Copy")
            || types.interfaces.iter().any(|i| i.name == name.text)
            || types.named.iter().any(|n| n == name.text)
        {
            return Err(name
                .pos
                .error("E_DUP", "型または制約の名前が重複しています"));
        }
        let mut methods = Vec::<Requirement>::new();
        loop {
            let line = lines
                .next()
                .ok_or_else(|| name.pos.error("E_END", "interface の終端が必要です"))?;
            let first = line.tokens[0];
            if first.text.is_empty() {
                return Err(first.pos.error("E_END", "interface の終端が必要です"));
            }
            if first.text == "." && line.depth == 0 && line.tokens.len() == 2 {
                break;
            }
            let mut row = Cursor::new(line, types);
            row.expect("fn")?;
            let method = row.name()?;
            if methods.iter().any(|m| m.name == method.text) {
                return Err(method
                    .pos
                    .error("E_DUP", "同じメソッドを複数回指定できません"));
            }
            let named_only = row.named_only()?;
            let mut receiver = None;
            let mut seen = std::collections::HashSet::new();
            let params = row.group(|c| {
                if receiver.is_none() {
                    c.expect("self")?;
                    receiver = Some(c.marker()?);
                    return Ok(None);
                }
                let p = c.param(false)?;
                if p.default.is_some() {
                    return Err(p
                        .name
                        .pos
                        .error("E_DEFAULT", "制約に既定値は指定できません"));
                }
                if !seen.insert(p.name.text) {
                    return Err(p.name.pos.error("E_DUP", "引数名が重複しています"));
                }
                Ok(Some((p.name.text.to_owned(), p.pass, p.ty)))
            })?;
            let receiver = receiver.ok_or_else(|| {
                method
                    .pos
                    .error("E_SELF", "制約のメソッドには self が必要です")
            })?;
            let result = if row.peek().text.is_empty() {
                Type::Unit
            } else {
                row.type_name()?
            };
            row.finish()?;
            methods.push(Requirement {
                named_only,
                name: method.text.into(),
                receiver,
                params: params.into_iter().flatten().collect(),
                result,
            });
        }
        if methods.is_empty() {
            return Err(name
                .pos
                .error("E_CONSTRAINT", "必要なメソッドを一つ以上指定してください"));
        }
        names.push(name);
        types.interfaces.push(Interface {
            name: name.text.into(),
            methods,
        });
    }
    Ok((ordinary, names))
}
