//! Execute the Markdown itself. A second set of example sources would drift.
mod book;
use bija::{Profile, Sources, compile_with_profile};
use std::{env, ffi::OsString, fs, path::Path};

const LESSONS: usize = 21;

type Outcome = Result<(), String>;

fn check_example(
    mode: &str,
    code: &str,
    input: &str,
    kind: &str,
    expected: &str,
    answer: Option<&Path>,
) -> Outcome {
    let profile = if mode == "bija system" {
        Profile::System
    } else {
        Profile::Application
    };
    let args: Vec<OsString> = mode
        .strip_prefix("bija args ")
        .unwrap_or("")
        .split_whitespace()
        .map(Into::into)
        .collect();
    let mut sources = Sources::default();
    let program = if let Some(path) = answer {
        sources.compile(path, profile)
    } else if let Some(file) = mode.strip_prefix("bija file ") {
        same_file(file, code)?;
        sources.compile(Path::new(file), profile)
    } else {
        compile_with_profile(code, profile)
    };
    let mut out = Vec::new();
    let result = program.and_then(|p| p.run_with_input(&args, input.as_bytes(), &mut out));
    if let Err(mut err) = result {
        if kind == "error" && err.code == expected.trim() && out.is_empty() {
            return Ok(());
        }
        if answer.is_some() {
            let (file, line) = sources.locate(&mut err);
            if let Some(file) = file {
                return Err(format!(
                    "{}:{}:{} [{}] {}\n{line}",
                    file.display(),
                    err.line,
                    err.column,
                    err.code,
                    err.message
                ));
            }
        }
        return Err(err.to_string());
    }
    let actual = String::from_utf8_lossy(&out);
    if kind == "error" {
        return Err(format!("{} が発生しませんでした", expected.trim()));
    }
    if actual != expected {
        return Err(format!(
            "入力 {input:?}  引数 {args:?}\n期待した表示\n{expected}実際の表示\n{actual}"
        ));
    }
    Ok(())
}

fn same_file(file: &str, code: &str) -> Outcome {
    let data = fs::read_to_string(file).map_err(|e| format!("{file} {e}"))?;
    if data.replace("\r\n", "\n") != code {
        return Err(format!("掲載コードと {file} が一致しません"));
    }
    Ok(())
}

fn lesson(n: usize, answer: Option<&Path>) -> Result<usize, String> {
    let path = format!("docs/tutorial/{n:02}.md");
    let text = fs::read_to_string(&path)
        .map_err(|e| format!("{path} {e}"))?
        .replace("\r\n", "\n");
    let (body, exercise) = text
        .split_once("\n## Exercise\n")
        .ok_or("腕試しがありません")?;
    let mut count = 0;
    for (part, is_exercise) in [(body, false), (exercise, true)] {
        let mut cases = 0;
        if answer.is_some() && !is_exercise {
            continue;
        }
        let mut source = None;
        let mut input = None;
        let mut pending = false;
        let blocks = part.split("```").collect::<Vec<_>>();
        if blocks.len() % 2 == 0 {
            return Err(format!("{path} 閉じていないコード欄があります"));
        }
        for block in blocks.into_iter().skip(1).step_by(2) {
            let (mode, code) = block.split_once('\n').ok_or("コードの開始行が不正です")?;
            match mode {
                "sh" | "csv" => (),
                k if k.starts_with("bija-module ") => {
                    same_file(k.trim_start_matches("bija-module "), code)?
                }
                _ if mode == "bija"
                    || mode == "bija system"
                    || mode.starts_with("bija file ")
                    || mode.starts_with("bija args ") =>
                {
                    if is_exercise && source.is_some() {
                        return Err(format!("{path} 解答例は1個にしてください"));
                    }
                    if pending {
                        return Err(format!("{path} 期待結果がありません"));
                    }
                    source = Some((mode, code));
                    pending = true;
                }
                "input" => {
                    if input.replace(code).is_some() {
                        return Err("入力が重複しています".into());
                    }
                    pending = true;
                }
                "output" | "error" => {
                    let (config, src) = source.ok_or("対応するコードがありません")?;
                    if !pending {
                        return Err("結果が重複しています".into());
                    }
                    count += 1;
                    cases += 1;
                    check_example(config, src, input.take().unwrap_or(""), mode, code, answer)
                        .map_err(|e| format!("{path} 例{count}\n{e}"))?;
                    pending = false;
                }
                _ => return Err(format!("未対応のコード欄 {mode}")),
            }
        }
        if pending || cases == 0 {
            return Err(format!("{path} コードと結果を確認してください"));
        }
    }
    Ok(count)
}

fn main() -> Outcome {
    let mut args = env::args_os().skip(1);
    let first = args.next();
    if first.as_deref() == Some(std::ffi::OsStr::new("--html")) {
        return book::build();
    }
    let n = first
        .and_then(|a| a.to_str()?.parse::<usize>().ok())
        .filter(|n| (1..=LESSONS).contains(n))
        .ok_or("cargo run --example tutorial -- 章番号 [自分の解答.bija]")?;
    let answer = args.next();
    if args.next().is_some() {
        return Err("解答は1ファイルを指定してください".into());
    }
    let count = lesson(n, answer.as_deref().map(Path::new)).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1);
    });
    let what = if answer.is_some() {
        "腕試し"
    } else {
        "掲載例と腕試し"
    };
    println!("第{n}章 {what} {count}件の結果が一致しました");
    Ok(())
}

#[test]
fn all_lessons() {
    for n in 1..=LESSONS {
        lesson(n, None).unwrap_or_else(|e| panic!("{e}"));
    }
}

#[test]
fn grade_the_submitted_file() {
    assert_eq!(
        lesson(21, Some(Path::new("docs/tutorial/report.bija"))).unwrap(),
        8
    );
    let mismatch = lesson(21, Some(Path::new("examples/hello.bija"))).unwrap_err();
    assert!(mismatch.contains("実際の表示"), "{mismatch}");
}
