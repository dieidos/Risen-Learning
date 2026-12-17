//! The verdicts of a SCIP index, counted: what the comparison compares with the bench (`scip.mjs`).
//!
//!     cargo run --release --example graph_counts -- <index.scip> <sources' folder> [--spans f.json] [--skip path]…
//!         [--library] [--list]
//!
//! One JSON line: the functions, the calls, and the count of each verdict. `--list` adds each function's verdict;
//! `--skip` names a path that is never opened.

use std::collections::BTreeMap;
use std::path::Path;

use risen_learning_core::graph::{Graph, Spans};
use risen_learning_core::scip::Index;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let after = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1));
    let index = Index::read(&std::fs::read(&args[0]).expect("an index")).expect("a SCIP index");
    let spans: Spans = after("--spans")
        .map(|f| serde_json::from_str(&std::fs::read_to_string(f).expect("spans")).expect("spans' JSON"))
        .unwrap_or_default();
    let skipped: Vec<&String> = args.windows(2).filter(|w| w[0] == "--skip").map(|w| &w[1]).collect();
    let sources: BTreeMap<String, String> = index
        .documents
        .iter()
        .filter(|d| !skipped.iter().any(|s| d.path == **s || d.path.starts_with(&format!("{}/", s.trim_end_matches('/')))))
        .filter_map(|d| {
            let bytes = std::fs::read(Path::new(&args[1]).join(&d.path)).ok()?;
            Some((d.path.clone(), String::from_utf8_lossy(&bytes).into_owned()))
        })
        .collect();
    let graph = Graph::of(&index, &spans);
    let verdicts = graph.verdicts(&sources, args.iter().any(|a| a == "--library"));
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for v in &verdicts {
        *counts.entry(v.name()).or_default() += 1;
    }
    let calls: usize = graph.calls.iter().map(|c| c.len()).sum();
    let mut out = serde_json::json!({"functions": graph.functions.len(), "calls": calls, "counts": counts});
    if args.iter().any(|a| a == "--list") {
        out["list"] = graph.functions.iter().zip(&verdicts).map(|(f, v)| serde_json::json!([f.symbol, v.name()])).collect();
    }
    println!("{out}");
}
