//! The Map as `risen-learning map` says it: its Ideas, flows, modules and doors, and what could not be seen.

use std::collections::{BTreeMap, BTreeSet};

use risen_learning_core::map::Facts;

use crate::ideas::{Board, TeamMap};
use crate::project::counted_as;

pub(crate) fn map_lines(board: &Board, drawn: &TeamMap, head: Option<&str>, each_function: bool) -> Vec<String> {
    let Ok(facts) = Facts::from_json(&drawn.facts) else { return Vec::new() };
    let name = |t: &String| board.name(t);
    let or_none = |said: Vec<String>, between: &str| if said.is_empty() { "none".to_owned() } else { said.join(between) };
    let flow = |(a, b): &(String, String)| format!("{} → {}", name(a), name(b));
    let sorted = |tokens: Vec<&String>| {
        let mut names: Vec<String> = tokens.into_iter().map(name).collect();
        names.sort();
        names.join(", ")
    };
    let modules = |of: &BTreeMap<String, String>, once: bool| {
        let mut inside: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (function, door) in of {
            inside.entry(name(door)).or_default().push(name(function));
        }
        let said = inside.into_iter().map(|(door, mut functions)| {
            functions.sort();
            if once {
                functions.dedup();
            }
            format!("{door} ⊃ {}", functions.join(", "))
        });
        said.collect::<Vec<_>>().join("; ")
    };

    let mut ideas: Vec<(String, u64)> = facts.ideas.iter().map(|(t, n)| (name(t), *n)).collect();
    ideas.sort_by(|a, b| a.0.cmp(&b.0));
    let mut out = vec![
        head.map_or_else(|| format!("Map of {}", board.team()), str::to_owned),
        format!("  Ideas (passages): {}", or_none(ideas.iter().map(|(t, n)| format!("{t} ({n})")).collect(), ", ")),
        format!("  Flows: {}", or_none(facts.flows.keys().map(flow).collect(), "; ")),
    ];
    if !facts.graph.is_empty() {
        let nodes: BTreeSet<&String> = facts.graph.keys().flat_map(|(a, b)| [a, b]).collect();
        out.push(format!("  Graph run: {}, {}, upstream to downstream", counted_as(nodes.len(), "function"), counted_as(facts.graph.len(), "call")));
    }
    let read: serde_json::Value = serde_json::from_str(&drawn.facts).unwrap_or_default();
    let cycles: Vec<Vec<String>> = serde_json::from_value(read["cycles"].clone()).unwrap_or_default();
    if !cycles.is_empty() {
        let said: Vec<String> = cycles.iter().map(|c| c.iter().map(name).collect::<Vec<_>>().join(" ⇄ ")).collect();
        out.push(format!("  Cycles, each one node: {}", said.join("; ")));
    }
    if !facts.modules.is_empty() {
        out.push(format!("  Modules: {}", modules(&facts.modules, false)));
    }
    let code = facts.code.clone().unwrap_or_default();
    if !code.doors.is_empty() {
        out.push(format!("  Doors, from the code: {}", sorted(code.doors.iter().collect())));
        if !code.modules.is_empty() {
            out.push(format!("  Modules, from the code: {}", modules(&code.modules, true)));
        }
    }
    let mut deduced: Vec<String> = code.deduced.iter().filter(|f| !facts.flows.contains_key(*f)).map(flow).collect();
    deduced.sort();
    if !deduced.is_empty() {
        out.push(format!("  Flows the code leads to, not observed: {}", deduced.join("; ")));
    }
    if each_function && !code.unreached.is_empty() {
        out.push(format!("  Nothing reaches: {}", sorted(code.unreached.iter().collect())));
    }
    let (unread, unknown) = board.not_known();
    out.extend(unread.iter().map(|why| format!("  Code of {why}.")));
    if !unknown.is_empty() {
        out.push(format!("  Doors the code does not know: {}", unknown.join(", ")));
    }
    if !facts.ideas.is_empty() && facts.graph.is_empty() {
        out.push("  Calls around the probes: not observed here (feature `observe` and RUSTFLAGS=\"-C instrument-coverage\").".to_owned());
    }
    out
}
