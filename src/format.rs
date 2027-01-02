use crate::{Op, Result, lexer};

// Reindent only leading trivia. Within a block comment, whitespace is content.
fn comment_gap(out: &mut String, gap: &str, start: bool, depth: usize, next: Option<usize>) {
    let mut leading = start;
    let mut block = 0usize;
    let mut line_comment = false;
    let mut chars = gap.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\n' {
            out.push(c);
            leading = true;
            line_comment = false;
            continue;
        }
        if leading && block == 0 {
            if matches!(c, ' ' | '\t') {
                continue;
            }
            out.push_str(&"\t".repeat(depth));
        }
        leading = false;
        out.push(c);
        if !line_comment {
            match (c, chars.peek()) {
                ('/', Some('/')) if block == 0 => line_comment = true,
                ('/', Some('*')) => {
                    block += 1;
                    out.push(chars.next().unwrap());
                }
                ('*', Some('/')) if block > 0 => {
                    block -= 1;
                    out.push(chars.next().unwrap());
                }
                _ => {}
            }
        }
    }
    if leading && let Some(n) = next {
        out.push_str(&"\t".repeat(n));
    }
}

// Preserve every token and logical line, including literal contents.
pub fn format_source(input: &str) -> Result<String> {
    let source = input.replace("\r\n", "\n").replace('\r', "\n");
    let lines = lexer::lex(&source)?;
    let mut out = String::new();
    let mut cursor = 0;
    let mut previous_end = false;
    let mut following = 0;
    for line in &lines {
        let mut levels = vec![];
        let mut depth = line.depth;
        let signature = line.tokens.iter().take(2).any(|t| t.text == "fn");
        let mut prev = "";
        let mut prefix = false;
        let mut prev_suffix = false;
        let mut choice = false;
        for (index, token) in line.tokens.iter().enumerate() {
            let text = token.text;
            if matches!(text, "" | "\n") {
                continue;
            }
            let separator = choice && text == ":";
            if text == "?" {
                choice = true;
            } else if separator {
                choice = false;
            }
            let next = line.tokens.get(index + 1).map_or("", |t| t.text);
            let suffix = matches!(text, "!" | "#")
                || (text == "&"
                    && matches!(next, "." | "from" | ":" | "," | ")" | "}" | "\n" | ""));
            let offset = token.text.as_ptr() as usize - source.as_ptr() as usize;
            let gap = &source[cursor..offset];
            let newline = gap.contains('\n');
            let closing = matches!(text, ")" | "]");
            if newline || cursor == 0 {
                let base = levels.last().copied().unwrap_or(line.depth);
                depth = if prev.is_empty() {
                    line.depth
                } else if closing {
                    base
                } else {
                    base + 1
                        + usize::from(
                            !levels.is_empty()
                                && ((!prev_suffix && Op::parse(prev).is_some()) || text == "|>"),
                        )
                };
                if depth > 128 {
                    return Err(token
                        .pos
                        .error("E_FORMAT", "整形できる入れ子の上限を超えました"));
                }
            }
            if gap.contains(['/', '*']) {
                comment_gap(&mut out, gap, cursor == 0, following, Some(depth));
            } else if newline || cursor == 0 {
                let definition = matches!(
                    text,
                    "pub" | "fn" | "enum" | "struct" | "interface" | "unsafe"
                );
                let count = if previous_end && definition && line.depth == 0 && prev.is_empty() {
                    2
                } else {
                    gap.matches('\n').count()
                };
                out.extend(std::iter::repeat_n('\n', count));
                out.push_str(&"\t".repeat(depth));
            } else if separator
                || (signature && prev == ")" && text == "(")
                || (!suffix && space(prev, text, prefix))
            {
                out.push(' ');
            }
            if matches!(text, "(" | "[") {
                levels.push(depth);
            }
            if closing {
                levels.pop();
            }
            following = levels.last().map_or(depth, |base| base + 1);
            out.push_str(text);
            cursor = offset + text.len();
            prefix = text == "~"
                || text == "-"
                    && (prev.is_empty()
                        || matches!(
                            prev,
                            "?" | ":"
                                | "("
                                | "["
                                | "{"
                                | ","
                                | "="
                                | "return"
                                | "if"
                                | "in"
                                | "not"
                                | "try"
                        )
                        || Op::parse(prev).is_some());
            prev_suffix = suffix;
            prev = text;
        }
        if !prev.is_empty() {
            following = line.depth + usize::from(prev == ":");
        }
        previous_end = line.depth == 0 && prev == ".";
    }
    let tail = &source[cursor..];
    comment_gap(
        &mut out,
        tail.trim_end_matches([' ', '\t', '\n']),
        cursor == 0,
        following,
        None,
    );
    if !out.is_empty() {
        out.push('\n');
    }
    let check = lexer::lex(&out)?;
    if lines.len() != check.len()
        || lines.iter().zip(&check).any(|(a, b)| {
            a.depth != b.depth
                || a.tokens
                    .iter()
                    .map(|t| t.text)
                    .ne(b.tokens.iter().map(|t| t.text))
        })
    {
        return Err(crate::Pos { line: 1, column: 1 }
            .error("E_FORMAT", "整形によって字句が変わるため中止しました"));
    }
    Ok(out)
}
fn space(prev: &str, text: &str, prefix: bool) -> bool {
    if matches!(text, "," | ":" | ")" | "]" | "}" | "." | "..")
        || matches!(prev, "(" | "[" | "{" | "." | "..")
        || prefix
    {
        return false;
    }
    if matches!(text, "(" | "[" | "{") {
        return Op::parse(prev).is_some()
            || matches!(
                prev,
                "?" | ":"
                    | "="
                    | ","
                    | "return"
                    | "if"
                    | "for"
                    | "in"
                    | "not"
                    | "let"
                    | "var"
                    | "const"
                    | "match"
                    | "try"
                    | "|>"
            );
    }
    true
}
