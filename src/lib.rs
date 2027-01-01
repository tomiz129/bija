//! Compile Bija source into a checked program and execute it on the VM.
mod compiler;
mod format;
mod highlight;
pub use highlight::highlight;
mod lexer;
pub use format::format_source;
mod parser;
mod vm;

pub use compiler::{
    BorrowHint, Profile, Program, Session, Sources, Status, compile_source, compile_with_profile,
};
pub use vm::{Text, Value};

include!("types.rs");

/// One-based line pairs. Use the parser's layout, including a single dot for
/// all the arms of when/match. Unclosed blocks provide no folding range.
pub fn block_ranges(source: &str) -> Result<Vec<(usize, usize)>> {
    let mut starts = std::collections::HashMap::new();
    let mut ranges = vec![];
    for line in lexer::lex(source)? {
        let head = line.tokens[0];
        if line.tokens.len() == 2 && head.text == "." {
            if let Some(start) = starts.remove(&line.depth) {
                ranges.push((start, head.pos.line));
            }
        } else if line
            .tokens
            .iter()
            .rev()
            .nth(1)
            .is_some_and(|t| t.text == ":")
        {
            starts.insert(line.depth, head.pos.line);
        }
    }
    ranges.sort();
    Ok(ranges)
}
