//! What the code says of itself: the repository's SCIP index, read for the Map.
//!
//! `rust-analyzer scip .` writes `index.scip` at the root of the repository. The Board reads it there, with the texts it
//! speaks of, and hands both to the core. Nothing of it leaves this machine: the Map keeps tokens. A repository without
//! an index, or whose index is older than its code, is said so on the Map. Beside the index, `index.scip.sum` holds the
//! SHA-256 of each file it read: when it is there, the index is judged by what the files hold, not by
//! their dates, so an index committed with the code holds after a clone. Beside its digests, a file the index read that
//! is gone, or a file of its languages come since, makes it old too: the module an agent adds is never left out of the Map.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use risen_learning_core::code::{files, Source};
use risen_learning_core::Ledger;

pub(crate) const INDEX: &str = "index.scip";
/// The SHA-256 of each file the index read, one `digest  path` a line: freshness by content.
const SUM: &str = "index.scip.sum";

/// Folders the code of a repository is not written in: tools, builds, environments (the same in the three languages).
const SKIP: [&str; 6] = ["node_modules", "target", "__pycache__", "site-packages", "dist", "build"];
/// The digest written for a file the indexer was shown and did not read: it was there, so it is not new.
const SEEN: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// A path the index gives that lies in the repository, where its code is written: relative, in no SKIP folder.
fn ours(file: &str) -> bool {
    let parts: Vec<&str> = file.split('/').collect();
    let (name, folders) = parts.split_last().expect("split gives one part at least");
    !name.is_empty() && !file.contains(':') && folders.iter().all(|p| !p.is_empty() && *p != ".." && !p.starts_with('.') && !SKIP.contains(p))
}

/// A file name's last suffix, its dot included; none for a name that only starts with dots (as Python and Node say it).
fn suffix(name: &str) -> &str {
    let bare = name.trim_start_matches('.');
    bare.rfind('.').map_or("", |at| &bare[at..])
}

/// The files of the repository in the languages the index read (by their last suffix), relative, sorted. Neither hidden
/// files and folders nor SKIP folders, an environment (`pyvenv.cfg`) or a deeper root (its own index); links are not
/// followed.
fn candidates(root: &Path, files: &[String]) -> Vec<String> {
    fn walk(dir: &Path, rel: &str, suffixes: &BTreeSet<&str>, out: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(kind) = entry.file_type() else { continue };
            if name.starts_with('.') {
                continue;
            }
            let (path, at) = (entry.path(), if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") });
            if kind.is_dir() {
                if !SKIP.contains(&name.as_str()) && !path.join("pyvenv.cfg").exists() && !path.join(INDEX).exists() {
                    walk(&path, &at, suffixes, out);
                }
            } else if kind.is_file() && suffixes.contains(suffix(&name)) {
                out.push(at);
            }
        }
    }
    let suffixes: BTreeSet<&str> =
        files.iter().filter(|f| ours(f)).map(|f| suffix(f.rsplit('/').next().unwrap_or(""))).filter(|s| !s.is_empty()).collect();
    let mut out = Vec::new();
    walk(root, "", &suffixes, &mut out);
    out.sort();
    out
}

/// The digests beside the index, by file; None when there are none (then the dates judge).
fn read_sum(root: &Path) -> Option<BTreeMap<String, String>> {
    let text = std::fs::read_to_string(root.join(SUM)).ok()?;
    Some(
        text.lines()
            .filter_map(|line| line.split_once("  ").filter(|(d, f)| d.len() == 64 && !f.is_empty()))
            .map(|(d, f)| (f.to_owned(), d.to_owned()))
            .collect(),
    )
}

/// Its line endings made one: a clone on another system writes CRLF or LF, the code is the same.
fn one_line_end(bytes: &[u8]) -> Vec<u8> {
    let mut one = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'\r' {
            one.push(b'\n');
            if bytes.get(at + 1) == Some(&b'\n') {
                at += 1;
            }
        } else {
            one.push(bytes[at]);
        }
        at += 1;
    }
    one
}

/// A file's digest, whatever its line endings.
fn sha256_hex(bytes: &[u8]) -> String {
    ring::digest::digest(&ring::digest::SHA256, &one_line_end(bytes)).as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

/// The doors the team names from the code, one function a line (`crate::module::function`), in `.risen-learning/`,
/// committed with it; `#` starts a comment.
pub(crate) const DOORS: &str = "doors";

/// What a Board read of its repositories.
#[derive(Default)]
pub(crate) struct Read {
    /// Function's token → its key: for this screen only.
    pub(crate) names: BTreeMap<String, String>,
    /// What could not be read, in words.
    pub(crate) unread: Vec<String>,
    /// The doors named in `.risen-learning/doors` that the code read does not know.
    pub(crate) unknown_doors: Vec<String>,
}

pub(crate) fn read(ledger: &mut Ledger, roots: &[PathBuf]) -> Read {
    let mut out = Read::default();
    for root in roots {
        let root = root.canonicalize().unwrap_or_else(|_| root.clone());
        let name = name_of(&root);
        match source(&root, roots).map(|(data, source)| ledger.read_code(&data, &source)) {
            Ok(Ok(names)) => out.names.extend(names),
            Ok(Err(refused)) => out.unread.push(format!("{name}: {INDEX} is refused ({})", refused.name())),
            Err(why) => out.unread.push(format!("{name}: {why}")),
        }
    }
    out
}

/// What a doors file may hold: it comes with a clone, so it is read as untrusted (bytes, doors, characters a line).
pub const DOORS_BYTES: u64 = 64 * 1024;
pub const DOORS_MAX: usize = 256;
pub const DOOR_CHARS: usize = 512;

/// Never printed back: controls, and the characters that hide or reorder text (the same set in the three languages).
fn hidden(c: char) -> bool {
    matches!(c, '\u{0}'..='\u{1f}' | '\u{7f}'..='\u{9f}' | '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
        | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{2069}' | '\u{feff}')
}

/// The doors a file names, one a line (`\n`): `#` starts a comment; a line too long (in characters), or with a hidden
/// character, is left out (a name is printed back as it is); at most [`DOORS_MAX`].
pub fn door_lines(text: &str) -> Vec<String> {
    text.split('\n')
        .map(|line| line.split('#').next().unwrap_or_default().trim_matches([' ', '\t', '\r']))
        .filter(|d| !d.is_empty() && d.chars().count() <= DOOR_CHARS && !d.chars().any(hidden))
        .take(DOORS_MAX)
        .map(str::to_owned)
        .collect()
}

/// Names the doors of `.risen-learning/doors` to the ledger. Nothing runs: the Map draws each door's module and the
/// flows between doors from the code alone. Returns the doors the code does not know. The file comes with the
/// repository: a link (the file or its folder), a file outside it or larger than [`DOORS_BYTES`] is not read.
pub(crate) fn doors(ledger: &mut Ledger, dir: &Path) -> Vec<String> {
    let path = dir.join(DOORS);
    let link = |p: &Path| std::fs::symlink_metadata(p).map_or(true, |m| m.file_type().is_symlink());
    if link(&path) || link(dir) {
        return Vec::new();
    }
    let inside = match (path.canonicalize(), dir.parent().unwrap_or(dir).canonicalize()) {
        (Ok(file), Ok(dir)) => file.starts_with(dir),
        _ => false,
    };
    let Some(text) = inside.then(|| read_bounded(&path, DOORS_BYTES)).flatten() else { return Vec::new() };
    door_lines(&String::from_utf8_lossy(&text)).into_iter().filter(|door| !ledger.door(door)).collect()
}

/// The file's bytes, opened once without following a link where the system allows it, and read at most `limit`;
/// `None` for a link, anything but a file, or more. The doors file and the salt come with a clone: both are read so.
pub(crate) fn read_bounded(path: &Path, limit: u64) -> Option<Vec<u8>> {
    use std::io::Read as _;
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::custom_flags(&mut options, libc::O_NOFOLLOW);
    let file = options.open(path).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut data = Vec::new();
    file.take(limit + 1).read_to_end(&mut data).ok()?;
    (data.len() as u64 <= limit).then_some(data)
}

#[cfg(test)]
mod tests {
    /// The same text gives the same doors in the three languages (`test_code.py`, `test/code.ts`).
    #[test]
    fn the_doors_of_a_text_are_the_same_in_the_three_languages() {
        let wide = "\u{1d465}".repeat(super::DOOR_CHARS);
        let text = format!("a:b\r\nc:d\u{2028}x\ne:f\u{61c}\ng:h\u{2060}\nk:l\rm:n\n  i:j \t# note\n{wide}\n{wide}x\n");
        assert_eq!(super::door_lines(&text), vec!["a:b".to_owned(), "i:j".to_owned(), wide]);
    }
}

/// A repository's index and what the core reads beside it: its texts, where its Python functions end, the folders a
/// deeper root holds; or, in words, why it cannot be read.
pub(crate) fn source(root: &Path, roots: &[PathBuf]) -> Result<(Vec<u8>, Source), String> {
    let root = &root.canonicalize().unwrap_or_else(|_| root.to_owned());
    let index = root.join(INDEX);
    let Ok(data) = std::fs::read(&index) else {
        return Err(format!("no {INDEX}, so what nothing reaches is not known"));
    };
    let changed = |path: &Path| std::fs::metadata(path).and_then(|m| m.modified()).ok();
    let files = files(&data).map_err(|refused| format!("{INDEX} is refused ({})", refused.name()))?;
    let mut held: Vec<String> = roots.iter().filter_map(|r| r.canonicalize().ok())
        .filter_map(|r| r.strip_prefix(root).ok().filter(|inside| !inside.as_os_str().is_empty()).map(|inside| slashed(inside) + "/"))
        .collect(); // read there, never here too
    held.sort();
    let deeper = |file: &str| held.iter().any(|h| file.starts_with(h.as_str()));
    let prefix = if roots.len() > 1 { format!("{}/", name_of(root)) } else { String::new() };
    let mut source = Source { prefix, ..Source::default() };
    let sums = read_sum(root);
    let old = || Err(format!("{INDEX} is older than the code; write it again"));
    for file in files.iter().filter(|f| !deeper(f)) {
        if !root.join(file).exists() {
            if sums.as_ref().is_some_and(|sums| sums.get(file).is_some_and(|d| d != SEEN)) {
                return old(); // a file the index read is gone
            }
            continue;
        }
        let Some(path) = root.join(file).canonicalize().ok().filter(|p| p.starts_with(root) && p.is_file()) else { continue };
        let bytes = std::fs::read(&path).ok();
        let stale = match (&sums, &bytes) {
            (None, _) => changed(&path) > changed(&index),
            (Some(sums), Some(bytes)) => sums.get(file) != Some(&sha256_hex(bytes)),
            (Some(_), None) => true,
        };
        if stale {
            return old();
        }
        if let Some(bytes) = bytes {
            let text = String::from_utf8_lossy(&one_line_end(&bytes)).into_owned();
            if file.ends_with(".py") {
                source.spans.insert(file.clone(), risen_learning_core::python_spans::python_spans(&text));
            }
            source.texts.insert(file.clone(), text);
        }
    }
    if let Some(sums) = &sums {
        // a file of its languages that neither the index nor its digests know: come since
        let known: BTreeSet<&str> = files.iter().map(String::as_str).chain(sums.keys().map(String::as_str)).collect();
        if candidates(root, &files).iter().any(|f| !known.contains(f.as_str()) && !deeper(f)) {
            return old();
        }
    }
    source.held = held;
    Ok((data, source))
}

/// Writes the digests of the files the index read, once the indexer is done; and SEEN for each file of
/// its languages it did not read, so that only a file come since makes the index old.
pub(crate) fn write_sum(root: &Path) {
    let Some(mut read) = std::fs::read(root.join(INDEX)).ok().and_then(|data| files(&data).ok()) else { return };
    read.sort();
    let root = &root.canonicalize().unwrap_or_else(|_| root.to_owned());
    let mut out = String::new();
    for file in &read {
        let path = root.join(file).canonicalize().ok().filter(|p| p.starts_with(root) && p.is_file());
        if let Some(bytes) = path.and_then(|p| std::fs::read(p).ok()) {
            out += &format!("{}  {file}\n", sha256_hex(&bytes));
        }
    }
    for file in candidates(root, &read).iter().filter(|f| !read.contains(f)) {
        out += &format!("{SEEN}  {file}\n");
    }
    let _ = std::fs::write(root.join(SUM), out);
}

pub(crate) fn name_of(root: &Path) -> String {
    root.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

/// A path inside a folder, as the index and the screen write it.
pub(crate) fn slashed(path: &Path) -> String {
    path.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")
}
