//! The public vectors are what the core says today, and the core refuses by name.

use risen_learning_core::{fingerprint_json, shape_json, Tree};
use serde_json::Value;

fn vectors() -> Value {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../vectors/probe-fingerprints-v1.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

#[test]
fn every_case_holds() {
    let v = vectors();
    let salt = v["salt"].as_str().unwrap();
    for case in v["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let tree = case["tree"].to_string();
        assert_eq!(fingerprint_json(salt, &tree).unwrap(), case["fingerprint"].as_str().unwrap(), "{name}");
        assert_eq!(shape_json(&tree).unwrap(), case["shape"].as_str().unwrap(), "{name}");
        let canonical: String = Tree::from_json(&tree).unwrap().canonical().iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(canonical, case["canonical"].as_str().unwrap(), "{name}");
        // a tree written back and read again is the same value
        let again = Tree::from_json(&tree).unwrap().to_json();
        assert_eq!(fingerprint_json(salt, &again).unwrap(), case["fingerprint"].as_str().unwrap(), "{name}, read back");
    }
}

#[test]
fn every_refusal_is_named() {
    for r in vectors()["refusals"].as_array().unwrap() {
        let got = fingerprint_json(r["salt"].as_str().unwrap(), r["tree_text"].as_str().unwrap()).unwrap_err();
        assert_eq!(got.name(), r["refused"].as_str().unwrap(), "{}", r["name"]);
    }
}

#[test]
fn too_deep_is_refused() {
    let deep = format!("{}[\"n\"]{}", "[\"l\",[".repeat(40), "]]".repeat(40));
    assert_eq!(shape_json(&deep).unwrap_err().name(), "VALUE_TOO_DEEP");
}

#[test]
fn another_salt_is_another_fingerprint() {
    let a = fingerprint_json("000102030405060708090a0b0c0d0e0f", "[\"b\",true]").unwrap();
    let b = fingerprint_json("100102030405060708090a0b0c0d0e0f", "[\"b\",true]").unwrap();
    assert_ne!(a, b);
}
