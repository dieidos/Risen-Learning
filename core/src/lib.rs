//! The core of the Risen Learning probes.
//!
//! One implementation, called by Python, TypeScript and Rust: each language only turns its own values into a
//! *value tree* and hands it over. What happens to the tree — its canonical bytes, its salted fingerprint, its shape —
//! is decided here, once, so that the same value gives the same fingerprint in the three languages.
//!
//! Nothing of the engine lives in this crate: no recipe, no engine algorithm. A fingerprint never leaves the
//! developer's machine with its value: only the fingerprint does, and it is salted by the repository.

pub mod code;
pub mod presentation;
mod fingerprint;
mod key;
pub mod graph;
mod ledger;
pub mod lock;
pub mod rest;
pub mod map;
pub mod order;
pub mod programs;
pub mod python_spans;
pub mod scip;
pub mod trace;
mod memory;
mod select;
mod tree;

pub use fingerprint::{fingerprint, Salt};
pub use ledger::{Context, Ledger, Passage, State};
pub use tree::{shape, Refused, Tree, MAX_DEPTH};

/// The fingerprint of a value tree given as JSON text: the door the bindings use.
pub fn fingerprint_json(salt_hex: &str, tree_json: &str) -> Result<String, Refused> {
    let salt = Salt::from_hex(salt_hex)?;
    let tree = Tree::from_json(tree_json)?;
    Ok(fingerprint(&salt, &tree))
}

/// The verdicts of the Language's one analyser on some lines: `(line, level, codes)`, the level being `D` (decided),
/// `P` (proposed), `A` (waiting) or `R` (refused).
pub fn judge(lines: &str) -> Vec<(usize, char, Vec<&'static str>)> {
    dieidos::analyse::check_text(lines).into_iter().map(|v| (v.line, v.level, v.codes)).collect()
}

/// The Map's lines, judged: refused if the analyser refuses any of them.
pub fn judged_lines(facts: &map::Facts) -> Result<String, Refused> {
    let lines = facts.lines();
    if judge(&lines).iter().any(|(_, level, _)| *level == 'R') {
        return Err(Refused::MapMalformed);
    }
    Ok(lines)
}

/// The committed Map's lines in their file, `.risen-learning/map.aimer`: the judged lines in a `.aimer` container.
pub fn map_file(facts: &map::Facts) -> Result<Vec<u8>, Refused> {
    Ok(dieidos::file::write(&judged_lines(facts)?))
}

/// why a committed Map's file is refused, or `None`. Its bytes must be a Dieidos file, every line Dieidos, and the
/// lines what the facts say (`MAP_LINES_EDITED` otherwise).
pub fn map_file_refusal(facts: &map::Facts, file: &[u8]) -> Option<String> {
    let text = match dieidos::file::read(file) {
        Ok(text) => text,
        Err(r) => return Some(r.code),
    };
    if let Some(code) = judge(&text).into_iter().filter(|(_, level, _)| *level == 'R').flat_map(|(_, _, codes)| codes).next() {
        return Some(code.to_owned());
    }
    match judged_lines(facts) {
        Ok(lines) if lines == text => None,
        Ok(_) => Some("MAP_LINES_EDITED".to_owned()),
        Err(r) => Some(r.name().to_owned()),
    }
}

/// The shape of a value tree given as JSON text.
pub fn shape_json(tree_json: &str) -> Result<String, Refused> {
    Ok(shape(&Tree::from_json(tree_json)?))
}
