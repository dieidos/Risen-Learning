//! The code's own graph: who calls whom, and what no entry ever reaches, from a SCIP index.
//!
//! The rules are the bench's (`scripts/ops/lib/scip.mjs`), one for one, so that both count the same on the same index
//! and the same sources. Four verdicts:
//! - `reached`: an entry of the software reaches it;
//! - `tests_only`: only tests reach it;
//! - `uncertain`: not reached, but a static graph cannot see how it could be (a method, a dunder, a function named at
//!   module level or as a string), nor what such a function calls: never said unreached;
//! - `unreached`: a plain function that nothing reaches.
//!
//! An entry is a `main`, a program run as such, a function decorated as one, or the public API of a library.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

use regex_lite::Regex;

use crate::scip::Index;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Verdict {
    Reached,
    TestsOnly,
    Uncertain,
    Unreached,
}

impl Verdict {
    pub fn name(self) -> &'static str {
        match self {
            Verdict::Reached => "reached",
            Verdict::TestsOnly => "tests_only",
            Verdict::Uncertain => "uncertain",
            Verdict::Unreached => "unreached",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Function {
    pub symbol: String,
    pub path: String,
    pub line: i32,
    start: i32,
    end: i32,
}

/// The extents of the functions of a file, `(definition line, last line)`, for an indexer that does not give them.
pub type Spans = HashMap<String, Vec<(i32, i32)>>;

#[derive(Debug, Default)]
pub struct Graph {
    /// In the order the index defines them.
    pub functions: Vec<Function>,
    at: HashMap<String, usize>,
    /// Function → the functions it calls.
    pub calls: Vec<BTreeSet<usize>>,
    /// (function named outside any function, file, line).
    named_outside: Vec<(usize, String, i32)>,
    pub tool: String,
}

pub fn is_function(symbol: &str) -> bool {
    symbol.ends_with(").") && !symbol.starts_with("local ")
}

/// A method: what comes before its name is a type (`#`).
pub fn is_method(symbol: &str) -> bool {
    let Some(head) = symbol.strip_suffix("().") else { return false };
    let Some(hash) = head.rfind('#') else { return false };
    let name = &head[hash + 1..];
    !name.contains('/') || (name.len() >= 2 && name.starts_with('`') && name.ends_with('`') && !name[1..name.len() - 1].contains('`'))
}

/// The short name of a function's symbol.
pub fn short_name(symbol: &str) -> String {
    let Some(head) = symbol.strip_suffix("().") else { return symbol.replace('`', "") };
    if let Some(quoted) = head.strip_suffix('`') {
        if let Some(open) = quoted.rfind('`').filter(|open| open + 1 < quoted.len()) {
            return quoted[open + 1..].to_owned();
        }
    }
    let name = head.rfind(|c: char| matches!(c, '/' | '#' | '.' | '`') || c.is_whitespace()).map_or(head, |i| {
        let c = head[i..].chars().next().expect("found there");
        &head[i + c.len_utf8()..]
    });
    if name.is_empty() { symbol.replace('`', "") } else { name.to_owned() }
}

impl Graph {
    pub fn of(index: &Index, spans: &Spans) -> Graph {
        let mut g = Graph { tool: index.tool.clone(), ..Graph::default() };
        for d in &index.documents {
            let extents: HashMap<i32, i32> = spans.get(&d.path).into_iter().flatten().copied().collect();
            for o in d.occurrences.iter().filter(|o| o.definition && is_function(&o.symbol)) {
                let Some(end) = o.enclosing.map(|(_, end)| end).or_else(|| extents.get(&o.line).copied()) else { continue };
                if g.at.contains_key(&o.symbol) {
                    continue;
                }
                g.at.insert(o.symbol.clone(), g.functions.len());
                g.functions.push(Function {
                    symbol: o.symbol.clone(),
                    path: d.path.clone(),
                    line: o.line,
                    start: o.enclosing.map_or(o.line, |(start, _)| start),
                    end,
                });
            }
        }
        g.calls = vec![BTreeSet::new(); g.functions.len()];
        let mut by_file: HashMap<&str, Vec<usize>> = HashMap::new();
        for (i, f) in g.functions.iter().enumerate() {
            by_file.entry(&f.path).or_default().push(i);
        }
        for here in by_file.values_mut() {
            here.sort_by_key(|i| std::cmp::Reverse(g.functions[*i].start)); // the innermost first
        }
        for d in &index.documents {
            let here = by_file.get(d.path.as_str()).map_or(&[][..], Vec::as_slice);
            for o in d.occurrences.iter().filter(|o| !o.definition) {
                let Some(&called) = g.at.get(&o.symbol) else { continue };
                match here.iter().copied().find(|i| g.functions[*i].start <= o.line && o.line <= g.functions[*i].end) {
                    None => g.named_outside.push((called, d.path.clone(), o.line)),
                    Some(caller) if caller != called => drop(g.calls[caller].insert(called)),
                    Some(_) => {}
                }
            }
        }
        g
    }

    /// The verdict of every function. `sources` are the files' texts; a file that is not there decides nothing.
    pub fn verdicts(&self, sources: &BTreeMap<String, String>, library: bool) -> Vec<Verdict> {
        let entries = self.entries(sources, &lines_of(sources), library);
        let walk = |starts: Vec<usize>| -> HashSet<usize> {
            let mut seen: HashSet<usize> = starts.iter().copied().collect();
            let mut queue: VecDeque<usize> = starts.into();
            while let Some(i) = queue.pop_front() {
                for &next in &self.calls[i] {
                    if seen.insert(next) {
                        queue.push_back(next);
                    }
                }
            }
            seen
        };
        let of = |test: bool| entries.iter().filter(|(_, t)| **t == test).map(|(i, _)| *i).collect::<Vec<_>>();
        let (production, tests) = (walk(of(false)), walk(of(true)));
        let mut named = HashSet::new();
        for text in sources.values() {
            quoted_names(text, &mut named);
        }
        let outside: HashSet<usize> = self.named_outside.iter().map(|(i, _, _)| *i).collect();
        let doubtful = walk(
            (0..self.functions.len())
                .filter(|i| {
                    let symbol = &self.functions[*i].symbol;
                    let name = short_name(symbol);
                    is_method(symbol) || is_dunder(&name) || outside.contains(i) || named.contains(name.as_str())
                })
                .collect(),
        );
        (0..self.functions.len())
            .map(|i| match () {
                () if production.contains(&i) => Verdict::Reached,
                () if tests.contains(&i) => Verdict::TestsOnly,
                () if doubtful.contains(&i) => Verdict::Uncertain,
                () => Verdict::Unreached,
            })
            .collect()
    }

    /// The doors the code proposes, without any LLM (E-1.6.b): the software's own entries, then every
    /// function that code of another folder calls, tests left out; only the heads, never what another one's module
    /// already holds. The person accepts or refuses each; in index order.
    pub fn proposals(&self, sources: &BTreeMap<String, String>, library: bool) -> Vec<(usize, Why)> {
        let re = Rules::new();
        let test = |i: usize| re.test_file.is_match(&self.functions[i].path) || re.js_test_file.is_match(&self.functions[i].path);
        let folder = |i: usize| self.functions[i].path.rsplit_once('/').map_or("", |(d, _)| d);
        let mut frontier = vec![false; self.functions.len()];
        for (caller, called) in self.calls.iter().enumerate().filter(|(caller, _)| !test(*caller)) {
            for &c in called.iter().filter(|c| !test(**c) && folder(**c) != folder(caller)) {
                frontier[c] = true;
            }
        }
        let entries = self.entries(sources, &lines_of(sources), library);
        let candidates: Vec<(usize, Why)> = (0..self.functions.len())
            .filter(|i| !test(*i)) // a test's file is no door of the software, whatever it defines
            .filter_map(|i| match entries.get(&i) {
                Some(false) => Some((i, Why::Entry)),
                Some(true) => None,
                None => frontier[i].then_some((i, Why::Frontier)),
            })
            .collect();
        // a candidate inside another one's module is not a door of its own: an entry that another candidate
        // reaches, a frontier that a candidate of its own folder reaches (in a cycle, the first in index order stays)
        let is_candidate: HashMap<usize, usize> = candidates.iter().enumerate().map(|(k, &(c, _))| (c, k)).collect();
        let reach: Vec<HashSet<usize>> = candidates
            .iter()
            .map(|&(c, _)| {
                let (mut seen, mut queue) = (HashSet::from([c]), VecDeque::from([c]));
                while let Some(i) = queue.pop_front() {
                    queue.extend(self.calls[i].iter().copied().filter(|n| seen.insert(*n)));
                }
                seen.retain(|n| *n != c && is_candidate.contains_key(n));
                seen
            })
            .collect();
        let inside = |k: usize| {
            let (c, why) = candidates[k];
            candidates.iter().enumerate().any(|(j, &(by, _))| {
                (why == Why::Entry || folder(by) == folder(c)) && reach[j].contains(&c) && !(reach[k].contains(&by) && c < by)
            })
        };
        (0..candidates.len()).filter(|k| !inside(*k)).map(|k| candidates[k]).collect()
    }

    /// The entries: function → whether it is a test's.
    fn entries(&self, sources: &BTreeMap<String, String>, lines: &HashMap<&str, Vec<&str>>, library: bool) -> HashMap<usize, bool> {
        let re = Rules::new();
        let mut out: HashMap<usize, bool> = HashMap::new();
        for (i, f) in self.functions.iter().enumerate() {
            let Some(text) = lines.get(f.path.as_str()) else { continue };
            let name = short_name(&f.symbol);
            let line = |n: i32| usize::try_from(n).ok().and_then(|n| text.get(n)).copied().unwrap_or("");
            if library && !is_method(&f.symbol) && !re.js_test_file.is_match(&f.path) {
                let defined = line(f.line);
                let public = (f.path.ends_with(".rs") && re.rust_public.is_match(defined))
                    || (f.path.ends_with(".py") && re.py_top.is_match(defined) && !name.starts_with('_'))
                    || (re.js_file.is_match(&f.path) && re.js_export.is_match(defined));
                if public {
                    out.insert(i, false);
                    continue;
                }
            }
            // attributes and decorators sit right above the definition, up to a blank line or another statement
            let mut above = Vec::new();
            let mut n = f.line.saturating_sub(1);
            while n >= 0 && above.len() < 80 {
                let t = line(n).trim();
                if t.is_empty() || re.block_edge.is_match(t) {
                    break;
                }
                above.push(t);
                n -= 1;
            }
            if f.path.ends_with(".rs") {
                let head = above.join("\n");
                if re.rust_test.is_match(&head) {
                    out.insert(i, true);
                } else if re.rust_entry.is_match(&head) || (name == "main" && re.rust_main_file.is_match(&f.path)) {
                    out.insert(i, false);
                }
            } else if f.path.ends_with(".py") {
                if above.iter().any(|l| re.py_fixture.is_match(l))
                    || (re.test_file.is_match(&f.path) && name.starts_with("test_"))
                    || re.pytest_hook.is_match(&name)
                {
                    out.insert(i, true);
                } else if above.iter().any(|l| re.py_entry.is_match(l)) {
                    out.insert(i, false);
                }
            }
        }
        // what a program names outside any function is what its process runs
        let mut main_line: HashMap<&str, Option<usize>> = HashMap::new();
        let mut js_role: HashMap<&str, Option<bool>> = HashMap::new();
        for (i, path, line) in self.named_outside.iter().filter(|(_, p, _)| p.ends_with(".py")) {
            let main = main_line.entry(path).or_insert_with(|| {
                lines.get(path.as_str()).and_then(|text| text.iter().position(|l| re.py_main.is_match(l)))
            });
            if main.is_some_and(|m| *line > m as i32) {
                out.entry(*i).or_insert(false);
            }
        }
        for (i, path, _) in self.named_outside.iter().filter(|(_, p, _)| re.js_file.is_match(p)) {
            let role = js_role.entry(path).or_insert_with(|| {
                if re.js_test_file.is_match(path) {
                    return Some(true);
                }
                sources.get(path).is_some_and(|text| re.js_run.is_match(text)).then_some(false)
            });
            if let Some(test) = *role {
                out.entry(*i).or_insert(test);
            }
        }
        out
    }
}

/// Why the code proposes a door.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// A `main`, a program, a decorated handler, a library's public function.
    Entry,
    /// A function that code of another folder calls.
    Frontier,
}

impl Why {
    pub fn name(self) -> &'static str {
        match self {
            Why::Entry => "entry",
            Why::Frontier => "frontier",
        }
    }
}

/// Each file's lines, without their `\r`.
fn lines_of(sources: &BTreeMap<String, String>) -> HashMap<&str, Vec<&str>> {
    sources.iter().map(|(p, t)| (p.as_str(), t.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect())).collect()
}

fn is_dunder(name: &str) -> bool {
    name.len() > 4 && name.starts_with("__") && name.ends_with("__") && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// The identifiers written as strings (three characters or more): reachable by their name.
fn quoted_names<'a>(text: &'a str, out: &mut HashSet<&'a str>) {
    let b = text.as_bytes();
    let quote = |i: usize| matches!(b.get(i), Some(b'"' | b'\'' | b'`'));
    let mut i = 0;
    while i < b.len() {
        if quote(i) && b.get(i + 1).is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_') {
            let mut j = i + 1;
            while b.get(j).is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_') {
                j += 1;
            }
            if j - i > 3 && quote(j) {
                out.insert(&text[i + 1..j]);
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }
}

/// The bench's own patterns (`scip.mjs`).
struct Rules {
    rust_entry: Regex,
    rust_test: Regex,
    rust_main_file: Regex,
    rust_public: Regex,
    py_entry: Regex,
    py_main: Regex,
    py_fixture: Regex,
    py_top: Regex,
    pytest_hook: Regex,
    test_file: Regex,
    block_edge: Regex,
    js_file: Regex,
    js_test_file: Regex,
    js_export: Regex,
    js_run: Regex,
}

impl Rules {
    fn new() -> Rules {
        let re = |pattern: &str| Regex::new(pattern).expect("a fixed pattern");
        Rules {
            rust_entry: re(r"#\[\s*(tool|pymodule|pyfunction|pymethods|no_mangle|wasm_bindgen|tokio::main|main)\b"),
            rust_test: re(r"#\[\s*(test|tokio::test|rstest|bench)\b"),
            rust_main_file: re(r"(^|/)(main\.rs|build\.rs|bin/)"),
            rust_public: re(r"^\s*pub(\([^)]*\))?\s+(async\s+)?(const\s+)?(unsafe\s+)?fn\b"),
            py_entry: re(concat!(
                r"^\s*@[\w.]*\.(?:[a-z]+_)?(get|post|put|patch|delete|route|websocket|tool|resource|prompt|on_event",
                r"|middleware|exception_handler|command|task|callback)\b"
            )),
            py_main: re(r#"^if\s+__name__\s*==\s*["']__main__["']\s*:"#),
            py_fixture: re(r"^\s*@pytest\.fixture\b"),
            py_top: re(r"^(async\s+)?def\s"),
            pytest_hook: re(r"^pytest_[a-z_]+$"),
            test_file: re(r"(^|/)(tests?|__tests__)/|(^|/)test_[^/]*\.py$|_test\.(py|rs)$"),
            block_edge: re(r"^(def |async def |class |fn |pub |impl |\}|\)\s*->|return\b)"),
            js_file: re(r"\.(m?js|cjs|jsx?|tsx?)$"),
            js_test_file: re(r"(^|/)(__tests__|tests?)/|\.(test|spec)\.[cm]?[jt]sx?$"),
            js_export: re(r"^\s*export\s"),
            js_run: re(concat!(
                r"(?m)process\.argv|import\.meta\.url\s*===|require\.main\s*===\s*module",
                r"|^(?:void\s+|await\s+)?main\s*\(\s*\)"
            )),
        }
    }
}
