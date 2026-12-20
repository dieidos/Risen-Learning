//! `risen-learning map`: the Map of a project folder, in one command (to 178).
//!
//! ```text
//! risen-learning map [folder]                 its code, the doors proposed, the Map, the replay, the Choices that wait
//! risen-learning map simulate [folder]        the replay alone: duplicate, contradiction, silo, then what is new
//! risen-learning map anticipate --without X   the last run's trials without X (or --only X): nothing is written
//! risen-learning map --accept [FOLDER/]       the doors proposed become doors: all, or a folder's
//! risen-learning map --refuse DOOR …          never proposed again (FOLDER/ refuses a whole folder)
//! risen-learning map --save                   what is seen now becomes the committed Map: the one way
//! ```
//!
//! Every repository the folder holds, whatever its language, and nothing git ignores. Nothing of the code runs: an index
//! missing or older than the code is written first, by its indexer. The core computes the Map here; with a sign-in kept,
//! the engine is asked as `map.simulate` asks it. Exit code: 0 everything holds, 1 a rule broken,
//! 2 a Choice waits for a person, 3 the code could not be read.

use std::collections::BTreeSet;
use std::io::{Error, Result};
use std::path::{Path, PathBuf};

use risen_learning_core::map::Facts;
use risen_learning_core::{presentation, programs, Ledger, Salt};

use crate::code::{self, name_of};
use crate::code_roots::{real, shown, survey, Root};
use crate::ideas::{self, invalid, read_file, Board, TeamMap, LAST_RUN};
use crate::map_lines::map_lines;
use crate::mapping::{anticipate_on, Simulation};

type Say<'a> = &'a mut dyn FnMut(&str);

/// Beyond this many doors proposed, they are said by folder (all of them with `--list`).
const SHOWN: usize = 20;
/// Where a person decides the Choices that wait: the AI tool, never the terminal.
const DECIDE: &str = "Decide them in your AI tool, with the dieidos plugin: https://dieidos.io/install";
/// How a refusal is kept in the doors file: a comment, so that nothing reads it as a door.
const REFUSED: &str = "# not a door:";

/// What a person asked of `risen-learning map`.
#[derive(Default)]
pub struct Asked {
    /// The doors proposed become doors: all of them when empty, else those of these folders.
    pub accept: Option<Vec<String>>,
    pub refuse: Vec<String>,
    pub save: bool,
    pub list: bool,
    /// Down to each function nothing reaches.
    pub each_function: bool,
    /// `map simulate`: the replay alone.
    pub replay_only: bool,
}

pub(crate) fn counted_as(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}

fn counted((functions, modules): (usize, usize)) -> String {
    format!("{}, {}", counted_as(functions, "function"), counted_as(modules, "module"))
}

/// The command a person types to write `index.scip` at a root by hand.
fn indexer((root, language): &Root) -> String {
    match *language {
        "python" => format!("npx -y @sourcegraph/scip-python@0.6.6 index . --project-name {}", name_of(root)),
        "rust" => "rust-analyzer scip .".to_owned(),
        _ => format!("npx -y @sourcegraph/scip-typescript@0.4.0 index{}", if root.join("tsconfig.json").exists() { "" } else { " --infer-tsconfig" }),
    }
}

/// Reads each root, its index written first when it must be; how many could not be read.
fn read_roots(project: &Path, roots: &[Root], say: Say) -> usize {
    let mut unread = 0;
    for root in roots {
        let (folder, language) = root;
        let alone = std::slice::from_ref(folder);
        let mut got = code::source(folder, alone);
        if got.is_err() {
            let name = name_of(folder);
            say(&format!("  indexing {name} ({language}) …"));
            match programs::index(folder, project, language, None) {
                Ok(()) => code::write_sum(folder), // the index is judged by what the files hold
                Err(why) => say(&format!("  {name}: {why}")),
            }
            got = code::source(folder, alone);
        }
        say(&format!("  {} ({language}): {}", shown(project, folder), got.as_ref().err().map_or("read", String::as_str)));
        if got.is_err() {
            unread += 1;
            say(&format!("    to index it: {}", indexer(root)));
        }
    }
    unread
}

// ------------------------------------------------------------------------------------- the doors

/// The doors the code proposes, `(key, why)`, from every root that could be read.
fn proposals(roots: &[PathBuf]) -> Vec<(String, &'static str)> {
    roots
        .iter()
        .filter_map(|root| code::source(root, roots).ok())
        .flat_map(|(index, source)| risen_learning_core::code::proposed(&index, &source).unwrap_or_default())
        .collect()
}

/// Every key already answered in the doors file: a door, or a refusal kept as a comment.
fn answered(file: &Path) -> BTreeSet<String> {
    let text = code::read_bounded(file, code::DOORS_BYTES).unwrap_or_default();
    let text = String::from_utf8_lossy(&text);
    let refused = text.split('\n').filter_map(|line| line.split_once(REFUSED)).map(|(_, key)| key.trim().to_owned());
    code::door_lines(&text).into_iter().chain(refused).collect()
}

/// Whether a proposed door is already answered: itself, or a folder answered whole (`folder/`).
fn settled<'a>(key: &str, mut known: impl Iterator<Item = &'a String>) -> bool {
    known.any(|k| k == key || (k.ends_with('/') && key.starts_with(k.as_str())))
}

/// The folder of a door's key (`folder/file:function`, or a Rust path `crate::module::function`).
fn folder_of(key: &str) -> String {
    let path = match key.rsplit_once("::") {
        Some((path, _)) => path.replace("::", "/"),
        None => key.split(':').next().unwrap_or(key).to_owned(),
    };
    path.rsplit_once('/').map_or_else(|| "./".to_owned(), |(folder, _)| format!("{folder}/"))
}

/// Writes the person's answers to the doors file: accepted keys as doors, refused ones as comments.
fn answer(file: &Path, accepted: &[String], refused: &[String]) -> Result<()> {
    if accepted.is_empty() && refused.is_empty() {
        return Ok(());
    }
    std::fs::create_dir_all(file.parent().unwrap_or(file))?;
    let mut text = if file.exists() { std::fs::read_to_string(file)?.replace("\r\n", "\n") } else { String::new() };
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    for line in accepted.iter().cloned().chain(refused.iter().map(|key| format!("{REFUSED} {key}"))) {
        text += &format!("{line}\n");
    }
    std::fs::write(file, text)
}

/// The doors proposed, once the person's answers are written; said, unless the replay alone is asked.
fn doors(project: &Path, roots: &[PathBuf], asked: &Asked, say: Say) -> Result<()> {
    let file = project.join(".risen-learning").join(code::DOORS);
    let known = answered(&file);
    let mut offered = proposals(roots);
    offered.retain(|(key, _)| !settled(key, known.iter()));
    if !asked.refuse.is_empty() {
        let new: Vec<String> = asked.refuse.iter().filter(|key| !known.contains(*key)).cloned().collect();
        answer(&file, &[], &new)?;
        offered.retain(|(key, _)| !settled(key, asked.refuse.iter()));
    }
    if let Some(accept) = &asked.accept {
        let taken: Vec<String> =
            offered.iter().map(|(key, _)| key.clone()).filter(|key| accept.is_empty() || settled(key, accept.iter())).collect();
        answer(&file, &taken, &[])?;
        offered.retain(|(key, _)| !taken.contains(key));
    }
    if offered.is_empty() || asked.replay_only {
        return Ok(());
    }
    let mut folders = std::collections::BTreeMap::<String, usize>::new();
    for (key, _) in &offered {
        *folders.entry(folder_of(key)).or_default() += 1;
    }
    say(&format!(
        "Doors proposed from the code: {}, in {} (accept with --accept [FOLDER/], refuse with --refuse DOOR or FOLDER/)",
        offered.len(),
        counted_as(folders.len(), "folder")
    ));
    if asked.list || offered.len() <= SHOWN {
        offered.iter().for_each(|(key, why)| say(&format!("  {key}  ({why})")));
        return Ok(());
    }
    let mut ranked: Vec<(String, usize)> = folders.into_iter().collect();
    ranked.sort_by_key(|(_, n)| std::cmp::Reverse(*n)); // a stable sort: by name within a count
    ranked.iter().take(SHOWN).for_each(|(folder, n)| say(&format!("  {folder}  {n}")));
    if ranked.len() > SHOWN {
        say(&format!("  … and {}", counted_as(ranked.len() - SHOWN, "more folder")));
    }
    say("  (each door: --list)");
    Ok(())
}

// ------------------------------------------------------------------------------------- the last run and the size

/// Functions the code holds, and modules: one a door, or one in all when no door is named.
fn size(drawn: &TeamMap, board: &Board) -> (usize, usize) {
    let doors = Facts::from_json(&drawn.facts).ok().and_then(|f| f.code).map_or(0, |c| c.doors.len());
    let functions = board.functions();
    (functions, doors.max(usize::from(functions > 0)))
}

/// The size of the committed Map, a count for this screen only: unreadable, it is not shown.
fn size_before(file: &Path) -> Option<(usize, usize)> {
    let text = std::fs::read_to_string(file).ok()?;
    let mut two = text.split_whitespace().map(|n| n.parse().ok());
    Some((two.next()??, two.next()??))
}

/// A run is kept under the Map's salt, and stays here, out of git, when the Map's files go: without that salt, its
/// fingerprints match nothing a new one would give.
fn own_run(dir: &Path) -> Result<()> {
    ideas::check_complete(dir)?;
    if dir.join(LAST_RUN).is_file() && !dir.join("salt").exists() {
        return Err(invalid("CONTEXT_MALFORMED".to_owned()));
    }
    Ok(())
}

/// The last run, read back: in words, what was read.
fn last_run(board: &Board) -> Result<String> {
    if !board.read_run()? {
        return Ok("  Trials: none kept here; run your tests with use_map() in them to replay them.".to_owned());
    }
    let note = if board.unknown_verdicts(None) { " Verdicts unknown. Run the tests again before asking for advice." } else { "" };
    Ok(format!("  Trials: the run of {}{note}", when(&board.dir().join(LAST_RUN))))
}

/// When a file was written: the day and the minute, in UTC.
fn when(file: &Path) -> String {
    let at = std::fs::metadata(file).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
    said_at(at.map_or(0, |d| d.as_secs()))
}

/// Seconds since 1970 as a date: the civil calendar, its years counted from March.
fn said_at(seconds: u64) -> String {
    let (days, minutes) = (seconds / 86400 + 719_468, seconds / 60 % 1440);
    let (era, of_era) = (days / 146_097, days % 146_097);
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let from_march = (5 * of_year + 2) / 153;
    let (day, month) = (of_year - (153 * from_march + 2) / 5 + 1, if from_march < 10 { from_march + 3 } else { from_march - 9 });
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02} {:02}:{:02} UTC", minutes / 60, minutes % 60)
}

// ------------------------------------------------------------------------------------- a git merge

/// Joins the two sides of a merge in conflict on `map.json` and writes the Map: how many results each side changed in its
/// own way, or None when git holds no such conflict. The marked file itself is not read, and the last run is left out: it
/// was made before the merge.
fn join(project: &Path, dir: &Path, text: &str) -> Result<Option<u64>> {
    let salt = ideas::salt_of(project)?;
    let refused = |name: &str| invalid(name.to_owned());
    let ledger = Ledger::new(Salt::from_hex(&salt).map_err(|r| refused(r.name()))?);
    let side = |stage: u8| programs::git(&["show", &format!(":{stage}:./map.json")], dir).map(|b| String::from_utf8_lossy(&b).into_owned());
    let (base, Some(left), Some(right)) = (side(1).unwrap_or_else(|| "{}".to_owned()), side(2), side(3)) else { return Ok(None) };
    for side in [&base, &left, &right] {
        serde_json::from_str::<serde_json::Value>(side).map_err(|_| refused("MAP_MALFORMED"))?;
        ideas::check_salt(&ledger, Some(side))?;
    }
    let joined = presentation::prepare("join", &format!("[{base},{left},{right}]")).ok_or_else(|| refused("MAP_MALFORMED"))?;
    let (map, apart): (String, u64) = serde_json::from_str(&joined).map_err(|_| refused("MAP_MALFORMED"))?;
    let known = Facts::from_json(&map).map_err(|r| refused(r.name()))?;
    let facts = ledger.committed(&known, None).map_err(|r| refused(r.name()))?;
    let lines = risen_learning_core::map_file(&facts).map_err(|r| refused(r.name()))?;
    ideas::ignore_local(dir)?;
    ideas::write_map(dir, &salt, Some(text), &facts.to_json(), &lines)?;
    Ok(Some(apart))
}

/// What `map --save` says in a git merge: both Maps are joined, and what each side changed in its own way. Nothing of the
/// code is read and no run is used.
fn joined(apart: u64, say: Say) -> i32 {
    say("Joined both sides of the merge. Saved to .risen-learning/.");
    if apart > 0 {
        say(&format!(
            "Both sides changed {}, each in its own way: neither is accepted. Check that the merged code gives the one you want.",
            counted_as(usize::try_from(apart).unwrap_or(usize::MAX), "result")
        ));
    }
    say("Run your tests again, then risen-learning map simulate, before you commit the merge.");
    i32::from(apart > 0)
}

// ------------------------------------------------------------------------------------- the command

/// What is seen now becomes the committed Map; its exit code.
fn saved(board: &Board, drawn: &TeamMap, replayed: &Simulation, say: Say) -> Result<i32> {
    if let Err(refused) = board.save_map() {
        if !refused.to_string().ends_with("BYPASS_NOT_SAVED") {
            return Err(refused);
        }
        // a bypass never enters the Map: nothing is written, each bypass is named, exit 1
        say("Not saved: a bypassed check never enters the Map. Fix the code, then save again.");
        replayed.contradiction.iter().filter(|c| c.nature == "bypassed_door").for_each(|c| say(&format!("  - {c}")));
        return Ok(1);
    }
    let (functions, modules) = size(drawn, board);
    std::fs::write(board.dir().join("size"), format!("{functions} {modules}\n"))?;
    say("Saved to .risen-learning/: commit it with the code.");
    let accepted: Vec<_> = replayed.duplicate.iter().chain(&replayed.contradiction).chain(&replayed.silo).collect();
    if !accepted.is_empty() {
        say(&format!("Accepted in the Map: {}", accepted.len()));
    }
    accepted.iter().for_each(|finding| say(&format!("  - {finding}")));
    let wait = replayed.new.len(); // the exit stays 2 while a Choice waits: said, so it reads as no failure
    if wait > 0 {
        say(&format!("Saved. {} still wait{} in your AI tool: exit 2.", counted_as(wait, "Choice"), if wait > 1 { "" } else { "s" }));
    }
    Ok(replayed.code())
}

/// `risen-learning map` (or `map simulate`): its exit code.
///
/// # Errors
/// A folder or a Map's file that cannot be read, said by [`unavailable`].
pub fn run(folder: &str, asked: &Asked, say: Say) -> Result<i32> {
    let project = real(Path::new(folder))?;
    let dir = project.join(".risen-learning");
    if asked.save && dir.join("map.json").exists() {
        let text = read_file(dir.join("map.json"))?;
        if format!("\n{text}").contains("\n<<<<<<< ") { // git's marks
            if let Some(apart) = join(&project, &dir, &text)? {
                return Ok(joined(apart, say));
            }
        }
    }
    let (found, left) = survey(&project)?;
    if found.is_empty() && !dir.join(LAST_RUN).is_file() {
        say(&format!(
            "No code found in {}: no pyproject.toml, setup.py, package.json or Cargo.toml outside what git ignores.",
            project.display()
        ));
        return Ok(3);
    }
    let alone = if found.is_empty() { " (no manifest: the Map holds the trials alone)" } else { "" };
    say(&format!("Project {}: {}{alone}", name_of(&project), counted_as(found.len(), "code root")));
    for (root, language) in &left {
        say(&format!("  {} ({language}): left out, another language holds this folder's one index", shown(&project, root)));
    }
    let unread = read_roots(&project, &found, say);
    let roots: Vec<PathBuf> = found.into_iter().map(|(root, _)| root).collect();
    doors(&project, &roots, asked, say)?;
    own_run(&dir)?;
    let board = open(&project, &roots, asked.save)?;
    say(&last_run(&board)?);
    let drawn = board.draw();
    let before = size_before(&dir.join("size"));
    // the code is expected (doors named, a committed Map that read it) and not read; or nothing at all can be read
    if !board.code_unread().is_empty() || (unread > 0 && board.passages().is_empty()) {
        say(&format!("Simulation: not given. {} not read (above), so nothing can be said in order.", counted_as(unread, "code root")));
        return Ok(3);
    }
    if unread > 0 {
        say("  The code was not read (above): the replay holds on the trials alone.");
    }
    if !asked.replay_only {
        map_lines(&board, &drawn, None, asked.each_function).iter().for_each(|line| say(line));
    }
    say("Simulation:");
    let replayed = Simulation::replayed(&board, &drawn); // the engine too, with a sign-in kept
    replayed.lines().iter().for_each(|line| say(line));
    let committed = before.map_or_else(String::new, |b| format!(" (committed Map: {})", counted(b)));
    say(&format!("  Size: {}{committed}", counted(size(&drawn, &board))));
    board.save_outbox(false)?; // what the AI tool reads: the Choices that wait, without a name
    if !replayed.new.is_empty() {
        say(&format!("Choices that wait: {}, in .risen-learning/outbox.json. {DECIDE}", replayed.new.len()));
    }
    if asked.save {
        saved(&board, &drawn, &replayed, say)
    } else {
        Ok(replayed.code())
    }
}

fn open(project: &Path, roots: &[PathBuf], to_save: bool) -> Result<Board> {
    let team = name_of(project);
    let board = if to_save { Board::open_to_save(&team, project)? } else { Board::open(&team, project, None, None, None)? };
    let roots: Vec<&Path> = roots.iter().map(PathBuf::as_path).collect();
    Ok(if roots.is_empty() { board } else { board.covering(&roots) })
}

/// `risen-learning map anticipate`: the last run's trials, some of them only, compared without running anything
///. `rerun` runs the project's tests first (`cargo test`).
///
/// # Errors
/// A folder or a Map's file that cannot be read, said by [`unavailable`].
pub fn anticipate(folder: &str, only: &[String], without: &[String], rerun: bool, say: Say) -> Result<i32> {
    let project = real(Path::new(folder))?;
    let dir = project.join(".risen-learning");
    if rerun {
        if !project.join("Cargo.toml").is_file() {
            say("--run starts cargo test, and this folder has no Cargo.toml: run its tests yourself, then anticipate.");
            return Ok(3);
        }
        say("Running the tests first: cargo test");
        match programs::found("cargo", &project) {
            Some(cargo) => drop(std::process::Command::new(cargo).arg("test").current_dir(&project).status()?),
            None => say("cargo is not installed: run the tests yourself."),
        }
    }
    let kept = dir.join(LAST_RUN);
    if !kept.is_file() {
        say("No run kept yet: run your tests with use_map() in them, or add --run.");
        return Ok(3);
    }
    own_run(&dir)?;
    let roots: Vec<PathBuf> = survey(&project)?.0.into_iter().map(|(root, _)| root).collect();
    let board = open(&project, &roots, false)?;
    let summary = last_run(&board)?;
    board.functions(); // the code is read first: a function's name may stand for the trials it ran in
    if board.unknown_verdicts(None) {
        say(&summary);
    }
    let asked: Vec<String> = only.iter().map(|x| format!("only {x}")).chain(without.iter().map(|x| format!("without {x}"))).collect();
    let title = format!("Anticipated before an agent acts, {} (the run of {}; nothing is written)", asked.join(", "), when(&kept));
    let [only, without] = [only, without].map(|all| all.iter().map(String::as_str).collect::<Vec<_>>());
    let drawn = anticipate_on(&board, &only, &without, &title);
    map_lines(&board, &drawn, Some(&title), false).iter().for_each(|line| say(line));
    say(drawn.after());
    Ok(0)
}

// ------------------------------------------------------------------------------------- a refusal, said

/// What a refusal of the Map's files means, and what to do, by the name the core gives it (never what the file holds).
const UNREADABLE: [(&str, &str); 4] = [
    ("SALT_MALFORMED", "salt is not a salt. Restore it from git. In a git merge, see 'Merge two Maps' in the developer guide"),
    ("MAP_MALFORMED", "map.json is not a Map. In a git merge, run risen-learning map --save: it joins both sides. Otherwise restore it from git"),
    ("CONTEXT_MALFORMED", "last-run.json is not a run of this Map. Run your tests again to replace the incomplete run"),
    ("FILE_REFUSED", DAMAGED),
];
const DAMAGED: &str = "map.aimer is damaged. Delete it, then run risen-learning map --save to write it again from map.json";

/// One line on why the Map cannot be given: the file, the reason, what to do. Never a word of the file's content.
#[must_use]
pub fn unavailable(error: &Error) -> String {
    let said = error.to_string();
    let name = said.rsplit(": ").next().unwrap_or_default();
    if [ideas::LOST, ideas::MOVED, ideas::BUSY, ideas::FOREIGN].iter().any(|words| said.contains(words)) {
        return format!("Map unavailable: {said}.");
    }
    if said.contains(ideas::STALE) {
        return format!("Map unavailable: .risen-learning/{}.", ideas::STALE);
    }
    if let Some((_, means)) = UNREADABLE.iter().find(|(known, _)| *known == name) {
        return format!("Map unavailable: .risen-learning/{means} ({name}).");
    }
    if error.kind() == std::io::ErrorKind::InvalidData && name.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_') {
        return format!("Map unavailable: .risen-learning/{DAMAGED} ({name})."); // the Language's own refusal of its lines
    }
    format!("Map unavailable: {said}.")
}

/// `risen-learning logout`: the sign-in kept on this computer, erased everywhere it is. True if there was one.
pub fn sign_out(endpoint: Option<&str>) -> std::result::Result<bool, crate::Error> {
    crate::Client::sign_out(endpoint)
}

#[cfg(test)]
mod tests {
    use super::{folder_of, said_at, settled};

    #[test]
    fn a_date_is_the_calendar_s() {
        for (seconds, said) in [(0, "1970-01-01 00:00 UTC"), (951_782_399, "2000-02-28 23:59 UTC"), (951_782_400, "2000-02-29 00:00 UTC"),
            (1_735_689_599, "2024-12-31 23:59 UTC"), (1_735_689_600, "2025-01-01 00:00 UTC"), (4_107_542_400, "2100-03-01 00:00 UTC")] {
            assert_eq!(said_at(seconds), said);
        }
    }

    #[test]
    fn a_folder_answers_for_its_doors() {
        assert_eq!([folder_of("a/b.py:C.d"), folder_of("b.py:d"), folder_of("shop::cart::add")], ["a/", "./", "shop/"]);
        let known = ["a/".to_owned(), "c.py:d".to_owned()];
        assert!(settled("a/b.py:C.d", known.iter()) && settled("c.py:d", known.iter()) && !settled("c.py:dd", known.iter()));
    }
}
