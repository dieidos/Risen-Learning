//! Writes the public vectors of the ledger of passages:
//! `cargo run --example passages > ../../vectors/probe-passages-v1.json`.
//!
//! A scenario is a list of steps played on one ledger; `ledger` is what the ledger must say afterwards. Every language
//! plays the same steps through its own binding and compares.

use risen_learning_core::{Context, Ledger, Salt, State, Tree};
use serde_json::{json, Value};

const SALT: &str = "000102030405060708090a0b0c0d0e0f";

fn main() {
    let steps = json!([
        {"do": "enter", "key": "shop.load_order", "input": ["l", [["m", [[["s", "lines"], ["l", []]]]]]], "context": {"who": "u1", "trial": "two lines", "revision": "r1"}},
        {"do": "leave", "id": 1, "state": "done", "output": ["m", [[["s", "lines"], ["l", []]]]]},
        {"do": "enter", "key": "shop.to_csv", "input": ["l", [["i", "3"]]], "context": {"who": "u1", "trial": "two lines", "revision": "r1", "change": "pr-412"}},
        {"do": "enter", "key": "shop.total", "input": ["l", [["i", "3"]]], "context": {"who": "u1", "trial": "two lines", "revision": "r1", "change": "pr-412", "parent": 2}},
        {"do": "leave", "id": 3, "state": "done", "output": ["f", "4021000000000000"]},
        {"do": "leave", "id": 2, "state": "failed", "output": ["o", "ValueError"]},
        {"do": "enter", "key": "shop.total", "input": ["l", [["i", "3"]]], "context": {}},
        {"do": "leave", "id": 4, "state": "cancelled"},
        {"do": "enter", "key": "shop.total", "input": ["l", [["i", "5"]]], "context": {"trial": "the sign"}},
        {"do": "signal", "id": 5},
        {"do": "leave", "id": 5, "state": "done", "output": ["i", "10"]},
        {"do": "enter", "key": "shop.total", "input": ["l", [["i", "5"]]], "context": {"trial": "the sign", "again": 5}},
        {"do": "leave", "id": 6, "state": "done", "output": ["i", "10"]},
    ]);
    let refusals = json!([
        {"name": "a parent that does not exist", "do": "enter", "key": "k", "input": ["n"], "context": {"parent": 9}, "refused": "PASSAGE_UNKNOWN"},
        {"name": "a passage that does not exist", "do": "leave", "id": 9, "state": "done", "refused": "PASSAGE_UNKNOWN"},
        {"name": "a passage ends once", "do": "leave", "id": 1, "state": "done", "refused": "PASSAGE_STATE"},
        {"name": "never back to pending", "do": "leave", "id": 4, "state": "pending", "refused": "PASSAGE_STATE"},
        {"name": "a context with an unknown fact", "do": "enter", "key": "k", "input": ["n"], "context": {"name": "Alice"}, "refused": "CONTEXT_MALFORMED"},
        {"name": "a sign after the passage ended", "do": "signal", "id": 1, "refused": "PASSAGE_STATE"},
        {"name": "running again what made no sign", "do": "enter", "key": "shop.load_order", "input": ["n"], "context": {"again": 1}, "refused": "PASSAGE_STATE"},
        {"name": "running again by another Idea", "do": "enter", "key": "shop.to_csv", "input": ["n"], "context": {"again": 5}, "refused": "PASSAGE_STATE"},
        {"name": "running again twice", "do": "enter", "key": "shop.total", "input": ["n"], "context": {"again": 5}, "refused": "PASSAGE_STATE"},
    ]);
    let mut ledger = Ledger::new(Salt::from_hex(SALT).unwrap());
    for step in steps.as_array().unwrap() {
        play(&mut ledger, step).unwrap();
    }
    for r in refusals.as_array().unwrap() {
        assert_eq!(play(&mut ledger, r).unwrap_err(), r["refused"].as_str().unwrap(), "{}", r["name"]);
    }
    let said: Value = serde_json::from_str(&ledger.to_json()).unwrap();
    let doc = json!({
        "about": "Risen Learning probes: the ledger of passages, the same in Python, TypeScript and Rust. Written by core (cargo run --example passages); never edited by hand.",
        "version": 1,
        "salt": SALT,
        "steps": steps,
        "ledger": said,
        "refusals": refusals,
        "ideas": {"shop.total": ledger.idea("shop.total"), "shop.to_csv": ledger.idea("shop.to_csv")},
    });
    println!("{}", serde_json::to_string_pretty(&doc).unwrap());
}

/// One step on a ledger; a refusal comes back by its name.
fn play(ledger: &mut Ledger, step: &Value) -> Result<(), String> {
    let name = |r: risen_learning_core::Refused| r.name().to_owned();
    match step["do"].as_str().unwrap() {
        "enter" => {
            let input = Tree::from_json(&step["input"].to_string()).map_err(name)?;
            let context = Context::from_json(&step["context"].to_string()).map_err(name)?;
            ledger.enter(step["key"].as_str().unwrap(), &input, context).map(|_| ()).map_err(name)
        }
        "signal" => ledger.signal(step["id"].as_u64().unwrap()).map_err(name),
        _ => {
            let state = State::from_name(step["state"].as_str().unwrap()).ok_or("PASSAGE_STATE")?;
            let output = step.get("output").map(|o| Tree::from_json(&o.to_string())).transpose().map_err(name)?;
            ledger.leave(step["id"].as_u64().unwrap(), state, output.as_ref()).map_err(name)
        }
    }
}
