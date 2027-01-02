// Generate a closed set of Rust patterns. Rule text is never pasted into Rust.
#[path = "rules/generate.rs"]
mod generate;

fn main() {
    const RULES: &str = "rules/integers.rules";
    println!("cargo:rerun-if-changed={RULES}");
    println!("cargo:rerun-if-changed=rules/generate.rs");
    let source = std::fs::read_to_string(RULES).expect("read integer rules");
    let matcher = generate::compile(&source).unwrap_or_else(|err| panic!("{RULES}:{err}"));
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::write(out.join("integer_rules.rs"), matcher).expect("write integer matcher");
}
