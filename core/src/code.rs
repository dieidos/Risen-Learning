//! What the code says of itself, on the Map: the functions nothing reaches, the flows a static reading deduces,
//! and an Idea that changed its name. All of it as tokens under the salt: never a name, never a line of code.
//!
//! - **never reached**: no entry of the software and no trial reaches it. A chain nothing reaches opens one Choice, at
//!   its head. A function that only recovers from an error is reached by what calls it: it is never in this list. What a
//!   static reading cannot follow is uncertain, and never in it either.
//! - **deduced flows**: from one Idea to another through functions without a probe, as the code is written. The Map
//!   shows them apart from the flows that were observed.
//! - **renamed**: a known Idea whose function left the code, and a new one that gives the same results. It is said only
//!   when every repository the committed Map had read was read again, and when one Idea alone answers.
//! - **pruning**: two trials with the same inputs and the same outputs from the outside, one of which ran without some
//!   functions. A trial where anything failed is never the reference: what recovers from a failure is not useless.
//! - **doors from the code**: functions the team names as its doors (`.risen-learning/doors`), read without running
//!   anything. Each is an Idea at its own place; its module is what it reaches in the code without going through
//!   another door, and the flows between doors are deduced. Nothing is observed: the Map says so apart.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde_json::{json, Value};

pub use crate::key::{key, key_among, rust_types, Types};
use crate::graph::{is_method, Graph, Spans, Verdict};
use crate::ledger::{Passage, State};
use crate::map::Facts;
use crate::scip::Index;
use crate::tree::Refused;

/// A repository's index, with what the language read for it.
#[derive(Debug, Default)]
pub struct Source {
    /// What its functions' keys start with: empty for one repository, its name and `/` for several.
    pub prefix: String,
    /// File → its text: what says which functions are entries.
    pub texts: BTreeMap<String, String>,
    pub spans: Spans,
    /// The folders, under this root, that a deeper root holds: their files are read there, never twice.
    pub held: Vec<String>,
}

/// The manifests read beside the code: what says whether a repository is used from the outside.
const MANIFESTS: [&str; 2] = ["pyproject.toml", "package.json"];

impl Source {
    /// A library, a package: its public functions are its entries. Its own manifest says it.
    fn is_library(&self) -> bool {
        let package = self.texts.get("package.json").and_then(|t| serde_json::from_str::<Value>(t).ok());
        self.texts.contains_key("src/lib.rs")
            || self.texts.get("pyproject.toml").is_some_and(|t| t.contains("[build-system]"))
            || package.is_some_and(|p| p["private"] != json!(true) && ["main", "module", "exports"].iter().any(|k| !p[*k].is_null()))
    }

    /// From JSON: `{"prefix": "", "texts": {path: text}, "spans": {path: [[line, end], …]}, "held": [folder/, …]}`. A
    /// Python file without its spans has them read from its text.
    pub fn from_json(text: &str) -> Result<Source, Refused> {
        let v: Value = serde_json::from_str(text).map_err(|_| Refused::ContextMalformed)?;
        let read = || -> Option<Source> {
            let texts: BTreeMap<String, String> = serde_json::from_value(v.get("texts")?.clone()).ok()?;
            let mut spans = v.get("spans").map_or(Some(Spans::new()), |s| serde_json::from_value(s.clone()).ok())?;
            for (file, text) in texts.iter().filter(|(file, _)| file.ends_with(".py")) {
                spans.entry(file.clone()).or_insert_with(|| crate::python_spans::python_spans(text));
            }
            Some(Source {
                prefix: v.get("prefix").map_or(Some(""), Value::as_str)?.to_owned(),
                texts,
                spans,
                held: v.get("held").map_or(Some(Vec::new()), |h| serde_json::from_value(h.clone()).ok())?,
            })
        };
        read().ok_or(Refused::ContextMalformed)
    }

    /// The index without the documents a deeper root holds.
    fn own(&self, index: &[u8]) -> Result<Index, Refused> {
        let mut index = Index::read(index)?;
        index.documents.retain(|d| !self.held.iter().any(|h| d.path.starts_with(h.as_str())));
        Ok(index)
    }
}

/// The files an index speaks of, then the manifests: what the language reads before `read_code`, where they exist.
pub fn files(index: &[u8]) -> Result<Vec<String>, Refused> {
    let documents = Index::read(index)?.documents.into_iter().map(|d| d.path);
    Ok(documents.chain(MANIFESTS.map(str::to_owned)).collect())
}

/// A function's key, as the doors file and the Map name it: its repository's prefix first, but for Rust, whose path
/// starts with its crate already.
fn key_of(graph: &Graph, types: &Types, source: &Source, i: usize) -> String {
    let f = &graph.functions[i];
    let mut key = key_among(&graph.tool, &f.path, &f.symbol, types);
    if graph.tool != "rust-analyzer" {
        key.insert_str(0, &source.prefix);
    }
    key
}

/// The doors a repository's code proposes (E-1.6.b): each function's key, and why (`entry`,
/// `frontier`). Nothing runs; a person accepts or refuses each, and the doors file is what was accepted.
pub fn proposed(index: &[u8], source: &Source) -> Result<Vec<(String, &'static str)>, Refused> {
    let index = source.own(index)?;
    let graph = Graph::of(&index, &source.spans);
    let types = if graph.tool == "rust-analyzer" { rust_types(&index) } else { Types::new() };
    let proposals = graph.proposals(&source.texts, source.is_library());
    Ok(proposals.into_iter().map(|(i, why)| (key_of(&graph, &types, source, i), why.name())).collect())
}

/// The code of the repositories read in this run.
#[derive(Debug, Default)]
pub struct Code {
    repositories: BTreeSet<String>,
    verdicts: BTreeMap<String, Verdict>,
    calls: BTreeMap<String, BTreeSet<String>>,
    /// Idea → its function's token in the code.
    places: BTreeMap<String, String>,
    /// The doors named from the code: Ideas at their own place, with or without passages.
    doors: BTreeSet<String>,
    /// Unreached in a graph that found no entry of its own: unreached for sure once the team names its doors.
    entryless: BTreeSet<String>,
}

impl Code {
    pub(crate) fn place(&mut self, idea: String, place: String) {
        self.places.insert(idea, place);
    }

    /// Idea → its function's token in the code: what the run graph names a probed function by, when it saw it from
    /// above or below.
    pub(crate) fn places(&self) -> &BTreeMap<String, String> {
        &self.places
    }

    /// A door named from the code: the Idea of a function, at its own place (its token is the function's).
    pub(crate) fn door(&mut self, idea: String) {
        self.places.insert(idea.clone(), idea.clone());
        self.doors.insert(idea);
    }

    /// Whether the code read knows this function.
    pub(crate) fn knows(&self, token: &str) -> bool {
        self.verdicts.contains_key(token)
    }

    pub(crate) fn read(
        &mut self,
        index: &[u8],
        source: &Source,
        token: impl Fn(&str) -> String,
    ) -> Result<BTreeMap<String, String>, Refused> {
        let index = source.own(index)?;
        let graph = Graph::of(&index, &source.spans);
        let types = if graph.tool == "rust-analyzer" { rust_types(&index) } else { Types::new() };
        let verdicts = graph.verdicts(&source.texts, source.is_library());
        // without one entry found, a graph calls everything dead: it then says nothing
        let entered = verdicts.contains(&Verdict::Reached);
        let mut names = BTreeMap::new();
        let tokens: Vec<String> = (0..graph.functions.len())
            .map(|i| {
                let key = key_of(&graph, &types, source, i);
                let t = token(&key);
                names.insert(t.clone(), key);
                t
            })
            .collect();
        for (i, (t, verdict)) in tokens.iter().zip(&verdicts).enumerate() {
            let method = is_method(&graph.functions[i].symbol);
            if *verdict == Verdict::Unreached && !entered && !method {
                self.entryless.insert(t.clone());
            }
            let verdict = if *verdict == Verdict::Unreached && !(entered && !method) { Verdict::Uncertain } else { *verdict };
            // two functions of one name in one file are one key: the best reached of them speaks
            let known = self.verdicts.entry(t.clone()).or_insert(verdict);
            *known = verdict.min(*known);
            self.calls.entry(t.clone()).or_default().extend(graph.calls[i].iter().map(|c| tokens[*c].clone()));
        }
        self.repositories.insert(token(&format!("repository {}", source.prefix)));
        Ok(names)
    }

    /// What the code adds to a run's facts; nothing when no index was read.
    pub(crate) fn facts(&self, passages: &[Passage]) -> Option<CodeFacts> {
        if self.repositories.is_empty() {
            return None;
        }
        let ideas: BTreeSet<&String> = passages.iter().map(|p| &p.idea).collect();
        let places: BTreeMap<String, String> = self
            .places
            .iter()
            .filter(|(i, _)| ideas.contains(i) || self.doors.contains(*i))
            .map(|(i, p)| (i.clone(), p.clone()))
            .collect();
        // what ran is alive, and so is what it calls
        let mut alive: BTreeSet<&String> = BTreeSet::new();
        let reached = passages.iter().flat_map(|p| &p.reached);
        // what was observed may be known in the code under another key (a compiled file): `place` says it
        let mut queue: Vec<&String> =
            places.values().chain(reached.flat_map(|r| std::iter::once(r).chain(self.places.get(r)))).collect();
        while let Some(t) = queue.pop() {
            if alive.insert(t) {
                queue.extend(self.calls.get(t).into_iter().flatten());
            }
        }
        let unreached: BTreeSet<String> = self
            .verdicts
            .iter()
            // the doors the team names are the entries of a code that has none of its own (a library, a service)
            .filter(|(t, v)| (**v == Verdict::Unreached || (!self.doors.is_empty() && self.entryless.contains(*t))) && !alive.contains(t))
            .map(|(t, _)| t.clone())
            .collect();
        let doors: BTreeSet<String> = self.doors.iter().filter(|d| self.verdicts.contains_key(*d)).cloned().collect();
        Some(CodeFacts {
            repositories: self.repositories.clone(),
            modules: self.modules(&doors),
            doors,
            deduced: self.deduced(&places),
            heads: self.heads(&unreached),
            places,
            unreached,
            renamed: BTreeMap::new(),
        })
    }

    /// From one Idea to the next ones its code leads to, through functions without a probe.
    fn deduced(&self, places: &BTreeMap<String, String>) -> BTreeSet<(String, String)> {
        // a door under probe is at its place twice, by its own name and by its Idea's: the Idea's is the one kept, so
        // a flow is said once, in the tokens the passages use
        let mut idea_at: HashMap<&String, &String> = HashMap::new();
        for (idea, place) in places {
            let kept = idea_at.entry(place).or_insert(idea);
            if *kept == place {
                *kept = idea;
            }
        }
        let mut out = BTreeSet::new();
        for (&place, &idea) in &idea_at {
            let mut seen = BTreeSet::from([place]);
            let mut queue = vec![place];
            while let Some(t) = queue.pop() {
                for next in self.calls.get(t).into_iter().flatten().filter(|n| seen.insert(n)) {
                    match idea_at.get(next) {
                        Some(other) => drop(out.insert((idea.clone(), (*other).clone()))),
                        None => queue.push(next),
                    }
                }
            }
        }
        out
    }

    /// Each function a door reaches in the code without going through another door → that door; a function two
    /// doors reach belongs to the first, in token order (the same code gives the same modules).
    fn modules(&self, doors: &BTreeSet<String>) -> BTreeMap<String, String> {
        let mut out = BTreeMap::new();
        for door in doors {
            let mut seen = BTreeSet::from([door]);
            let mut queue = vec![door];
            while let Some(t) = queue.pop() {
                for next in self.calls.get(t).into_iter().flatten().filter(|n| !doors.contains(*n) && seen.insert(n)) {
                    out.entry(next.clone()).or_insert_with(|| door.clone());
                    queue.push(next);
                }
            }
        }
        out
    }

    /// The functions no other unreached function calls; of a ring that calls itself, its first.
    fn heads(&self, unreached: &BTreeSet<String>) -> BTreeSet<String> {
        let within = |t: &String| self.calls.get(t).into_iter().flatten().filter(|c| unreached.contains(*c));
        let called: BTreeSet<&String> = unreached.iter().flat_map(|t| within(t).filter(move |c| *c != t)).collect();
        let mut covered: BTreeSet<&String> = BTreeSet::new();
        let mut out = BTreeSet::new();
        let first = unreached.iter().filter(|t| !called.contains(t));
        for head in first.chain(unreached) {
            if covered.contains(head) {
                continue;
            }
            out.insert(head.clone());
            let mut queue = vec![head];
            while let Some(t) = queue.pop() {
                if covered.insert(t) {
                    queue.extend(within(t));
                }
            }
        }
        out
    }
}

/// What the code says, on the committed Map.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CodeFacts {
    /// The repositories read, as tokens.
    pub repositories: BTreeSet<String>,
    /// Idea → its function's token in the code.
    pub places: BTreeMap<String, String>,
    /// Every function nothing reaches.
    pub unreached: BTreeSet<String>,
    /// The first of each chain nothing reaches: what a Choice is opened on. Not committed.
    heads: BTreeSet<String>,
    /// (Idea, Idea): a flow the code leads to.
    pub deduced: BTreeSet<(String, String)>,
    /// Idea → the one it became.
    pub renamed: BTreeMap<String, String>,
    /// The doors named from the code that the code knows.
    pub doors: BTreeSet<String>,
    /// A function → the door whose module it belongs to, as the code is written (never observed).
    pub modules: BTreeMap<String, String>,
}

impl CodeFacts {
    pub(crate) fn to_value(&self) -> Value {
        let mut v = json!({
            "repositories": self.repositories, "places": self.places, "unreached": self.unreached,
            "deduced": self.deduced, "renamed": self.renamed,
        });
        if !self.doors.is_empty() {
            v["doors"] = json!(self.doors);
            v["modules"] = json!(self.modules);
        }
        v
    }

    pub(crate) fn from_value(v: &Value) -> Result<CodeFacts, Refused> {
        let part = |key: &str| v[key].clone();
        let bad = |_| Refused::MapMalformed;
        Ok(CodeFacts {
            repositories: serde_json::from_value(part("repositories")).map_err(bad)?,
            places: serde_json::from_value(part("places")).map_err(bad)?,
            unreached: serde_json::from_value(part("unreached")).map_err(bad)?,
            heads: BTreeSet::new(),
            deduced: serde_json::from_value(part("deduced")).map_err(bad)?,
            renamed: serde_json::from_value(part("renamed")).map_err(bad)?,
            doors: if v["doors"].is_null() { BTreeSet::new() } else { serde_json::from_value(part("doors")).map_err(bad)? },
            modules: if v["modules"].is_null() { BTreeMap::new() } else { serde_json::from_value(part("modules")).map_err(bad)? },
        })
    }

    /// The heads of the chains that were not known as unreached.
    pub(crate) fn newly_unreached(&self, known: Option<&CodeFacts>) -> Vec<String> {
        self.heads.iter().filter(|t| !known.is_some_and(|k| k.unreached.contains(*t))).cloned().collect()
    }

    /// The doors named since the committed Map, and those it had that are no longer on it: what an agent changes in
    /// `.risen-learning/doors` is a Choice too. Said only when every repository the committed Map read was read again.
    pub(crate) fn changed_doors(&self, known: Option<&CodeFacts>) -> (Vec<String>, Vec<String>) {
        match known {
            Some(k) if k.repositories.is_subset(&self.repositories) => {
                (self.doors.difference(&k.doors).cloned().collect(), k.doors.difference(&self.doors).cloned().collect())
            }
            _ => (Vec::new(), Vec::new()),
        }
    }

    pub(crate) fn merged(&self, newer: &CodeFacts) -> CodeFacts {
        let mut out = self.clone();
        // what was read again replaces what was said; a repository left out keeps what it had
        if self.repositories.is_subset(&newer.repositories) {
            out.unreached = newer.unreached.clone();
            out.doors = newer.doors.clone();
            out.modules = newer.modules.clone();
        } else {
            out.unreached.extend(newer.unreached.iter().cloned());
            out.doors.extend(newer.doors.iter().cloned());
            out.modules.extend(newer.modules.iter().map(|(f, d)| (f.clone(), d.clone())));
        }
        out.repositories.extend(newer.repositories.iter().cloned());
        out.places.extend(newer.places.iter().map(|(i, p)| (i.clone(), p.clone())));
        out.deduced.extend(newer.deduced.iter().cloned());
        out.heads = BTreeSet::new();
        out
    }
}

/// The known Ideas whose function left the code, each with the one new Idea that gives the same results.
pub(crate) fn renames(known: &Facts, current: &Facts, code: &Code) -> BTreeMap<String, String> {
    let Some(before) = known.code.as_ref().filter(|k| k.repositories.is_subset(&code.repositories)) else {
        return BTreeMap::new();
    };
    let results = |facts: &'_ Facts, idea: &str| -> BTreeMap<String, String> {
        facts.results.iter().filter(|((i, _), _)| i == idea).map(|((_, x), y)| (x.clone(), y.clone())).collect()
    };
    let fresh: Vec<(&String, BTreeMap<String, String>)> =
        current.ideas.keys().filter(|i| !known.ideas.contains_key(*i)).map(|i| (i, results(current, i))).collect();
    let mut out = BTreeMap::new();
    for (old, place) in &before.places {
        if code.verdicts.contains_key(place) || current.ideas.contains_key(old) {
            continue;
        }
        let was = results(known, old);
        let same = |now: &BTreeMap<String, String>| {
            let mut shared = was.iter().filter_map(|(x, y)| now.get(x).map(|z| y == z)).peekable();
            shared.peek().is_some() && shared.all(|equal| equal)
        };
        let answers: Vec<&String> = fresh.iter().filter(|(_, now)| same(now)).map(|(i, _)| *i).collect();
        if let [one] = answers[..] {
            out.insert(old.clone(), one.clone());
        }
    }
    let mut taken: BTreeMap<String, usize> = BTreeMap::new();
    out.values().for_each(|new| *taken.entry(new.clone()).or_default() += 1);
    out.retain(|_, new| taken[new] == 1); // two lost Ideas for one new: nobody can say which
    out
}

impl Facts {
    /// The same facts, each renamed Idea under its new token.
    pub(crate) fn renamed(&self, renames: &BTreeMap<String, String>) -> Facts {
        if renames.is_empty() {
            return self.clone();
        }
        let now = |t: &String| renames.get(t).unwrap_or(t).clone();
        let pair = |(a, b): &(String, String)| if now(a) <= now(b) { (now(a), now(b)) } else { (now(b), now(a)) };
        let mut f = self.clone();
        f.ideas = self.ideas.iter().map(|(i, n)| (now(i), *n)).collect();
        f.flows = self.flows.iter().map(|((a, b), n)| ((now(a), now(b)), *n)).collect();
        f.callers = self.callers.iter().map(|(i, who)| (now(i), who.clone())).collect();
        f.results = self.results.iter().map(|((i, x), y)| ((now(i), x.clone()), y.clone())).collect();
        f.duplicates = self.duplicates.iter().map(pair).collect();
        f.repeated = self.repeated.iter().map(|(i, x)| (now(i), x.clone())).collect();
        f.modules = self.modules.iter().map(|(function, door)| (function.clone(), now(door))).collect();
        f.bypasses = self.bypasses.iter().map(|(a, function, d)| (now(a), function.clone(), now(d))).collect();
        f.marks = self.marks.iter().map(|(m, i, about)| (m.clone(), now(i), about.clone())).collect();
        f.prunings = self.prunings.iter().map(|s| s.iter().map(now).collect::<BTreeSet<_>>().into_iter().collect()).collect();
        if let Some(code) = &mut f.code {
            code.places.retain(|i, _| !renames.contains_key(i));
            code.deduced = code.deduced.iter().map(|(a, b)| (now(a), now(b))).collect();
            code.renamed.extend(renames.iter().map(|(a, b)| (a.clone(), b.clone())));
        }
        f
    }
}

/// What some trials do without: (the Ideas and functions left out) → the passages compared, the reference's first.
pub(crate) fn prunings(passages: &[Passage]) -> BTreeMap<Vec<String>, Vec<u64>> {
    #[derive(Default)]
    struct Trial<'a> {
        outer: BTreeMap<(&'a str, &'a str), &'a str>,
        ids: Vec<u64>,
        ran: BTreeSet<&'a String>,
        failed: bool,
    }
    let mut trials: BTreeMap<&String, Trial> = BTreeMap::new();
    for p in passages.iter().filter(|p| p.context.again.is_none()) {
        let Some(label) = &p.context.trial else { continue };
        let t = trials.entry(label).or_default();
        t.ran.insert(&p.idea);
        t.ran.extend(&p.reached);
        match (&p.output, p.state) {
            (Some(output), State::Done) if p.context.parent.is_none() => {
                let before = t.outer.insert((&p.idea, &p.input), output);
                t.failed |= before.is_some_and(|b| b != output); // it does not always give the same: no reference
                t.ids.push(p.id);
            }
            (_, State::Done) => {}
            _ => t.failed = true,
        }
    }
    let mut alike: BTreeMap<&BTreeMap<(&str, &str), &str>, Vec<&Trial>> = BTreeMap::new();
    for t in trials.values().filter(|t| !t.failed && !t.outer.is_empty()) {
        alike.entry(&t.outer).or_default().push(t);
    }
    let caller = |p: &Passage| p.context.parent.map(|id| &passages[id as usize - 1].idea);
    let mut out = BTreeMap::new();
    for group in alike.values() {
        for reference in group {
            for variant in group.iter().filter(|v| v.ran.len() < reference.ran.len() && v.ran.is_subset(&reference.ran)) {
                let without: BTreeSet<&String> = reference.ran.difference(&variant.ran).copied().collect();
                // of what is left out, only what something kept was calling
                let mut first: BTreeSet<String> = BTreeSet::new();
                for p in passages {
                    if without.contains(&p.idea) {
                        if caller(p).is_none_or(|c| !without.contains(c)) {
                            first.insert(p.idea.clone());
                        }
                    } else {
                        first.extend(p.reached.iter().filter(|f| without.contains(f)).cloned());
                    }
                }
                let thread = reference.ids.iter().chain(&variant.ids).copied().collect();
                out.entry(first.into_iter().collect::<Vec<_>>()).or_insert(thread);
            }
        }
    }
    out
}
