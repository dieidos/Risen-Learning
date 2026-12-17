//! Run all four examples in order. Only the two explicit handoff modes exchange work.
use ring::rand::{SecureRandom, SystemRandom};
use std::io;
use std::path::Path;
use std::process::{Command, ExitCode};
use std::{env, fs};

fn run(example: &str, args: &[String], cwd: &Path) -> io::Result<bool> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let mut cmd = Command::new(env!("CARGO"));
    cmd.args(["run", "--quiet", "--locked", "--manifest-path"])
        .arg(manifest)
        .args([
            "--features",
            "secure-store,observe",
            "--example",
            example,
            "--",
        ])
        .args(args)
        .current_dir(cwd);
    let mut flags = env::var("CARGO_ENCODED_RUSTFLAGS").unwrap_or_else(|_| {
        env::var("RUSTFLAGS")
            .unwrap_or_default()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join("\x1f")
    });
    if !flags.contains("instrument-coverage") {
        if !flags.is_empty() {
            flags.push('\x1f');
        }
        flags.push_str("-C\x1finstrument-coverage");
    }
    cmd.env("CARGO_ENCODED_RUSTFLAGS", flags);
    if env::var_os("LLVM_PROFILE_FILE").is_none() {
        cmd.env("LLVM_PROFILE_FILE", if cfg!(windows) { "NUL" } else { "/dev/null" });
    }
    Ok(cmd.status()?.success())
}

fn reader(name: &str, example: &str, args: &[String]) -> io::Result<bool> {
    let receipt = format!("{name}-receipt.json");
    if !fs::symlink_metadata(&receipt)?.is_file() {
        return Err(io::Error::other("expected a receipt from agent-a"));
    }
    let mut bytes = [0; 16];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| io::Error::other("no randomness"))?;
    let dir = env::temp_dir().join(format!("risen-reader-{:032x}", u128::from_le_bytes(bytes)));
    let builder = fs::DirBuilder::new();
    #[cfg(unix)]
    let mut builder = builder;
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(&dir)?;
    let target = dir.join(&receipt);
    let result = fs::copy(&receipt, &target).and_then(|_| run(example, args, &dir));
    if target.exists() {
        fs::remove_file(target)?;
    }
    fs::remove_dir(dir)?;
    result
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args().skip(1).collect();
    let mode = match args.as_slice() {
        [] => "single run",
        [flag, role] if flag == "--handoff" && matches!(role.as_str(), "agent-a" | "agent-b") => {
            role
        }
        _ => {
            eprintln!("cargo run --example hello [-- --handoff agent-a|agent-b]");
            return ExitCode::from(2);
        }
    };
    println!("Blackboard | {mode} | Uses the online engine and demo data.");
    let mut results = Vec::new();
    for (name, example) in [
        ("shop", "hello_dev_shop"),
        ("accounts", "hello_dev_accounts"),
        ("iris", "hello_dts_iris"),
        ("har", "hello_dts_har"),
    ] {
        println!("\n--- {name} ---");
        let done = if mode == "agent-b" && matches!(name, "iris" | "har") {
            reader(name, example, &args)
        } else {
            run(example, &args, Path::new("."))
        };
        let success = done.unwrap_or_else(|error| {
            eprintln!("{error}");
            false
        });
        results.push((name, success));
    }
    let passed = results.iter().filter(|(_, ok)| *ok).count();
    println!("Blackboard | {mode} | {passed}/4 passed");
    for (name, ok) in results {
        println!("{name}: {}", if ok { "OK" } else { "FAILED" });
    }
    if passed == 4 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
