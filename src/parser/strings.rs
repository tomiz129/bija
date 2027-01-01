use super::{Cursor, Expr, Kind, Result, Token, lex};

impl<'s> Cursor<'_, 's> {
    pub(super) fn string(&mut self, t: Token<'s>, depth: usize) -> Result<Expr<'s>> {
        let at = t.pos;
        let raw = t.text.starts_with('`');
        let character = t.text.starts_with('\'');
        let n = if t.text.starts_with("\"\"\"") { 3 } else { 1 };
        let mut body = &t.text[n..t.text.len() - n];
        let multiline = body.contains('\n');
        let mut indent = "";
        if multiline {
            let (before, end) = body.rsplit_once('\n').unwrap();
            if !body.starts_with('\n') || !end.trim().is_empty() {
                return Err(at.error(
                    "E_STRING",
                    "複数行文字列の開始記号の直後と終了記号の直前で改行してください",
                ));
            }
            indent = end;
            body = before.strip_prefix('\n').unwrap_or(before);
        } else if n == 3 {
            return Err(at.error("E_STRING", "三重引用符の直後で改行してください"));
        }
        let mut parts = vec![];
        let mut text = String::new();
        for (index, line) in body.split('\n').enumerate() {
            if index != 0 {
                text.push('\n');
            }
            let line = if line.is_empty() {
                line
            } else {
                line.strip_prefix(indent).ok_or_else(|| {
                    at.error(
                        "E_INDENT",
                        "文字列の内容を終了記号の位置まで字下げしてください",
                    )
                })?
            };
            if raw {
                text.push_str(line);
                continue;
            }
            let mut chars = line.char_indices().peekable();
            while let Some((i, ch)) = chars.next() {
                let mut pos = at;
                pos.line += index + usize::from(multiline);
                if ch == '\\' {
                    let invalid = || pos.error("E_ESCAPE", "無効なエスケープです");
                    text.push(match chars.next().ok_or_else(invalid)?.1 {
                        't' => '\t',
                        'r' => '\r',
                        'n' => '\n',
                        '0' => '\0',
                        c @ ('"' | '\'' | '\\' | '$') => c,
                        'u' => {
                            if chars.next().map(|p| p.1) != Some('{') {
                                return Err(invalid());
                            }
                            let start = i + 3;
                            let end = chars.find(|p| p.1 == '}').ok_or_else(invalid)?.0;
                            let hex = &line[start..end];
                            if !(1..=6).contains(&hex.len())
                                || !hex.bytes().all(|b| b.is_ascii_hexdigit())
                            {
                                return Err(invalid());
                            }
                            u32::from_str_radix(hex, 16)
                                .ok()
                                .and_then(char::from_u32)
                                .ok_or_else(invalid)?
                        }
                        _ => return Err(invalid()),
                    });
                } else if !character && ch == '$' && chars.peek().is_some_and(|p| p.1 == '{') {
                    chars.next();
                    let end = chars
                        .find(|p| p.1 == '}')
                        .ok_or_else(|| pos.error("E_STRING", "補間を } で閉じてください"))?
                        .0;
                    let expr = line[i + 2..end].trim();
                    if expr.is_empty() {
                        return Err(pos.error("E_STRING", "補間には式が必要です"));
                    }
                    if !text.is_empty() {
                        parts.push(Expr {
                            at,
                            kind: Kind::Text(std::mem::take(&mut text)),
                        });
                    }
                    let start = if multiline {
                        1 + indent.chars().count()
                    } else {
                        at.column + n
                    };
                    let offset =
                        start + line[..i + 2].chars().count() + line[i + 2..end].chars().count()
                            - line[i + 2..end].trim_start().chars().count()
                            - 1;
                    let mut tokens = lex(expr)
                        .map_err(|mut e| {
                            e.line = pos.line;
                            e.column += offset;
                            e
                        })?
                        .remove(0);
                    for token in &mut tokens.tokens {
                        token.pos.line = pos.line;
                        token.pos.column += offset;
                    }
                    let mut inner = Cursor::new(tokens, self.types);
                    parts.push(inner.expr(1, depth + 1)?);
                    inner.finish()?;
                } else if !character
                    && ch == '$'
                    && chars
                        .peek()
                        .is_some_and(|p| p.1.is_ascii_alphabetic() || p.1 == '_')
                {
                    return Err(pos.error("E_STRING", "補間は ${name} のように書いてください"));
                } else {
                    text.push(ch);
                }
            }
        }
        let kind = if character {
            let mut chars = text.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) => Kind::Char(c),
                _ => {
                    return Err(at.error(
                        "E_CHAR",
                        "Char には Unicode スカラー値を一つだけ指定してください",
                    ));
                }
            }
        } else if parts.is_empty() {
            Kind::Text(text)
        } else {
            if !text.is_empty() {
                parts.push(Expr {
                    at,
                    kind: Kind::Text(text),
                });
            }
            Kind::Interpolate(parts)
        };
        Ok(Expr { at, kind })
    }
}
