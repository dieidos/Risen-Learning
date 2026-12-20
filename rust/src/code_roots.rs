//! Where the code of a project folder lies: the roots of `risen-learning map`. Nothing of
//! the code runs.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Error, Result};
use std::path::{Path, PathBuf};

use risen_learning_core::programs;

use crate::code::slashed;

/// A code root and the language its one index is written in.
pub(crate) type Root = (PathBuf, &'static str);

/// A manifest says which language a folder's code is, and so which indexer reads it.
const MANIFESTS: [(&str, &str); 4] = [("pyproject.toml", "python"), ("setup.py", "python"), ("package.json", "typescript"), ("Cargo.toml", "rust")];
/// The files of each language, to tell which one a folder is mostly written in when two share it.
const SUFFIXES: [(&str, &[&str]); 3] = [("python", &["py"]), ("typescript", &["ts", "tsx", "js", "jsx", "mjs", "cjs"]), ("rust", &["rs"])];
/// Where npm, cargo and pip put what they download or build: left out even where git is not there to say it.
const FETCHED: [&str; 4] = ["node_modules", "target", "site-packages", "__pycache__"];

/// A folder's own path, links followed, as a person reads it: without the `\\?\` Windows adds.
pub(crate) fn real(folder: &Path) -> Result<PathBuf> {
    let path = folder.canonicalize().map_err(|e| Error::new(e.kind(), format!("{}: {e}", folder.display())))?;
    let text = path.to_string_lossy().into_owned();
    Ok(text.strip_prefix(r"\\?\").filter(|rest| rest.as_bytes().get(1) == Some(&b':')).map_or(path, PathBuf::from))
}

/// A folder inside the project, as the screen says it.
pub(crate) fn shown(project: &Path, root: &Path) -> String {
    let inside = slashed(root.strip_prefix(project).unwrap_or(root));
    if inside.is_empty() {
        ".".to_owned()
    } else {
        inside
    }
}

/// The code roots of a project folder, and the languages left unread. In each repository, a root is the outermost folder
/// that carries a manifest of its language. One folder holds one index: when two languages share it, the one with more
/// files under it is read there, and the other one is said left out (its deeper manifests are still roots).
pub(crate) fn survey(project: &Path) -> Result<(Vec<Root>, Vec<Root>)> {
    let (mut roots, mut left) = (Vec::new(), Vec::new());
    walk(project, &mut roots, &mut left)?;
    for found in [&mut roots, &mut left] {
        found.sort_by_key(|(folder, language): &Root| (folder.iter().map(|part| part.to_owned()).collect::<Vec<_>>(), *language));
    }
    Ok((roots, left))
}

fn walk(repo: &Path, roots: &mut Vec<Root>, left: &mut Vec<Root>) -> Result<()> {
    // the folders git ignores: the downloaded dependencies, the builds. None without git
    let out = programs::git(&["ls-files", "--others", "--ignored", "--exclude-standard", "--directory", "-z"], repo).unwrap_or_default();
    let out = String::from_utf8_lossy(&out);
    let ignored: BTreeSet<PathBuf> = out.split('\0').filter_map(|p| p.strip_suffix('/')).map(|p| repo.join(p)).collect();
    let mut manifests: Vec<(PathBuf, BTreeSet<&'static str>)> = Vec::new();
    let mut files: BTreeMap<PathBuf, [usize; 3]> = BTreeMap::new(); // under each folder, the files of each language
    let mut stack = vec![repo.to_owned()];
    while let Some(here) = stack.pop() {
        let (mut count, mut languages) = ([0; 3], BTreeSet::new());
        for child in std::fs::read_dir(&here)?.flatten() {
            let (name, Ok(kind)) = (child.file_name().to_string_lossy().into_owned(), child.file_type()) else { continue };
            if kind.is_file() {
                languages.extend(MANIFESTS.iter().filter(|(file, _)| *file == name).map(|(_, language)| *language));
                let suffix = Path::new(&name).extension().and_then(|e| e.to_str()).unwrap_or("");
                for (n, (_, suffixes)) in SUFFIXES.iter().enumerate() {
                    count[n] += usize::from(suffixes.contains(&suffix));
                }
            } else if kind.is_dir() && !name.starts_with('.') && !FETCHED.contains(&name.as_str()) {
                let path = here.join(&name);
                if path.join(".git").exists() {
                    walk(&path, roots, left)?; // a repository of its own: its own roots, its own ignores
                } else if !path.join("pyvenv.cfg").exists() && !ignored.contains(&path) {
                    stack.push(path);
                }
            }
        }
        if !languages.is_empty() {
            manifests.push((here.clone(), languages));
        }
        files.insert(here, count);
    }
    let depth = |folder: &Path| folder.components().count();
    let mut folders: Vec<PathBuf> = files.keys().filter(|f| f.as_path() != repo).cloned().collect();
    folders.sort_by_key(|f| std::cmp::Reverse(depth(f)));
    for here in folders { // each folder adds up to its parent
        let count = files[&here];
        if let Some(above) = here.parent().and_then(|p| files.get_mut(p)) {
            (0..3).for_each(|n| above[n] += count[n]);
        }
    }
    manifests.sort_by_key(|(folder, _)| depth(folder));
    let mut held: Vec<Root> = Vec::new();
    for (here, languages) in manifests {
        let count = |language: &str| files[&here][SUFFIXES.iter().position(|(l, _)| *l == language).unwrap_or(0)];
        let free = languages.into_iter().filter(|l| !held.iter().any(|(r, of)| of == l && here.starts_with(r)));
        let mut free: Vec<(usize, &'static str)> = free.map(|l| (count(l), l)).collect();
        free.sort_by(|a, b| b.cmp(a));
        let Some((&(_, language), others)) = free.split_first() else { continue };
        held.push((here.clone(), language));
        roots.push((here.clone(), language));
        left.extend(others.iter().map(|(_, l)| (here.clone(), *l)));
    }
    Ok(())
}
