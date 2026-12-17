//! Writes the public vectors of the Map: `cargo run --example map > ../../vectors/probe-map-v1.json`.
//!
//! Two days of a small shop. Day 1 runs against no committed Map: everything is new. Its Map is committed. Day 2 runs
//! a changed `total` with another caller, against the committed Map: only what is new opens a Choice. Every language
//! plays the same steps through its own binding and compares.

use risen_learning_core::map::{choices, thread, Facts};
use risen_learning_core::{judge, judged_lines, Context, Ledger, Salt, State, Tree};
use serde_json::{json, Value};

const SALT: &str = "000102030405060708090a0b0c0d0e0f";

fn enter(key: &str, input: i64, context: Value) -> Value {
    json!({"do": "enter", "key": key, "input": ["l", [["i", input.to_string()]]], "context": context})
}

fn leave(id: u64, output: Value) -> Value {
    json!({"do": "leave", "id": id, "state": "done", "output": output})
}

fn main() {
    let day1 = json!({"who": "alice", "trial": "two lines", "revision": "r1"});
    let under = |parent: u64| {
        let mut c = day1.clone();
        c["parent"] = json!(parent);
        c
    };
    let steps1 = json!([
        enter("shop.load_order", 1, day1.clone()), leave(1, json!(["i", "100"])),
        enter("shop.to_csv", 100, day1.clone()),
        enter("shop.total", 100, under(2)),
        json!({"do": "observe", "id": 3, "key": "shop.price_lines"}), leave(3, json!(["i", "12"])),
        enter("shop.total", 100, under(2)), leave(4, json!(["i", "12"])),
        enter("shop.format_amount", 12, under(2)), leave(5, json!(["s", "12.00"])),
        enter("shop.format_total", 12, under(2)), leave(6, json!(["s", "12.00"])),
        leave(2, json!(["s", "total;12.00"])),
    ]);
    let day2 = json!({"who": "agent-a", "trial": "with a code", "revision": "r2"});
    let under2 = |parent: u64| {
        let mut c = day2.clone();
        c["parent"] = json!(parent);
        c
    };
    let steps2 = json!([
        enter("shop.load_order", 1, day2.clone()), leave(1, json!(["i", "100"])),
        enter("shop.to_csv", 100, day2.clone()),
        json!({"do": "observe", "id": 2, "key": "shop.price_lines"}),
        enter("shop.total", 100, under2(2)), leave(3, json!(["i", "11"])),
        enter("shop.format_amount", 11, under2(2)), leave(4, json!(["s", "11.00"])),
        leave(2, json!(["s", "total;11.00"])),
    ]);

    let salt = Salt::from_hex(SALT).unwrap();
    let mut first = Ledger::new(salt.clone());
    steps1.as_array().unwrap().iter().for_each(|s| play(&mut first, s));
    let facts1 = first.facts(Some("r1"));
    let choices1 = choices(&salt, first.passages(), &facts1, &Facts::default());
    let lines1 = judged_lines(&facts1).expect("the Map's lines are never refused");
    let verdicts1: Vec<Value> = judge(&lines1).iter().map(|(l, v, c)| json!([l, v.to_string(), c])).collect();

    let mut second = Ledger::new(salt.clone());
    steps2.as_array().unwrap().iter().for_each(|s| play(&mut second, s));
    let facts2 = second.facts(Some("r2"));
    let choices2 = choices(&salt, second.passages(), &facts2, &facts1);
    let merged = facts1.merged(&facts2);

    let doc = json!({
        "about": "Risen Learning probes: the Map and the Choices, the same in Python, TypeScript and Rust. Written by core (cargo run --example map); never edited by hand.",
        "version": 1,
        "salt": SALT,
        "day1": {
            "revision": "r1", "steps": steps1,
            "facts": serde_json::from_str::<Value>(&facts1.to_json()).unwrap(),
            "choices": choices1.iter().map(|c| c.to_value()).collect::<Vec<_>>(),
            "lines": lines1, "verdicts": verdicts1,
            "thread": {"of": 2, "is": thread(first.passages(), 2).unwrap()},
        },
        "day2": {
            "revision": "r2", "steps": steps2,
            "choices": choices2.iter().map(|c| c.to_value()).collect::<Vec<_>>(),
            "merged": serde_json::from_str::<Value>(&merged.to_json()).unwrap(),
        },
    });
    println!("{}", serde_json::to_string_pretty(&doc).unwrap());
}

fn play(ledger: &mut Ledger, step: &Value) {
    match step["do"].as_str().unwrap() {
        "enter" => {
            let input = Tree::from_json(&step["input"].to_string()).unwrap();
            let context = Context::from_json(&step["context"].to_string()).unwrap();
            ledger.enter(step["key"].as_str().unwrap(), &input, context).unwrap();
        }
        "observe" => ledger.observe(step["id"].as_u64().unwrap(), step["key"].as_str().unwrap()).unwrap(),
        _ => {
            let output = Tree::from_json(&step["output"].to_string()).unwrap();
            ledger.leave(step["id"].as_u64().unwrap(), State::Done, Some(&output)).unwrap();
        }
    }
}
