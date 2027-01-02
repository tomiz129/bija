# Local packages

**English** · [日本語](packages.ja.md)

Use a package when two projects should share a library without copying its source. A standalone script still runs with `bija run file.bija`. The Rust-built `bija` command includes the [Bija resolver](../tools/package.bija). No registry, network access or install step is required.

## Try a library and an app

Put `bija` on PATH as described in the [README](../README.md). Start in an empty directory.

```sh
mkdir math demo
(cd math && bija init --lib)
cd demo
bija init
bija add ../math
bija tree
```

The tree shows `demo 0.1.0` with `math 0.1.0` underneath. The generated library exports `answer()`. Replace the generated `demo/src/main.bija` with this program and run the commands from `demo`.

```bija
import math

fn main():
	print(math.answer())
.
```

```sh
bija lock --check
bija check
bija run
bija build -o demo_app
./demo_app
```

Both runs print `42`. Edit the library’s return value and run again to use the change immediately. To detach the library, remove its import and uses from your code and run `bija remove math`.

## Commands

| Command | Effect |
|---|---|
| `bija init [name] [--lib]` | Create `bija.pkg`, `bija.lock` and `src/main.bija` or `src/lib.bija` in the current directory. Use the directory name by default. Refuse existing package files or an existing `src`. |
| `bija add PATH` | Read a local library’s declared name and exact version. Validate the proposed graph before updating both files. |
| `bija remove NAME` | Remove a direct dependency by name. A library still needed elsewhere stays in the graph. |
| `bija tree` | Resolve the current manifests without writing. Shared packages appear under each parent, but their children expand only once. |
| `bija lock` | Resolve again after editing manifests and record the graph. |
| `bija lock --check` | Fail if the lock is missing or stale. Never write. |
| `bija check` | Check the entry module and its imports. Libraries support checking. |
| `bija run -- one two` | Run an application with two values in `args()`. |
| `bija build -o FILE` | Build a standalone executable from an application. |

Use the package root for commands without a source path. An explicit path like `bija check demo/src/main.bija` also discovers the manifest directly above `src`. There is no search up the directory tree. The editor uses the same import table for hints.

## Manifest and lock

```text
app demo 0.1.0
dep math 0.1.0 ../math
```

The first line is `app NAME VERSION` or `lib NAME VERSION`. Following lines are `dep NAME VERSION PATH`, blank lines or comments starting with `// `. Use a single space between fields. Package names use up to 64 lowercase ASCII letters, digits and underscores, starting with a letter. Avoid keywords. Versions have three decimal components, each up to 64 digits, without leading zeroes. Paths are relative to the declaring package and may contain single spaces. Use UTF-8. Limits are 64 KiB per manifest and 128 distinct directories.

Each direct dependency maps its name to its `src/lib.bija`. Declare a dependency directly to import it, even if another library already uses it. A same-name local file, two directories providing one name, a cycle, a missing entry or a version mismatch stops resolution. To upgrade, edit the exact version in the dependent manifest and run `bija lock`. Review and commit both files.

When editing a dependency, both files are staged before publication. Each rename is atomic on the same filesystem. The pair can still be interrupted. If that happens, review `bija.pkg` and regenerate `bija.lock` with `bija lock`. The manifest is authoritative.

The version-one lock records names, kinds, versions and relative edges in declaration order. Check and run reject stale locks and require a lock when dependencies exist. The lock records metadata only. Local sources remain live. Pin the source tree separately for reproducible builds. Use trusted local paths. A dependency can refer to sibling directories. Resolution reads manifests and checks entry paths without running package scripts. Remote downloads, version ranges, publication and source signatures are outside this implementation.
