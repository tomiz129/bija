//! Token colours for both the terminal and the local tutorial.
//! Unlike compilation this must work with incomplete strings and comments.
use crate::lexer::word_len;

/// Pass every source fragment, in order, to the renderer. An empty class
/// means plain text. The renderer handles escaping for its output device.
pub fn highlight(mut s: &str, mut emit: impl FnMut(&'static str, &str)) {
    let mut after_fn = false;
    let mut in_header = false;
    while !s.is_empty() {
        let mut len = word_len(s);
        let word = &s[..len];
        let kind = if s.starts_with("//") {
            len = s.find('\n').unwrap_or(s.len());
            "comment"
        } else if s.starts_with("/*") {
            len = 2;
            let mut depth = 1;
            while depth > 0 && len < s.len() {
                if s[len..].starts_with("/*") {
                    depth += 1;
                    len += 2;
                } else if s[len..].starts_with("*/") {
                    depth -= 1;
                    len += 2;
                } else {
                    len += s[len..].chars().next().unwrap().len_utf8();
                }
            }
            "comment"
        } else if matches!(word, "\"" | "'" | "`") {
            let delim = if s.starts_with("\"\"\"") {
                "\"\"\""
            } else {
                word
            };
            len = delim.len();
            let mut start = 0;
            while len < s.len() {
                let tail = &s[len..];
                if tail.starts_with(delim) {
                    len += delim.len();
                    break;
                }
                if delim != "`" && tail.starts_with('\\') {
                    len += 1 + tail[1..].chars().next().map_or(0, char::len_utf8);
                } else if delim.starts_with('"')
                    && tail.starts_with("${")
                    && let Some(end) = tail.find('}')
                {
                    emit("string", &s[start..len]);
                    emit("mark", &tail[..=end]);
                    len += end + 1;
                    start = len;
                } else {
                    len += tail.chars().next().unwrap().len_utf8();
                }
            }
            emit("string", &s[start..len]);
            s = &s[len..];
            continue;
        } else {
            match word {
                "named" if in_header && !after_fn => "keyword",
                _ if after_fn
                    && (word.as_bytes()[0].is_ascii_alphabetic() || word.starts_with('_')) =>
                {
                    "function"
                }
                "if" | "when" | "match" | "default" | "for" | "in" | "return" | "break"
                | "continue" | "defer" | "try" | "fn" | "pub" | "import" | "let" | "var"
                | "const" | "struct" | "enum" | "interface" | "alias" | "from" | "unsafe"
                | "as" | "and" | "not" | "or" => "keyword",
                "true" | "false" | "Some" | "None" | "Ok" | "Err" => "constant",
                "!" | "#" | "&" | "|>" | ".." | "**" => "mark",
                _ if word.as_bytes()[0].is_ascii_digit() => "constant",
                _ if word.as_bytes()[0].is_ascii_uppercase() => "type",
                _ if (word.as_bytes()[0].is_ascii_alphabetic() || word.starts_with('_'))
                    && s[len..]
                        .trim_start_matches([' ', '\t'])
                        .starts_with(['(', '{']) =>
                {
                    "function"
                }
                _ => "",
            }
        };
        if kind != "comment" && !word.trim().is_empty() {
            after_fn = word == "fn";
            if after_fn || matches!(word, "(" | ":") {
                in_header = after_fn;
            }
        }
        emit(kind, &s[..len]);
        s = &s[len..];
    }
}

#[test]
fn colouring_preserves_source() {
    let src = "fn f(t Int!):\n/* a /* b */ . */print(\"雪 ${t}\") // ok\n`raw${t}`\n\"unfinished\\";
    let mut text = String::new();
    let mut marks = vec![];
    highlight(src, |kind, part| {
        text.push_str(part);
        if kind == "mark" {
            marks.push(part.to_owned());
        }
    });
    assert_eq!(src, text);
    assert_eq!(marks, ["!", "${t}"]);
}

#[test]
fn fallback_keyword_is_default() {
    let mut words = Vec::new();
    highlight("when: default: match x: else:", |kind, part| {
        if kind == "keyword" {
            words.push(part.to_owned());
        }
    });
    assert_eq!(words, ["when", "default", "match"]);
}

#[test]
fn named_is_contextual() {
    let mut classes = vec![];
    highlight(
        "fn named{T} named(named T):\n\tnamed(named = 2)\n.",
        |kind, word| {
            if word == "named" {
                classes.push(kind);
            }
        },
    );
    assert_eq!(classes, ["function", "keyword", "", "function", ""]);
}
