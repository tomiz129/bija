# Bija for VS Code, Cursor and Vim

**English** · [日本語](README.ja.md)

Run `cargo build --bin bija` in the repository root. Try `code --extensionDevelopmentPath="$PWD/tools/vscode" .` or replace `code` with `cursor`. Check for an existing installation before linking the extension. Reload the editor and open a .bija file. The current theme controls syntax colors.

If Bija is outside PATH, set `bija.compilerPath` to the absolute path of the Rust compiler build at `target/debug/bija`. In a trusted workspace, Format Document sends the unsaved buffer to `bija fmt -` and applies successful output only. It does not execute the program. Enable format on save for Bija alone with these settings.

```json
{
    "[bija]": {
        "editor.defaultFormatter": "bija-local.bija-language",
        "editor.formatOnSave": true
    }
}
```

## Vim

Start Vim 9.1 in the repository root.

```vim
let g:bija_compiler = getcwd() . '/target/debug/bija'
source tools/vim/bija.vim
edit examples/hello.bija
```

Use `:BijaFormat` on a saved file and review the buffer before `:write`. Show inferred borrow origins with `:BijaBorrows` and clear them with `:BijaClear`.

## Terminal

To suppress interactive highlighting use `NO_COLOR=1 cargo run --quiet -- repl`. Preview formatting with `cargo run --quiet -- fmt examples/hello.bija`. Redirecting output to the same file can truncate it before the formatter reads the source. The [tutorial](../../docs/tutorial/README.md) uses the same highlighting rules.
