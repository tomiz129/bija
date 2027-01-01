use bija::{Session, Status};
use rustyline::{
    Cmd, ConditionalEventHandler, Config, Editor, Event, EventContext, EventHandler, KeyEvent,
    Movement, RepeatCount, error::ReadlineError,
};
use std::{
    io::{self, IsTerminal, Write},
    process::ExitCode,
};

const HELP: &str = "\
式を入力すると値を表示します。ブロックは単独の . で閉じます。
端末では : の後で自動的に1段下げ、行頭の . で開始行に戻ります。
字下げは自由です。ファイルは bija fmt で揃えられます。
when と match でどの分岐にも当てはまらない場合は、最後に default: を置きます。
↑ / ↓    前の入力・次の入力を呼び出す（Enterで実行）
:vars    変数と型、現在の値を表示
:begin   複数行の式や文をまとめて入力（:end で確定）
:cancel  入力中の内容を破棄
:reset   定義・変数・入力履歴をすべて消去
:help    このヘルプを表示
:quit    終了";

struct Colours {
    pending: String,
}
impl rustyline::Helper for Colours {}
impl rustyline::completion::Completer for Colours {
    type Candidate = String;
}
impl rustyline::hint::Hinter for Colours {
    type Hint = String;
}
impl rustyline::validate::Validator for Colours {}
impl rustyline::highlight::Highlighter for Colours {
    fn highlight_char(&self, _: &str, _: usize, _: rustyline::highlight::CmdKind) -> bool {
        true
    }
    fn highlight<'a>(&self, line: &'a str, _: usize) -> std::borrow::Cow<'a, str> {
        let src = format!("{}{line}", self.pending);
        let mut skip = self.pending.len();
        let mut out = String::new();
        bija::highlight(&src, |class, text| {
            let begin = skip.min(text.len());
            skip -= begin;
            if begin == text.len() {
                return;
            }
            let code = match class {
                "keyword" => "\x1b[35m",
                "type" => "\x1b[36m",
                "constant" => "\x1b[33m",
                "function" => "\x1b[34m",
                "string" => "\x1b[32m",
                "comment" => "\x1b[90m",
                "mark" => "\x1b[1;33m",
                _ => "",
            };
            out.push_str(code);
            out.push_str(&text[begin..]);
            if !code.is_empty() {
                out.push_str("\x1b[0m");
            }
        });
        std::borrow::Cow::Owned(out)
    }
}

struct CloseBlock(usize);

impl ConditionalEventHandler for CloseBlock {
    fn handle(&self, _: &Event, n: RepeatCount, _: bool, ctx: &EventContext) -> Option<Cmd> {
        let line = ctx.line();
        if n == 1
            && ctx.pos() == line.len()
            && line.len() > self.0
            && line.bytes().all(|b| b == b'\t')
        {
            Some(Cmd::Replace(
                Movement::BeginningOfLine,
                Some(format!("{}.", &line[..self.0])),
            ))
        } else {
            None
        }
    }
}

fn show_example(error: &bija::Diagnostic, source: &str) {
    match error.code {
        "E_DEFAULT_ARM" | "E_WHEN" => {
            eprintln!(
                "例（when 全体を一つの . で閉じます）\nwhen:\n    true:\n        print(1)\n    default:\n        print(0)\n."
            );
        }
        "E_END"
            if source.lines().any(|line| {
                line.trim_start().starts_with("when:") || line.trim_start().starts_with("match ")
            }) =>
        {
            eprintln!("条件や候補は1段、本文は2段下げ、最後の . は when や match と揃えます。");
        }
        "E_END" => {
            eprintln!(
                "例（本文は1段下げ、終端の . は fn と揃えます）\nfn add(a Int, b Int) Int:\n    return a + b\n."
            );
        }
        "E_TYPE" => {
            if let Some(ty) = error.message.strip_prefix("期待型 Unit、実際の型 ")
                && let Some(header) = source
                    .lines()
                    .find(|line| line.trim_start().starts_with("fn "))
            {
                let signature = header
                    .split_once("//")
                    .map_or(header, |(code, _)| code)
                    .trim_end();
                let example = signature
                    .strip_suffix(':')
                    .map(str::trim_end)
                    .filter(|s| s.ends_with(')'))
                    .unwrap_or("fn example()");
                eprintln!(
                    "値を返す関数では引数の後に戻り値の型を書きます。\n修正例  {example} {ty}:"
                );
            }
        }
        _ => {}
    }
}

pub fn start() -> io::Result<ExitCode> {
    let stdin = io::stdin();
    let interactive = stdin.is_terminal() && io::stdout().is_terminal();
    let mut out = io::stdout().lock();
    let mut editor = if interactive {
        let mut editor = Editor::<Colours, rustyline::history::DefaultHistory>::with_config(
            Config::builder().tab_stop(4).build(),
        )
        .map_err(io::Error::other)?;
        if std::env::var_os("NO_COLOR").is_none() {
            editor.set_helper(Some(Colours {
                pending: String::new(),
            }));
        }
        editor.bind_sequence(KeyEvent::from('\t'), Cmd::SelfInsert(1, '\t'));
        Some(editor)
    } else {
        None
    };
    let mut session = Session::default();
    let mut pending = String::new();
    let mut collecting = false;
    let mut line = String::new();
    let mut pasted = std::collections::VecDeque::new();
    let mut status = ExitCode::SUCCESS;
    if interactive {
        writeln!(
            out,
            "Bija {}  (:help で使い方を表示)",
            env!("CARGO_PKG_VERSION")
        )?;
    }
    loop {
        line.clear();
        let eof = if let Some(part) = pasted.pop_front() {
            line = part;
            false
        } else if let Some(editor) = &mut editor {
            let prompt = if pending.is_empty() && !collecting {
                ">>> "
            } else {
                "... "
            };
            let depth = if pending.is_empty() {
                0
            } else {
                session.continuation_indent()
            };
            editor.bind_sequence(
                KeyEvent::from('.'),
                EventHandler::Conditional(Box::new(CloseBlock(session.closing_indent()))),
            );
            if let Some(helper) = editor.helper_mut() {
                helper.pending.clone_from(&pending);
            }
            let indent = "\t".repeat(depth);
            match editor.readline_with_initial(prompt, (&indent, "")) {
                Ok(mut text) => {
                    // Respect explicit indentation when an indented body is pasted.
                    if depth > 0
                        && let Some(rest) = text.strip_prefix(&indent)
                        && (rest.starts_with('\t') || rest.starts_with("    "))
                    {
                        text.drain(..depth);
                    }
                    // A bracketed paste or a recalled block may contain several lines.
                    // Process them just like individually entered lines.
                    if !text.ends_with('\n') {
                        text.push('\n');
                    }
                    pasted.extend(text.split_inclusive('\n').map(str::to_owned));
                    continue;
                }
                Err(ReadlineError::Interrupted) => {
                    collecting = false;
                    pending.clear();
                    continue;
                }
                Err(ReadlineError::Eof) => true,
                Err(e) => return Err(io::Error::other(e)),
            }
        } else {
            stdin.read_line(&mut line)? == 0
        };
        if eof {
            if interactive {
                writeln!(out)?;
            }
            if !pending.is_empty() || collecting {
                eprintln!(
                    "<repl> [E_INCOMPLETE] 入力が未完了です。式やブロックの終端を確認してください"
                );
                return Ok(ExitCode::FAILURE);
            }
            break;
        }
        let command = line.trim();
        let finish = command == ":end" && collecting;
        if finish {
            collecting = false;
            line.clear();
        } else if command.starts_with(':') {
            match command {
                ":quit" => break,
                ":help" => writeln!(out, "{HELP}")?,
                ":begin" if pending.is_empty() && !collecting => collecting = true,
                ":cancel" => {
                    collecting = false;
                    pending.clear();
                }
                ":reset" => {
                    collecting = false;
                    pending.clear();
                    session = Session::default();
                    if let Some(editor) = &mut editor {
                        editor.clear_history().map_err(io::Error::other)?;
                    }
                }
                ":vars" => {
                    for entry in session.variables() {
                        writeln!(out, "{entry}")?
                    }
                }
                _ => {
                    eprintln!("不明なコマンドです。:help で一覧を表示します");
                    if !interactive {
                        status = ExitCode::FAILURE
                    }
                }
            }
            continue;
        }
        pending.push_str(&line);
        if collecting {
            continue;
        }
        let result = session.submit(&pending, &mut out);
        // Keep even failed submissions for correction. Skip commands and partial blocks.
        if let Some(editor) = &mut editor
            && !matches!(result, Ok(Status::Incomplete))
            && !pending.trim().is_empty()
        {
            editor
                .add_history_entry(pending.trim_end_matches('\n'))
                .map_err(io::Error::other)?;
        }
        match result {
            Ok(Status::Incomplete) => continue,
            Ok(Status::Done) => {}
            Ok(Status::Display(value)) => writeln!(out, "{value}")?,
            Err(mut error) => {
                let defs = session.definition_lines();
                if error.line <= defs.len() {
                    super::report("<definition>", &error, &defs[error.line - 1]);
                } else {
                    error.line -= defs.len();
                    let source_line = pending.split('\n').nth(error.line - 1).unwrap_or_default();
                    super::report("<repl>", &error, source_line);
                    show_example(&error, &pending);
                }
                if !interactive {
                    status = if error.code.starts_with("R_") {
                        ExitCode::from(2)
                    } else {
                        ExitCode::FAILURE
                    };
                }
            }
        }
        pending.clear();
    }
    Ok(status)
}
