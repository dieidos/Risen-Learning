//! under: the real call stack above a probe, kept as the graph's upstream — in a debug build
//! (the tests) only; a release build says the upstream was not read.
#![cfg(debug_assertions)]

use risen_learning::ideas::{use_idea, Board, Idea};

fn shop_total(n: u32) -> u32 {
    n * 2
}

#[inline(never)]
fn shop_handler(p: &Idea<fn(u32) -> u32>, n: u32) -> u32 {
    p.impact(n)
}

#[inline(never)]
fn shop_main(p: &Idea<fn(u32) -> u32>) -> u32 {
    shop_handler(p, 3)
}

#[test]
fn the_stack_above_a_probe_is_its_upstream() {
    let repo = std::env::temp_dir().join(format!("rl-climb-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&repo);
    let p: Idea<fn(u32) -> u32> = use_idea(shop_total as fn(u32) -> u32);
    let board = Board::open("graph-team", &repo, None, None, None).unwrap().observing(&["climb"]);
    assert_eq!(board.run(|| board.trial("one call", || shop_main(&p))), 6);
    let facts: serde_json::Value = serde_json::from_str(&board.draw().facts).unwrap();
    let graph: Vec<(String, String)> = facts["graph"]
        .as_array()
        .map(|g| g.iter().map(|e| (e[0].as_str().unwrap().to_owned(), e[1].as_str().unwrap().to_owned())).collect())
        .unwrap_or_default();
    let (main, handler) = (board.idea("climb::shop_main"), board.idea("climb::shop_handler"));
    assert!(graph.contains(&(main.clone(), handler.clone())), "main calls handler: {graph:?}");
    assert!(graph.iter().any(|(a, _)| *a == handler), "handler calls the probe: {graph:?}");
    let _ = std::fs::remove_dir_all(&repo);
}
