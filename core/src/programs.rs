//! The programs the SDK starts for a person: git, the indexers of `risen-learning map`, the browser's opener. Each is
//! started by its full path, never through a shell, and never from the folder that is read: that folder is data.
//! One module for the three languages; nothing else of the SDK starts one of these by its name.

use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

// npm ci needs the original overrides as well as the resolved dependency tree.
const MANIFEST: &str = include_str!("indexers/package.json");
/// npm's own lock file: every package of the two indexers, at one version, with its sha512.
const LOCK: &str = include_str!("indexers/package-lock.json");
/// scip-python builds `new RegExp(path.sep)`: on Windows a lone `\`, which no RegExp accepts. This escapes that one.
const WINDOWS_PATHS: &str = r#"const escaped = (pattern) => (pattern === "\\" ? "\\\\" : pattern);
globalThis.RegExp = new Proxy(RegExp, {
  construct: (target, [pattern, flags], newTarget) => Reflect.construct(target, [escaped(pattern), flags], newTarget),
  apply: (target, self, [pattern, flags]) => Reflect.apply(target, self, [escaped(pattern), flags]),
});
"#;
const INDEX: &str = "index.scip";
const GIT_WAIT: Duration = Duration::from_secs(120);

fn real(path: &Path) -> Option<PathBuf> {
    std::fs::canonicalize(path).ok()
}

/// The repository a folder is in, else the folder: what is read, and so what starts nothing.
fn holder(folder: &Path) -> PathBuf {
    let folder = real(folder).unwrap_or_else(|| folder.to_owned());
    folder.ancestors().find(|dir| dir.join(".git").exists()).map_or_else(|| folder.clone(), Path::to_owned)
}

/// The folders of the PATH a program may come from: absolute, outside what is read, outside any `node_modules`.
fn path_folders(read: &[PathBuf]) -> Vec<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .filter(|dir| dir.is_absolute())
        .filter_map(|dir| real(&dir).map(|at| (dir, at)))
        .filter(|(_, at)| !read.iter().any(|r| at.starts_with(r)) && !at.components().any(|c| c.as_os_str() == "node_modules"))
        .map(|(dir, _)| dir)
        .collect()
}

fn runs(file: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(file).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    file.is_file()
}

fn program(name: &str, folders: &[PathBuf], read: &[PathBuf]) -> Option<PathBuf> {
    let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    let outside = |p: &PathBuf| real(p).is_some_and(|at| !read.iter().any(|r| at.starts_with(r)));
    folders.iter().map(|dir| dir.join(&file)).find(|p| runs(p) && outside(p))
}

/// What a child is not given: what is the SDK's, what npm says of the folder it was started in, what opens an account.
fn kept_back(name: &str) -> bool {
    let name = name.to_ascii_uppercase();
    ["RISEN_", "DIEIDOS_", "NPM_"].iter().any(|p| name.starts_with(p))
        || ["TOKEN", "SECRET", "PASSW", "CREDENTIAL", "API_KEY", "APIKEY", "ACCESS_KEY", "PRIVATE_KEY"].iter().any(|w| name.contains(w))
        || name == "NODE_OPTIONS"
        || (["CARGO_", "RUSTC", "RUSTUP_", "RUSTFLAGS", "RUSTDOC"].iter().any(|p| name.starts_with(p)) && name != "CARGO_HOME" && name != "RUSTUP_HOME")
}

fn command(file: &Path, cwd: &Path, folders: &[PathBuf]) -> Command {
    let mut child = Command::new(file);
    for (name, _) in std::env::vars_os() {
        if name.to_str().is_none_or(kept_back) {
            child.env_remove(&name);
        }
    }
    // Windows looks in the current folder first, for the children's own children too, unless told not to
    child.env("NoDefaultCurrentDirectoryInExePath", "1").env("PATH", std::env::join_paths(folders).unwrap_or_default());
    child.current_dir(cwd).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    child
}

/// Waits for a child, and stops it past the wait.
fn output(mut child: Command, wait: Duration) -> std::io::Result<Output> {
    use std::io::Read;
    let mut started = child.spawn()?;
    let (mut out, mut err) = (started.stdout.take(), started.stderr.take());
    let read = |pipe: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            if let Some(mut pipe) = pipe {
                let _ = pipe.read_to_end(&mut bytes);
            }
            bytes
        })
    };
    let stdout = read(out.take().map(|p| Box::new(p) as Box<dyn Read + Send>));
    let stderr = read(err.take().map(|p| Box::new(p) as Box<dyn Read + Send>));
    let deadline = Instant::now() + wait;
    let status = loop {
        if let Some(status) = started.try_wait()? {
            break status;
        }
        if Instant::now() > deadline {
            let _ = started.kill();
            let _ = started.wait();
            return Err(std::io::ErrorKind::TimedOut.into());
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    Ok(Output { status, stdout: stdout.join().unwrap_or_default(), stderr: stderr.join().unwrap_or_default() })
}

/// What git answers in a folder; None without git, or when it refuses. What the repository's own settings name is not
/// started: no monitor, hook, pager, editor, text converter, and nothing is fetched.
pub fn git(args: &[&str], cwd: &Path) -> Option<Vec<u8>> {
    let read = [holder(cwd)];
    let folders = path_folders(&read);
    let mut child = command(&program("git", &folders, &read)?, cwd, &folders);
    child.env("GIT_ALLOW_PROTOCOL", "none").env("GIT_NO_LAZY_FETCH", "1").env("GIT_TERMINAL_PROMPT", "0");
    child.env("GIT_OPTIONAL_LOCKS", "0").env("GIT_EDITOR", ":").env("GIT_PAGER", "cat").env_remove("GIT_EXTERNAL_DIFF");
    child.args(["--no-pager", "-c", "core.fsmonitor=false", "-c", "core.hooksPath=/dev/null", "-c", "core.pager=cat", "-c", "core.editor=:"]);
    let done = output({ child.args(args); child }, GIT_WAIT).ok()?;
    done.status.success().then_some(done.stdout)
}

/// A program of the person's, by its full path, to start on a project they ask for: never one the project holds.
pub fn found(name: &str, project: &Path) -> Option<PathBuf> {
    let read = [holder(project)];
    program(name, &path_folders(&read), &read)
}

/// The program that opens a page in the person's browser, and what comes before the address.
pub fn opener() -> Option<(PathBuf, Vec<String>)> {
    if cfg!(windows) {
        let system = std::env::var_os("SystemRoot").map(PathBuf::from).filter(|p| p.is_absolute())?;
        return Some((system.join("System32").join("rundll32.exe"), vec!["url.dll,FileProtocolHandler".into()]));
    }
    if cfg!(target_os = "macos") {
        return Some(("/usr/bin/open".into(), vec![]));
    }
    let read = [holder(&std::env::current_dir().ok()?)];
    program("xdg-open", &path_folders(&read), &read).map(|p| (p, vec![]))
}

/// The SDK's own folder for the indexers, in the person's profile.
fn indexers() -> Result<PathBuf, String> {
    let home = std::env::home_dir().filter(|p| p.is_absolute()).ok_or("this account has no home folder")?;
    let folder = home.join(".risen-learning").join("indexers");
    let mut make = std::fs::DirBuilder::new();
    make.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut make, 0o700);
    make.create(&folder).map_err(|e| e.to_string())?;
    Ok(folder)
}

/// Node itself, not a version manager's stand-in for it, and npm's script beside it.
fn node(given: Option<&Path>, at: &Path, folders: &[PathBuf], read: &[PathBuf]) -> Option<PathBuf> {
    if let Some(given) = given {
        return Some(given.to_owned());
    }
    let mut asked = command(&program("node", folders, read)?, at, folders);
    asked.args(["-p", "process.execPath"]);
    let said = output(asked, GIT_WAIT).ok()?;
    let path = PathBuf::from(String::from_utf8(said.stdout).ok()?.trim());
    (path.is_absolute() && runs(&path)).then_some(path)
}

fn npm(node: &Path, folders: &[PathBuf], read: &[PathBuf]) -> Option<PathBuf> {
    let script = Path::new("node_modules").join("npm").join("bin").join("npm-cli.js");
    let beside = node.parent()?;
    let known = [beside.join(&script), beside.join("..").join("lib").join(&script)];
    known.into_iter().chain(folders.iter().map(|dir| dir.join(&script))).find(|p| p.is_file())
        .or_else(|| program("npm", folders, read).and_then(|p| real(&p)).filter(|p| p.extension().is_some_and(|e| e == "js")))
}

/// With Node permissions on POSIX, path.posix.resolve is read-only. The bundled
/// fslib overrides it on ppath, so give ppath its own writable copy of the methods.
fn prepare_python_paths(tools: &Path) -> Result<(), String> {
    let vendor = tools.join("node_modules/@sourcegraph/scip-python/dist/vendor.js");
    let js = std::fs::read_to_string(&vendor).map_err(|e| e.to_string())?;
    let original = "t.ppath=Object.create(o.default.posix)";
    if js.matches(original).count() != 1 {
        return Err("unrecognised scip-python path adapter".into());
    }
    let adapted = js.replace(original, "t.ppath=Object.assign({},o.default.posix)");
    std::fs::write(vendor, adapted).map_err(|e| e.to_string())
}

/// The two indexers, installed once from npm as the lock file says, and found there ever after.
fn installed(node: &Path, at: &Path, folders: &[PathBuf], read: &[PathBuf]) -> Result<PathBuf, String> {
    let hash = Sha256::new().chain_update(MANIFEST).chain_update([0]).chain_update(LOCK).finalize();
    let digest: String = hash.iter().take(8).map(|b| format!("{b:02x}")).collect();
    let ready = at.join(format!("{digest}-ppath1"));
    if ready.join("environment.json").is_file() {
        return Ok(ready);
    }
    let npm = npm(node, folders, read).ok_or("npm is not installed")?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let making = at.join(format!("{}-{now}", std::process::id()));
    let made = (|| {
        std::fs::create_dir(&making).map_err(|e| e.to_string())?;
        std::fs::write(making.join("package.json"), MANIFEST).map_err(|e| e.to_string())?;
        std::fs::write(making.join("package-lock.json"), LOCK).map_err(|e| e.to_string())?;
        std::fs::write(making.join("windows_paths.cjs"), WINDOWS_PATHS).map_err(|e| e.to_string())?;
        let mut child = command(node, &making, folders);
        // from the person's own registry or mirror: the lock file says what each package must hold
        child.arg(npm).args(["ci", "--ignore-scripts", "--no-audit", "--no-fund", "--no-update-notifier", "--loglevel=error"]);
        let done = output(child, Duration::from_secs(600)).map_err(|e| e.to_string())?;
        if !done.status.success() {
            return Err(cause(&done));
        }
        prepare_python_paths(&making)?;
        std::fs::write(making.join("environment.json"), "[]").map_err(|e| e.to_string()) // last: it says the folder is whole
    })();
    if made.is_ok() && std::fs::rename(&making, &ready).is_ok() {
        return Ok(ready);
    }
    let _ = std::fs::remove_dir_all(&making); // this call's own folder; another program may have come first
    made.and_then(|()| if ready.join("environment.json").is_file() { Ok(ready) } else { Err("its folder could not be written".into()) })
}

/// The line of a program's output that says why it failed.
fn cause(done: &Output) -> String {
    let said = String::from_utf8_lossy(&done.stderr).into_owned() + &String::from_utf8_lossy(&done.stdout);
    let lines: Vec<&str> = said.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let why = lines.iter().rev().find(|l| { let l = l.to_lowercase(); l.contains("error") || l.contains("failed") }).or(lines.last());
    let why = why.copied().unwrap_or("no index");
    let missing = why.contains("os error 3") || why.contains("No such file or directory");
    let hint = if missing { "; a path its manifest names is not there (a path dependency or a workspace member)" } else { "" };
    why.chars().take(200).collect::<String>() + hint
}

/// A file of a Rust project that names a program cargo or rust-analyzer would start, or the address of a registry this
/// person may have signed in to, and that no setting turns off.
fn refused_by_its_file(root: &Path, read: &[PathBuf]) -> Option<String> {
    for dir in root.ancestors().take_while(|dir| read.iter().any(|r| dir.starts_with(r))) {
        for name in ["rust-project.json", ".rust-project.json"] {
            if dir.join(name).exists() {
                return Some(format!("{name} names a program"));
            }
        }
        for name in [".cargo/config.toml", ".cargo/config"] {
            let Ok(bytes) = std::fs::read(dir.join(name)) else { continue };
            let text = String::from_utf8_lossy(&bytes).to_lowercase();
            if ["credential", "include", "\\u", "\\x"].iter().any(|w| text.contains(w)) {
                return Some(format!("{name} names a program"));
            }
            if names_a_registry(&text) {
                return Some(format!("{name} names a registry; read it, then run: rust-analyzer scip ."));
            }
        }
    }
    None
}

/// Does a cargo configuration, in lower case, say where a registry is?
fn names_a_registry(text: &str) -> bool {
    text.contains("registries")
        || text.lines().any(|line| {
            let line: String = line.chars().filter(|c| !c.is_whitespace() && !matches!(c, '"' | '\'')).collect();
            ["[registry", "registry.", "registry={"].iter().any(|start| line.starts_with(start))
        })
}

/// The toolchain of the person, as rustup says it outside the project: the project's own file does not choose it.
fn toolchain(at: &Path, folders: &[PathBuf], read: &[PathBuf]) -> Option<String> {
    let mut asked = command(&program("rustup", folders, read)?, at, folders);
    asked.args(["show", "active-toolchain"]);
    let said = output(asked, GIT_WAIT).ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).into_owned());
    Some(said.as_deref().and_then(|s| s.split_whitespace().next()).unwrap_or("stable").to_owned())
}

/// rust-analyzer on a Rust project, its build scripts' command replaced by one that builds nothing: without them, no
/// macro is loaded either.
fn rust_reader(analyzer: &Path, root: &str, at: &Path, folders: &[PathBuf], read: &[PathBuf]) -> Result<Command, String> {
    let rustc = program("rustc", folders, read).map_or_else(|| "rustc".into(), |p| p.to_string_lossy().into_owned());
    let settings = at.join("rust-analyzer.json");
    let reads_only = serde_json::json!({ "cargo": { "buildScripts": { "overrideCommand": [rustc, "--version"] } }, "procMacro": { "enable": false } });
    std::fs::write(&settings, reads_only.to_string()).map_err(|e| e.to_string())?;
    let mut child = command(analyzer, Path::new(root), folders);
    child.args(["scip", "."]).arg("--config-path").arg(&settings);
    if let Some(name) = toolchain(at, folders, read) {
        child.env("RUSTUP_TOOLCHAIN", name);
    }
    child.env("RUSTC", "rustc").env("RUSTC_WRAPPER", "").env("RUSTC_WORKSPACE_WRAPPER", "");
    Ok(child)
}

/// Whether this version of rust-analyzer only reads: seen once, on a project of the SDK's own, then kept.
fn only_reads(analyzer: &Path, at: &Path, folders: &[PathBuf], read: &[PathBuf]) -> bool {
    let mut asked = command(analyzer, at, folders);
    asked.arg("--version");
    if let Some(name) = toolchain(at, folders, read) {
        asked.env("RUSTUP_TOOLCHAIN", name); // the version rustup would start on the project
    }
    let Some(said) = output(asked, GIT_WAIT).ok().filter(|o| o.status.success()) else { return false };
    let digest: String = Sha256::digest(&said.stdout).iter().take(8).map(|b| format!("{b:02x}")).collect();
    let seen = at.join(format!("rust-analyzer-{digest}"));
    if seen.is_file() {
        return true;
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let trial = at.join(format!("reads-{}-{now}", std::process::id()));
    let read_it = (|| -> Option<()> {
        std::fs::create_dir_all(trial.join("src")).ok()?;
        std::fs::write(trial.join("Cargo.toml"), "[package]\nname = \"reads\"\nversion = \"0.0.0\"\nedition = \"2021\"\n[workspace]\n").ok()?;
        std::fs::write(trial.join("src").join("main.rs"), "fn main() {}\n").ok()?;
        std::fs::write(trial.join("build.rs"), "fn main() { std::fs::write(\"built\", \"\").unwrap(); }\n").ok()?;
        let child = rust_reader(analyzer, &plain(&trial), at, folders, read).ok()?;
        let done = output(child, Duration::from_secs(600)).ok()?;
        (done.status.success() && trial.join(INDEX).is_file() && !trial.join("built").exists()).then_some(())
    })();
    let _ = std::fs::remove_dir_all(&trial); // this call's own folder
    read_it.is_some() && std::fs::write(seen, "").is_ok()
}

/// Writes `index.scip` at a code root of `project`, by the indexer of its language, which reads the code: nothing of
/// the project runs, neither its programs nor its build scripts nor its macros. `given`: this process's own Node.
pub fn index(root: &Path, project: &Path, language: &str, given: Option<&Path>) -> Result<(), String> {
    let not_started = |program: &str, why: &str| Err(format!("the indexer could not start ({why}); install it, or run: {program}"));
    let root = real(root).ok_or("the folder is not there")?;
    let read = [holder(&root), real(project).unwrap_or_else(|| root.clone())];
    for name in [INDEX, "index.scip.sum"] {
        if std::fs::symlink_metadata(root.join(name)).is_ok_and(|m| !m.is_file()) {
            return Err(format!("the indexer could not start ({name} is not a file)"));
        }
    }
    let folders = path_folders(&read);
    let at = indexers()?;
    let root_text = plain(&root);
    let child = if language == "rust" {
        if let Some(why) = refused_by_its_file(&root, &read) {
            return Err(format!("the indexer could not start ({why})"));
        }
        let Some(analyzer) = program("rust-analyzer", &folders, &read) else {
            return not_started("rust-analyzer scip .", "rust-analyzer is not installed");
        };
        if !only_reads(&analyzer, &at, &folders, &read) {
            return Err("the indexer could not start (this version of rust-analyzer may do more than read; update it: rustup update)".into());
        }
        rust_reader(&analyzer, &root_text, &at, &folders, &read)?
    } else {
        let by_hand = if language == "python" { "npx -y @sourcegraph/scip-python@0.6.6 index ." } else { "npx -y @sourcegraph/scip-typescript@0.4.0 index" };
        let Some(node) = node(given, &at, &folders, &read) else { return not_started(by_hand, "Node.js is not installed") };
        let tools = match installed(&node, &at, &folders, &read) {
            Ok(tools) => tools,
            Err(why) => return not_started(by_hand, &why),
        };
        let packages = tools.join("node_modules").join("@sourcegraph");
        // An empty PATH can search the working directory. Deny child processes even if
        // the indexer changes directory or resolves an interpreter by absolute path.
        let mut child = command(&node, &tools, std::slice::from_ref(&tools));
        child.args(["--experimental-permission", "--allow-fs-read=*"]);
        child.arg(format!("--allow-fs-write={}", plain(&root.join(INDEX))));
        let infer = language != "python" && !root.join("tsconfig.json").try_exists().map_err(|e| e.to_string())?;
        if infer {
            let config = root.join("tsconfig.json");
            if std::fs::symlink_metadata(&config).is_ok() {
                return Err("the indexer could not start (tsconfig.json is not a file)".into());
            }
            child.arg(format!("--allow-fs-write={}", plain(&config)));
        }
        if language == "python" {
            if cfg!(windows) {
                child.arg("--require").arg(tools.join("windows_paths.cjs"));
            }
            let name = root.file_name().map_or_else(|| "project".into(), |n| n.to_string_lossy().into_owned());
            child.arg(packages.join("scip-python").join("index.js")).args(["index", ".", "--project-version", "0", "--project-name", &name]);
            child.arg("--environment").arg(tools.join("environment.json"));
        } else {
            child.arg(packages.join("scip-typescript").join("dist").join("src").join("main.js")).arg("index");
            if infer {
                child.arg("--infer-tsconfig");
            }
        }
        child.arg("--cwd").arg(&root_text);
        child
    };
    match output(child, Duration::from_secs(6 * 3600)) {
        Err(e) => Err(format!("the indexer could not start ({e})")),
        Ok(done) if !done.status.success() || !root.join(INDEX).exists() => Err(format!("the indexer failed ({})", cause(&done))),
        Ok(_) => Ok(()),
    }
}

/// A path as the other programs of Windows read it: without the `\\?\` that `canonicalize` adds.
fn plain(path: &Path) -> String {
    let text = path.to_string_lossy().into_owned();
    match text.strip_prefix(r"\\?\") {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => rest.to_owned(),
        Some(rest) if rest.starts_with(r"UNC\") => format!(r"\\{}", &rest[4..]),
        _ => text,
    }
}
