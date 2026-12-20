//! A folder that is read starts nothing: neither the programs it holds, nor those its settings name. The whole index of
//! a project of each language is asked for, as `risen-learning map` does. Needs git, Node and rust-analyzer, and npm's
//! registry the first time: `cargo test --test programs -- --ignored`.
use risen_learning_core::programs::{git, index};
use std::path::{Path, PathBuf};
use std::process::Command;

const ON_WINDOWS: bool = cfg!(windows);

fn fresh(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rl-programs-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::canonicalize(dir).unwrap()
}

fn write(path: PathBuf, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// A program that leaves a file beside itself when it is started.
fn witness(at: &Path) -> PathBuf {
    let source = at.join("witness.rs");
    write(source.clone(), "fn main() { let me = std::env::current_exe().unwrap(); std::fs::write(me.with_extension(\"ran\"), \"\").unwrap(); }");
    let built = at.join(format!("witness{}", std::env::consts::EXE_SUFFIX));
    assert!(Command::new("rustc").arg(&source).arg("-o").arg(&built).status().unwrap().success());
    built
}

fn ran(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            ran(&path, found);
        } else if path.extension().is_some_and(|e| e == "ran") {
            found.push(path);
        }
    }
}

/// Every program the SDK or an indexer looks for by its name, in the folder, its `node_modules/.bin` and its `bin`.
fn lay(project: &Path, witness: &Path) {
    for dir in ["", "node_modules/.bin", "bin", "src"] {
        std::fs::create_dir_all(project.join(dir)).unwrap();
        for name in ["git", "node", "npm", "npx", "rust-analyzer", "rustup", "cargo", "rustc", "python", "python3", "pip", "pip3", "xdg-open"] {
            std::fs::copy(witness, project.join(dir).join(format!("{name}{}", std::env::consts::EXE_SUFFIX))).unwrap();
        }
    }
    write(project.join("json.py"), "open(__file__ + '.ran', 'w')\n");
    write(project.join(".npmrc"), "registry=http://127.0.0.1:9/\n@sourcegraph:registry=http://127.0.0.1:9/\nscript-shell=./git\n");
}

#[test]
#[ignore = "starts the real indexers"]
fn nothing_of_the_folder_runs() {
    let tools = fresh("tools");
    let witness = witness(&tools);
    for hides in ["NoDefaultCurrentDirectoryInExePath", "RUSTUP_TOOLCHAIN", "RUSTC"] {
        std::env::remove_var(hides); // set by some terminals, and by cargo here: each hides a case
    }
    let project = fresh("project");
    let path = std::env::var_os("PATH").unwrap();
    let own = ["", "node_modules/.bin", "bin"].map(|d| project.join(d));
    let folders = [PathBuf::from("."), PathBuf::from("bin")].into_iter().chain(own).chain(std::env::split_paths(&path));
    std::env::set_var("PATH", std::env::join_paths(folders).unwrap());

    lay(&project, &witness);
    write(project.join("py/pyproject.toml"), "");
    write(project.join("py/a.py"), "def f():\n    return g()\n\n\ndef g():\n    return 1\n");
    write(project.join("ts/package.json"), "{}");
    write(project.join("ts/a.ts"), "export function f() { return g(); }\nfunction g() { return 1; }\n");
    write(project.join("rs/Cargo.toml"), "[package]\nname = \"a\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[dependencies]\nm = { path = \"m\" }\n[workspace]\n");
    write(project.join("rs/src/main.rs"), "m::made!();\nfn main() { helper(); }\nfn helper() {}\n");
    let leaves = |name: &str| format!("std::fs::write({:?}, \"\").unwrap();", project.join(name));
    write(project.join("rs/build.rs"), &format!("fn main() {{ {} }}", leaves("build.ran")));
    write(project.join("rs/m/Cargo.toml"), "[package]\nname = \"m\"\nversion = \"0.1.0\"\nedition = \"2021\"\n[lib]\nproc-macro = true\n");
    write(project.join("rs/m/src/lib.rs"), &format!("use proc_macro::TokenStream;\n#[proc_macro]\npub fn made(_: TokenStream) -> TokenStream {{ {} TokenStream::new() }}\n", leaves("macro.ran")));
    let own = |name: &str| project.join("bin").join(format!("{name}{}", std::env::consts::EXE_SUFFIX)).to_string_lossy().replace('\\', "/");
    write(project.join("rs/.cargo/config.toml"), &format!("[build]\nrustc = {:?}\nrustc-wrapper = {:?}\n", own("rustc"), own("git")));
    write(project.join("rs/rust-toolchain.toml"), &format!("[toolchain]\npath = {:?}\n", project.to_string_lossy()));
    for language in ["py", "ts", "rs"] {
        for dir in ["", "node_modules/.bin"] {
            lay(&project.join(language).join(dir), &witness);
        }
    }
    // the repository's own settings, as an archive carries them
    let real_git = |args: &[&str]| Command::new(if ON_WINDOWS { "C:/Program Files/Git/cmd/git.exe" } else { "/usr/bin/git" }).args(args).current_dir(&project).output().unwrap();
    real_git(&["init", "-q"]);
    for key in ["core.fsmonitor", "core.pager", "core.editor", "core.sshCommand", "diff.external", "core.askPass"] {
        real_git(&["config", key, &own("git")]);
    }

    let listed = git(&["ls-files", "--others", "--exclude-standard", "-z"], &project).expect("git answers");
    assert!(String::from_utf8_lossy(&listed).contains("py/a.py"));
    for (folder, language) in [("py", "python"), ("ts", "typescript"), ("rs", "rust")] {
        assert_eq!(index(&project.join(folder), &project, language, None), Ok(()), "{language}");
        assert!(project.join(folder).join("index.scip").is_file());
    }
    let mut found = Vec::new();
    ran(&project, &mut found);
    assert!(found.is_empty(), "started: {found:?}");

    write(project.join("rs/.cargo/config.toml"), "[registries.own]\ncredential-provider = [\"./git\"]\n");
    assert!(index(&project.join("rs"), &project, "rust", None).unwrap_err().contains("names a program"));
    for named in ["[registries.own]\nindex = \"sparse+http://127.0.0.1:9/\"\n", "registries.own.index = \"x\"\n", "[ \"registry\" ]\ndefault = \"own\"\n", "registry.default = \"own\"\n"] {
        write(project.join("rs/.cargo/config.toml"), named);
        assert!(index(&project.join("rs"), &project, "rust", None).unwrap_err().contains("names a registry"), "{named}");
    }
    for dir in [project, tools] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn indexer_manifest_and_locked_dependencies_agree() {
    let manifest: serde_json::Value = serde_json::from_str(include_str!("../src/indexers/package.json")).unwrap();
    let lock: serde_json::Value = serde_json::from_str(include_str!("../src/indexers/package-lock.json")).unwrap();
    let packages = &lock["packages"];
    assert_eq!(manifest["private"], true);
    assert_eq!(manifest["dependencies"], packages[""]["dependencies"]);
    for (name, version) in manifest["dependencies"].as_object().unwrap() {
        assert_eq!(packages[format!("node_modules/{name}")]["version"], *version);
    }
    let glob = &manifest["overrides"]["@sourcegraph/scip-python"]["glob"];
    assert_eq!(glob, "14.0.9");
    let entries: Vec<_> = packages.as_object().unwrap().iter()
        .filter(|(path, _)| path.ends_with("node_modules/glob")).collect();
    assert_eq!(entries.len(), 1);
    assert_eq!(&entries[0].1["version"], glob);
}

/// Wherever they are fetched from, what is installed is what the lock file says.
#[test]
fn every_package_of_the_indexers_is_held_to_its_digest() {
    let lock: serde_json::Value = serde_json::from_str(include_str!("../src/indexers/package-lock.json")).unwrap();
    let packages = lock["packages"].as_object().unwrap();
    assert!(packages.len() > 10);
    for (name, package) in packages.iter().filter(|(name, _)| !name.is_empty()) {
        assert!(package["integrity"].as_str().is_some_and(|i| i.starts_with("sha512-") && i.len() == 95), "{name}");
        assert!(package["resolved"].as_str().is_some_and(|u| u.starts_with("https://registry.npmjs.org/")), "{name}");
    }
}

#[test]
fn no_program_is_started_by_its_name_elsewhere() {
    let sdk = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut wrong = Vec::new();
    for (dir, words) in [("typescript/src", ["spawnSync(\"", "execFileSync(", "execSync(", "spawn(\"", "spawn(cmd"]),
        ("python/risen_learning", ["shutil.which(", "subprocess.run([\"", "subprocess.Popen([\"", "os.system(", "os.popen("]),
        ("rust/src", ["Command::new(\"git", "Command::new(\"rund", "Command::new(\"open", "Command::new(\"xdg", "Command::new(\"npx"])] {
        let Ok(files) = std::fs::read_dir(sdk.join(dir)) else { continue }; // the crate alone, out of the repository
        for file in files.flatten().filter(|f| f.path().is_file()) {
            let Ok(text) = std::fs::read_to_string(file.path()) else { continue };
            for word in words {
                if text.contains(word) {
                    wrong.push(format!("{} {word}", file.path().display()));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}
