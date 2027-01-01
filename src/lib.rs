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
