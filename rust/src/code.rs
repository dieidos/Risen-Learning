//! What the code says of itself: the repository's SCIP index, read for the Map.
//!
//! `rust-analyzer scip .` writes `index.scip` at the root of the repository. The Board reads it there, with the texts it
//! speaks of, and hands both to the core. Nothing of it leaves this machine: the Map keeps tokens. A repository without
//! an index, or whose index is older than its code, is said so on the Map. Beside the index, `index.scip.sum` holds the
//! SHA-256 of each file it read: when it is there, the index is judged by what the files hold, not by
//! their dates, so an index committed with the code holds after a clone.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use risen_learning_core::code::{files, Source};
use risen_learning_core::{Ledger, Refused};

const INDEX: &str = "index.scip";
/// The SHA-256 of each file the index read, one `digest  path` a line: freshness by content.
const SUM: &str = "index.scip.sum";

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

/// A file's digest, its line endings made one: a clone on another system writes CRLF or LF, the code is the same.
fn sha256_hex(bytes: &[u8]) -> String {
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
    ring::digest::digest(&ring::digest::SHA256, &one).as_ref().iter().map(|b| format!("{b:02x}")).collect()
}
/// The doors the team names from the code, one function a line (`crate::module::function`), in `.risen-learning/`,
/// committed with it; `#` starts a comment.
const DOORS: &str = "doors";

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
        let name = root.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let prefix = if roots.len() > 1 { format!("{name}/") } else { String::new() };
        match one(ledger, &root, prefix) {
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

fn one(ledger: &mut Ledger, root: &Path, prefix: String) -> Result<Result<BTreeMap<String, String>, Refused>, String> {
    let index = root.join(INDEX);
    let Ok(data) = std::fs::read(&index) else {
        return Err(format!("no {INDEX}, so what nothing reaches is not known"));
    };
    let changed = |path: &Path| std::fs::metadata(path).and_then(|m| m.modified()).ok();
    let files = match files(&data) {
        Ok(files) => files,
        Err(refused) => return Ok(Err(refused)),
    };
    let mut source = Source { prefix, ..Source::default() };
    let sums = read_sum(root);
    for file in files {
        let Some(path) = root.join(&file).canonicalize().ok().filter(|p| p.starts_with(root) && p.is_file()) else { continue };
        let bytes = std::fs::read(&path).ok();
        let stale = match (&sums, &bytes) {
            (None, _) => changed(&path) > changed(&index),
            (Some(sums), Some(bytes)) => sums.get(&file) != Some(&sha256_hex(bytes)),
            (Some(_), None) => true,
        };
        if stale {
            return Err(format!("{INDEX} is older than the code; write it again"));
        }
        if let Some(bytes) = bytes {
            source.texts.insert(file, String::from_utf8_lossy(&bytes).into_owned());
        }
    }
    Ok(ledger.read_code(&data, &source))
}
