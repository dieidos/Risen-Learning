//! The Map: what the passages say of the architecture, and what is new since the Map the team committed.
//!
//! A Map holds *facts*, all of them fingerprints and tokens, never a value or a name:
//! - the Ideas seen, and how many passages each;
//! - the flows: which Idea ran inside which (from the passages' `parent`);
//! - the callers: who triggered which Idea from the outside (`who`, on a passage no probe called: inside, it is the
//!   code that calls, and that is a flow). The caller's code is kept as a token under the salt, never in clear;
//! - the results: for an Idea and an input, the output it gave;
//! - the duplicates: two Ideas that give the same output for the same input, and never differ;
//! - the repeated works: one Idea run twice on the same input, for one result, inside one caller;
//! - the modules: a door (a probed Idea) and the functions without a probe it reaches, observed around the probes;
//! - the bypasses: a door that reaches a function of another door's module without passing through that door;
//! - the prunings, and what the code itself says (`code.rs`).
//!
//! In nobody decides yet (deciding is done in the AI tool): « new » means « new since the last
//! committed Map ». A fact already in the committed Map is silent; any other opens a Choice. A Choice
//! never says « validated ».
//!
//! The Map's structure is also written in Dieidos lines (`lines`): the Ideas as voices of the machine `sdk`, the flows
//! as lines between two voices. The lines are judged by the one analyser of the Language before they are given.

use std::collections::{BTreeMap, BTreeSet};

use hmac::{Hmac, Mac};
use serde_json::{json, Value};
use sha2::Sha256;

use crate::code::CodeFacts;
use crate::fingerprint::Salt;
use crate::ledger::{Passage, State};
pub use crate::select::{thread, Selection};
use crate::tree::Refused;

/// The natures of a Choice the Map opens, in the order they are listed: 's, then 's.
pub const NATURES: [&str; 12] = [
    "first_flow", "bypassed_door", "first_caller", "changed_trial", "duplicate", "repeated_work",
    "renamed", "never_reached", "pruning", "door_named", "door_gone", //,: what the doors file says changed
    "raised_hand", //: `use_choice("…")` from the inside
];

/// The three rules the replay reads: the natures that break each. Every other nature is
/// new (E-2.c), for a person to decide.
pub const THREE: [(&str, &[&str]); 3] = [
    ("duplicate", &["duplicate", "repeated_work"]),
    ("contradiction", &["changed_trial", "bypassed_door"]),
    ("silo", &["never_reached", "pruning"]),
];

/// What the replay reads a nature as, if any of the three: `duplicate`, `contradiction` or `silo`.
pub fn replay_of(nature: &str) -> Option<&'static str> {
    THREE.iter().find(|(_, natures)| natures.contains(&nature)).map(|(word, _)| *word)
}

/// What a Map knows. Every set is ordered: the same passages give the same Map, byte for byte.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Facts {
    /// The revision the Map was made at, as the developer named it.
    pub revision: Option<String>,
    /// Idea → its number of passages.
    pub ideas: BTreeMap<String, u64>,
    /// (caller Idea, called Idea) → how many times.
    pub flows: BTreeMap<(String, String), u64>,
    /// The rest of the graph the probes ran, beside the flows between Ideas: (caller, callee) → how many
    /// times, every node a token, probed or not: the real call stacks above each probe, and the calls observed under it. Each edge was
    /// run, none deduced from the index. Kept as edges only: upstream, downstream, the order and the
    /// cycles are read from them.
    pub graph: BTreeMap<(String, String), u64>,
    /// (Idea, caller's token).
    pub callers: BTreeSet<(String, String)>,
    /// (Idea, input) → output.
    pub results: BTreeMap<(String, String), String>,
    /// (Idea, Idea), the smaller token first.
    pub duplicates: BTreeSet<(String, String)>,
    /// (Idea, input).
    pub repeated: BTreeSet<(String, String)>,
    /// A function without a probe → the door whose module it belongs to: the first door seen reaching it.
    pub modules: BTreeMap<String, String>,
    /// (door that went round, function reached, door of its module).
    pub bypasses: BTreeSet<(String, String, String)>,
    /// What these trials do not need: the Ideas and functions without which a trial gives the same.
    pub prunings: BTreeSet<Vec<String>>,
    /// What passages were marked with: (mark, Idea, what it is about): a raised hand, and 's marks.
    pub marks: BTreeSet<(String, String, String)>,
    /// What the code itself says, when its index was read (`code.rs`).
    pub code: Option<CodeFacts>,
    /// What tells the salt this Map was saved with: a token, as an Idea's. A Map and the salt of another one match
    /// nothing. Absent before 0.1.2, and never a line.
    pub salt_mark: Option<String>,
}

/// The name whose token a saved Map keeps as [`Facts::salt_mark`].
pub const SALT_MARK: &str = "risen-learning: the salt of this Map";

/// A Choice opened by the Map: something new since the committed Map, for a person to decide in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    /// 32 hex digits: the same nature on the same point is the same Choice, on every machine of the team.
    pub id: String,
    pub nature: &'static str,
    /// 16 hex digits: what the Choice is about. One Idea: its token; a pair: a token of the ordered pair.
    pub point: String,
    /// The Ideas (and, for a first caller, the caller's token) it is about.
    pub subject: Vec<String>,
    /// The passages that opened it: its thread.
    pub thread: Vec<u64>,
    /// The trial of its first passage, when there is one.
    pub trial: Option<String>,
    /// The revision of the committed Map it is new against; none when no Map was committed yet.
    pub since: Option<String>,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn mac(salt: &Salt, domain: &[u8], parts: &[&str]) -> Vec<u8> {
    let mut m = Hmac::<Sha256>::new_from_slice(salt.bytes()).expect("HMAC takes a key of any length");
    m.update(domain);
    for part in parts {
        m.update(part.as_bytes());
        m.update(b"\0");
    }
    m.finalize().into_bytes().to_vec()
}

/// The point of a Choice: the Idea's own token for one Idea; a token of the ordered parts otherwise.
pub fn point(salt: &Salt, subject: &[String]) -> String {
    match subject {
        [one] => one.clone(),
        parts => hex(&mac(salt, b"rl-point-v1\0", &parts.iter().map(String::as_str).collect::<Vec<_>>())[..8]),
    }
}

/// The token of a caller's code: 16 hex digits under the salt. The code itself stays where it was given.
pub fn who_token(salt: &Salt, who: &str) -> String {
    hex(&mac(salt, b"rl-who-v1\0", &[who])[..8])
}

/// The id of a Choice: its nature and its point, under the salt.
pub fn choice_id(salt: &Salt, nature: &str, point: &str) -> String {
    hex(&mac(salt, b"rl-choice-v1\0", &[nature, point])[..16])
}

impl Facts {
    /// The facts of a run's passages. A second run (`again`) counts as a passage, never as a result.
    pub fn of(salt: &Salt, passages: &[Passage], revision: Option<&str>) -> Facts {
        let mut f = Facts { revision: revision.map(str::to_owned), ..Facts::default() };
        let idea_of = |id: u64| passages.get(id as usize - 1).map(|p| p.idea.clone());
        let mut seen_under: BTreeMap<(u64, String, String), String> = BTreeMap::new();
        for p in passages {
            *f.ideas.entry(p.idea.clone()).or_insert(0) += 1;
            if let Some(caller) = p.context.parent.and_then(idea_of) {
                *f.flows.entry((caller, p.idea.clone())).or_insert(0) += 1;
            }
            // the stack above, from the entry down to the probe: each caller calls the next
            let mut below = &p.idea;
            for caller in &p.upstream {
                if caller != below {
                    *f.graph.entry((caller.clone(), below.clone())).or_insert(0) += 1;
                }
                below = caller;
            }
            for edge in &p.edges {
                *f.graph.entry(edge.clone()).or_insert(0) += 1;
            }
            f.marks.extend(p.marks.iter().map(|(mark, about)| (mark.to_string(), p.idea.clone(), about.clone())));
            if let (Some(who), None) = (&p.context.who, p.context.parent) {
                f.callers.insert((p.idea.clone(), who_token(salt, who)));
            }
            if p.context.again.is_some() || p.state != State::Done {
                continue;
            }
            let Some(output) = p.output.clone() else { continue };
            f.results.entry((p.idea.clone(), p.input.clone())).or_insert_with(|| output.clone());
            if let Some(parent) = p.context.parent {
                let key = (parent, p.idea.clone(), p.input.clone());
                match seen_under.get(&key) {
                    Some(before) if *before == output => {
                        f.repeated.insert((p.idea.clone(), p.input.clone()));
                    }
                    Some(_) => {}
                    None => {
                        seen_under.insert(key, output);
                    }
                }
            }
        }
        f.duplicates = duplicates(&f.results);
        let (modules, bypasses) = modules_and_bypasses(passages, &BTreeMap::new());
        f.modules = modules;
        f.bypasses = bypasses;
        f.prunings = crate::code::prunings(passages).into_keys().collect();
        f
    }

    /// The facts as JSON: what is committed beside the lines.
    pub fn to_json(&self) -> String {
        let pairs = |set: &BTreeSet<(String, String)>| set.iter().map(|(a, b)| json!([a, b])).collect::<Vec<_>>();
        let mut v = json!({
            "version": 1,
            "revision": self.revision,
            "ideas": self.ideas,
            "flows": self.flows.iter().map(|((a, b), n)| json!([a, b, n])).collect::<Vec<_>>(),
            "callers": pairs(&self.callers),
            "results": self.results.iter().map(|((i, x), y)| json!([i, x, y])).collect::<Vec<_>>(),
            "duplicates": pairs(&self.duplicates),
            "repeated": pairs(&self.repeated),
            "modules": self.modules,
            "bypasses": self.bypasses.iter().map(|(a, f, d)| json!([a, f, d])).collect::<Vec<_>>(),
        });
        if !self.graph.is_empty() {
            // upstream first; the cycles are said, never stored as such (read back from the edges)
            let ordered = self.ordered();
            v["graph"] = json!(ordered.sort(self.graph.keys()).into_iter().map(|e| json!([e.0, e.1, self.graph[e]])).collect::<Vec<_>>());
            if !ordered.cycles.is_empty() {
                v["cycles"] = json!(ordered.cycles);
            }
        }
        if let Some(salt) = &self.salt_mark {
            v["salt_mark"] = json!(salt);
        }
        if !self.prunings.is_empty() {
            v["prunings"] = json!(self.prunings);
        }
        if !self.marks.is_empty() {
            v["marks"] = json!(self.marks);
        }
        if let Some(code) = &self.code {
            v["code"] = code.to_value();
        }
        serde_json::to_string_pretty(&v).expect("facts serialise") + "\n"
    }

    /// Facts from their JSON. A Map of another version, or not a Map, is refused by name.
    pub fn from_json(text: &str) -> Result<Facts, Refused> {
        let v: Value = serde_json::from_str(text).map_err(|_| Refused::MapMalformed)?;
        if v["version"] != json!(1) {
            return Err(Refused::MapMalformed);
        }
        let text_of = |x: &Value| x.as_str().map(str::to_owned).ok_or(Refused::MapMalformed);
        let rows = |key: &str| v[key].as_array().cloned().ok_or(Refused::MapMalformed);
        let pair = |row: &Value| Ok::<_, Refused>((text_of(&row[0])?, text_of(&row[1])?));
        let mut f = Facts { revision: v["revision"].as_str().map(str::to_owned), ..Facts::default() };
        for (idea, n) in v["ideas"].as_object().ok_or(Refused::MapMalformed)? {
            f.ideas.insert(idea.clone(), n.as_u64().ok_or(Refused::MapMalformed)?);
        }
        for row in rows("flows")? {
            f.flows.insert(pair(&row)?, row[2].as_u64().ok_or(Refused::MapMalformed)?);
        }
        for row in rows("callers")? {
            f.callers.insert(pair(&row)?);
        }
        for row in rows("results")? {
            f.results.insert(pair(&row)?, text_of(&row[2])?);
        }
        for row in rows("duplicates")? {
            f.duplicates.insert(pair(&row)?);
        }
        for row in rows("repeated")? {
            f.repeated.insert(pair(&row)?);
        }
        for (function, door) in v["modules"].as_object().ok_or(Refused::MapMalformed)? {
            f.modules.insert(function.clone(), text_of(door)?);
        }
        for row in rows("bypasses")? {
            let (a, function) = pair(&row)?;
            f.bypasses.insert((a, function, text_of(&row[2])?));
        }
        for row in v.get("graph").and_then(Value::as_array).into_iter().flatten() {
            f.graph.insert(pair(row)?, row[2].as_u64().ok_or(Refused::MapMalformed)?);
        }
        if let Some(sets) = v.get("prunings") {
            f.prunings = serde_json::from_value(sets.clone()).map_err(|_| Refused::MapMalformed)?;
        }
        if let Some(marks) = v.get("marks") {
            f.marks = serde_json::from_value(marks.clone()).map_err(|_| Refused::MapMalformed)?;
        }
        f.code = v.get("code").map(CodeFacts::from_value).transpose()?;
        f.salt_mark = v.get("salt_mark").map(text_of).transpose()?;
        Ok(f)
    }

    /// The known facts joined with new ones: what the next committed Map holds.
    pub fn merged(&self, newer: &Facts) -> Facts {
        let mut f = self.clone();
        f.revision = newer.revision.clone().or(f.revision);
        for (k, n) in &newer.ideas {
            *f.ideas.entry(k.clone()).or_insert(0) += n;
        }
        for (k, n) in &newer.flows {
            *f.flows.entry(k.clone()).or_insert(0) += n;
        }
        for (k, n) in &newer.graph {
            *f.graph.entry(k.clone()).or_insert(0) += n;
        }
        f.callers.extend(newer.callers.iter().cloned());
        for (k, y) in &newer.results {
            f.results.insert(k.clone(), y.clone()); // the newer output is what the code gives now
        }
        f.repeated.extend(newer.repeated.iter().cloned());
        for (function, door) in &newer.modules {
            f.modules.entry(function.clone()).or_insert_with(|| door.clone()); // a module keeps its first door
        }
        f.bypasses.extend(newer.bypasses.iter().cloned());
        f.duplicates = duplicates(&f.results).union(&self.duplicates).cloned().collect();
        f.prunings.extend(newer.prunings.iter().cloned());
        f.marks.extend(newer.marks.iter().cloned());
        f.code = match (f.code, &newer.code) {
            (Some(known), Some(code)) => Some(known.merged(code)),
            (known, code) => known.or_else(|| code.clone()),
        };
        f.salt_mark = f.salt_mark.or_else(|| newer.salt_mark.clone());
        f
    }

    /// The graph laid out upstream to downstream, its cycles folded: the Ideas and every node of
    /// the graph, through its edges and the flows.
    pub fn ordered(&self) -> crate::order::Ordered {
        crate::order::order(self.ideas.keys(), self.graph.keys().chain(self.flows.keys()))
    }

    /// What reaches `token` and what it reaches, through the graph run: (upstream, downstream), each in
    /// the Map's order, the token itself left out.
    pub fn around(&self, token: &str) -> (Vec<String>, Vec<String>) {
        let mut forward: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        let mut backward: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for (a, b) in self.graph.keys().chain(self.flows.keys()) {
            forward.entry(a).or_default().push(b);
            backward.entry(b).or_default().push(a);
        }
        let reach = |next: &BTreeMap<&str, Vec<&str>>| {
            let mut seen: BTreeSet<String> = BTreeSet::from([token.to_owned()]);
            let mut todo = vec![token.to_owned()];
            while let Some(n) = todo.pop() {
                for m in next.get(n.as_str()).into_iter().flatten() {
                    if seen.insert(m.to_string()) {
                        todo.push(m.to_string());
                    }
                }
            }
            seen.remove(token);
            seen
        };
        let (up, down) = (reach(&backward), reach(&forward));
        let ordered = self.ordered();
        let laid = |set: &BTreeSet<String>| ordered.nodes.iter().filter(|n| set.contains(*n)).cloned().collect();
        (laid(&up), laid(&down))
    }

    /// The Map's structure in Dieidos lines, upstream to downstream: every node as a voice of `sdk`,
    /// eight to a line, in the Map's order; then one line per call, the caller's place first. A call inside a folded
    /// cycle is not a line: the cycle is one node.
    pub fn lines(&self) -> String {
        let voice = |token: &str| format!("i{token}");
        let mut out = String::new();
        let ordered = self.ordered();
        let tokens: Vec<&String> = ordered.nodes.iter().collect();
        // a line of one voice after the first is refused by the Language (LINE_REFUSED): 8k + 1 Ideas end on 7 and 2
        let mut chunks: Vec<&[&String]> = tokens.chunks(8).collect();
        if let [.., last, alone] = chunks.as_slice() {
            if alone.len() == 1 {
                let (seven, two) = tokens[tokens.len() - last.len() - 1..].split_at(7);
                let n = chunks.len();
                chunks[n - 2] = seven;
                chunks[n - 1] = two;
            }
        }
        for chunk in chunks {
            let names: Vec<String> = chunk.iter().map(|t| voice(t)).collect();
            out.push_str(&format!("[sdk] [voix {}]\n", names.join(" ")));
        }
        let calls: BTreeSet<&(String, String)> = self.graph.keys().chain(self.flows.keys()).collect();
        for (a, b) in ordered.sort(calls) {
            if a != b && !ordered.inside(a, b) {
                out.push_str(&format!("[sdk.{} → sdk.{}]\n", voice(a), voice(b)));
            }
        }
        out
    }
}

/// Ideas that share at least one input, give the same output for every input they share, and are not one Idea.
fn duplicates(results: &BTreeMap<(String, String), String>) -> BTreeSet<(String, String)> {
    let mut by_idea: BTreeMap<&String, BTreeMap<&String, &String>> = BTreeMap::new();
    for ((idea, input), output) in results {
        by_idea.entry(idea).or_default().insert(input, output);
    }
    let ideas: Vec<_> = by_idea.iter().collect();
    let mut out = BTreeSet::new();
    for (i, (a, ra)) in ideas.iter().enumerate() {
        for (b, rb) in &ideas[i + 1..] {
            let shared: Vec<_> = ra.keys().filter(|x| rb.contains_key(*x)).collect();
            if !shared.is_empty() && shared.iter().all(|x| ra[*x] == rb[*x]) {
                out.insert(((**a).clone(), (**b).clone()));
            }
        }
    }
    out
}

/// A function without a probe → the door of its module.
type Modules = BTreeMap<String, String>;
/// (door that went round, function reached, door of its module).
type Bypasses = BTreeSet<(String, String, String)>;

/// The bypasses a run shows against the committed Map's modules: the one computation, read by [`choices`] and by the
/// save, which refuses them, whatever the order of the calls.
pub(crate) fn bypasses_against(passages: &[Passage], known: &BTreeMap<String, String>) -> BTreeSet<(String, String, String)> {
    modules_and_bypasses(passages, known).1
}

/// The modules of a run (a function → the first door seen reaching it, the known ones first) and its bypasses: a
/// passage of a door that reaches a function of another door's module, without running inside that door.
fn modules_and_bypasses(passages: &[Passage], known: &Modules) -> (Modules, Bypasses) {
    let mut modules = known.clone();
    let firsts: Vec<&Passage> = passages.iter().filter(|p| p.context.again.is_none()).collect();
    for p in &firsts {
        for function in &p.reached {
            modules.entry(function.clone()).or_insert_with(|| p.idea.clone());
        }
    }
    let inside = |p: &Passage, door: &str| {
        let mut up = p.context.parent;
        while let Some(id) = up {
            let caller = &passages[id as usize - 1];
            if caller.idea == door {
                return true;
            }
            up = caller.context.parent;
        }
        false
    };
    let mut bypasses = BTreeSet::new();
    for p in &firsts {
        for function in &p.reached {
            let door = &modules[function];
            if door != &p.idea && !inside(p, door) {
                bypasses.insert((p.idea.clone(), function.clone(), door.clone()));
            }
        }
    }
    (modules, bypasses)
}

/// The Choices a run opens against the committed Map (`known`; empty when none was committed).
pub fn choices(salt: &Salt, passages: &[Passage], current: &Facts, known: &Facts) -> Vec<Choice> {
    let mut out = Vec::new();
    let mut open = |nature: &'static str, subject: Vec<String>, thread: Vec<u64>| {
        out.push(Choice::open(salt, passages, known, nature, subject, thread));
    };
    let first_results = |pred: &dyn Fn(&Passage) -> bool| passages.iter().filter(|p| pred(p)).map(|p| p.id).collect::<Vec<u64>>();
    let idea_of = |id: Option<u64>| id.and_then(|i| passages.get(i as usize - 1)).map(|p| p.idea.clone());

    for (a, b) in current.flows.keys().filter(|k| !known.flows.contains_key(*k)) {
        let thread = first_results(&|p| &p.idea == b && idea_of(p.context.parent).as_ref() == Some(a));
        open("first_flow", vec![a.clone(), b.clone()], thread);
    }
    // a bypass is never known (a Map committed before holds some: they are shown again, code 1)
    for (round, function, door) in &bypasses_against(passages, &known.modules) {
        let thread = first_results(&|p| &p.idea == round && p.reached.contains(function) && p.context.again.is_none());
        open("bypassed_door", vec![round.clone(), function.clone(), door.clone()], thread);
    }
    for (idea, who) in current.callers.iter().filter(|k| !known.callers.contains(*k)) {
        let thread = first_results(&|p| {
            &p.idea == idea && p.context.parent.is_none() && p.context.who.as_deref().map(|w| who_token(salt, w)).as_ref() == Some(who)
        });
        open("first_caller", vec![idea.clone(), who.clone()], thread);
    }
    // a trial that changes names the first Idea where the change appears: a changed passage whose own callee changed
    // is explained by it, and joins the thread of the callee's Choice instead of opening its own
    let changed: BTreeSet<u64> = passages
        .iter()
        .filter(|p| p.context.again.is_none() && p.state == State::Done)
        .filter(|p| {
            let before = known.results.get(&(p.idea.clone(), p.input.clone()));
            before.is_some() && before != p.output.as_ref()
        })
        .map(|p| p.id)
        .collect();
    let explained = |id: u64| changed.iter().any(|c| passages[*c as usize - 1].context.parent == Some(id));
    let mut origins: BTreeMap<&String, Vec<u64>> = BTreeMap::new();
    for id in changed.iter().copied().filter(|id| !explained(*id)) {
        let p = &passages[id as usize - 1];
        let thread = origins.entry(&p.idea).or_default();
        thread.push(id);
        let mut up = p.context.parent;
        while let Some(caller) = up.filter(|c| changed.contains(c)) {
            thread.push(caller);
            up = passages[caller as usize - 1].context.parent;
        }
    }
    for (idea, mut thread) in origins {
        thread.sort_unstable();
        thread.dedup();
        open("changed_trial", vec![idea.clone()], thread);
    }
    for (a, b) in current.duplicates.iter().filter(|k| !known.duplicates.contains(*k)) {
        let thread = first_results(&|p| (&p.idea == a || &p.idea == b) && p.context.again.is_none());
        open("duplicate", vec![a.clone(), b.clone()], thread);
    }
    let mut repeated: BTreeMap<&String, Vec<u64>> = BTreeMap::new();
    for (idea, input) in current.repeated.iter().filter(|k| !known.repeated.contains(*k)) {
        let ids = first_results(&|p| &p.idea == idea && &p.input == input && p.context.again.is_none());
        repeated.entry(idea).or_default().extend(ids);
    }
    for (idea, thread) in repeated {
        open("repeated_work", vec![idea.clone()], thread);
    }
    let prunings = crate::code::prunings(passages);
    for (subject, thread) in prunings.into_iter().filter(|(s, _)| !known.prunings.contains(s)) {
        open("pruning", subject, thread);
    }
    for (mark, idea, about) in current.marks.iter().filter(|k| !known.marks.contains(*k)) {
        let Some(nature) = NATURES.into_iter().find(|n| n == mark) else { continue };
        let thread = first_results(&|p| &p.idea == idea && p.marks.iter().any(|(m, a)| m == mark && a == about));
        open(nature, vec![idea.clone(), about.clone()], thread);
    }
    for head in current.code.iter().flat_map(|code| code.newly_unreached(known.code.as_ref())) {
        open("never_reached", vec![head], Vec::new());
    }
    if let Some(code) = &current.code {
        let (named, gone) = code.changed_doors(known.code.as_ref());
        named.into_iter().for_each(|door| open("door_named", vec![door], Vec::new()));
        gone.into_iter().for_each(|door| open("door_gone", vec![door], Vec::new()));
    }
    sort(&mut out);
    out
}

/// The order the Choices are listed in.
pub(crate) fn sort(choices: &mut [Choice]) {
    choices.sort_by_key(|c| (NATURES.iter().position(|n| *n == c.nature), c.point.clone()));
}

impl Choice {
    pub(crate) fn open(
        salt: &Salt,
        passages: &[Passage],
        known: &Facts,
        nature: &'static str,
        subject: Vec<String>,
        thread: Vec<u64>,
    ) -> Choice {
        let point = point(salt, &subject);
        let trial = thread.first().and_then(|id| passages.get(*id as usize - 1)).and_then(|p| p.context.trial.clone());
        Choice { id: choice_id(salt, nature, &point), nature, point, subject, thread, trial, since: known.revision.clone() }
    }

    pub fn to_value(&self) -> Value {
        json!({
            "id": self.id, "nature": self.nature, "point": self.point, "subject": self.subject,
            "thread": self.thread, "trial": self.trial, "since": self.since, "replay": replay_of(self.nature),
        })
    }
}
