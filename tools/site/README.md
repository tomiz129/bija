# Build the Bija website

**English** · [日本語](README.ja.md)

Run from the repository root with Rust and Python 3. Choose an empty output directory.

```sh
python3 tools/site/build.py target/pages
```

Open `target/pages/index.html` for the introduction, 36 tour pages and reference. For the introduction alone run

```sh
python3 tools/site/build.py --intro-only target/pages-intro
```

Each tour page pairs one language feature with a runnable example and its result so readers can follow any topic without learning an application domain first.

The builder checks examples before using them, copies the logo and styles, removes links to private files and verifies local destinations. It does not upload anything. Review the generated directory and publish only its contents on a dedicated Pages branch to keep development files private.
