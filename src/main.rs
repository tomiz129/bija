mod package;
mod repl;
use bija::{Profile, Sources};
use std::{env, io, path::Path, process::ExitCode};

fn main() -> ExitCode {
    let mut args: Vec<_> = env::args_os().skip(1).collect();
    if args.is_empty() || (args.len() == 1 && args[0] == "repl") {
        return repl::start().unwrap_or_else(|err| {
            eprintln!("REPL: {err}");
            ExitCode::FAILURE
        });
    }
    if args.len() == 1 && (args[0] == "--help" || args[0] == "-h") {
        println!(
            "Bija\n  bija [repl]\n  bija init [name] [--lib]\n  bija add PATH | remove NAME | tree | lock [--check]\n  bija check | run [-- values...] | build -o OUTPUT\n  bija fmt [--check] <source|->\n  bija blocks -\n  bija hints <source>\n  bija audit <source>\n  bija borrows <source>\n  bija check [--profile application|system] <source>\n  bija run [--profile application|system] <source> [-- values...]\n  bija build [--profile application|system] <source> -o <output>\n  bija build --target aarch64-virt <source> -o <output>"
        );
        return ExitCode::SUCCESS;
    }
    if args.len() == 2 && args[0] == "blocks" && args[1] == "-" {
        let Ok(source) = io::read_to_string(io::stdin().lock()) else {
            return ExitCode::FAILURE;
        };
        return match bija::block_ranges(&source) {
            Ok(ranges) => {
                for (start, end) in ranges {
                    println!("{start} {end}");
                }
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{e}");
                ExitCode::FAILURE
            }
        };
    }
    if args[0] == "fmt" {
        let check = args.get(1).is_some_and(|a| a == "--check");
        if args.len() != 2 + usize::from(check) {
            eprintln!("bija fmt [--check] <source|->");
            return ExitCode::from(2);
        }
        let path = Path::new(args.last().unwrap());
        let input = if path == Path::new("-") {
            io::read_to_string(io::stdin().lock())
        } else {
            std::fs::read_to_string(path)
        };
        let source = match input {
            Ok(s) => s,
            Err(e) => {
                eprintln!("{}: {e}", path.display());
                return ExitCode::FAILURE;
            }
        };
        match bija::format_source(&source) {
            Ok(formatted) if check && formatted != source => {
                eprintln!("{} は整形が必要です", path.display());
                return ExitCode::FAILURE;
            }
            Ok(formatted) if !check => {
                use std::io::Write;
                if io::stdout().lock().write_all(formatted.as_bytes()).is_err() {
                    return ExitCode::FAILURE;
                }
            }
            Ok(_) => {}
            Err(e) => {
                eprintln!("{}:{e}", path.display());
                return ExitCode::FAILURE;
            }
        }
        return ExitCode::SUCCESS;
    }
    let mut sources = Sources::default();
    match package::prepare(&mut args, &mut sources) {
        Ok(true) => return ExitCode::SUCCESS,
        Ok(false) => (),
        Err(e) => {
            eprintln!("bija [E_PACKAGE] {e}");
            return ExitCode::FAILURE;
        }
    }
    let separator = if args.get(1).is_some_and(|a| a == "--profile") {
        4
    } else {
        2
    };
    let values = if args[0] == "run" && args.get(separator).is_some_and(|a| a == "--") {
        let values = args.split_off(separator + 1);
        args.pop();
        values
    } else {
        Vec::new()
    };
    let board = args[0] == "build" && args.get(1).is_some_and(|v| v == "--target");
    let (profile, args) = if args[0] == "audit" {
        (Profile::System, args)
    } else if board {
        if args.len() != 6 || args[2] != "aarch64-virt" {
            eprintln!("bija build --target aarch64-virt <source> -o <output>");
            return ExitCode::from(2);
        }
        args.drain(1..3);
        (Profile::System, args)
    } else if args.get(1).is_some_and(|v| v == "--profile")
        && args.len() >= 4
        && (args[0] == "check" || args[0] == "run" || args[0] == "build")
    {
        let profile = if args[2] == "system" {
            Profile::System
        } else if args[2] == "application" {
            Profile::Application
        } else {
            eprintln!("--profile は application または system です");
            return ExitCode::from(2);
        };
        args.drain(1..3);
        (profile, args)
    } else {
        (Profile::Application, args)
    };
    if args.len() == 2 && args[0] == "hints" {
        return match sources.editor_hints(Path::new(&args[1]), profile) {
            Ok(hints) => {
                for (line, col, label) in hints {
                    println!("{line}\t{col}\t{label}");
                }
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{e}");
                ExitCode::FAILURE
            }
        };
    }
    let build = args.len() == 4 && args[0] == "build" && args[2] == "-o";
    if !build
        && (args.len() != 2
            || (args[0] != "check"
                && args[0] != "run"
                && args[0] != "borrows"
                && args[0] != "audit"))
    {
        eprintln!(
            "usage: bija [repl] | bija <check|run|borrows|audit> <source> | bija build [--profile application|system] <source> -o <output>\n  bija build --target aarch64-virt <source> -o <output>"
        );
        return ExitCode::from(2);
    }
    let path = Path::new(&args[1]);
    let checked = sources.compile(path, profile);
    if args[0] == "audit"
        && let Ok(program) = &checked
    {
        for (name, d) in program.unsafe_sites() {
            let mut site = d.clone();
            let (file, _) = sources.locate(&mut site);
            println!(
                "{}:{}:{} {name} [{}] {:?}",
                file.unwrap_or(path).display(),
                site.line,
                site.column,
                site.code,
                site.message
            );
        }
        return ExitCode::SUCCESS;
    }
    if args[0] == "borrows" && checked.is_ok() {
        for hint in sources.borrow_hints() {
            let mode = if hint.explicit { "明記" } else { "推論" };
            let origin = if hint.origins.is_empty() {
                "引数からの借用なし".to_owned()
            } else {
                format!("from {}", hint.origins.join(", "))
            };
            println!(
                "{}:{}:{} {}  {} ({mode})",
                hint.path.display(),
                hint.line,
                hint.column,
                hint.function,
                origin
            );
        }
        return ExitCode::SUCCESS;
    }
    if let Ok(program) = &checked {
        for mut warning in program.warnings().cloned() {
            let (file, line) = sources.locate(&mut warning);
            report(&file.unwrap_or(path).display().to_string(), &warning, line);
        }
    }
    if build && let Ok(program) = &checked {
        let output = Path::new(&args[3]);
        let result = if board {
            program.build_virt(output)
        } else {
            program.build(output)
        };
        if let Err(e) = result {
            eprintln!("build: {e}");
            return ExitCode::FAILURE;
        }
        return ExitCode::SUCCESS;
    }
    let result = checked.and_then(|program| {
        if args[0] == "run" {
            program.run_with_input(&values, io::stdin().lock(), io::stdout().lock())?;
        }
        Ok(())
    });
    if let Err(mut e) = result {
        let (file, line) = sources.locate(&mut e);
        report(&file.unwrap_or(path).display().to_string(), &e, line);
        return ExitCode::from(if e.code.starts_with("R_") { 2 } else { 1 });
    }
    ExitCode::SUCCESS
}

fn report(label: &str, e: &bija::Diagnostic, line: &str) {
    eprintln!("{label}:{e}");
    let mut expanded = String::new();
    let mut col = 0;
    let mut caret = 0;
    for (i, c) in line.chars().enumerate() {
        if c == '\t' {
            let width = 4 - col % 4;
            expanded.push_str(&" ".repeat(width));
            col += width;
        } else {
            expanded.push(c);
            col += 1;
        }
        if i + 1 < e.column {
            caret = col
        }
    }
    eprintln!("{expanded}\n{}^", " ".repeat(caret));
}
