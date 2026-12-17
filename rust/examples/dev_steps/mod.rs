//! The scene of the developer Hello Worlds (`hello_dev_world.rs`, `hello_dev_shop.rs`, `hello_dev_accounts.rs`), as
//! the Python `dev_steps.py`: how a step, a floor and what you write print, a first program under a fresh git root, the
//! code's index written by hand, and the steps the three share (`world.rs`). No stand-in here, and no secure store:
//! run by hand (`RUSTFLAGS="-C instrument-coverage" cargo run --example hello_dev_shop --features secure-store,observe`), a developer Hello World goes through the real
//! door (`door_steps`). Under the tests alone, `tests/hello_dev_*.rs` build a `Way` on the stand-in door of
//! `tests/hello_common` and install its Wall (`stand_in_wall`).
#![allow(dead_code)] // each journey uses what it needs

pub mod snippets;
pub mod world;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use risen_learning::ideas::Choice;
use risen_learning::Board;
use serde_json::Value;

pub use super::door_steps::Way;

// ── the steps ────────────────────────────────────────────────────────────────────────────────────────────────────────

/// The steps held so far: each one's checks pass, or the journey stops there and says which.
pub struct Journey {
    held: usize,
    not_played: usize,
    code: &'static [(&'static str, &'static str)],
    calls: usize,
}

/// The floors shown: `HELLO_FLOOR=8` (or `3,5`), since `cargo test` takes no `--floor`. Every step still runs and is
/// checked; only what is printed changes. A display setting: it opens nothing. Unset, the three scenes alone are
/// printed — a duplicate, a contradiction, a new call that waits for a person (/12); `HELLO_FLOOR=team`
/// prints the whole journey.
fn shown_floors() -> Vec<String> {
    std::env::var("HELLO_FLOOR").map(|v| v.split(',').map(str::to_owned).collect()).unwrap_or_default()
}

thread_local!(static SHOWING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
thread_local!(static FLOOR_SHOWING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

/// One of the three scenes begins: printed by default, whatever its floor; until its step ends.
pub fn scene() {
    if shown_floors().is_empty() {
        SHOWING.with(|s| s.set(true));
    }
}

fn scene_over() {
    SHOWING.with(|s| s.set(FLOOR_SHOWING.with(|f| f.get())));
}

/// Print, unless this floor is not shown.
pub fn say(line: &str) {
    if SHOWING.with(|s| s.get()) {
        println!("{line}");
    }
}

fn said(panic: &(dyn std::any::Any + Send)) -> String {
    panic.downcast_ref::<String>().cloned().or_else(|| panic.downcast_ref::<&str>().map(|s| (*s).to_owned())).unwrap_or_default()
}

impl Journey {
    pub fn new(title: &str) -> Self {
        if let Some(bad) = shown_floors().iter().find(|f| !["3", "5", "8", "team"].contains(&f.as_str())) {
            panic!("HELLO_FLOOR takes 3, 5, 8, team, not {bad}");
        }
        println!("{title}");
        Journey { held: 0, not_played: 0, code: &[], calls: 0 }
    }
    /// What you write for each step (by its title), printed before what it gives.
    pub fn code(mut self, code: &'static [(&'static str, &'static str)]) -> Self {
        self.code = code;
        self
    }
    pub fn floor(&self, name: &str) {
        let floors = shown_floors();
        let tag = match name.split(' ').nth(1) {
            Some("+") => "team",
            Some(n) => n,
            None => "",
        };
        let shown = floors.iter().any(|f| f == "team" || f == tag);
        FLOOR_SHOWING.with(|f| f.set(shown));
        SHOWING.with(|s| s.set(shown));
        say(&format!("\n{name}"));
    }
    pub fn step(&mut self, title: &str, body: impl FnOnce()) {
        if let Some((_, code)) = self.code.iter().find(|(prefix, _)| title.starts_with(prefix)) {
            for line in code.lines() {
                say(&format!("    │ {line}"));
            }
        }
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(body)) {
            Ok(()) => {
                let notes = NOTES.with(|n| n.take());
                if notes.is_empty() {
                    self.held += 1;
                    say(&format!("  ✔ {title}"));
                } else {
                    // a part of it is not played: no ✔
                    self.not_played += 1;
                    say(&format!("  ⏸ {title}"));
                    for note in notes {
                        say(&format!("      not played: {note}"));
                    }
                }
                scene_over();
            }
            Err(panic) => {
                println!("  ✘ {title}\n      {}", said(panic.as_ref()));
                std::panic::resume_unwind(panic);
            }
        }
    }
    /// Before anything is sent: what goes out, where, and how many calls.
    pub fn tell(&mut self, way: &Way, sent: &str, calls: usize) {
        self.calls = calls;
        super::door_steps::tell(way, sent, calls);
    }
    /// The last lines: the steps held, the calls made (never more than announced), and what this run does not prove.
    pub fn end(&self, way: &Way, name: &str) {
        let floors = shown_floors();
        let shown = if floors.is_empty() {
            " (three scenes)".to_owned()
        } else if floors.iter().any(|f| f == "team") {
            String::new()
        } else {
            format!(" (shown: floor {}; HELLO_FLOOR=team for the whole journey)", floors.join(", "))
        };
        let waited = if self.not_played == 0 { String::new() } else { format!(" {} not played.", self.not_played) };
        println!("\n{} steps, all held{shown}.{waited} {name}", self.held);
        if way.stand_in {
            let made = way.asked.lock().unwrap().len();
            assert!(made <= self.calls, "{made} calls made, {} announced", self.calls);
            println!("Not proven here: the engine's words (the stand-in's), the code's index (written by hand, as a SCIP indexer writes it),\nthe plugin carrying pending decisions to your AI tool, a who= that is declared, not authenticated.");
        } else {
            println!("At most {} calls through the door, 0 credits.", self.calls);
            println!("Not proven here: human approval, the code's index\n(written by hand, as a SCIP indexer writes it), a who= that is declared, not authenticated.");
        }
    }
}

/// A fresh folder under the temporary one.
pub fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rl-hello-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

// ── the code's index, written by hand as `rust-analyzer scip` writes it (as `tests/code.rs`) ─────────────────────────

fn field(number: u8, bytes: &[u8]) -> Vec<u8> {
    let mut out = vec![number << 3 | 2];
    let mut n = bytes.len();
    while n > 127 {
        out.push(n as u8 & 0x7f | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
    out.extend(bytes);
    out
}

/// `index.scip` of crate `krate` at `root`: each of `defined` (its first line; it spans three), and each call of
/// `called` (the line it is written on, inside the function that calls it). `main` is the program's entry.
pub fn index(root: &Path, krate: &str, defined: &[(u8, &str)], called: &[(u8, &str)]) {
    let occurrence = |line: u8, name: &str, end: Option<u8>| {
        let mut o = field(1, &[line, 4, 9]);
        o.extend(field(2, format!("rust-analyzer cargo {krate} 0.1.0 {name}().").as_bytes()));
        if let Some(end) = end {
            o.extend([3 << 3, 1]);
            o.extend(field(7, &[line, 0, end, 1]));
        }
        field(2, &o)
    };
    let mut document = field(1, b"src/main.rs");
    for &(line, name) in defined {
        document.extend(occurrence(line, name, Some(line + 2)));
    }
    for &(line, name) in called {
        document.extend(occurrence(line, name, None));
    }
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("src/main.rs"), "fn main() {
}
").unwrap(); // the code first: an index older than it is read as nothing
    let mut out = field(1, &field(2, &field(1, b"rust-analyzer")));
    out.extend(field(2, &document));
    std::fs::write(root.join("index.scip"), out).unwrap();
}

/// `index.scip` of a shop of crate `krate` where `main` calls `total`, which calls `add`; `old` calls `older`, and
/// nothing calls `old`.
pub fn shop(root: &Path, krate: &str) {
    index(root, krate, &[(0, "main"), (3, "total"), (6, "add"), (9, "old"), (12, "older")], &[(1, "total"), (4, "add"), (10, "older")]);
}

// ── the team's door ──────────────────────────────────────────────────────────────────────────────────────────────────

thread_local!(static NOTES: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) });

/// How the team's door answers, under the tests alone (`hello_common::wall`). Never set on the real door.
static WALL: OnceLock<fn(&Value, &Value, bool) -> Result<Value, String>> = OnceLock::new();

/// Under the tests alone: the stand-in Wall answers the team's door.
pub fn stand_in_wall(wall: fn(&Value, &Value, bool) -> Result<Value, String>) {
    let _ = WALL.set(wall);
}

/// What a person decided at each point, on the Wall, as the team's door reads it; under the tests alone.
#[derive(Clone, Default)]
pub struct TeamDoor {
    pub decided: Arc<Mutex<Value>>,
    pub fail: bool,
}

impl TeamDoor {
    pub fn new(decided: Value) -> Self {
        TeamDoor { decided: Arc::new(Mutex::new(decided)), fail: false }
    }
    pub fn failing() -> Self {
        TeamDoor { fail: true, ..TeamDoor::default() }
    }
    pub fn door(&self) -> impl Fn(&Value) -> Result<Value, String> + Send + Sync + 'static {
        let (decided, fail) = (self.decided.clone(), self.fail);
        let wall = *WALL.get().expect("the team's door is the stand-in's, under the tests alone");
        move |request: &Value| wall(&decided.lock().unwrap(), request, fail)
    }
}

// ── the developer Hello Worlds: how a scene prints, a first program run under a fresh git root ────────────────────────

/// What your team says, as risen-learning.com says it.
pub fn heard(line: &str) {
    say(&format!("\n  {line}"));
}

/// What the SDK printed, as it printed it.
pub fn shows<S: AsRef<str>>(lines: impl IntoIterator<Item = S>) {
    for line in lines {
        for part in line.as_ref().lines() {
            say(&format!("      {part}"));
        }
    }
}

/// `head`, then each of `lines` indented by two spaces: the shape of most scenes.
pub fn under<S: AsRef<str>>(head: &str, lines: impl IntoIterator<Item = S>) -> Vec<String> {
    std::iter::once(head.to_owned()).chain(lines.into_iter().map(|l| format!("  {}", l.as_ref()))).collect()
}

/// The lines of `text` from the one starting with `first`, up to the one starting with `until`.
pub fn block(text: &str, first: &str, until: Option<&str>) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.iter().position(|l| l.starts_with(first)).unwrap_or_else(|| panic!("no line {first:?} in:\n{text}"));
    let end = until
        .and_then(|u| lines.iter().enumerate().position(|(i, l)| i > start && l.starts_with(u)))
        .unwrap_or(lines.len());
    lines[start..end].iter().map(|l| (*l).to_owned()).collect()
}

/// The lines of `text` that start, once trimmed, with one of `starts`.
pub fn lines_of(text: &str, starts: &[&str]) -> Vec<String> {
    text.lines().map(str::trim).filter(|l| starts.iter().any(|s| l.starts_with(s))).map(str::to_owned).collect()
}

/// The call, or the words of its panic (a function under approval that is blocked panics `held: …`), without the panic
/// hook's noise.
pub fn quietly<R>(run: impl FnOnce() -> R) -> Result<R, String> {
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run));
    std::panic::set_hook(hook);
    out.map_err(|p| p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| (*s).to_owned())).unwrap_or_default())
}

/// Why a call under approval did not run: `held: pay does not run for agent-a: <why>` → `<why>`.
pub fn why_held(said: &str) -> String {
    said.splitn(3, ": ").last().unwrap_or(said).to_owned()
}

pub fn natures(choices: &[Choice]) -> Vec<&str> {
    choices.iter().map(|c| c.nature.as_str()).collect()
}

/// The Choices of this Board that wait for a person.
pub fn waiting(board: &Board) -> Vec<Choice> {
    board.found().into_iter().filter(|c| c.replay.is_none()).collect()
}

/// A function that can fail: a wrapped one gives back the same `Err`.
pub fn parsed(text: String) -> Result<i64, std::num::ParseIntError> {
    text.parse()
}

/// A newcomer's first program, run alone in `src/<folder>` of a fresh git repository, on a thread of its own: the
/// repository, and what the program said.
pub fn first_run(folder: &str, program: impl FnOnce() -> String + Send + 'static) -> (PathBuf, String) {
    let repo = temp(&format!("dev-{folder}"));
    assert!(std::process::Command::new("git").args(["init", "-q"]).current_dir(&repo).status().unwrap().success());
    let deep = repo.join("src").join(folder);
    std::fs::create_dir_all(&deep).unwrap();
    let back = std::env::current_dir().unwrap(); // the folder the test started in: coverage writes its counts there
    std::env::set_current_dir(&deep).unwrap();
    let said = std::thread::spawn(program).join().unwrap();
    std::env::set_current_dir(back).unwrap();
    (repo, said)
}

/// What `.risen-learning/` holds at `repo`'s root, and whether any of `values` was written there.
pub fn kept(repo: &Path, folder: &str, values: &[&str]) -> Vec<String> {
    let kept = repo.join(".risen-learning");
    assert!(kept.join("salt").is_file() && !repo.join("src").join(folder).join(".risen-learning").exists());
    let written: String = std::fs::read_dir(&kept).unwrap().flatten().filter(|e| e.path().is_file())
        .map(|e| String::from_utf8_lossy(&std::fs::read(e.path()).unwrap()).into_owned()).collect();
    assert!(!values.iter().any(|v| written.contains(v)), "a value was written");
    let mut names: Vec<String> = std::fs::read_dir(&kept).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

/// The lines an agent wrote in `source` (between `// agent: begin` and `// agent: end`): what nobody had to read.
pub fn agent_lines(source: &str) -> usize {
    let mut inside = false;
    let mut count = 0;
    for line in source.lines().map(str::trim) {
        if line == "// agent: begin" {
            inside = true;
        } else if line == "// agent: end" {
            inside = false;
        } else if inside && !line.is_empty() {
            count += 1;
        }
    }
    count
}
