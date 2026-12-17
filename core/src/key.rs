//! A function's key, as the observer of its language knows it: the same in the index read and in the probe.

use std::collections::{BTreeSet, HashMap};

use crate::graph::short_name;
use crate::scip::Index;

/// The key of a function, as the observer of its language knows it: its file and qualified name in Python, its file and
/// name in TypeScript, its path in Rust (`std::any::type_name`).
pub fn key(tool: &str, path: &str, symbol: &str) -> String {
    key_among(tool, path, symbol, &Types::new())
}

/// Rust types by name → the modules that define one, as the index defines them (`module/Type#`).
pub type Types = HashMap<String, BTreeSet<String>>;

/// The Rust types an index defines. A method's path names its type where the type is defined, not where its `impl` is.
pub fn rust_types(index: &Index) -> Types {
    let mut types = Types::new();
    let defined = index.documents.iter().flat_map(|d| &d.occurrences).filter(|o| o.definition && o.symbol.ends_with('#'));
    for o in defined {
        let names = descriptors(o.symbol.splitn(5, ' ').nth(4).unwrap_or(""));
        if let Some(((ty, _), modules)) = names.split_last().filter(|((n, _), _)| n != "impl" && !n.starts_with('[')) {
            let module: Vec<&str> = modules.iter().map(|(m, _)| m.as_str()).collect();
            types.entry(ty.clone()).or_default().insert(module.join("::"));
        }
    }
    types
}

/// A symbol's descriptors: each name, with the character that ends it.
fn descriptors(descriptors: &str) -> Vec<(String, char)> {
    let (mut names, mut name, mut quoted) = (Vec::<(String, char)>::new(), String::new(), false);
    for c in descriptors.chars() {
        match c {
            '`' => quoted = !quoted,
            '/' | '#' | '.' if !quoted => names.push((std::mem::take(&mut name), c)),
            '(' | ')' if !quoted => {}
            _ => name.push(c),
        }
    }
    names
}

/// The leading `[…]` of a name (a method of an `impl`: `[Type]`, then `[Trait]` for a trait's), and what follows.
fn brackets(mut name: &str) -> (Vec<&str>, &str) {
    let mut found = Vec::new();
    while name.starts_with('[') {
        let mut depth = 0;
        let Some(end) = name.char_indices().find_map(|(i, c)| {
            depth += match c { '[' => 1, ']' => -1, _ => 0 };
            (depth == 0).then_some(i)
        }) else { break };
        found.push(&name[1..end]);
        name = &name[end + 1..];
    }
    (found, name)
}

/// [`key`], knowing where the index defines each Rust type: a method of an `impl` is
/// `crate::module::Type::method`, the module being its type's, as `type_name` writes it. A type defined in several
/// modules is the one of the `impl`'s module, else the `impl`'s module is kept. A trait's method has its type's path too.
pub fn key_among(tool: &str, path: &str, symbol: &str, types: &Types) -> String {
    if tool != "scip-python" && tool != "rust-analyzer" {
        return format!("{path}:{}", short_name(symbol));
    }
    let mut parts = symbol.splitn(5, ' ').skip(2);
    let package = parts.next().unwrap_or("");
    let names = descriptors(parts.nth(1).unwrap_or(""));
    if tool == "rust-analyzer" {
        let mut path: Vec<String> = Vec::new();
        let mut names = names.into_iter().map(|(n, _)| n).peekable();
        while let Some(n) = names.next() {
            let (found, method) = names.peek().map_or((vec![], ""), |next| brackets(next));
            if n != "impl" || found.is_empty() {
                path.push(n);
                continue;
            }
            let ty = found[0].split('<').next().unwrap_or(found[0]).to_owned();
            let here = path.join("::");
            match types.get(&ty) {
                Some(m) if !m.contains(&here) && m.len() == 1 => {
                    path = m.iter().next().into_iter().filter(|m| !m.is_empty()).map(|m| m.to_owned()).collect();
                }
                _ => {}
            }
            path.extend([ty, method.to_owned()]);
            names.next();
        }
        let crate_name = package.replace('-', "_");
        return std::iter::once(crate_name).chain(path).collect::<Vec<_>>().join("::");
    }
    let mut qualified = String::new();
    let inner: Vec<_> = names.into_iter().filter(|(_, end)| *end != '/').collect();
    for (i, (n, end)) in inner.iter().enumerate() {
        qualified.push_str(n);
        if i + 1 < inner.len() {
            qualified.push_str(if *end == '.' { ".<locals>." } else { "." });
        }
    }
    format!("{path}:{qualified}")
}
