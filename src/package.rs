//! Filesystem adapter for the bundled Bija program. Only the trusted manager
//! gets this channel. Dependency code never runs during resolution.
use bija::{Program, Sources};
use std::{
    cell::RefCell,
    ffi::OsString,
    fs::{self, OpenOptions},
    io::{self, BufReader, Cursor, Read, Write},
    path::{Path, PathBuf},
};

const MANAGER: &str = include_str!("../tools/package.bija");
const MANIFEST: &str = "bija.pkg";
const LOCK: &str = "bija.lock";
type Result<T> = std::result::Result<T, String>;

struct Input<'a>(&'a RefCell<Cursor<Vec<u8>>>);
impl Read for Input<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.0.borrow_mut().read(buf)
    }
}

#[derive(Default)]
struct Plan {
    root: PathBuf,
    dirs: Vec<PathBuf>,
    snapshots: Vec<String>,
    edges: Vec<(usize, usize, String)>,
    entry: String,
    source: String,
    manifest: String,
    lock: String,
    tree: String,
    error: Option<String>,
    complete: bool,
}

fn regular(path: &Path) -> Result<()> {
    if !path.symlink_metadata().is_ok_and(|m| m.is_file()) {
        return Err(format!("expected a regular file: {}", path.display()));
    }
    Ok(())
}

impl Plan {
    fn read(&mut self, parent: usize, relative: &str) -> Result<Vec<u8>> {
        if Path::new(relative).is_absolute() {
            return Err("use a relative dependency path".into());
        }
        let base = if self.dirs.is_empty() {
            self.root.as_path()
        } else {
            &self.dirs[parent]
        };
        let path = base.join(relative);
        let dir = path
            .canonicalize()
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let id = if let Some(i) = self.dirs.iter().position(|p| *p == dir) {
            i
        } else {
            if self.dirs.len() >= 128 {
                return Err("package limit exceeded (128)".into());
            }
            let file = dir.join(MANIFEST);
            regular(&file)?;
            let mut text = String::new();
            fs::File::open(&file)
                .and_then(|f| f.take(65537).read_to_string(&mut text))
                .map_err(|e| format!("{}: {e}", file.display()))?;
            if text.len() > 65536 || text.lines().any(|s| s.contains(['\r', '\0'])) {
                return Err(format!(
                    "{}: invalid manifest or over 64 KiB",
                    file.display()
                ));
            }
            self.snapshots.push(text);
            self.dirs.push(dir);
            self.dirs.len() - 1
        };
        let text = &self.snapshots[id];
        let mut reply = format!("{id}\n{}\n{text}", text.lines().count());
        if !reply.ends_with('\n') {
            reply.push('\n');
        }
        Ok(reply.into_bytes())
    }
    fn validate(&self, sources: &mut Sources) -> Result<()> {
        for (id, dir) in self.dirs.iter().enumerate() {
            let src = dir.join("src");
            if !src.symlink_metadata().is_ok_and(|m| m.is_dir()) {
                return Err(format!("expected a source directory: {}", src.display()));
            }
            regular(&src.join(if id == 0 && self.entry == "app" {
                "main.bija"
            } else {
                "lib.bija"
            }))?;
        }
        for (parent, child, name) in &self.edges {
            let dir = self.dirs[*parent].join("src");
            let local = dir.join(format!("{name}.bija"));
            if local.try_exists().map_err(|e| e.to_string())? {
                return Err(format!(
                    "{} conflicts with dependency {name}",
                    local.display()
                ));
            }
            sources.dependency(dir, name.clone(), self.dirs[*child].join("src"));
        }
        Ok(())
    }
}

// print() can split a line across writes. Frame by newline, not write call.
// Buffer all proposed edits until Bija has checked the complete graph.
struct Output<'a> {
    input: &'a RefCell<Cursor<Vec<u8>>>,
    plan: &'a mut Plan,
    pending: Vec<u8>,
}
impl Output<'_> {
    fn accept(&mut self, line: &str) -> Result<()> {
        let (op, data) = line.split_once('\t').unwrap_or((line, ""));
        let index = |s: &str| {
            s.parse::<usize>()
                .map_err(|_| "invalid package id".to_string())
        };
        let p = &mut self.plan;
        let dest = match op {
            "read" => {
                let (id, path) = data.split_once('\t').ok_or("invalid manifest request")?;
                *self.input.borrow_mut() = Cursor::new(p.read(index(id)?, path)?);
                return Ok(());
            }
            "edge" => {
                let mut words = data.splitn(4, '\t');
                let a = index(words.next().unwrap_or(""))?;
                let b = index(words.next().unwrap_or(""))?;
                p.edges
                    .push((a, b, words.next().ok_or("missing dependency name")?.into()));
                return Ok(());
            }
            "entry" => {
                p.entry = data.into();
                return Ok(());
            }
            "ok" => {
                p.complete = true;
                return Ok(());
            }
            "error" => {
                p.error = Some(data.into());
                return Ok(());
            }
            "lock" => &mut p.lock,
            "source" => &mut p.source,
            "manifest" => &mut p.manifest,
            "tree" => &mut p.tree,
            _ => return Err("invalid manager response".into()),
        };
        dest.push_str(data);
        dest.push('\n');
        Ok(())
    }
}
impl Write for Output<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        for &byte in bytes {
            if byte == b'\n' {
                let line = String::from_utf8(std::mem::take(&mut self.pending))
                    .map_err(io::Error::other)?;
                self.accept(&line).map_err(io::Error::other)?;
            } else {
                self.pending.push(byte);
            }
        }
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn resolve(manager: &Program, options: &[OsString], root: &Path) -> Result<Plan> {
    let input = RefCell::new(Cursor::new(vec![]));
    let mut plan = Plan {
        root: root.to_owned(),
        ..Default::default()
    };
    let out = Output {
        input: &input,
        plan: &mut plan,
        pending: vec![],
    };
    manager
        .run_with_input(options, BufReader::new(Input(&input)), out)
        .map_err(|e| e.to_string())?;
    if let Some(e) = plan.error {
        return Err(e);
    }
    if !plan.complete {
        return Err("incomplete package graph".into());
    }
    Ok(plan)
}

fn create(path: &Path, text: &str) -> Result<()> {
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    f.write_all(text.as_bytes())
        .and_then(|_| f.sync_all())
        .map_err(|e| e.to_string())
}

// Stage both files beside their destinations before publishing either.
// The manifest is authoritative. If interrupted between renames, a stale
// lock prevents compilation and can be regenerated with "bija lock".
struct Edit {
    target: &'static str,
    temp: PathBuf,
}
impl Drop for Edit {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.temp);
    }
}
impl Edit {
    fn stage(target: &'static str, text: &str, previous: Option<&str>) -> Result<Option<Self>> {
        let path = Path::new(target);
        let mut permissions = None;
        if path.symlink_metadata().is_ok() {
            regular(path)?;
            let old = fs::read_to_string(path).map_err(|e| e.to_string())?;
            if previous.is_some_and(|snapshot| snapshot != old) {
                return Err(format!("{target} changed during resolution"));
            }
            if old == text {
                return Ok(None);
            }
            if target == LOCK && !old.starts_with("bija-lock 1\n") {
                return Err("unrecognized bija.lock; refusing to overwrite".into());
            }
            let mode = fs::metadata(path).map_err(|e| e.to_string())?.permissions();
            if mode.readonly() {
                return Err(format!("{target} is read-only"));
            }
            permissions = Some(mode);
        } else if previous.is_some() {
            return Err(format!("{target} disappeared during resolution"));
        }
        let temp = PathBuf::from(format!(".{target}.{}.tmp", std::process::id()));
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
            .map_err(|e| format!("{target}: {e}"))?;
        let edit = Self { target, temp };
        if let Some(mode) = permissions {
            file.set_permissions(mode).map_err(|e| e.to_string())?;
        }
        file.write_all(text.as_bytes())
            .and_then(|_| file.sync_all())
            .map_err(|e| format!("{target}: {e}"))?;
        Ok(Some(edit))
    }
    fn publish(self) -> Result<()> {
        fs::rename(&self.temp, self.target).map_err(|e| format!("{}: {e}", self.target))
    }
}
fn init(manager: &Program, args: &[OsString]) -> Result<()> {
    let lib = args.iter().any(|v| v == "--lib");
    let names: Vec<_> = args.iter().filter(|v| *v != "--lib").collect();
    if names.len() > 1 || args.len() > names.len() + usize::from(lib) {
        return Err("bija init [name] [--lib]".into());
    }
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    let name = names
        .first()
        .map(|n| n.as_os_str())
        .or_else(|| cwd.file_name())
        .ok_or("provide a package name")?;
    let kind = if lib { "lib" } else { "app" };
    let plan = resolve(
        manager,
        &["init".into(), name.into(), kind.into()],
        Path::new("."),
    )?;
    for path in [MANIFEST, LOCK, "src"] {
        if Path::new(path).symlink_metadata().is_ok() {
            return Err(format!("{path} already exists"));
        }
    }
    fs::create_dir("src").map_err(|e| e.to_string())?;
    create(
        Path::new(if lib { "src/lib.bija" } else { "src/main.bija" }),
        &plan.source,
    )?;
    create(Path::new(MANIFEST), &plan.manifest)?;
    create(Path::new(LOCK), &plan.lock)?;
    println!("Created {kind} {}", name.to_string_lossy());
    Ok(())
}

// Return true when a management command consumed the entire invocation.
pub fn prepare(args: &mut Vec<OsString>, sources: &mut Sources) -> Result<bool> {
    let command = args[0].to_string_lossy().into_owned();
    let manage = matches!(
        command.as_str(),
        "init" | "add" | "remove" | "tree" | "lock"
    );
    let index = if args
        .get(1)
        .is_some_and(|a| a == "--profile" || a == "--target")
    {
        3
    } else {
        1
    };
    let compile = matches!(
        command.as_str(),
        "check" | "run" | "build" | "audit" | "borrows" | "hints"
    );
    let implicit = compile
        && (args.len() == index
            || (command == "run" && args.get(index).is_some_and(|s| s == "--"))
            || (command == "build" && args.get(index).is_some_and(|s| s == "-o")));
    // Explicit source paths under a package must also work for editor queries.
    let root = if manage || implicit {
        Path::new(".").to_owned()
    } else if compile
        && let Some(file) = args.get(index)
        && let Some(src) = Path::new(file).parent()
        && src.ends_with("src")
        && let Some(parent) = src.parent()
        && parent.join(MANIFEST).is_file()
    {
        parent.to_owned()
    } else {
        return Ok(false);
    };
    let manager = bija::compile_source(MANAGER).map_err(|e| format!("package.bija:{e}"))?;
    if command == "init" {
        init(&manager, &args[1..])?;
        return Ok(true);
    }
    let edit = matches!(command.as_str(), "add" | "remove");
    let verify = command == "lock" && args.len() == 2 && args[1] == "--check";
    if manage && !verify && args.len() != 1 + usize::from(edit) {
        return Err("usage: bija add PATH | remove NAME | tree | lock [--check]".into());
    }
    let plan = resolve(&manager, if manage { args } else { &args[..1] }, &root)?;
    plan.validate(sources)?;
    if command == "tree" {
        print!("{}", plan.tree);
        return Ok(true);
    }
    if edit || (command == "lock" && !verify) {
        if edit && plan.manifest.len() > 65536 {
            return Err("edited bija.pkg exceeds 64 KiB".into());
        }
        let manifest = if edit {
            Edit::stage(MANIFEST, &plan.manifest, Some(&plan.snapshots[0]))?
        } else {
            None
        };
        let lock = Edit::stage(LOCK, &plan.lock, None)?;
        for file in [lock, manifest].into_iter().flatten() {
            file.publish()?;
        }
        print!("{}", plan.tree);
        return Ok(true);
    }
    let path = root.join(LOCK);
    if (verify || path.symlink_metadata().is_ok() || !plan.edges.is_empty())
        && (!path.symlink_metadata().is_ok_and(|m| m.is_file())
            || fs::read_to_string(&path).ok().as_ref() != Some(&plan.lock))
    {
        return Err("missing or stale bija.lock; run bija lock".into());
    }
    if !implicit && !manage {
        return Ok(false);
    }
    if verify {
        println!("bija.lock is current");
        return Ok(true);
    }
    if plan.entry == "lib" && matches!(command.as_str(), "run" | "build") {
        return Err("a library has no executable entry point; use bija check".into());
    }
    args.insert(
        index,
        if plan.entry == "lib" {
            "src/lib.bija".into()
        } else {
            "src/main.bija".into()
        },
    );
    Ok(false)
}
