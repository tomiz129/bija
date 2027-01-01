use crate::{Op, Pos, Result};

#[derive(Clone, Copy, Debug)]
pub(crate) struct Token<'s> {
    pub text: &'s str,
    pub pos: Pos,
}

#[derive(Clone)]
pub(crate) struct Line<'s> {
    pub depth: usize,
    pub tokens: Vec<Token<'s>>,
}

pub(crate) fn word_len(s: &str) -> usize {
    let bytes = s.as_bytes();
    match bytes[0] {
        b'a'..=b'z' | b'A'..=b'Z' | b'_' => bytes
            .iter()
            .take_while(|c| c.is_ascii_alphanumeric() || **c == b'_')
            .count(),
        b'0'..=b'9' => bytes.iter().take_while(|c| c.is_ascii_digit()).count(),
        b'<' | b'>' if bytes.get(1) == Some(&bytes[0]) => 2,
        b'|' if bytes.get(1) == Some(&b'>') => 2,
        b'.' if bytes.get(1) == Some(&b'.') => 2,
        b'*' if bytes.get(1) == Some(&b'*') => 2,
        b'<' | b'>' | b'=' | b'!' | b'+' | b'-' | b'*' | b'/' | b'%'
            if bytes.get(1) == Some(&b'=') =>
        {
            2
        }
        _ => s.chars().next().unwrap().len_utf8(),
    }
}

// Derive layout from complete logical lines. An arm has a heading but
// shares its closing dot with its when/match, even after nested blocks.
#[derive(Default)]
struct Layout {
    blocks: Vec<(usize, bool)>,
    next: usize,
}

impl Layout {
    fn place(&mut self, tokens: &[Token<'_>]) -> usize {
        let head = tokens[0].text;
        if tokens.len() == 1 && head == "." {
            self.next = self.blocks.pop().map_or(0, |(depth, _)| depth);
            return self.next;
        }
        let depth = self.next;
        if tokens.last().unwrap().text != ":" {
            return depth;
        }
        if let Some(&(parent, true)) = self.blocks.last()
            && !matches!(head, "if" | "for" | "when" | "match" | "unsafe")
        {
            self.next = parent + 2;
            return parent + 1;
        }
        self.blocks.push((depth, matches!(head, "when" | "match")));
        self.next = depth + 1;
        depth
    }
}

// Logical lines preserve physical source positions, including tabs and UTF-8 comments.
pub(crate) fn lex(source: &str) -> Result<Vec<Line<'_>>> {
    Ok(scan(source, None)?.expect("file input always ends"))
}

pub(crate) fn scan<'a>(
    source: &'a str,
    mut indent: Option<&mut usize>,
) -> Result<Option<Vec<Line<'a>>>> {
    let mut lines: Vec<Line> = Vec::new();
    let mut pending = Line {
        depth: 0,
        tokens: Vec::new(),
    };
    let mut layout = Layout::default();
    let mut parens = Vec::new();
    let mut comments = Vec::new();
    let mut eof = Pos { line: 1, column: 1 };
    let mut physical = source.split('\n').enumerate();
    while let Some((i, line)) = physical.next() {
        let mut pos = Pos {
            line: i + 1,
            column: 1,
        };
        let mut rest = line;
        let mut first = true;
        while !rest.is_empty() {
            let len = if rest.starts_with("/*") {
                comments.push(pos);
                2
            } else if !comments.is_empty() {
                if rest.starts_with("*/") {
                    comments.pop();
                    2
                } else {
                    rest.chars().next().unwrap().len_utf8()
                }
            } else if rest.starts_with("//") {
                pos.column += rest.chars().count();
                break;
            } else if rest.starts_with([' ', '\t', '\r']) {
                1
            } else {
                if first && rest.starts_with("|>") {
                    if pending.tokens.is_empty() {
                        pending = lines
                            .pop()
                            .ok_or_else(|| pos.error("E_PIPE", "|> の前に入力値が必要です"))?;
                        pending.tokens.pop();
                    } else if pending.tokens.last().is_some_and(|t| t.text == "\n") {
                        pending.tokens.pop();
                    }
                }
                first = false;
                if rest.starts_with(['"', '`', '\'']) {
                    let delim = if rest.starts_with("\"\"\"") {
                        &rest[..3]
                    } else {
                        &rest[..1]
                    };
                    let multiline = delim.len() == 3 || delim == "`";
                    let begin = rest.as_ptr() as usize - source.as_ptr() as usize;
                    let tail = if multiline { &source[begin..] } else { rest };
                    let mut chars = tail[delim.len()..].char_indices();
                    let mut closing = None;
                    while let Some((i, ch)) = chars.next() {
                        let offset = i + delim.len();
                        if tail[offset..].starts_with(delim) {
                            closing = Some(offset + delim.len());
                            break;
                        }
                        if ch == '\\' && delim != "`" {
                            chars.next();
                        }
                    }
                    let Some(n) = closing else {
                        if multiline && indent.is_some() {
                            return Ok(None);
                        }
                        return Err(pos.error("E_STRING", "文字列または文字の閉じ記号が必要です"));
                    };
                    let text = &tail[..n];
                    pending.tokens.push(Token { text, pos });
                    if let Some((_, last)) = text.rsplit_once('\n') {
                        let count = text.matches('\n').count();
                        let (_, line) = physical.nth(count - 1).unwrap();
                        rest = &line[last.len()..];
                        pos.line += count;
                        pos.column = 1 + last.chars().count();
                    } else {
                        rest = &rest[n..];
                        pos.column += text.chars().count();
                    }
                    continue;
                }
                let n = word_len(rest);
                let word = &rest[..n];
                if matches!(word, "(" | "[") {
                    parens.push((pos, if word == "(" { ")" } else { "]" }));
                }
                if matches!(word, ")" | "]") && parens.pop().is_none_or(|(_, close)| close != word)
                {
                    return Err(
                        pos.error("E_SYNTAX", format!("{word} に対応する開き括弧がありません"))
                    );
                }
                pending.tokens.push(Token {
                    text: &rest[..n],
                    pos,
                });
                n
            };
            pos.column += rest[..len].chars().count();
            rest = &rest[len..];
        }
        eof = pos;
        if !first
            && let Some(last) = pending.tokens.last().copied()
            && (Op::parse(last.text).is_none()
                || (last.text == "&"
                    && pending.tokens.iter().take(3).any(|t| t.text == "fn")
                    && !pending
                        .tokens
                        .iter()
                        .rev()
                        .take_while(|t| !matches!(t.text, "," | "\n" | "("))
                        .any(|t| t.text == "=")))
        {
            if last.text == "|>" {
                return Err(last.pos.error("E_PIPE", "改行は |> の直前に置いてください"));
            }
            let end = if last.text.contains('\n') {
                pos
            } else {
                Pos {
                    line: last.pos.line,
                    column: last.pos.column + last.text.chars().count(),
                }
            };
            if !parens.is_empty() {
                pending.tokens.push(Token {
                    text: "\n",
                    pos: end,
                });
                continue;
            }
            pending.depth = layout.place(&pending.tokens);
            if let Some(next) = indent.as_deref_mut() {
                *next = layout.next;
            }
            pending.tokens.push(Token { text: "", pos: end });
            lines.push(pending);
            pending = Line {
                depth: 0,
                tokens: Vec::new(),
            };
        }
    }
    if indent.is_some()
        && (!comments.is_empty() || !parens.is_empty() || !pending.tokens.is_empty())
    {
        return Ok(None);
    }
    if let Some(at) = comments.pop() {
        return Err(at.error("E_COMMENT", "コメントの終端 */ が必要です"));
    }
    if let Some((at, close)) = parens.pop() {
        return Err(at.error("E_SYNTAX", format!("対応する {close} が必要です")));
    }
    if let Some(t) = pending.tokens.last() {
        return Err(t.pos.error("E_SYNTAX", "演算子の右辺が必要です"));
    }
    lines.push(Line {
        depth: 0,
        tokens: vec![Token { text: "", pos: eof }],
    });
    Ok(Some(lines))
}
