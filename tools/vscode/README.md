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

## Reading code

In a trusted workspace the Rust build of `bija blocks -` pairs headers with periods in the unsaved buffer. The extension uses these pairs for folding and shows the opening text beside an uncommented closing period six or more lines below its header. A `when` or `match` gets one pair. Add a comment when the context is important in a plain diff.

On save, `bija hints file.bija` checks the file and its imports. With editor inlay hints enabled, open `examples/borrow.bija` to see `Score! from game.home` beside `current`. This identifies the target of later assignments. The extension skips inferred types inside generic specializations, suppresses semantic hints during editing or on failure and never runs the source. Output rows have a line, column and label separated by tabs. Positions count Unicode scalars from one. Column zero places the label at line end.

## Vim

Start Vim 9.1 in the repository root.

```vim
let g:bija_compiler = getcwd() . '/target/debug/bija'
source tools/vim/bija.vim
edit examples/hello.bija
```

Use `:BijaFormat` on a saved file and review the buffer before `:write`. Show inferred borrow origins with `:BijaBorrows` and clear them with `:BijaClear`.

## Terminal

To suppress interactive highlighting use `NO_COLOR=1 cargo run --quiet -- repl`. Preview formatting with `cargo run --quiet -- fmt examples/hello.bija`. Redirecting output to the same file can truncate it before the formatter reads the source. The [tour](../../docs/tutorial/README.md) uses the same highlighting rules.
