//! Writes the public vectors of the probes' fingerprints:
//! `cargo run --example vectors > ../../vectors/probe-fingerprints-v1.json`.
//!
//! Each case gives a value three ways: `native`, a description every language can build its own value from; `tree`,
//! what that value must become; and what the core says of it (`canonical`, `fingerprint`, `shape`). `same_as` names an
//! earlier case that must give the very same fingerprint.
//!
//! `native` is JSON, with these conventions: a JSON number is an integer; `{"$float": "0.1"}` a float (also `nan`,
//! `inf`, `-inf`, `-0`); `{"$int": "…"}` an integer of any size; `{"$bytes": "00ff"}` bytes; `{"$map": [[k, v], …]}` a
//! mapping whose keys are not all strings; `{"$set": […]}` a set. A case without `native` has none in every language.

use risen_learning_core::{fingerprint, shape, Salt, Tree};
use serde_json::{json, Value};

const SALT: &str = "000102030405060708090a0b0c0d0e0f";

type Case = (&'static str, Option<Value>, Value, Option<&'static str>);

fn cases() -> Vec<Case> {
    vec![
        ("nothing", Some(json!(null)), json!(["n"]), None),
        ("true", Some(json!(true)), json!(["b", true]), None),
        ("false", Some(json!(false)), json!(["b", false]), None),
        ("zero", Some(json!(0)), json!(["i", "0"]), None),
        ("three", Some(json!(3)), json!(["i", "3"]), None),
        ("three as a float is three", Some(json!({"$float": "3.0"})), json!(["f", "4008000000000000"]), Some("three")),
        ("minus zero is zero", Some(json!({"$float": "-0"})), json!(["f", "8000000000000000"]), Some("zero")),
        ("negative", Some(json!(-12)), json!(["i", "-12"]), None),
        (
            "an integer of any size",
            Some(json!({"$int": "123456789012345678901234567890"})),
            json!(["i", "123456789012345678901234567890"]),
            None,
        ),
        ("a tenth", Some(json!({"$float": "0.1"})), json!(["f", "3fb999999999999a"]), None),
        ("not a number", Some(json!({"$float": "nan"})), json!(["f", "7ff8000000000000"]), None),
        ("another NaN is the same NaN", None, json!(["f", "7ff0000000000001"]), Some("not a number")),
        ("infinity", Some(json!({"$float": "inf"})), json!(["f", "7ff0000000000000"]), None),
        ("minus infinity", Some(json!({"$float": "-inf"})), json!(["f", "fff0000000000000"]), None),
        ("empty text", Some(json!("")), json!(["s", ""]), None),
        ("text", Some(json!("héllo, wörld — ✓")), json!(["s", "héllo, wörld — ✓"]), None),
        ("bytes", Some(json!({"$bytes": "00ff10"})), json!(["y", "00ff10"]), None),
        ("empty list", Some(json!([])), json!(["l", []]), None),
        ("a list keeps its order", Some(json!([1, "a", null])), json!(["l", [["i", "1"], ["s", "a"], ["n"]]]), None),
        ("the other order is another value", Some(json!([null, "a", 1])), json!(["l", [["n"], ["s", "a"], ["i", "1"]]]), None),
        ("empty mapping", Some(json!({})), json!(["m", []]), None),
        (
            "a mapping",
            Some(json!({"a": 1, "b": [true]})),
            json!(["m", [[["s", "a"], ["i", "1"]], [["s", "b"], ["l", [["b", true]]]]]]),
            None,
        ),
        (
            "a mapping in the other order",
            None,
            json!(["m", [[["s", "b"], ["l", [["b", true]]]], [["s", "a"], ["i", "1"]]]]),
            Some("a mapping"),
        ),
        (
            "keys that are not text",
            Some(json!({"$map": [[2, "two"], [1, "one"]]})),
            json!(["m", [[["i", "2"], ["s", "two"]], [["i", "1"], ["s", "one"]]]]),
            None,
        ),
        ("a set", Some(json!({"$set": ["b", "a"]})), json!(["m", [[["s", "b"], ["n"]], [["s", "a"], ["n"]]]]), None),
        (
            "nested",
            Some(json!({"lines": [["pen", 3, {"$float": "1.5"}]], "code": null})),
            json!(["m", [
                [["s", "lines"], ["l", [["l", [["s", "pen"], ["i", "3"], ["f", "3ff8000000000000"]]]]]],
                [["s", "code"], ["n"]]
            ]]),
            None,
        ),
        ("an opaque object", None, json!(["o", "Connection"]), None),
    ]
}

fn main() {
    let salt = Salt::from_hex(SALT).unwrap();
    let mut out = Vec::new();
    let mut seen: Vec<(&str, String)> = Vec::new();
    for (name, native, tree_json, same_as) in cases() {
        let tree = Tree::from_json(&tree_json.to_string()).unwrap();
        let print = fingerprint(&salt, &tree);
        if let Some(other) = same_as {
            let earlier = &seen.iter().find(|(n, _)| *n == other).expect("same_as names an earlier case").1;
            assert_eq!(earlier, &print, "{name} must be {other}");
        }
        seen.push((name, print.clone()));
        let mut case = json!({
            "name": name,
            "tree": tree_json,
            "canonical": tree.canonical().iter().map(|b| format!("{b:02x}")).collect::<String>(),
            "fingerprint": print,
            "shape": shape(&tree),
        });
        if let Some(n) = native {
            case["native"] = n;
        }
        if let Some(s) = same_as {
            case["same_as"] = json!(s);
        }
        out.push(case);
    }
    let refusals = json!([
        {"name": "not a tree", "salt": SALT, "tree_text": "{\"i\": 3}", "refused": "VALUE_MALFORMED"},
        {"name": "an unknown tag", "salt": SALT, "tree_text": "[\"z\", 1]", "refused": "VALUE_MALFORMED"},
        {"name": "an integer that is not decimal", "salt": SALT, "tree_text": "[\"i\", \"0x10\"]", "refused": "VALUE_MALFORMED"},
        {"name": "a salt too short", "salt": "00ff", "tree_text": "[\"n\"]", "refused": "SALT_MALFORMED"},
        {"name": "a salt that is not hex", "salt": "zz0102030405060708090a0b0c0d0e0f", "tree_text": "[\"n\"]", "refused": "SALT_MALFORMED"},
    ]);
    let doc = json!({
        "about": "Risen Learning probes: the salted fingerprint of a value, the same in Python, TypeScript and Rust. Written by core (cargo run --example vectors); never edited by hand.",
        "version": 1,
        "fingerprint": "hex of the first 16 bytes of HMAC-SHA-256(key = salt, message = \"rl-probe-v1\" + 0x00 + canonical bytes)",
        "salt": SALT,
        "cases": out,
        "refusals": refusals,
    });
    println!("{}", serde_json::to_string_pretty(&doc).unwrap());
}
